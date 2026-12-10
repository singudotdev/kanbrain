use super::*;
use crate::store::Store;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-pixels-";
const LIMIT: u64 = DEFAULT_IMPORT_LIMIT;

/// A repository folder with a `.brain/` in it and a file `docs/My spec (v2).pdf`, and a folder outside it with `shot.png`.
struct Project {
    dir: tempfile::TempDir,
}

impl Project {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        fs::create_dir_all(root.join(".brain")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs/My spec (v2).pdf"), b"%PDF-1.7 spec").unwrap();
        fs::write(root.join("logo.PNG"), PNG).unwrap();
        fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
        fs::write(dir.path().join("elsewhere/shot.png"), PNG).unwrap();
        fs::write(dir.path().join("elsewhere/notes.txt"), b"plain").unwrap();
        Self { dir }
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("repo")
    }

    fn brain_dir(&self) -> PathBuf {
        self.root().join(".brain")
    }

    fn elsewhere(&self, name: &str) -> PathBuf {
        self.dir.path().join("elsewhere").join(name)
    }

    fn brain(&self) -> Brain {
        let mut brain = Brain::open(Store::at(self.brain_dir()).unwrap()).unwrap();
        brain.add(crate::brain::NewEntry { title: "A task".into(), ..Default::default() }).unwrap();
        brain
    }
}

#[test]
fn names_are_made_safe_for_a_folder_and_a_link() {
    let cases = [
        ("shot.png", "shot.png"),
        ("Screen Shot (1).PNG", "Screen-Shot-1.png"),
        ("../../etc/passwd", "passwd"),
        ("..\\..\\evil.exe", "evil.exe"),
        (".hidden", "hidden"),
        ("a[b](c).md", "a-b-c.md"),
        ("日本語.pdf", "日本語.pdf"),
        ("", "file"),
        ("...", "file"),
        ("con.txt", "_con.txt"),
        ("LPT1", "_LPT1"),
        ("archive.tar.GZ", "archive.tar.gz"),
        ("trailing. ", "trailing"),
    ];
    for (given, want) in cases {
        assert_eq!(safe_name(given), want, "{given:?}");
    }
    assert!(safe_name(&"x".repeat(500)).len() <= MAX_STEM);
}

#[test]
fn images_go_to_assets_images_and_other_files_to_assets_documents() {
    let project = Project::new();
    let shot = import_bytes(&project.brain_dir(), Some("shot.png"), PNG, LIMIT).unwrap();
    assert_eq!(shot.link, "![shot.png](assets/images/shot.png)");
    assert_eq!((shot.how, shot.image), (How::Imported, true));
    assert_eq!(fs::read(project.brain_dir().join("assets/images/shot.png")).unwrap(), PNG);
    let doc = import_bytes(&project.brain_dir(), Some("My notes.txt"), b"hi", LIMIT).unwrap();
    assert_eq!(doc.link, "[My-notes.txt](assets/documents/My-notes.txt)");
    assert!(!doc.image);
    assert!(project.brain_dir().join("assets/documents/My-notes.txt").is_file());
}

#[test]
fn the_same_name_with_the_same_content_reuses_the_file_and_other_content_takes_a_number() {
    let project = Project::new();
    let brain = project.brain_dir();
    let first = import_bytes(&brain, Some("a.txt"), b"one", LIMIT).unwrap();
    let again = import_bytes(&brain, Some("a.txt"), b"one", LIMIT).unwrap();
    assert_eq!((first.how, again.how), (How::Imported, How::Reused));
    assert_eq!(first.dest, again.dest);
    let second = import_bytes(&brain, Some("a.txt"), b"two", LIMIT).unwrap();
    assert_eq!(second.dest, "assets/documents/a-2.txt");
    let third = import_bytes(&brain, Some("a.txt"), b"three", LIMIT).unwrap();
    assert_eq!(third.dest, "assets/documents/a-3.txt");
    // Each is found again by its content, wherever in the row it is.
    assert_eq!(import_bytes(&brain, Some("a.txt"), b"two", LIMIT).unwrap().dest, second.dest);
    assert_eq!(import_bytes(&brain, Some("a.txt"), b"three", LIMIT).unwrap().how, How::Reused);
    let folder = brain.join("assets/documents");
    assert_eq!(fs::read(folder.join("a.txt")).unwrap(), b"one", "never overwritten");
    assert_eq!(fs::read_dir(folder).unwrap().count(), 3);
}

