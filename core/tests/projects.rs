use super::*;

/// A `.brain/` folder inside a repository folder named `repo`, under `parent`.
fn repo_dir(parent: &Path, repo: &str) -> PathBuf {
    let dir = parent.join(repo).join(".brain");
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_project_can_have_several_repositories() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    assert!(load(central.path()).unwrap().is_empty(), "no registry yet");
    let (api, web, blog) = (repo_dir(code.path(), "api"), repo_dir(code.path(), "web"), repo_dir(code.path(), "blog"));
    register(central.path(), "shop", &api).unwrap();
    register(central.path(), "shop", &web).unwrap();
    register(central.path(), "blog", &blog).unwrap();
    register(central.path(), "shop", &api).unwrap();
    let repos = load(central.path()).unwrap();
    let labels: Vec<_> = repos.iter().map(|r| r.label(&repos)).collect();
    assert_eq!(labels, ["shop/api", "shop/web", "blog"]);
    assert_eq!(find(central.path(), "shop/web").unwrap().dir, web);
    assert_eq!(find(central.path(), "blog").unwrap().dir, blog);
    let ambiguous = format!("{:#}", find(central.path(), "shop").unwrap_err());
    assert_eq!(ambiguous, "project `shop` has several repositories: name one, shop/api, shop/web");
    assert_eq!(find(central.path(), "Shop/WEB").unwrap().dir, web, "in any case");
    register(central.path(), "Blog", &repo_dir(code.path(), "other")).unwrap();
    assert_eq!(find(central.path(), "Blog").unwrap().project, "Blog", "the exact one first");
    assert!(find(central.path(), "BLOG").is_err(), "two alike: neither");
}

#[test]
fn registering_moves_a_repository_and_refuses_twins_and_bad_names() {
    let (central, code, other) =
        (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = repo_dir(code.path(), "api");
    register(central.path(), "shop", &api).unwrap();
    register(central.path(), "store", &api).unwrap();
    assert_eq!(load(central.path()).unwrap(), [Repo { project: "store".into(), dir: api.clone() }], "moved");
    let twin = repo_dir(other.path(), "api");
    assert!(register(central.path(), "store", &twin).is_err(), "two live `api` repositories in one project");
    fs::remove_dir_all(code.path().join("api")).unwrap();
    register(central.path(), "store", &twin).unwrap();
    assert_eq!(
        load(central.path()).unwrap(),
        [Repo { project: "store".into(), dir: twin.clone() }],
        "the gone one gives way"
    );
    for bad in [CENTRAL, "a: b", "a/b", " a"] {
        assert!(register(central.path(), bad, &twin).is_err(), "{bad}");
    }
}

#[test]
fn repositories_share_the_project_card_and_keep_their_own_notes() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web) = (repo_dir(code.path(), "api"), repo_dir(code.path(), "web"));
    for dir in [&api, &web] {
        register(central.path(), "shop", dir).unwrap();
        write_repo_card(dir, &RepoCard { project: "shop".into(), repo: None, notes: String::new() }).unwrap();
    }
    assert!(ensure_description(central.path(), "shop").unwrap());
    assert!(!ensure_description(central.path(), "shop").unwrap(), "only once");
    assert_eq!(read_description(central.path(), "shop"), "", "the placeholder reads as no description");
    write_description(central.path(), "shop", "An online shop.").unwrap();
    write_repo_card(&web, &RepoCard { project: "shop".into(), repo: None, notes: "The React front end.".into() })
        .unwrap();
    let info = info(&web, Some(central.path())).unwrap();
    assert_eq!(
        (info.description.as_str(), info.repo.as_str(), info.notes.as_str()),
        ("An online shop.", "web", "The React front end.")
    );
    assert_eq!(info.siblings, [("api".to_string(), api.clone())]);
    assert_eq!(super::info(&api, None).unwrap().description, "", "without the central brain, only its own card");
    assert!(super::info(central.path(), Some(central.path())).is_none(), "the central brain isn't a project");
}

