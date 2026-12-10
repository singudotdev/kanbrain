//! Previews of the images a text links over `https`: which URLs may be fetched, the fetch, and the cache on disk.
//!
//! An image link whose destination is a file of the project needs none of this (see `kanbrain_core::attach::resolve`);
//! only `![](https://…)` does. A preview is a request the person didn't make for that page, so it is held to rules:
//! - `https` only: any other scheme, and a URL with credentials, is shown as a plain link, never fetched;
//! - only public hosts: `localhost`, names that only a local network has, and any address that is loopback, private,
//!   link-local, shared, multicast or reserved are refused, **after** the name is resolved (the address connected to
//!   is the one checked, pinned with curl's `--resolve`), and again at every redirect, of which three are followed;
//! - at most [`MAX_IMAGE`] bytes, [`TIMEOUT`] seconds and [`MAX_PARALLEL`] fetches at a time, and only what starts as
//!   an image of a format the window draws (PNG, JPEG, GIF, WebP, BMP): nothing else is kept;
//! - cached in the cache folder ([`cache_folder`]), at most [`MAX_CACHE`] bytes in all, the least recently used
//!   removed first ([`evict`]);
//! - never while the setting is off (`Board::url_previews`).
//!
//! curl's options are those of its manual ([`--resolve`](https://curl.se/docs/manpage.html#--resolve),
//! [`--proto` and `--proto-redir`](https://curl.se/docs/manpage.html#--proto),
//! [`--max-filesize`](https://curl.se/docs/manpage.html#--max-filesize),
//! [`--write-out`](https://curl.se/docs/manpage.html#-w), whose `%{stderr}` sends what follows to the error output).
//! The window draws the files with GPUI's `img` element and takes dropped files and clipboard images through
//! `ExternalPaths` and `ClipboardEntry::Image` (Zed 1.29.2, `crates/gpui/src/{elements/img,platform,interactive}.rs`).
//!
//! The fetch is done by `curl`, as the update check is (`kanbrain_core::cli::update`): no HTTP client of the app's own,
//! so no new dependency, and TLS is the system's.

use kanbrain_core::cli::update::hide_console;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

/// The most bytes one image may have.
pub const MAX_IMAGE: u64 = 10 * 1024 * 1024;
/// The most bytes the cache keeps in all; the least recently used images go first.
pub const MAX_CACHE: u64 = 200 * 1024 * 1024;
/// The most time one fetch may take, connecting included.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// How many fetches run at once.
pub const MAX_PARALLEL: usize = 4;
/// How many redirects a fetch follows, each checked as the first URL is.
const MAX_REDIRECTS: usize = 3;

/// The folder the previews are cached in: `kanbrain/previews` in the user's cache folder, where `kb` keeps its locks
/// and backups too, which an uninstall that purges removes with it. None in tests, which name their own.
#[cfg(not(test))]
pub fn cache_folder() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("kanbrain").join("previews"))
}

/// In tests, none, so nothing is fetched or cached in the real one.
#[cfg(test)]
pub fn cache_folder() -> Option<PathBuf> {
    None
}

/// Why a URL isn't fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Not `https`.
    NotHttps,
    /// No host, a space or control character, or credentials (`user:pass@`).
    Malformed,
    /// `localhost`, a name only a local network has, or an address that isn't a public one.
    NotPublic,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotHttps => "only https images are previewed",
            Self::Malformed => "not a URL that can be previewed",
            Self::NotPublic => "a local or private address isn't previewed",
        })
    }
}

/// Where an `https` URL points: its host and port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// The host, lowercase, without the brackets an IPv6 address is written in or a final dot.
    pub host: String,
    /// The port, 443 unless the URL names one.
    pub port: u16,
}