#[test]
fn a_file_over_the_limit_is_refused_and_says_to_reference_it() {
    let project = Project::new();
    let error = import_bytes(&project.brain_dir(), Some("big.bin"), &[0; 11], 10).unwrap_err().to_string();
    assert!(error.contains("big.bin is 11B, over this brain's import limit of 10B"), "{error}");
    assert!(error.contains("reference it instead") && error.contains("--reference"), "{error}");
    let file = project.elsewhere("notes.txt");
    let error = import_file(&project.brain_dir(), &file, None, 4).unwrap_err().to_string();
    assert!(error.contains("notes.txt over this brain's import limit of 4B"), "{error}");
    assert!(!project.brain_dir().join("assets").exists(), "nothing written");
    assert!(import_file(&project.brain_dir(), &file, None, 5).is_ok(), "a file as big as the limit is imported");
    assert!(import_bytes(&project.brain_dir(), Some("fits.bin"), &[0; 10], 10).is_ok(), "at the limit is fine");
    assert!(read_limited(&[1u8, 2, 3][..], 3, "x").is_ok());
    let error = read_limited(&[1u8, 2, 3, 4][..], 3, "x").unwrap_err().to_string();
    assert!(error.contains("x over this brain's import limit of 3B"), "{error}");
}

#[test]
fn a_file_with_no_name_gets_a_timestamp_and_the_extension_its_bytes_show() {
    let project = Project::new();
    let png = import_bytes(&project.brain_dir(), None, PNG, LIMIT).unwrap();
    let name = png.dest.strip_prefix("assets/images/").unwrap();
    assert!(name.starts_with("image-") && name[name.len() - 4..].eq_ignore_ascii_case(".png") && name.len() == 25);
    assert!(png.image);
    let pdf = import_bytes(&project.brain_dir(), None, b"%PDF-1.4 x", LIMIT).unwrap();
    assert!(
        pdf.dest.starts_with("assets/documents/file-") && pdf.dest[pdf.dest.len() - 4..].eq_ignore_ascii_case(".pdf"),
        "{}",
        pdf.dest
    );
    let unknown = import_bytes(&project.brain_dir(), None, b"???", LIMIT).unwrap();
    assert!(unknown.dest.starts_with("assets/documents/file-") && !unknown.dest.contains(".b"), "{}", unknown.dest);
    // `--name shot` on a PNG: the extension is added, and then it is an image.
    let named = import_bytes(&project.brain_dir(), Some("shot"), PNG, LIMIT).unwrap();
    assert_eq!(named.dest, "assets/images/shot.png");
}

#[cfg(unix)]
#[test]
fn nothing_is_written_through_a_link_out_of_the_brain() {
    let project = Project::new();
    let out = project.dir.path().join("elsewhere");
    fs::create_dir_all(project.brain_dir().join("assets")).unwrap();
    std::os::unix::fs::symlink(&out, project.brain_dir().join("assets/images")).unwrap();
    let error = import_bytes(&project.brain_dir(), Some("x.png"), PNG, LIMIT).unwrap_err().to_string();
    assert!(error.contains("leads out of the brain"), "{error}");
    assert!(!out.join("x.png").exists());
    // A link in place of the file itself is another file, never read as the same.
    let documents = project.brain_dir().join("assets/documents");
    fs::create_dir_all(&documents).unwrap();
    std::os::unix::fs::symlink(project.elsewhere("notes.txt"), documents.join("n.txt")).unwrap();
    let made = import_bytes(&project.brain_dir(), Some("n.txt"), b"plain", LIMIT).unwrap();
    assert_eq!(made.dest, "assets/documents/n-2.txt");
}

#[test]
fn a_file_of_the_project_is_referenced_by_its_path_from_the_root() {
    let project = Project::new();
    let spec = reference_file(&project.root(), &project.root().join("docs/My spec (v2).pdf")).unwrap();
    assert_eq!(spec.link, "[My spec (v2).pdf](docs/My%20spec%20%28v2%29.pdf)");
    assert_eq!((spec.how, spec.image), (How::Referenced, false));
    // Read back, through a `..` in the path given, and from where it resolves.
    let target = resolve(&project.brain_dir(), Some(&project.root()), &spec.dest).unwrap();
    assert_eq!(target, Target::File(project.root().join("docs/My spec (v2).pdf").canonicalize().unwrap()));
    let logo = reference_file(&project.root(), &project.root().join("docs/../logo.PNG")).unwrap();
    assert_eq!(logo.link, "![logo.PNG](logo.PNG)");
    assert!(logo.image);
    let outside = reference_file(&project.root(), &project.elsewhere("shot.png")).unwrap_err().to_string();
    assert!(outside.contains("outside the project") && outside.contains("--import"), "{outside}");
    assert!(reference_file(&project.root(), &project.root().join("docs")).is_err(), "a folder");
    assert!(reference_file(&project.root(), &project.root().join("nope.txt")).is_err());
}