#[cfg(unix)]
#[test]
fn a_repository_registered_by_another_path_to_its_folder_moves_rather_than_doubles() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = repo_dir(code.path(), "api");
    // Through a symlink, as macOS's `/var` is to `/private/var`.
    let link = code.path().join("link");
    std::os::unix::fs::symlink(code.path(), &link).unwrap();
    register(central.path(), "shop", &link.join("api/.brain")).unwrap();
    register(central.path(), "shop", &api).unwrap();
    assert_eq!(load(central.path()).unwrap().len(), 1, "already registered, by another path");
    register(central.path(), "store", &api).unwrap();
    assert_eq!(load(central.path()).unwrap(), [Repo { project: "store".into(), dir: api.clone() }], "moved, once");
}

#[test]
fn projects_whose_names_slug_alike_each_keep_their_own_card() {
    let central = tempfile::tempdir().unwrap();
    let names = ["my-app", "my_app", "shop", "Shop", "日記", "Проект"];
    for name in names {
        write_description(central.path(), name, &format!("About {name}.")).unwrap();
    }
    for name in names {
        assert_eq!(read_description(central.path(), name), format!("About {name}."));
    }
    assert!(remove_description(central.path(), "my_app").unwrap());
    assert_eq!(read_description(central.path(), "my-app"), "About my-app.", "only its own card goes");
    rename(central.path(), "日記", "Дневник").unwrap();
    assert_eq!(read_description(central.path(), "Дневник"), "About 日記.");
    assert_eq!(read_description(central.path(), "Проект"), "About Проект.");
}

#[test]
fn cards_written_before_each_had_its_own_place_are_read_and_moved() {
    let central = tempfile::tempdir().unwrap();
    let cards = cards_dir(central.path());
    fs::create_dir_all(&cards).unwrap();
    // `my_app`'s card under its slug alone, as before 0.4.0.
    fs::write(cards.join("my-app.md"), "# my_app\n\nThe app.\n").unwrap();
    assert_eq!(read_description(central.path(), "my_app"), "The app.");
    assert_eq!(read_description(central.path(), "my-app"), "", "titled with another project: not my-app's");
    write_description(central.path(), "my-app", "Another app.").unwrap();
    assert_eq!(read_description(central.path(), "my_app"), "The app.", "moved to its own place, not overwritten");
    assert_eq!(read_description(central.path(), "my-app"), "Another app.");
    write_description(central.path(), "my_app", "The app, again.").unwrap();
    let mut files: Vec<_> = fs::read_dir(&cards).unwrap().map(|e| e.unwrap().file_name()).collect();
    files.sort();
    assert_eq!(files.len(), 2, "one card each: {files:?}");
    assert!(!ensure_description(central.path(), "my_app").unwrap());
}

#[test]
fn names_are_one_line_without_separators_or_a_leading_dash() {
    for bad in ["", " shop", "a:b", "a/b", "two\nlines", "two\rlines", "--help", "-x", "central", "Central"] {
        assert!(check_name(bad).is_err(), "{bad:?} is a project name");
    }
    for bad in ["", "my app", "a,b", "a#b", "a:b", "a/b", "--help"] {
        assert!(check_repo_name(bad).is_err(), "{bad:?} is a repository name");
    }
    assert!(check_name("shop v2").is_ok() && check_name("日記").is_ok() && check_repo_name("back-app").is_ok());
}

#[test]
fn a_project_renamed_to_its_own_slug_keeps_one_card() {
    let central = tempfile::tempdir().unwrap();
    let cards = cards_dir(central.path());
    fs::create_dir_all(&cards).unwrap();
    // `Shop`'s card from before 0.4.0, under its slug alone.
    fs::write(cards.join("shop.md"), "# Shop\n\nThe shop.\n").unwrap();
    rename(central.path(), "Shop", "shop").unwrap();
    assert_eq!(read_description(central.path(), "shop"), "The shop.");
    let files: Vec<_> = fs::read_dir(&cards).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(files, ["shop.md"], "no card left behind");
}

#[test]
fn a_card_moved_aside_never_lands_on_that_projects_own() {
    let central = tempfile::tempdir().unwrap();
    write_description(central.path(), "Shop", "Shop, as it is now.").unwrap();
    // A copy from before 0.4.0 left where `shop`'s card goes.
    fs::write(cards_dir(central.path()).join("shop.md"), "# Shop\n\nShop, long ago.\n").unwrap();
    write_description(central.path(), "shop", "The other shop.").unwrap();
    assert_eq!(read_description(central.path(), "Shop"), "Shop, as it is now.", "not the old copy over it");
    assert_eq!(read_description(central.path(), "shop"), "The other shop.");
}

