use super::*;
use std::net::{Ipv4Addr, Ipv6Addr};

#[test]
fn only_https_urls_to_public_hosts_are_previewed() {
    let site = |url: &str| check_url(url).map(|s| (s.host, s.port));
    assert_eq!(site("https://example.com/a.png"), Ok(("example.com".into(), 443)));
    assert_eq!(site("HTTPS://Example.COM:8443/a.png?x=1#f"), Ok(("example.com".into(), 8443)));
    assert_eq!(site("https://example.com./a"), Ok(("example.com".into(), 443)), "a final dot is the same host");
    assert_eq!(site("https://8.8.8.8/a.png"), Ok(("8.8.8.8".into(), 443)));
    assert_eq!(site("https://[2606:4700::1111]/a.png"), Ok(("2606:4700::1111".into(), 443)));
    for url in [
        "http://example.com/a.png",
        "ftp://example.com/a.png",
        "file:///etc/passwd",
        "data:image/png;base64,AA",
        "//example.com/a.png",
        "a.png",
    ] {
        assert_eq!(site(url), Err(Refused::NotHttps), "{url}");
    }
    for url in [
        "https://",
        "https:///a.png",
        "https://user:pw@example.com/a.png",
        "https://example.com:port/a.png",
        "https://example.com/a b.png",
        "https://example.com/a\nb",
        "https://[::1/a.png",
    ] {
        assert_eq!(site(url), Err(Refused::Malformed), "{url:?}");
    }
    for url in [
        "https://localhost/a.png",
        "https://LOCALHOST:8443/a.png",
        "https://app.localhost/a.png",
        "https://printer.local/a.png",
        "https://nas.lan/a.png",
        "https://wiki.internal/a.png",
        "https://router.home.arpa/a.png",
        "https://intranet/a.png",
        "https://127.0.0.1/a.png",
        "https://10.1.2.3/a.png",
        "https://192.168.0.1/a.png",
        "https://169.254.169.254/latest/meta-data",
        "https://[::1]/a.png",
        "https://[fe80::1]/a.png",
        "https://[::ffff:127.0.0.1]/a.png",
        "https://0.0.0.0/a.png",
    ] {
        assert_eq!(site(url), Err(Refused::NotPublic), "{url}");
    }
}

#[test]
fn which_addresses_are_public() {
    let v4 = |s: &str| public(IpAddr::V4(s.parse::<Ipv4Addr>().unwrap()));
    let v6 = |s: &str| public(IpAddr::V6(s.parse::<Ipv6Addr>().unwrap()));
    for yes in [
        "8.8.8.8",
        "1.0.0.1",
        "192.0.1.1",
        "192.1.0.1",
        "193.0.0.1",
        "1.1.1.1",
        "93.184.216.34",
        "100.63.255.255",
        "100.128.0.1",
        "172.15.0.1",
        "172.32.0.1",
        "198.17.0.1",
        "198.20.0.1",
        "239.255.255.255".replace("239", "223").as_str(),
    ] {
        assert!(v4(yes), "{yes}");
    }
    for no in [
        "0.0.0.0",
        "0.1.2.3",
        "127.0.0.1",
        "127.255.255.254",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "169.254.1.1",
        "100.64.0.1",
        "100.127.255.255",
        "192.0.0.1",
        "192.0.2.1",
        "198.18.0.1",
        "198.19.255.255",
        "224.0.0.1",
        "240.0.0.1",
        "255.255.255.255",
        "203.0.113.5",
        "198.51.100.5",
    ] {
        assert!(!v4(no), "{no}");
    }
    for yes in ["2606:4700::1111", "2001:4860:4860::8888", "64:ff9b::808:808", "::ffff:8.8.8.8"] {
        assert!(v6(yes), "{yes}");
    }
    for no in [
        "::",
        "::1",
        "fe80::1",
        "febf::1",
        "fec0::1",
        "fc00::1",
        "fd12:3456::1",
        "ff02::1",
        "2001:db8::1",
        "::ffff:10.0.0.1",
        "64:ff9b::7f00:1",
    ] {
        assert!(!v6(no), "{no}");
    }
}

