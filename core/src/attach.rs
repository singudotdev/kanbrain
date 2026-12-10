//! References in items: the images, documents and URLs a task, note or decision links to from its markdown. Nothing
//! new is stored in an entry's file, only a [CommonMark link or image](https://spec.commonmark.org/0.31.2/#links)
//! in its description or a comment, so an older `kb` reads them as the text they are.
//!
//! Three kinds of reference:
//! - a file that is already in the project is referenced **in place**, by its path relative to the project's
//!   repository root (the folder holding `.brain/`): `[spec](docs/spec.pdf)`; nothing is copied;
//! - a file that has no place in the project is **imported**: copied into the brain's `assets/images/` (an image) or
//!   `assets/documents/` (any other file) and linked by its path relative to the brain, `![shot](assets/images/shot.png)`
//!   or `[spec](assets/documents/spec.pdf)`; the same name with the same content reuses the file, the same name with
//!   other content takes `-2`, `-3`… (nothing is ever overwritten), and a file over the brain's import limit
//!   ([`crate::settings::Settings::import_limit`]) is refused;
//! - a **URL** (`http` or `https`) is linked as it is, an image's as `![](URL)`.
//!
//! [`import_bytes`], [`import_file`], [`reference_file`] and [`url_link`] make the link; [`resolve`] turns a link's
//! destination back into a file (or a URL), refusing what leaves the brain's `assets/` or the repository.

use crate::brain::Brain;
use crate::model::{infallible, local, now};
use crate::settings::{DEFAULT_IMPORT_LIMIT, fmt_size};
use anyhow::{Context, Result, anyhow, bail};
use std::fmt::Write as _;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};

/// Where a brain keeps the images it imports, relative to the brain.
pub const IMAGES_DIR: &str = "assets/images";
/// Where a brain keeps the other files it imports, relative to the brain.
pub const DOCUMENTS_DIR: &str = "assets/documents";

/// The extensions of the files taken for images, lowercase: what is linked as `![](…)` and kept in `assets/images`.
const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif"];
/// The most characters of an imported file's name before its extension.
const MAX_STEM: usize = 100;
/// The most files of one name (`-2`, `-3`…) before an import gives up.
const MAX_SAME_NAME: u32 = 1000;

/// How a reference was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum How {
    /// A file of the project, linked where it is.
    Referenced,
    /// A file copied into the brain's `assets/`.
    Imported,
    /// A file of the brain's `assets/` already had this name and content: not copied again.
    Reused,
    /// A URL, linked as it is.
    Url,
}

impl How {
    /// The word `--json` says it with.
    pub fn as_str(self) -> &'static str {
        match self {
            How::Referenced => "referenced",
            How::Imported => "imported",
            How::Reused => "reused",
            How::Url => "url",
        }
    }
}

/// A reference made: the markdown to put in a text, and what it points to.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reference {
    /// The markdown link, `![name](assets/images/name.png)` for an image, `[name](assets/documents/name.pdf)` else.
    pub link: String,
    /// The link's destination: relative to the brain (an import) or the repository root (a reference), or the URL.
    pub dest: String,
    /// Whether it is an image, shown as one by a reader of the markdown.
    pub image: bool,
    /// How it was made.
    pub how: How,
}

/// What a link's destination points to ([`resolve`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Target {
    /// An `http` or `https` URL, as written.
    Url(String),
    /// A file, as an absolute path inside the brain's `assets/` or the repository.
    File(PathBuf),
}

/// Why a link's destination isn't a [`Target`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unresolved {
    /// It leaves the brain's `assets/` and the repository: `..`, an absolute path, or a link out of them.
    Escapes,
    /// No such file.
    Missing(String),
    /// Not a file or an `http(s)` URL: another scheme (`file:`, `data:`, `javascript:`…), or text that isn't a path.
    Unsupported(String),
}