/// Where `url` points, if it may be previewed: an `https` URL (any case) with a host that is a public name or
/// address by what can be told without asking the network (see [`public`] for the addresses a name resolves to).
pub fn check_url(url: &str) -> Result<Site, Refused> {
    let url = url.trim();
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Refused::Malformed);
    }
    let (scheme, rest) = url.split_once("://").ok_or(Refused::NotHttps)?;
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(Refused::NotHttps);
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err(Refused::Malformed);
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(inner) => {
            let (host, after) = inner.split_once(']').ok_or(Refused::Malformed)?;
            (host, after.strip_prefix(':'))
        }
        None => match authority.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    let port = match port {
        None => 443,
        Some(port) => port.parse().map_err(|_| Refused::Malformed)?,
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Err(Refused::Malformed);
    }
    let local_name = host == "localhost"
        || [".localhost", ".local", ".internal", ".lan", ".home.arpa", ".intranet", ".corp"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
        // A name with no dot is a local network's.
        || (host.parse::<IpAddr>().is_err() && !host.contains('.'));
    if local_name || host.parse::<IpAddr>().is_ok_and(|ip| !public(ip)) {
        return Err(Refused::NotPublic);
    }
    Ok(Site { host, port })
}

/// Whether `ip` is an address of the public internet: not loopback, unspecified, private, link-local, shared
/// (carrier-grade NAT), documentation, benchmarking, multicast, broadcast or reserved, and for an IPv6 address that
/// carries an IPv4 one (mapped, NAT64), not when that one isn't.
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

/// [`public`] for an IPv4 address.
fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        // 0.0.0.0/8, this network.
        || a == 0
        // 100.64.0.0/10, shared address space.
        || (a == 100 && (64..128).contains(&b))
        // 192.0.0.0/24, IETF protocol assignments.
        || (a == 192 && b == 0 && c == 0)
        // 198.18.0.0/15, benchmarking.
        || (a == 198 && (b == 18 || b == 19))
        // 240.0.0.0/4, reserved.
        || a >= 240)
}

/// [`public`] for an IPv6 address.
fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return public_v4(v4);
    }
    let segments = ip.segments();
    let s = |i: usize| segments[i];
    // 64:ff9b::/96, NAT64: the address it carries is the one reached.
    if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        let [high, second] = segments[6].to_be_bytes();
        let [third, low] = segments[7].to_be_bytes();
        return public_v4(Ipv4Addr::new(high, second, third, low));
    }
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        // fc00::/7, unique local.
        || (s(0) & 0xfe00) == 0xfc00
        // fe80::/10, link-local; fec0::/10, site-local, deprecated.
        || (s(0) & 0xffc0) == 0xfe80
        || (s(0) & 0xffc0) == 0xfec0
        // 2001:db8::/32, documentation.
        || (s(0) == 0x2001 && s(1) == 0xdb8))
}

/// The extension of the image format `bytes` start as, among those the window draws, or none: what isn't one of them
/// is never cached.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'B', b'M', ..] if bytes.len() > 14 => Some("bmp"),
        _ => None,
    }
}

/// The extensions a cached image may have.
const EXTENSIONS: [&str; 5] = ["png", "jpg", "gif", "webp", "bmp"];