#[test]
fn an_image_is_told_by_its_first_bytes() {
    assert_eq!(sniff(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
    assert_eq!(sniff(b"\xff\xd8\xff\xe0rest"), Some("jpg"));
    assert_eq!(sniff(b"GIF89arest"), Some("gif"));
    assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
    assert_eq!(sniff(b"BM0123456789012345"), Some("bmp"));
    assert_eq!(sniff(b"BM"), None, "too short to be a bitmap");
    assert_eq!(sniff(b"BM012345678901"), None, "14 bytes: no room for a bitmap's header and its data");
    assert_eq!(sniff(b"BM0123456789012"), Some("bmp"));
    assert_eq!(sniff(b"RIFF\0\0\0\0WAVEfmt "), None);
    assert_eq!(sniff(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"), None, "scripts in an SVG aren't fetched");
    assert_eq!(sniff(b"<html>"), None);
    assert_eq!(sniff(b""), None);
}

/// [`MAX_IMAGE`], as a length.
const LIMIT: usize = 10 * 1024 * 1024;

/// Bytes of a PNG, `n` long.
fn png(n: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.resize(n, 0);
    bytes
}

#[test]
fn an_image_is_cached_by_its_url_and_found_again() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("previews");
    let url = "https://example.com/a.png";
    assert_eq!(cached(&folder, url), None);
    let path = store(&folder, url, &png(100), MAX_CACHE).unwrap();
    assert_eq!(path, folder.join(format!("{}.png", cache_name(url))));
    assert_eq!(cached(&folder, url), Some(path.clone()));
    assert_eq!(std::fs::read(&path).unwrap().len(), 100);
    assert_eq!(cached(&folder, "https://example.com/b.png"), None, "another URL, another file");
    assert_ne!(cache_name(url), cache_name("https://example.com/b.png"));
    let names: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "no temporary file is left: {names:?}");
}

#[test]
fn what_is_too_big_or_not_an_image_is_not_cached() {
    let tmp = tempfile::tempdir().unwrap();
    let url = "https://example.com/a.png";
    let big = store(tmp.path(), url, &png(LIMIT + 1), MAX_CACHE).unwrap_err();
    assert!(big.contains("over 10 MB"), "{big}");
    assert!(store(tmp.path(), url, &png(LIMIT), MAX_CACHE).is_ok(), "exactly the limit is fine");
    let html = store(tmp.path(), "https://example.com/b", b"<html>login</html>", MAX_CACHE).unwrap_err();
    assert!(html.contains("not an image"), "{html}");
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1, "only the first was kept");
}

/// Sets `path`'s modification time `secs` seconds after the epoch.
fn touch(path: &Path, secs: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
}

#[test]
fn the_cache_evicts_the_least_recently_used_down_to_its_bound() {
    let tmp = tempfile::tempdir().unwrap();
    let [a, b, c] = ["https://x.dev/a.png", "https://x.dev/b.png", "https://x.dev/c.png"];
    let paths: Vec<_> = [a, b, c].iter().map(|u| store(tmp.path(), u, &png(100), MAX_CACHE).unwrap()).collect();
    touch(&paths[0], 1_000);
    touch(&paths[1], 3_000);
    touch(&paths[2], 2_000);
    // A leftover temporary file goes, whatever the bound; other files are left alone.
    fs::write(tmp.path().join(".dead.tmp"), "x").unwrap();
    fs::write(tmp.path().join("notes.txt"), "keep").unwrap();
    evict(tmp.path(), 300);
    assert!(paths.iter().all(|p| p.exists()), "within the bound nothing goes");
    assert!(!tmp.path().join(".dead.tmp").exists());
    evict(tmp.path(), 250);
    assert_eq!(paths.iter().map(|p| p.exists()).collect::<Vec<_>>(), [false, true, true], "the oldest");
    evict(tmp.path(), 100);
    assert_eq!(paths.iter().map(|p| p.exists()).collect::<Vec<_>>(), [false, true, false], "the most recent stays");
    evict(tmp.path(), 0);
    assert!(!paths[1].exists());
    assert!(tmp.path().join("notes.txt").exists(), "only the cache's own files are touched");
    evict(&tmp.path().join("missing"), 0);
}

#[test]
fn eviction_takes_as_many_as_it_needs_and_only_leftover_temporary_files() {
    let tmp = tempfile::tempdir().unwrap();
    let urls = ["https://x.dev/a.png", "https://x.dev/b.png", "https://x.dev/c.png", "https://x.dev/d.png"];
    let paths: Vec<_> = urls.iter().map(|u| store(tmp.path(), u, &png(100), MAX_CACHE).unwrap()).collect();
    for (path, secs) in paths.iter().zip([4_000, 1_000, 3_000, 2_000]) {
        touch(path, secs);
    }
    // Hidden files and others ending in `.tmp` are not the cache's leftovers: only both together are.
    fs::write(tmp.path().join(".hidden"), "keep").unwrap();
    fs::write(tmp.path().join("other.tmp"), "keep").unwrap();
    fs::write(tmp.path().join(".left.tmp"), "go").unwrap();
    evict(tmp.path(), 150);
    let left: Vec<_> = paths.iter().map(|p| p.exists()).collect();
    assert_eq!(left, [true, false, false, false], "three go to leave 100 of 400, the most recently used staying");
    assert!(tmp.path().join(".hidden").exists() && tmp.path().join("other.tmp").exists());
    assert!(!tmp.path().join(".left.tmp").exists());
}

#[test]
fn storing_evicts_and_a_use_makes_an_image_the_most_recent() {
    let tmp = tempfile::tempdir().unwrap();
    let [a, b, c] = ["https://x.dev/a.png", "https://x.dev/b.png", "https://x.dev/c.png"];
    let first = store(tmp.path(), a, &png(100), 250).unwrap();
    touch(&first, 1_000);
    let second = store(tmp.path(), b, &png(100), 250).unwrap();
    touch(&second, 2_000);
    // Used again: `a` is now the more recent, so `b` goes when `c` doesn't fit.
    assert_eq!(cached(tmp.path(), a), Some(first.clone()));
    let third = store(tmp.path(), c, &png(100), 250).unwrap();
    assert!(first.exists() && third.exists() && !second.exists());
}

#[test]
fn curls_answer_is_read() {
    assert_eq!(reply("200 "), Reply { status: 200, redirect: String::new() });
    assert_eq!(reply("302 https://cdn.dev/a.png"), Reply { status: 302, redirect: "https://cdn.dev/a.png".into() });
    assert_eq!(reply("curl: (6) no\n000 "), Reply { status: 0, redirect: String::new() });
    assert_eq!(reply(""), Reply { status: 0, redirect: String::new() });
    assert_eq!(reply("garbage"), Reply { status: 0, redirect: String::new() });
}

#[test]
fn curl_is_held_to_https_the_address_checked_and_the_limits() {
    let site = check_url("https://example.com:8443/a.png").unwrap();
    let args = curl_args("https://example.com:8443/a.png", &site, "93.184.216.34".parse().unwrap(), 1234);
    let has = |pair: [&str; 2]| args.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1]);
    assert!(has(["--proto", "=https"]) && has(["--proto-redir", "=https"]));
    assert!(has(["--resolve", "example.com:8443:93.184.216.34"]), "{args:?}");
    assert!(has(["--max-filesize", "1234"]) && has(["--max-time", "20"]));
    assert_eq!(args.last().unwrap(), "https://example.com:8443/a.png");
    assert_eq!(args[args.len() - 2], "--", "the URL can't be taken as an option");
    assert!(!args.iter().any(|a| a == "--location" || a == "-L"), "redirects are checked, not followed");
    let v6 = curl_args("https://x.dev/", &check_url("https://x.dev/").unwrap(), "2606:4700::1111".parse().unwrap(), 1);
    assert!(v6.contains(&"x.dev:443:[2606:4700::1111]".to_string()), "{v6:?}");
}