impl std::fmt::Display for Unresolved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Escapes => write!(f, "leaves the brain's assets and the repository"),
            Self::Missing(path) => write!(f, "no file `{path}` in the brain's assets or the repository"),
            Self::Unsupported(what) => write!(f, "`{what}` is neither a file of the project nor an http(s) URL"),
        }
    }
}

impl std::error::Error for Unresolved {}

/// Whether a file named `name` is an image, by its extension (`.PNG` counts).
pub fn is_image(name: &str) -> bool {
    extension(name).is_some_and(|ext| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

/// The extension of `name`, without its dot, if it has a name before it.
fn extension(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then_some(ext)
}

/// `name` as the name of a file in `assets/`: its last path component, with anything but letters, digits, `.`, `_`
/// and `-` made a `-` (so it needs no quoting in a link and can't climb out of the folder), no leading or trailing
/// dot, an extension in lowercase, never a name Windows keeps for devices, at most [`MAX_STEM`] characters before the
/// extension. A name with nothing left is `file`.
pub fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut cleaned = String::new();
    for c in last.chars() {
        let keep = c.is_alphanumeric() || matches!(c, '.' | '_' | '-');
        let c = if keep { c } else { '-' };
        if c == '-' && cleaned.ends_with('-') {
            continue;
        }
        cleaned.push(c);
    }
    let cleaned = cleaned.trim_matches(['.', '-', '_']);
    let (stem, ext) = match extension(cleaned) {
        Some(ext) => (&cleaned[..cleaned.len() - ext.len() - 1], Some(ext.to_ascii_lowercase())),
        None => (cleaned, None),
    };
    let stem = stem.trim_matches(['.', '-', '_']);
    let mut stem: String = stem.chars().take(MAX_STEM).collect();
    if stem.is_empty() {
        stem = "file".to_string();
    }
    // `CON`, `nul.txt`…: Windows opens a device, whatever the extension.
    let device = ["con", "prn", "aux", "nul"].contains(&stem.to_ascii_lowercase().as_str())
        || (stem.len() == 4
            && (stem[..3].eq_ignore_ascii_case("com") || stem[..3].eq_ignore_ascii_case("lpt"))
            && stem.as_bytes()[3].is_ascii_digit());
    if device {
        stem.insert(0, '_');
    }
    match ext {
        Some(ext) => format!("{stem}.{ext}"),
        None => stem,
    }
}

/// The extension of the kind of file `bytes` start like, for what has no name: images and PDFs.
fn sniff_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'%', b'P', b'D', b'F', b'-', ..] => Some("pdf"),
        _ => None,
    }
}

/// The name of an import that has none (a pasted screenshot, bytes on stdin): `image-20261210-101502.png` for an
/// image, `file-…` for anything else, with the extension its first bytes say.
fn nameless(bytes: &[u8]) -> String {
    let at = local(now());
    let stamp = format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        at.year(),
        at.month(),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    );
    let ext = sniff_extension(bytes);
    let word = if ext.is_some_and(is_image_ext) { "image" } else { "file" };
    match ext {
        Some(ext) => format!("{word}-{stamp}.{ext}"),
        None => format!("{word}-{stamp}"),
    }
}

/// Whether `ext` is an image's.
fn is_image_ext(ext: &str) -> bool {
    IMAGE_EXTENSIONS.contains(&ext)
}