/// The name a URL's cached image has, without its extension: the 64-bit FNV-1a hash of the URL, in hex. A name only
/// has to be the same for the same URL, and not to climb out of the folder.
pub fn cache_name(url: &str) -> String {
    let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

/// The image cached for `url` in `folder`, if there is one; it counts as used now, so [`evict`] leaves it for last.
pub fn cached(folder: &Path, url: &str) -> Option<PathBuf> {
    let name = cache_name(url);
    let path = EXTENSIONS.iter().map(|ext| folder.join(format!("{name}.{ext}"))).find(|path| path.is_file())?;
    // Touched, so it's the most recently used; a failure only leaves it older than it is.
    fs::File::options().write(true).open(&path).and_then(|file| file.set_modified(SystemTime::now())).ok();
    Some(path)
}

/// Keeps `bytes`, an image fetched from `url`, in `folder` (made if missing) and then evicts down to `max` bytes in
/// all. Refused when they're over [`MAX_IMAGE`] or aren't an image the window draws.
pub fn store(folder: &Path, url: &str, bytes: &[u8], max: u64) -> Result<PathBuf, String> {
    if bytes.len() as u64 > MAX_IMAGE {
        return Err(format!("the image is over {} MB", MAX_IMAGE / (1024 * 1024)));
    }
    let ext = sniff(bytes).ok_or("not an image of a kind that can be previewed (PNG, JPEG, GIF, WebP, BMP)")?;
    fs::create_dir_all(folder).map_err(|e| format!("couldn't make the cache folder: {e}"))?;
    let name = cache_name(url);
    let path = folder.join(format!("{name}.{ext}"));
    let temporary = folder.join(format!(".{name}.tmp"));
    fs::write(&temporary, bytes)
        .and_then(|()| fs::rename(&temporary, &path))
        .map_err(|e| format!("couldn't cache the image: {e}"))?;
    evict(folder, max);
    Ok(path)
}

/// Deletes the least recently used images of `folder` until the rest are at most `max` bytes, and any temporary file a
/// fetch left. Only files of the cache's own names are touched.
pub fn evict(folder: &Path, max: u64) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = entry.metadata().and_then(|m| m.modified().map(|at| (m.len(), at))) else { continue };
        if name.starts_with('.') && Path::new(&name).extension().is_some_and(|ext| ext == "tmp") {
            fs::remove_file(entry.path()).ok();
        } else if EXTENSIONS.iter().any(|ext| name.ends_with(&format!(".{ext}"))) {
            files.push((meta.1, meta.0, entry.path()));
        }
    }
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    files.sort();
    for (_, size, path) in files {
        if total <= max {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

/// What curl said after a request: the status code and where a redirect points.
#[derive(Debug, PartialEq, Eq)]
pub struct Reply {
    /// The HTTP status code, 0 when there was none.
    pub status: u16,
    /// The URL of a redirect, empty if the reply isn't one.
    pub redirect: String,
}

/// Reads what curl's `--write-out '%{stderr}%{http_code} %{redirect_url}'` wrote.
pub fn reply(written: &str) -> Reply {
    let line = written.lines().last().unwrap_or_default().trim();
    let (code, redirect) = line.split_once(' ').unwrap_or((line, ""));
    Reply { status: code.parse().unwrap_or(0), redirect: redirect.trim().to_string() }
}

/// curl's arguments for fetching `url` from `site`, at the address `ip` that was checked: it connects there and nowhere
/// else (`--resolve`), speaks `https` only, also for a redirect, which isn't followed (the caller checks it first),
/// and gives up past [`TIMEOUT`] or `max` bytes.
pub fn curl_args(url: &str, site: &Site, ip: IpAddr, max: u64) -> Vec<String> {
    let address = match ip {
        IpAddr::V6(ip) => format!("[{ip}]"),
        IpAddr::V4(ip) => ip.to_string(),
    };
    vec![
        "--silent".into(),
        "--proto".into(),
        "=https".into(),
        "--proto-redir".into(),
        "=https".into(),
        "--max-time".into(),
        TIMEOUT.as_secs().to_string(),
        "--max-filesize".into(),
        max.to_string(),
        "--resolve".into(),
        format!("{}:{}:{address}", site.host, site.port),
        "--user-agent".into(),
        "kanbrain".into(),
        "--write-out".into(),
        "%{stderr}%{http_code} %{redirect_url}".into(),
        "--".into(),
        url.into(),
    ]
}

/// Fetches the image at `url` into the cache `folder`: through `program` (`curl`), at an address of the host that is
/// public, following up to [`MAX_REDIRECTS`] redirects, each checked as `url` is. The path of the cached image, or why
/// there is none, in words for a person.
pub fn fetch(program: &str, url: &str, folder: &Path, cache_max: u64) -> Result<PathBuf, String> {
    let mut url = url.trim().to_string();
    for _ in 0..=MAX_REDIRECTS {
        let site = check_url(&url).map_err(|e| e.to_string())?;
        let addresses: Vec<IpAddr> = (site.host.as_str(), site.port)
            .to_socket_addrs()
            .map_err(|_| format!("couldn't find {}", site.host))?
            .map(|a| a.ip())
            .collect();
        // Every address must be public: a name that also resolves to a private one isn't trusted.
        let ip = addresses.first().copied().filter(|_| addresses.iter().all(|&ip| public(ip)));
        let ip = ip.ok_or_else(|| Refused::NotPublic.to_string())?;
        let (body, reply) = run(program, &curl_args(&url, &site, ip, MAX_IMAGE), MAX_IMAGE)?;
        match reply.status {
            200 => return store(folder, &url, &body, cache_max),
            301 | 302 | 303 | 307 | 308 if !reply.redirect.is_empty() => url = reply.redirect,
            0 => return Err("couldn't connect".to_string()),
            status => return Err(format!("the server answered {status}")),
        }
    }
    Err("too many redirects".to_string())
}

/// Runs `program` with `args`, reading at most `max` bytes of its output, which it is stopped for beyond: that and
/// what it said of the reply.
fn run(program: &str, args: &[String], max: u64) -> Result<(Vec<u8>, Reply), String> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_console(&mut command);
    let mut child = command.spawn().map_err(|e| format!("couldn't run {program}: {e}"))?;
    let mut body = Vec::new();
    let read = child.stdout.take().map(|out| out.take(max + 1).read_to_end(&mut body));
    if body.len() as u64 > max {
        child.kill().ok();
        child.wait().ok();
        return Err(format!("the download was stopped at {} MB", MAX_IMAGE / (1024 * 1024)));
    }
    let mut written = String::new();
    if let Some(mut err) = child.stderr.take() {
        err.read_to_string(&mut written).ok();
    }
    child.wait().ok();
    if let Some(Err(e)) = read {
        return Err(format!("couldn't read the image: {e}"));
    }
    Ok((body, reply(&written)))
}

/// Where a preview stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    /// Being fetched.
    Loading,
    /// Cached at this path.
    Ready(PathBuf),
    /// Not fetched or not an image, with why.
    Failed(String),
}