/// [`fetch`], tried again while the program is busy: a script just written can't be run while another test's thread,
/// forking at that moment, still holds the file open for writing (`ETXTBSY`), which passes in a moment.
#[cfg(unix)]
fn fetch_retrying(program: &str, url: &str, folder: &Path) -> Result<PathBuf, String> {
    let mut tried = 0;
    loop {
        let result = fetch(program, url, folder, MAX_CACHE);
        tried += 1;
        if tried > 50 || result.as_ref().err().is_none_or(|e| !e.contains("busy")) {
            return result;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A program standing for curl: it writes `body` to its output and `said` to its error, as curl does with the
/// `--write-out` it is given, and records the URL it was asked for in `log`.
#[cfg(unix)]
fn fake_curl(dir: &Path, name: &str, body: &[u8], said: &str, log: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let bodyfile = dir.join(format!("{name}.body"));
    fs::write(&bodyfile, body).unwrap();
    let script = dir.join(name);
    let text = format!(
        "#!/bin/sh\nfor last; do :; done\necho \"$last\" >> '{}'\ncat '{}'\nprintf '%s' '{said}' >&2\n",
        log.display(),
        bodyfile.display()
    );
    fs::write(&script, text).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script.display().to_string()
}

#[cfg(unix)]
#[test]
fn a_fetch_caches_what_curl_returns_and_follows_checked_redirects() {
    let tmp = tempfile::tempdir().unwrap();
    let (folder, log) = (tmp.path().join("cache"), tmp.path().join("log"));
    let ok = fake_curl(tmp.path(), "ok", &png(64), "200 ", &log);
    let url = "https://8.8.8.8/a.png";
    let path = fetch_retrying(&ok, url, &folder).unwrap();
    assert_eq!(path, folder.join(format!("{}.png", cache_name(url))));
    assert_eq!(fs::read(&path).unwrap(), png(64));

    // A redirect to another public address is followed; one to a private address is refused before any request.
    fs::remove_file(&log).unwrap();
    let hop = fake_curl(tmp.path(), "hop", b"", "302 https://1.1.1.1/b.png", &log);
    let loops = fetch_retrying(&hop, url, &folder).unwrap_err();
    assert_eq!(loops, "too many redirects");
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 4, "the first and three redirects");
    fs::remove_file(&log).unwrap();
    let inward = fake_curl(tmp.path(), "inward", b"", "301 https://169.254.169.254/latest", &log);
    let refused = fetch_retrying(&inward, url, &folder).unwrap_err();
    assert_eq!(refused, Refused::NotPublic.to_string());
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 1, "the private address was never asked");
}

#[cfg(unix)]
#[test]
fn a_fetch_that_fails_says_why() {
    let tmp = tempfile::tempdir().unwrap();
    let (folder, log) = (tmp.path().join("cache"), tmp.path().join("log"));
    let url = "https://8.8.8.8/a.png";
    let fetch_with = |name: &str, body: &[u8], said: &str| {
        let program = fake_curl(tmp.path(), name, body, said, &log);
        fetch_retrying(&program, url, &folder)
    };
    assert_eq!(fetch_with("nf", b"", "404 ").unwrap_err(), "the server answered 404");
    assert_eq!(fetch_with("down", b"", "000 ").unwrap_err(), "couldn't connect");
    assert_eq!(fetch_with("redirect-nowhere", b"", "302 ").unwrap_err(), "the server answered 302");
    assert!(fetch_with("html", b"<html>", "200 ").unwrap_err().contains("not an image"));
    assert_eq!(fetch_with("huge", &vec![0; LIMIT + 10], "200 ").unwrap_err(), "the download was stopped at 10 MB");
    assert_eq!(fetch_with("one-over", &vec![0; LIMIT + 1], "200 ").unwrap_err(), "the download was stopped at 10 MB");
    // Exactly the limit is read whole (and, as it's no image, refused only for that).
    assert!(fetch_with("exact", &vec![0; LIMIT], "200 ").unwrap_err().contains("not an image"));
    assert!(fetch("/nonexistent/curl", url, &folder, MAX_CACHE).unwrap_err().contains("couldn't run"));
    assert!(!folder.exists() || fs::read_dir(&folder).unwrap().count() == 0, "nothing was cached");
    // Refused before curl runs: not https, a private host.
    assert_eq!(
        fetch("/nonexistent/curl", "http://8.8.8.8/a.png", &folder, MAX_CACHE).unwrap_err(),
        Refused::NotHttps.to_string()
    );
    assert_eq!(
        fetch("/nonexistent/curl", "https://127.0.0.1/a.png", &folder, MAX_CACHE).unwrap_err(),
        Refused::NotPublic.to_string()
    );
}

#[test]
fn previews_are_asked_for_once_queued_and_started_a_few_at_a_time() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().to_path_buf();
    let previews = Previews::new(Some(folder.clone()));
    let urls: Vec<String> = (0..6).map(|i| format!("https://x.dev/{i}.png")).collect();
    for url in &urls {
        assert_eq!(previews.want(url), Preview::Loading);
        assert_eq!(previews.want(url), Preview::Loading, "asking again queues nothing more");
    }
    let (at, first) = previews.take_wanted().unwrap();
    assert_eq!((at, first.len()), (folder, MAX_PARALLEL), "no more than MAX_PARALLEL at once");
    assert_eq!(first[..], urls[..MAX_PARALLEL]);
    assert_eq!(previews.take_wanted(), None, "the rest wait for a fetch to end");
    let path = store(tmp.path(), &urls[0], &png(10), MAX_CACHE).unwrap();
    previews.finish(&urls[0], Ok(path.clone()));
    previews.finish(&urls[1], Err("the server answered 404".into()));
    assert_eq!(previews.want(&urls[0]), Preview::Ready(path));
    assert_eq!(previews.want(&urls[1]), Preview::Failed("the server answered 404".into()));
    let (_, rest) = previews.take_wanted().unwrap();
    assert_eq!(rest[..], urls[MAX_PARALLEL..], "two ended, so the two waiting start");
    previews.retry_failed();
    assert_eq!(previews.want(&urls[1]), Preview::Loading, "a failure is tried again once asked to");
    assert!(matches!(previews.want(&urls[0]), Preview::Ready(_)), "what was fetched stays");
}