#[cfg(unix)]
#[test]
fn a_link_inside_the_project_to_a_file_outside_is_not_referenced() {
    let project = Project::new();
    std::os::unix::fs::symlink(project.elsewhere("shot.png"), project.root().join("sneaky.png")).unwrap();
    let error = reference_file(&project.root(), &project.root().join("sneaky.png")).unwrap_err().to_string();
    assert!(error.contains("outside the project"), "{error}");
    assert_eq!(
        resolve(&project.brain_dir(), Some(&project.root()), "sneaky.png"),
        Err(Unresolved::Escapes),
        "and a link written by hand isn't followed out"
    );
}

#[test]
fn urls_are_linked_as_they_are_and_an_image_url_as_an_image() {
    assert_eq!(url_link("https://example.com/a/b.PNG?x=1").unwrap().link, "![](https://example.com/a/b.PNG?x=1)");
    assert!(url_link("https://example.com/a/b.png").unwrap().image);
    assert_eq!(
        url_link("http://example.com/files/report.pdf").unwrap().link,
        "[report.pdf](http://example.com/files/report.pdf)"
    );
    assert_eq!(url_link("https://example.com/").unwrap().link, "[example.com](https://example.com/)");
    assert_eq!(url_link("https://example.com/a_(b)").unwrap().dest, "https://example.com/a_%28b%29");
    for bad in [
        "ftp://example.com/x",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "https://",
        "https://a b",
        "https://a/\u{7f}c",
        "https://a/<b",
        "https://a/b>",
        "https://a/c\td",
        "example.com",
    ] {
        assert!(url_link(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_destination_resolves_to_a_url_or_a_file_and_never_out() {
    let project = Project::new();
    let (brain, root) = (project.brain_dir(), project.root());
    let imported = import_bytes(&brain, Some("shot.png"), PNG, LIMIT).unwrap();
    let resolved = |dest: &str| resolve(&brain, Some(&root), dest);
    assert_eq!(
        resolved(&imported.dest),
        Ok(Target::File(brain.join("assets/images/shot.png").canonicalize().unwrap()))
    );
    assert_eq!(resolved("https://example.com/x.png"), Ok(Target::Url("https://example.com/x.png".into())));
    assert_eq!(resolved("<docs/My spec (v2).pdf>").unwrap(), resolved("docs/My%20spec%20(v2).pdf#page=2").unwrap());
    assert_eq!(resolved("./docs//logo.png"), Err(Unresolved::Missing("docs/logo.png".into())));
    for escaping in
        ["../elsewhere/shot.png", "docs/../../elsewhere/shot.png", "/etc/passwd", "assets/images/../../x", "%2e%2e/x"]
    {
        assert_eq!(resolved(escaping), Err(Unresolved::Escapes), "{escaping}");
    }
    for unsupported in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "C:/x.png",
        "//host/x.png",
        "",
        "a\\b",
        "%zz",
    ] {
        assert!(matches!(resolved(unsupported), Err(Unresolved::Unsupported(_))), "{unsupported}");
    }
    assert_eq!(resolved("docs"), Err(Unresolved::Missing("docs".into())), "a folder isn't a file");
    assert_eq!(
        resolved("docs/a:b.pdf"),
        Err(Unresolved::Missing("docs/a:b.pdf".into())),
        "a colon in a path is no scheme"
    );
    assert_eq!(resolved("1x:y"), Err(Unresolved::Missing("1x:y".into())), "a scheme starts with a letter");
    // The central brain has no repository: only its assets resolve.
    assert!(resolve(&brain, None, &imported.dest).is_ok());
    assert!(matches!(resolve(&brain, None, "logo.PNG"), Err(Unresolved::Missing(_))));
    assert!(Unresolved::Escapes.to_string().contains("leaves"));
}

#[test]
fn attach_puts_the_link_at_the_end_of_the_description_or_in_a_comment() {
    let project = Project::new();
    let mut brain = project.brain();
    let first =
        brain.attach(1, Source::Path(&project.elsewhere("shot.png")), Mode::Auto, None, Place::Description).unwrap();
    assert_eq!((first.how, first.dest.as_str()), (How::Imported, "assets/images/shot.png"));
    assert_eq!(brain.entry(1).unwrap().description, "![shot.png](assets/images/shot.png)");
    brain.attach(1, Source::Url("https://example.com/a.pdf"), Mode::Auto, None, Place::Description).unwrap();
    assert_eq!(
        brain.entry(1).unwrap().description,
        "![shot.png](assets/images/shot.png)\n\n[a.pdf](https://example.com/a.pdf)"
    );
    brain.attach(1, Source::Bytes(None, b"%PDF-1 x"), Mode::Auto, Some("spec.pdf"), Place::Comment).unwrap();
    let task = brain.entry(1).unwrap();
    assert_eq!(task.comments.last().unwrap().body, "[spec.pdf](assets/documents/spec.pdf)");
    // On disk and read back by a fresh load.
    let (tasks, skipped) = Store::at(project.brain_dir()).unwrap().load_entries().unwrap();
    assert_eq!(skipped.len(), 0);
    assert!(tasks[0].description.contains("](https://example.com/a.pdf)"));
}

#[test]
fn auto_references_a_file_of_the_project_and_imports_any_other() {
    let project = Project::new();
    let brain = project.brain();
    let inside = project.root().join("docs/My spec (v2).pdf");
    let made = brain.reference(Source::Path(&inside), Mode::Auto, None).unwrap();
    assert_eq!(made.how, How::Referenced);
    assert!(!project.brain_dir().join("assets").exists(), "nothing copied");
    let copied = brain.reference(Source::Path(&inside), Mode::Import, None).unwrap();
    assert_eq!(copied.dest, "assets/documents/My-spec-v2.pdf");
    assert_eq!(copied.how, How::Imported);
    let elsewhere = project.elsewhere("shot.png");
    assert_eq!(brain.reference(Source::Path(&elsewhere), Mode::Auto, None).unwrap().how, How::Imported);
    let error = brain.reference(Source::Path(&elsewhere), Mode::Reference, None).unwrap_err().to_string();
    assert!(error.contains("outside the project"), "{error}");
    // A file already in the brain's assets is linked, not copied onto itself.
    let imported = project.brain_dir().join("assets/images/shot.png");
    let again = brain.reference(Source::Path(&imported), Mode::Auto, None).unwrap();
    assert_eq!((again.how, again.dest.as_str()), (How::Reused, "assets/images/shot.png"));
    assert_eq!(again.link, "![shot.png](assets/images/shot.png)");
    let doc = project.brain_dir().join("assets/documents/n.txt");
    fs::create_dir_all(doc.parent().unwrap()).unwrap();
    fs::write(&doc, "n").unwrap();
    let again = brain.reference(Source::Path(&doc), Mode::Auto, None).unwrap();
    assert_eq!((again.how, again.image, again.link.as_str()), (How::Reused, false, "[n.txt](assets/documents/n.txt)"));
    assert_eq!(fs::read_dir(project.brain_dir().join("assets/images")).unwrap().count(), 1);
    // Choices that don't fit what is given.
    for (source, mode, name) in [
        (Source::Url("https://example.com/x.png"), Mode::Import, None),
        (Source::Url("https://example.com/x.png"), Mode::Auto, Some("x")),
        (Source::Bytes(None, PNG), Mode::Reference, None),
        (Source::Path(&inside), Mode::Reference, Some("x")),
    ] {
        assert!(brain.reference(source, mode, name).is_err());
    }
    assert!(brain.reference(Source::Path(&project.root().join("missing.png")), Mode::Auto, None).is_err());
}

#[test]
fn the_import_limit_of_the_brain_is_the_one_in_its_settings() {
    let project = Project::new();
    let brain = project.brain();
    assert_eq!(brain.import_limit().unwrap(), 50 * 1024 * 1024);
    let store = Store::at(project.brain_dir()).unwrap();
    let mut settings = store.load_settings().unwrap();
    settings.import_limit = Some(4);
    store.save_settings(&settings).unwrap();
    assert_eq!(brain.import_limit().unwrap(), 4);
    let error =
        brain.reference(Source::Path(&project.elsewhere("notes.txt")), Mode::Auto, None).unwrap_err().to_string();
    assert!(error.contains("over this brain's import limit of 4B"), "{error}");
}

#[test]
fn the_central_brain_imports_and_has_no_repository_to_reference_in() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(Store::at(dir.path().join("central")).unwrap()).unwrap();
    brain.add(crate::brain::NewEntry { title: "A task".into(), ..Default::default() }).unwrap();
    assert_eq!(brain.repo_root(), None);
    let file = dir.path().join("a.txt");
    fs::write(&file, "text").unwrap();
    let made = brain.attach(1, Source::Path(&file), Mode::Auto, None, Place::Description).unwrap();
    assert_eq!(made.dest, "assets/documents/a.txt");
    assert!(dir.path().join("central/assets/documents/a.txt").is_file());
    let error = brain.reference(Source::Path(&file), Mode::Reference, None).unwrap_err().to_string();
    assert!(error.contains("central brain has no repository"), "{error}");
}

#[test]
fn an_entry_that_isnt_there_gets_no_copy() {
    let project = Project::new();
    let mut brain = project.brain();
    assert!(
        brain.attach(9, Source::Path(&project.elsewhere("shot.png")), Mode::Auto, None, Place::Description).is_err()
    );
    assert!(!project.brain_dir().join("assets").exists());
}

#[test]
fn links_in_a_text_are_found_by_search_and_do_not_disturb_the_context() {
    let project = Project::new();
    let mut brain = project.brain();
    brain.attach(1, Source::Path(&project.elsewhere("shot.png")), Mode::Auto, None, Place::Description).unwrap();
    brain
        .attach(1, Source::Path(&project.root().join("docs/My spec (v2).pdf")), Mode::Auto, None, Place::Comment)
        .unwrap();
    let found = brain.search("shot");
    assert_eq!(found.len(), 1, "found by the name in its link");
    assert!(brain.entry_text(1).unwrap().contains("![shot.png](assets/images/shot.png)"));
    assert_ne!(brain.context_markdown().len(), 0);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_is_an_error_not_a_search_for_a_free_name() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new();
    let folder = project.brain_dir().join("assets/documents");
    fs::create_dir_all(&folder).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let result = import_bytes(&project.brain_dir(), Some("a.txt"), b"x", LIMIT);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    let error = format!("{:#}", result.unwrap_err());
    assert!(error.contains("writing"), "{error}");
}

#[test]
fn a_url_with_a_port_is_named_by_its_host_and_a_file_in_assets_is_not_copied_onto_itself() {
    assert_eq!(url_link("https://example.com:8080").unwrap().link, "[example.com:8080](https://example.com:8080)");
    let project = Project::new();
    let nested = project.brain_dir().join("assets/images/sub");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("x.png"), PNG).unwrap();
    let brain = project.brain();
    let made = brain.reference(Source::Path(&nested.join("x.png")), Mode::Import, None).unwrap();
    assert_eq!(made.dest, "assets/images/x.png", "a deeper file is another file, imported");
}

#[test]
fn how_is_said_in_a_word_each() {
    let said: Vec<&str> = [How::Referenced, How::Imported, How::Reused, How::Url].iter().map(|h| h.as_str()).collect();
    assert_eq!(said, ["referenced", "imported", "reused", "url"]);
}

#[test]
fn the_kind_of_a_nameless_file_is_told_by_its_first_bytes() {
    let sniffed = |bytes: &[u8]| sniff_extension(bytes);
    assert_eq!(sniffed(b"\xFF\xD8\xFFrest"), Some("jpg"));
    assert_eq!(sniffed(b"RIFF\x01\x02\x03\x04WEBPVP8 "), Some("webp"));
    assert_eq!(sniffed(b"GIF89a.."), Some("gif"));
    assert_eq!(sniffed(b"GIF87a.."), Some("gif"));
    assert_eq!(sniffed(b"RIFF\x01\x02\x03\x04WAVEfmt "), None);
    assert_eq!(sniffed(b"plain"), None);
}

#[test]
fn an_extension_needs_a_name_before_it_and_something_after() {
    assert_eq!(split_extension("a.png"), ("a", Some("png")));
    assert_eq!(split_extension("a.tar.gz"), ("a.tar", Some("gz")));
    assert_eq!(split_extension(".png"), (".png", None));
    assert_eq!(split_extension("a."), ("a.", None));
    assert_eq!(split_extension("."), (".", None));
    assert_eq!(split_extension("plain"), ("plain", None));
    assert_eq!(extension("a.png"), Some("png"));
}

#[test]
fn percent_escapes_are_read_back_and_a_bad_one_is_refused() {
    assert_eq!(decode("a%20b%28c%29").as_deref(), Some("a b(c)"));
    assert_eq!(decode("%C3%A9%2f").as_deref(), Some("é/"));
    assert_eq!(decode("plain").as_deref(), Some("plain"));
    for bad in ["%", "a%2", "%zz", "%2g", "%e9", "100%"] {
        assert_eq!(decode(bad), None, "{bad}");
    }
}