/// What the app knows of the previews, shared by the board and the views drawn from it.
#[derive(Debug, Clone, Default)]
pub struct Previews {
    /// The state, behind a cell: drawing a text asks for a preview and starts it, with the board only borrowed.
    inner: Rc<RefCell<Inner>>,
}

/// What [`Previews`] holds.
#[derive(Debug, Default)]
struct Inner {
    /// Where each URL asked for stands.
    states: HashMap<String, Preview>,
    /// The URLs waiting for a fetch, which [`Previews::take_wanted`] hands out.
    wanted: Vec<String>,
    /// How many fetches run.
    running: usize,
    /// The cache folder; none when there's no place to keep one.
    folder: Option<PathBuf>,
}

impl Previews {
    /// Previews cached in `folder`.
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self { inner: Rc::new(RefCell::new(Inner { folder, ..Inner::default() })) }
    }

    /// Where the preview of `url` stands, started if it's new: the cache is looked in first, then it's queued. A URL
    /// that may not be fetched is failed at once.
    pub fn want(&self, url: &str) -> Preview {
        let mut inner = self.inner.borrow_mut();
        if let Some(state) = inner.states.get(url) {
            return state.clone();
        }
        let state = if let Err(refused) = check_url(url) {
            Preview::Failed(refused.to_string())
        } else if let Some(path) = inner.folder.as_deref().and_then(|folder| cached(folder, url)) {
            Preview::Ready(path)
        } else if inner.folder.is_none() {
            Preview::Failed("there's no cache folder to keep it in".to_string())
        } else {
            inner.wanted.push(url.to_string());
            Preview::Loading
        };
        inner.states.insert(url.to_string(), state.clone());
        state
    }

    /// The URLs to fetch now, as many as [`MAX_PARALLEL`] leaves room for, with the folder they go in.
    pub fn take_wanted(&self) -> Option<(PathBuf, Vec<String>)> {
        let mut inner = self.inner.borrow_mut();
        let folder = inner.folder.clone()?;
        let room = MAX_PARALLEL.saturating_sub(inner.running).min(inner.wanted.len());
        let urls: Vec<String> = inner.wanted.drain(..room).collect();
        inner.running += urls.len();
        (!urls.is_empty()).then_some((folder, urls))
    }

    /// Records how the fetch of `url` ended.
    pub fn finish(&self, url: &str, result: Result<PathBuf, String>) {
        let mut inner = self.inner.borrow_mut();
        inner.running = inner.running.saturating_sub(1);
        inner.states.insert(url.to_string(), result.map_or_else(Preview::Failed, Preview::Ready));
    }

    /// Forgets the failures, so the next draw asks for those images again: when previews are turned back on.
    pub fn retry_failed(&self) {
        self.inner.borrow_mut().states.retain(|_, state| !matches!(state, Preview::Failed(_)));
    }
}