#[test]
fn a_preview_already_cached_is_ready_at_once_and_one_refused_never_queues() {
    let tmp = tempfile::tempdir().unwrap();
    let previews = Previews::new(Some(tmp.path().to_path_buf()));
    let url = "https://x.dev/a.png";
    let path = store(tmp.path(), url, &png(10), MAX_CACHE).unwrap();
    assert_eq!(previews.want(url), Preview::Ready(path));
    assert_eq!(previews.want("http://x.dev/a.png"), Preview::Failed(Refused::NotHttps.to_string()));
    assert_eq!(previews.want("https://localhost/a.png"), Preview::Failed(Refused::NotPublic.to_string()));
    assert_eq!(previews.take_wanted(), None, "nothing to fetch");
    let nowhere = Previews::new(None);
    assert!(matches!(nowhere.want(url), Preview::Failed(why) if why.contains("no cache folder")));
    assert_eq!(nowhere.take_wanted(), None);
}

/// Images over a brain with a `repo` folder, an image in each of its places, and previews on.
fn images(tmp: &Path) -> Images {
    let (brain, repo) = (tmp.join("repo/.brain"), tmp.join("repo"));
    fs::create_dir_all(brain.join("assets/images")).unwrap();
    fs::create_dir_all(brain.join("assets/documents")).unwrap();
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(brain.join("assets/images/shot.png"), png(20)).unwrap();
    fs::write(brain.join("assets/documents/spec.pdf"), "%PDF").unwrap();
    fs::write(repo.join("docs/diagram.svg"), "<svg/>").unwrap();
    fs::write(repo.join("secret.txt"), "x").unwrap();
    Images {
        brain: brain.canonicalize().unwrap(),
        root: Some(repo.canonicalize().unwrap()),
        previews: Previews::new(Some(tmp.join("cache"))),
        enabled: true,
    }
}