/// Copies `bytes` into the brain at `brain`: `assets/images/` for an image, else `assets/documents/`, as `name`
/// ([`safe_name`]d; with none, one made from the time and the bytes' first ones). A file of that name with the same
/// content is reused; with other content, the copy is named `NAME-2.EXT`, `-3`… Never overwrites. Refused when
/// `bytes` are more than `limit`.
pub fn import_bytes(brain: &Path, name: Option<&str>, bytes: &[u8], limit: u64) -> Result<Reference> {
    let mut name = match name {
        Some(name) => safe_name(name),
        None => nameless(bytes),
    };
    // A name with no extension (a pipe's, `--name shot`) gets the one the bytes show.
    if extension(&name).is_none()
        && let Some(ext) = sniff_extension(bytes)
    {
        name = format!("{name}.{ext}");
    }
    if bytes.len() as u64 > limit {
        bail!("{}", too_big(&name, Some(bytes.len() as u64), limit));
    }
    let image = is_image(&name);
    let folder = if image { IMAGES_DIR } else { DOCUMENTS_DIR };
    let (stored, reused) = store_asset(brain, folder, &name, bytes)?;
    let dest = format!("{folder}/{stored}");
    Ok(Reference {
        link: markdown(image, &stored, &dest),
        dest,
        image,
        how: if reused { How::Reused } else { How::Imported },
    })
}

/// Copies the file at `file` into the brain at `brain`, as [`import_bytes`] does with its content, named after it
/// (`name` says another). The size is checked before the file is read.
pub fn import_file(brain: &Path, file: &Path, name: Option<&str>, limit: u64) -> Result<Reference> {
    let shown = file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().into_owned());
    let size = regular_file(file)?.len();
    if size > limit {
        bail!("{}", too_big(&shown, Some(size), limit));
    }
    let bytes = fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    import_bytes(brain, Some(name.unwrap_or(&shown)), &bytes, limit)
}

/// What a file's metadata says, refused for anything but a file (a folder, a device, a pipe).
fn regular_file(file: &Path) -> Result<fs::Metadata> {
    let meta = fs::metadata(file).with_context(|| format!("reading {}", file.display()))?;
    if !meta.is_file() {
        bail!("{} isn't a file", file.display());
    }
    Ok(meta)
}

/// The refusal of a file over the limit, which says what else to do.
fn too_big(name: &str, size: Option<u64>, limit: u64) -> String {
    let is = size.map_or_else(|| "over".to_string(), |size| format!("is {}, over", fmt_size_roughly(size)));
    format!(
        "{name} {is} this brain's import limit of {}: reference it instead if it is a file of the project \
         (`--reference`), or raise the limit with `kb import-limit SIZE`",
        fmt_size(limit)
    )
}

/// A size for people: `120.5MB` (a megabyte is 1024 KB), or bytes when small.
fn fmt_size_roughly(size: u64) -> String {
    const UNITS: [(&str, u64); 3] = [("GB", 1 << 30), ("MB", 1 << 20), ("KB", 1 << 10)];
    for (unit, each) in UNITS {
        if size >= each {
            return format!("{}.{}{unit}", size / each, (size % each) * 10 / each);
        }
    }
    format!("{size}B")
}

/// Writes `bytes` as `name` in `folder` of the brain, or as the first of `name-2`, `name-3`… that doesn't exist yet
/// with other content; a file with the same content is the one used. Returns the name stored and whether it was there.
fn store_asset(brain: &Path, folder: &str, name: &str, bytes: &[u8]) -> Result<(String, bool)> {
    let root = brain.canonicalize().with_context(|| format!("reading {}", brain.display()))?;
    let dir = root.join(folder);
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    // `assets` may be a link: what it leads to has to be in the brain, or the file would be written elsewhere.
    let canonical = dir.canonicalize().with_context(|| format!("reading {}", dir.display()))?;
    if !canonical.starts_with(&root) {
        bail!("{} leads out of the brain: nothing written", dir.display());
    }
    let (stem, ext) = match extension(name) {
        Some(ext) => (&name[..name.len() - ext.len() - 1], format!(".{ext}")),
        None => (name, String::new()),
    };
    for n in 1..=MAX_SAME_NAME {
        let candidate = if n == 1 { name.to_string() } else { format!("{stem}-{n}{ext}") };
        let path = canonical.join(&candidate);
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let written = file.write_all(bytes).and_then(|()| file.sync_all());
                if let Err(e) = written {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(e).with_context(|| format!("writing {}", path.display()));
                }
                return Ok((candidate, false));
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                if same_content(&path, bytes) {
                    return Ok((candidate, true));
                }
            }
            Err(e) => return Err(e).with_context(|| format!("writing {}", path.display())),
        }
    }
    bail!("{MAX_SAME_NAME} different files are already named {name} in {folder}")
}