/// How an image link `![alt](dest)` is shown, from what its destination points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// The image, a file to draw: of the project, or a preview cached.
    Image(PathBuf),
    /// A preview being fetched: the link stands in for it.
    Loading(String),
    /// A URL shown as a link, with why it isn't a preview: not `https`, a private address, previews turned off, a fetch
    /// that failed.
    Link(String, String),
    /// A file of the project that isn't an image: a link to open it.
    File(String),
    /// Nothing to draw or open: why (no such file, a path out of the project, not a link).
    Missing(String),
}

/// What turns an image's destination in a text of one brain into what is drawn: where its files are, and whether
/// previews of URLs are on.
#[derive(Debug, Clone)]
pub struct Images {
    /// The brain's folder, where `assets/` is.
    pub brain: PathBuf,
    /// The repository's root, where a file referenced in place is; none for the central brain.
    pub root: Option<PathBuf>,
    /// The previews, shared.
    pub previews: Previews,
    /// Whether URLs are previewed.
    pub enabled: bool,
}

impl Images {
    /// What `dest` is as an image.
    pub fn show(&self, dest: &str) -> Shown {
        use kanbrain_core::attach::{Target, is_image, resolve};
        match resolve(&self.brain, self.root.as_deref(), dest) {
            Ok(Target::File(path)) => {
                if path.file_name().and_then(|n| n.to_str()).is_some_and(is_image) {
                    Shown::Image(path)
                } else {
                    Shown::File(dest.to_string())
                }
            }
            Ok(Target::Url(url)) => {
                if let Err(refused) = check_url(&url) {
                    return Shown::Link(url, refused.to_string());
                }
                if !self.enabled {
                    return Shown::Link(url, "previews of URLs are off".to_string());
                }
                match self.previews.want(&url) {
                    Preview::Ready(path) => Shown::Image(path),
                    Preview::Loading => Shown::Loading(url),
                    Preview::Failed(why) => Shown::Link(url, why),
                }
            }
            Ok(_) => Shown::Missing(format!("{dest} isn't a file or a URL")),
            // Plain text: the reason names the path in markdown's backticks.
            Err(e) => Shown::Missing(e.to_string().replace('`', "")),
        }
    }

    /// The file a link to `dest` opens: why not, if it's none.
    pub fn file(&self, dest: &str) -> Result<PathBuf, String> {
        match kanbrain_core::attach::resolve(&self.brain, self.root.as_deref(), dest) {
            Ok(kanbrain_core::attach::Target::File(path)) => Ok(path),
            Ok(kanbrain_core::attach::Target::Url(url)) => Err(format!("{url} is a URL, not a file")),
            Ok(_) => Err(format!("{dest} isn't a file")),
            Err(e) => Err(format!("can't open {dest}: {e}")),
        }
    }
}

#[cfg(test)]
#[path = "../tests/previews.rs"]
mod tests;