#[test]
fn a_projects_card_is_written_under_the_central_brains_lock() {
    use std::time::{Duration, Instant};
    type Write = fn(&Path);
    let central = tempfile::tempdir().unwrap();
    let writes: [(&str, Write); 3] = [
        ("write", |central| write_description(central, "shop", "An online shop.").unwrap()),
        ("ensure", |central| assert!(ensure_description(central, "blog").unwrap())),
        ("remove", |central| assert!(remove_description(central, "shop").unwrap())),
    ];
    for (what, write) in writes {
        // Held by another thread: this one's would let it take the lock again.
        let (held, wait) = std::sync::mpsc::channel();
        let dir = central.path().to_path_buf();
        let holder = std::thread::spawn(move || {
            let lock = Store::at(&dir).unwrap().lock().unwrap();
            held.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(800));
            drop(lock);
        });
        wait.recv().unwrap();
        let started = Instant::now();
        write(central.path());
        assert!(started.elapsed() >= Duration::from_millis(500), "{what} didn't wait for the lock");
        holder.join().unwrap();
    }
}

#[test]
fn these_tests_fall_back_to_a_temporary_folder_not_the_users_data_folder() {
    // A mutant of how `KANBRAIN_DIR` is read once sent these tests' writes to the real central brain.
    let fallback = super::data_dir().unwrap();
    assert!(fallback.starts_with(std::env::temp_dir()), "{}", fallback.display());
    assert_ne!(Some(fallback), dirs::data_dir());
}

#[test]
fn kanbrain_dir_set_but_empty_is_unset_and_a_relative_one_is_refused() {
    let data = || Some(PathBuf::from(if cfg!(windows) { r"C:\data" } else { "/data" }));
    let fallback = data().unwrap().join("kanbrain");
    assert_eq!(central_dir_from(None, data).unwrap(), fallback);
    assert_eq!(central_dir_from(Some("".into()), data).unwrap(), fallback, "empty is unset, not the current folder");
    let absolute = if cfg!(windows) { r"D:\notes\todo" } else { "/home/me/todo" };
    assert_eq!(central_dir_from(Some(absolute.into()), || None).unwrap(), Path::new(absolute));
    let mut relative = vec!["todo", "./todo", "../todo"];
    if cfg!(windows) {
        assert_eq!(
            central_dir_from(Some(r"\\server\share\todo".into()), || None).unwrap(),
            Path::new(r"\\server\share\todo")
        );
        let verbatim = r"\\?\C:\notes\todo";
        assert_eq!(central_dir_from(Some(verbatim.into()), || None).unwrap(), Path::new(verbatim));
        // Each depends on the current folder: its drive, or the one on drive D.
        relative.extend([r"\todo", "D:todo"]);
    }
    for value in relative {
        let err = format!("{:#}", central_dir_from(Some(value.into()), data).unwrap_err());
        assert_eq!(
            err,
            format!("KANBRAIN_DIR must be an absolute path, not `{value}`: set it to the folder's full path")
        );
    }
    // Left unexpanded by a shell (quoted) or by what sets it without one (a systemd environment.d file).
    let err = format!("{:#}", central_dir_from(Some("~/todo".into()), data).unwrap_err());
    assert_eq!(
        err,
        "KANBRAIN_DIR must be an absolute path, not `~/todo`: `~` isn't expanded there (as when quoted, or in a \
         systemd environment.d file); write it with the home folder's full path"
    );
    let err = format!("{:#}", central_dir_from(None, || None).unwrap_err());
    assert_eq!(err, "could not determine the data directory; set KANBRAIN_DIR");
}