/// Whether the file at `path` (not a link) holds exactly `bytes`.
fn same_content(path: &Path, bytes: &[u8]) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else { return false };
    meta.is_file() && meta.len() == bytes.len() as u64 && fs::read(path).is_ok_and(|have| have == bytes)
}

/// Links the file at `file`, which is somewhere in the repository at `root`, by its path from the root; nothing is
/// copied. Refused when it is outside (also through a link) or isn't a file: import it instead.
pub fn reference_file(root: &Path, file: &Path) -> Result<Reference> {
    let root = root.canonicalize().with_context(|| format!("reading {}", root.display()))?;
    let path = file.canonicalize().with_context(|| format!("reading {}", file.display()))?;
    if !path.is_file() {
        bail!("{} isn't a file", file.display());
    }
    let Ok(relative) = path.strip_prefix(&root) else {
        bail!("{} is outside the project ({}): import it instead (`--import`)", file.display(), root.display());
    };
    let mut parts = Vec::new();
    for part in relative.components() {
        let Component::Normal(part) = part else { bail!("{} has no path from the project's root", file.display()) };
        parts.push(part.to_str().ok_or_else(|| anyhow!("{} isn't valid Unicode", file.display()))?);
    }
    let name = parts.last().copied().unwrap_or_default();
    let dest = parts.iter().map(|p| encode(p)).collect::<Vec<_>>().join("/");
    let image = is_image(name);
    Ok(Reference { link: markdown(image, name, &dest), dest, image, how: How::Referenced })
}

/// Links `url`, an `http` or `https` one, as it is: `![](URL)` when its path ends in an image's extension, else
/// `[last part of the path](URL)`. Refused for another scheme or a URL with a space or a control character.
pub fn url_link(url: &str) -> Result<Reference> {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    if rest.is_none_or(str::is_empty) {
        bail!("`{url}` isn't an http or https URL");
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>')) {
        bail!("`{url}` has a space, control character, < or >: encode it (%20)");
    }
    // Parentheses end a link destination early: their encoded forms are the same address.
    let dest = url.replace('(', "%28").replace(')', "%29");
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let image = is_image(path);
    let text = path.trim_end_matches('/').rsplit('/').next().filter(|t| !t.contains(':') && !t.is_empty());
    let host = path.split("://").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or(url);
    let link = if image { format!("![]({dest})") } else { markdown(false, text.unwrap_or(host), &dest) };
    Ok(Reference { link, dest, image, how: How::Url })
}