#[test]
fn an_image_link_to_a_file_is_drawn_and_what_cant_be_says_why() {
    let tmp = tempfile::tempdir().unwrap();
    let images = images(tmp.path());
    let brain = &images.brain;
    assert_eq!(images.show("assets/images/shot.png"), Shown::Image(brain.join("assets/images/shot.png")));
    assert_eq!(images.show("docs/diagram.svg"), Shown::Image(images.root.clone().unwrap().join("docs/diagram.svg")));
    assert_eq!(
        images.show("assets/documents/spec.pdf"),
        Shown::File("assets/documents/spec.pdf".into()),
        "a document isn't drawn"
    );
    assert_eq!(images.show("secret.txt"), Shown::File("secret.txt".into()));
    for (dest, why) in [
        ("assets/images/none.png", "no file"),
        ("../outside.png", "leaves the brain's assets and the repository"),
        ("/etc/passwd", "leaves the brain's assets and the repository"),
        ("file:///etc/passwd", "neither a file of the project nor an http(s) URL"),
        ("javascript:alert(1)", "neither a file of the project nor an http(s) URL"),
        ("data:image/png;base64,AAAA", "neither a file of the project nor an http(s) URL"),
    ] {
        let Shown::Missing(said) = images.show(dest) else { panic!("{dest}") };
        assert!(said.contains(why), "{dest}: {said}");
    }
}