#[test]
fn verbatim_paths_lose_the_prefix_only_where_windows_reads_both_alike() {
    let plain = |path: &str| simplified(Path::new(path));
    assert_eq!(plain(r"\\?\C:\code\api\.brain"), Path::new(r"C:\code\api\.brain"));
    assert_eq!(plain(r"\\?\d:\"), Path::new(r"d:\"), "a drive's root");
    assert_eq!(plain(r"\\?\UNC\server\share\api\.brain"), Path::new(r"\\server\share\api\.brain"));
    assert_eq!(plain(r"\\?\UNC\server\share"), Path::new(r"\\server\share"));
    let long = format!(r"\\?\C:\{}", ["folder"; 40].join(r"\"));
    let kept = [
        // Each names something else, or nothing, without the prefix.
        r"\\?\C:\code\api.\.brain",
        r"\\?\C:\code\api \.brain",
        r"\\?\C:\code\con\.brain",
        r"\\?\C:\code\Aux.txt\.brain",
        r"\\?\C:\code\lpt1 .md",
        r"\\?\C:\code\a*b",
        r"\\?\C:\code\a/b",
        r"\\?\C:\code\.",
        r"\\?\C:\code\..\x",
        r"\\?\C:\code\\x",
        r"\\?\C:\code\",
        r"\\?\C:",
        r"\\?\C:x",
        r"\\?\1:\x",
        r"\\?\UNC\server",
        r"\\?\UNC\server\\x",
        r"\\?\UNC\server\nul\x",
        r"\\?\Volume{0b1c2d3e-0000-0000-0000-100000000000}\x",
        r"\\?\GLOBALROOT\Device\x",
        &long,
    ];
    for path in kept {
        assert_eq!(plain(path), Path::new(path), "kept: {path}");
    }
    for path in [r"C:\code\api", r"\\server\share\api", "/home/me/api", r"\\.\COM1", "api"] {
        assert_eq!(plain(path), Path::new(path), "not verbatim: {path}");
    }
    assert_eq!(plain(r"\\?\C:\code\console\.brain"), Path::new(r"C:\code\console\.brain"), "only device names");
    // A device name is cut at the first dot, and has superscript and console forms too.
    for device in ["con.tar.gz", "Nul .txt", "COM0", "com9.log", "COM¹", "lpt³.txt", "CONIN$", "conout$.x"] {
        let path = format!(r"\\?\C:\code\{device}");
        assert_eq!(plain(&path), Path::new(&path), "a device: {device}");
    }
    for name in ["COM10", "LPT", "COM¹¹", "CONIN", "con-tar.gz", ".con", "auxiliary.txt", "NUL_"] {
        let path = format!(r"\\?\C:\code\{name}");
        assert_eq!(plain(&path), Path::new(&path[4..]), "not a device: {name}");
    }
    let within = format!(r"\\?\C:\{}", ["folder"; 35].join(r"\"));
    assert_eq!(plain(&within), Path::new(&within[4..]), "within MAX_PATH");
}

#[test]
fn a_registry_written_with_verbatim_paths_matches_their_plain_form() {
    let central = tempfile::tempdir().unwrap();
    // As released versions wrote it on Windows: `init` registered the canonical path, with its `\\?\`.
    let registry = "# Projects\n\n- shop: \\\\?\\C:\\code\\api\\.brain\n- blog: \\\\?\\UNC\\nas\\work\\blog\\.brain\n";
    fs::write(central.path().join(REGISTRY_FILE), registry).unwrap();
    let dirs: Vec<_> = load(central.path()).unwrap().into_iter().map(|r| r.dir).collect();
    assert_eq!(dirs, [PathBuf::from(r"C:\code\api\.brain"), PathBuf::from(r"\\nas\work\blog\.brain")]);
    // Registered again by its plain path, as `init` gives it now: one line, written back plain.
    register(central.path(), "blog", Path::new(r"\\nas\work\blog\.brain")).unwrap();
    let text = fs::read_to_string(central.path().join(REGISTRY_FILE)).unwrap();
    assert!(!text.contains(r"\\?\"), "{text}");
    assert_eq!(load(central.path()).unwrap().len(), 2, "{text}");
    // Its folder gone (not on this machine), a plain path still names it, as one typed by hand or written by a
    // newer kanbrain is.
    let out = unregister(central.path(), Path::new(r"C:\code\api\.brain")).unwrap();
    assert_eq!(out.map(|r| r.project).as_deref(), Some("shop"));
    let text = fs::read_to_string(central.path().join(REGISTRY_FILE)).unwrap();
    assert!(text.ends_with("- blog: \\\\nas\\work\\blog\\.brain\n"), "written back plain: {text}");
}

#[test]
fn registering_a_repository_again_leaves_a_hand_edited_registry_as_it_is() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = repo_dir(code.path(), "api");
    let text = format!("# Projects\n\nMine, by hand.\n\n- shop: {}\n", api.display());
    fs::write(central.path().join(REGISTRY_FILE), &text).unwrap();
    register(central.path(), "shop", &api).unwrap();
    assert_eq!(fs::read_to_string(central.path().join(REGISTRY_FILE)).unwrap(), text);
}

#[test]
fn a_brain_whose_card_another_registered_folder_has_is_an_unregistered_copy() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, copy) = (repo_dir(code.path(), "api"), repo_dir(code.path(), "copy"));
    let card = RepoCard { project: "shop".into(), repo: Some("backend".into()), notes: "Notes.".into() };
    write_repo_card(&api, &card).unwrap();
    write_repo_card(&copy, &RepoCard { notes: "Changed here.".into(), ..card.clone() }).unwrap();
    assert_eq!(unregistered_copy(&copy, central.path()), None, "nothing registered");
    register(central.path(), "shop", &api).unwrap();
    assert_eq!(unregistered_copy(&copy, central.path()), Some(api.clone()), "the notes don't tell them apart");
    assert_eq!(unregistered_copy(&api, central.path()), None, "the registered one is no copy");

    // The registered folder without its `.brain/`, or its card: nothing to be a copy of.
    write_repo_card(&api, &RepoCard { repo: None, ..card.clone() }).unwrap();
    assert_eq!(unregistered_copy(&copy, central.path()), None, "another repository's name");
    write_repo_card(&api, &card).unwrap();
    fs::remove_file(api.join(PROJECT_FILE)).unwrap();
    assert_eq!(unregistered_copy(&copy, central.path()), None, "no card there");
    write_repo_card(&api, &card).unwrap();
    fs::remove_dir_all(&api).unwrap();
    assert_eq!(unregistered_copy(&copy, central.path()), None, "gone");
}

#[test]
fn a_brains_project_is_its_registered_one_else_its_cards_and_the_central_brain_is_central() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = repo_dir(code.path(), "api");
    assert_eq!(project_of(&api, central.path()), None, "not registered, no card");
    register(central.path(), "shop", &api).unwrap();
    assert_eq!(project_of(&api, central.path()).as_deref(), Some("shop"));
    write_repo_card(&api, &RepoCard { project: "old".into(), repo: None, notes: String::new() }).unwrap();
    assert_eq!(project_of(&api, central.path()).as_deref(), Some("shop"), "the registry's name over the card's");
    let copy = repo_dir(code.path(), "copy");
    write_repo_card(&copy, &RepoCard { project: "blog".into(), repo: None, notes: String::new() }).unwrap();
    assert_eq!(project_of(&copy, central.path()).as_deref(), Some("blog"), "an unregistered one, by its card");
    assert_eq!(project_of(central.path(), central.path()).as_deref(), Some(CENTRAL));
}

#[test]
fn a_projects_users_follow_its_card_when_renamed_and_go_when_it_does() {
    let central = tempfile::tempdir().unwrap();
    let c = central.path();
    ensure_description(c, "shop").unwrap();
    crate::users::add(c, "shop", "Ana").unwrap();
    assert_eq!(users_path(c, "shop"), cards_dir(c).join("shop.users"));
    assert_eq!(users_path(c, "central"), cards_dir(c).join("central.users"));
    rename(c, "shop", "store").unwrap();
    assert!(!users_path(c, "shop").exists());
    assert_eq!(crate::users::list(c, "store"), ["Ana"], "moved with the card");
    // A project with no card or list renames as it did, and one that has a list at its new name keeps it.
    rename(c, "ghost", "spirit").unwrap();
    ensure_description(c, "blog").unwrap();
    crate::users::add(c, "blog", "Bo").unwrap();
    rename(c, "store", "blog").unwrap();
    assert_eq!(crate::users::list(c, "blog"), ["Bo"], "never over another's");
    assert!(remove_description(c, "blog").unwrap());
    assert!(!users_path(c, "blog").exists(), "gone with the project's card");
    assert!(!remove_description(c, "blog").unwrap());
    crate::users::add(c, "nocard", "Cy").unwrap();
    assert!(!remove_description(c, "nocard").unwrap(), "no card");
    assert!(!users_path(c, "nocard").exists(), "its list goes all the same");
}