/// `![text](dest)` for an image, `[text](dest)` else, with `text`'s brackets and backslashes escaped.
fn markdown(image: bool, text: &str, dest: &str) -> String {
    let mut escaped = String::new();
    for c in text.chars() {
        if matches!(c, '[' | ']' | '\\') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    format!("{}[{escaped}]({dest})", if image { "!" } else { "" })
}

/// A path part as a link destination: a space, parentheses, brackets, `<`, `>`, `\`, `%`, `#`, `?` and control
/// characters as `%XX`, the rest as it is. [`resolve`] reads it back.
fn encode(part: &str) -> String {
    let mut out = String::new();
    for c in part.chars() {
        if c.is_control()
            || c.is_whitespace()
            || matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '\\' | '%' | '#' | '?')
        {
            let mut buf = [0; 4];
            for byte in c.encode_utf8(&mut buf).bytes() {
                infallible(write!(out, "%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The text of a link destination with its `%XX` escapes read; `None` for a bad escape or bytes that aren't UTF-8.
fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = text.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What the destination `dest` of a link in an item's markdown points to: an `http(s)` URL as it is, else a file.
/// A path under `assets/images/` or `assets/documents/` is looked for in the brain at `brain` first; any path is then
/// looked for from the repository root `root` (`None` for the central brain, which has none). Refused: anything that
/// leaves them (a `..`, an absolute path, a link to a file elsewhere), what has another scheme, a missing file, a
/// folder.
pub fn resolve(brain: &Path, root: Option<&Path>, dest: &str) -> Result<Target, Unresolved> {
    let dest = dest.trim();
    let dest = dest.strip_prefix('<').and_then(|d| d.strip_suffix('>')).unwrap_or(dest);
    let lower = dest.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(Target::Url(dest.to_string()));
    }
    let scheme = dest.split_once(':').is_some_and(|(s, _)| {
        s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    });
    let unsupported = || Unresolved::Unsupported(dest.to_string());
    if scheme || dest.starts_with("//") {
        return Err(unsupported());
    }
    let path = dest.split(['?', '#']).next().unwrap_or_default();
    let path = decode(path).ok_or_else(unsupported)?;
    if path.is_empty() || path.contains(['\\', '\0']) || path.chars().any(char::is_control) {
        return Err(unsupported());
    }
    if path.starts_with('/') {
        return Err(Unresolved::Escapes);
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => return Err(Unresolved::Escapes),
            part => parts.push(part),
        }
    }
    let relative = parts.join("/");
    let in_assets = [IMAGES_DIR, DOCUMENTS_DIR].iter().any(|dir| relative.starts_with(&format!("{dir}/")));
    let mut places: Vec<(&Path, PathBuf)> = Vec::new();
    if in_assets {
        places.push((brain, brain.join("assets")));
    }
    if let Some(root) = root {
        places.push((root, root.to_path_buf()));
    }
    for (base, inside) in places {
        let path = base.join(&relative);
        if fs::symlink_metadata(&path).is_err() {
            continue;
        }
        let (Ok(found), Ok(inside)) = (path.canonicalize(), inside.canonicalize()) else {
            return Err(Unresolved::Escapes);
        };
        if !found.starts_with(&inside) {
            return Err(Unresolved::Escapes);
        }
        if found.is_file() {
            return Ok(Target::File(found));
        }
    }
    Err(Unresolved::Missing(relative))
}

/// What `kb attach` is given.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum Source<'a> {
    /// A file, as typed (relative to the current folder).
    Path(&'a Path),
    /// An `http` or `https` URL.
    Url(&'a str),
    /// A file's bytes with its name, if it has one: what comes on stdin, or from a clipboard.
    Bytes(Option<&'a str>, &'a [u8]),
}

/// What to do with a file that is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Mode {
    /// Reference a file that is in the project, import any other.
    #[default]
    Auto,
    /// Copy it into the brain.
    Import,
    /// Link it where it is, only if it is in the project.
    Reference,
}

/// Where in an entry the link goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Place {
    /// At the end of the description.
    #[default]
    Description,
    /// In a new comment.
    Comment,
}

impl Brain {
    /// The repository root of a project's brain: the folder holding its `.brain/`. `None` for the central brain.
    pub fn repo_root(&self) -> Option<PathBuf> {
        let dir = self.store.dir();
        let name = dir.file_name().and_then(|n| n.to_str());
        let canonical = dir.canonicalize().ok()?;
        (name == Some(crate::store::PROJECT_DIR)).then(|| canonical.parent().map(Path::to_path_buf)).flatten()
    }

    /// The most bytes a file imported into this brain may have: its `import-limit` setting, else 50 MB.
    pub fn import_limit(&self) -> Result<u64> {
        Ok(self.store.load_settings()?.import_limit.unwrap_or(DEFAULT_IMPORT_LIMIT))
    }

    /// Makes the reference to `source` for this brain, importing a file into its `assets/` where `mode` says (or, with
    /// [`Mode::Auto`], where the file isn't in the project) and writing nothing else.
    pub fn reference(&self, source: Source<'_>, mode: Mode, name: Option<&str>) -> Result<Reference> {
        let dir = self.store.dir();
        let root = self.repo_root();
        let named = |what: &str| name.map_or(Ok(()), |_| bail!("--name names a file that is imported: {what}"));
        match source {
            Source::Url(url) => {
                if mode == Mode::Import {
                    bail!("a URL is linked, not imported: leave out --import");
                }
                named("a URL is linked as it is")?;
                url_link(url)
            }
            Source::Bytes(given, bytes) => {
                if mode == Mode::Reference {
                    bail!("bytes from stdin have no place in the project to reference: leave out --reference");
                }
                import_bytes(dir, name.or(given), bytes, self.import_limit()?)
            }
            Source::Path(file) => {
                if let Some(already) = already_imported(dir, file) {
                    named("this file is in the brain's assets already")?;
                    return Ok(already);
                }
                let inside = root.as_deref().is_some_and(|root| {
                    root.canonicalize()
                        .ok()
                        .zip(file.canonicalize().ok())
                        .is_some_and(|(root, file)| file.starts_with(root))
                });
                match mode {
                    Mode::Reference => {
                        named("a file is referenced where it is")?;
                        let Some(root) = &root else {
                            bail!("the central brain has no repository to reference a file in: import it (`--import`)");
                        };
                        reference_file(root, file)
                    }
                    Mode::Import => import_file(dir, file, name, self.import_limit()?),
                    Mode::Auto => match &root {
                        Some(root) if inside => {
                            named("a file in the project is referenced where it is: add --import")?;
                            reference_file(root, file)
                        }
                        _ => import_file(dir, file, name, self.import_limit()?),
                    },
                }
            }
        }
    }

    /// Makes the reference to `source` ([`Brain::reference`]) and puts its link in entry `id`: at the end of the
    /// description after a blank line, or in a new comment.
    pub fn attach(
        &mut self,
        id: u32,
        source: Source<'_>,
        mode: Mode,
        name: Option<&str>,
        into: Place,
    ) -> Result<Reference> {
        // An entry that isn't there is found before a file is copied for it.
        let entry = self.entry(id)?;
        let description = entry.description.clone();
        let reference = self.reference(source, mode, name)?;
        match into {
            Place::Comment => {
                self.add_comment(id, &reference.link)?;
            }
            Place::Description => {
                let text = if description.trim().is_empty() {
                    reference.link.clone()
                } else {
                    format!("{}\n\n{}", description.trim_end(), reference.link)
                };
                self.set_description(id, &text)?;
            }
        }
        Ok(reference)
    }
}

/// The reference to `file` if it is already a file of the brain's `assets/images/` or `assets/documents/`, which
/// needs no copy.
fn already_imported(brain: &Path, file: &Path) -> Option<Reference> {
    let brain = brain.canonicalize().ok()?;
    let file = file.canonicalize().ok().filter(|f| f.is_file())?;
    let relative = file.strip_prefix(&brain).ok()?;
    let parts: Vec<&str> = relative.components().filter_map(|c| c.as_os_str().to_str()).collect();
    let [assets, folder @ ("images" | "documents"), name] = parts.as_slice() else { return None };
    if *assets != "assets" || relative.components().count() != 3 {
        return None;
    }
    let image = *folder == "images";
    let dest = format!("assets/{folder}/{}", encode(name));
    Some(Reference { link: markdown(image, name, &dest), dest, image, how: How::Reused })
}

/// Everything on `reader` up to `limit` bytes; one more is an error, the file being over it.
pub fn read_limited(reader: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit.saturating_add(1)).read_to_end(&mut bytes).context("reading stdin")?;
    if bytes.len() as u64 > limit {
        bail!("{}", too_big("what came on stdin", None, limit));
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "../tests/attach.rs"]
mod tests;