#[test]
fn an_image_link_to_a_url_is_a_preview_only_over_https_and_when_on() {
    let tmp = tempfile::tempdir().unwrap();
    let mut images = images(tmp.path());
    let url = "https://x.dev/a.png";
    assert_eq!(images.show(url), Shown::Loading(url.into()), "being fetched");
    assert_eq!(images.show(url), Shown::Loading(url.into()));
    let path = store(&tmp.path().join("cache"), url, &png(10), MAX_CACHE).unwrap();
    images.previews.finish(url, Ok(path.clone()));
    assert_eq!(images.show(url), Shown::Image(path));
    images.previews.finish("https://x.dev/b.png", Err("the server answered 404".into()));
    images.previews.want("https://x.dev/b.png");
    assert_eq!(
        images.show("https://x.dev/b.png"),
        Shown::Link("https://x.dev/b.png".into(), "the server answered 404".into())
    );
    // Never fetched, so never asked for.
    for (dest, why) in [
        ("http://x.dev/a.png", "only https"),
        ("https://localhost/a.png", "local or private"),
        ("https://192.168.1.5/a.png", "local or private"),
    ] {
        let Shown::Link(shown, said) = images.show(dest) else { panic!("{dest}") };
        assert!(shown == dest && said.contains(why), "{dest}: {said}");
    }
    assert_eq!(
        images.previews.take_wanted().map(|(_, urls)| urls),
        Some(vec![url.to_string()]),
        "only the one https URL"
    );
    images.enabled = false;
    assert_eq!(
        images.show(url),
        Shown::Link(url.into(), "previews of URLs are off".into()),
        "off: a link, even one cached"
    );
    assert_eq!(
        images.show("assets/images/shot.png"),
        Shown::Image(images.brain.join("assets/images/shot.png")),
        "files still show"
    );
}

#[test]
fn a_link_to_a_file_opens_only_one_of_the_project() {
    let tmp = tempfile::tempdir().unwrap();
    let images = images(tmp.path());
    assert_eq!(images.file("assets/documents/spec.pdf"), Ok(images.brain.join("assets/documents/spec.pdf")));
    assert_eq!(images.file("secret.txt"), Ok(images.root.clone().unwrap().join("secret.txt")));
    assert!(images.file("../x").unwrap_err().contains("leaves"));
    assert!(images.file("nothing.pdf").unwrap_err().contains("no file"));
    assert!(images.file("https://x.dev/a.pdf").unwrap_err().contains("is a URL"));
}
