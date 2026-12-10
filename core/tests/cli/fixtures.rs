//! Every format of a brain a released `kb` wrote, as `e2e/fixtures/brains/VERSION/` holds it (the `.brain/` of a
//! repository, made by that release's own `kb`: three tasks, a note, a decision, one comment, tags, a start), is read
//! and brought up to this version by `init --all`, and the state folder's files as `e2e/fixtures/state/` holds them
//! are read as before. The rules for changing a format are in `docs/data-format.md`: a change that stops this build
//! reading one of these fails here, and a breaking one needs its migration, which `init --all` runs, and its test.
//!
//! Adding a fixture for a format change: run the release's `kb` in a scratch repository (see the folder's names) and
//! copy its `.brain/` here; the list below needs no edit.

use super::init::init_all;
use crate::migrate::{FORMAT, FORMAT_FILE, format_of};
use crate::model::Kind;
use crate::projects;
use crate::store::Store;
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../e2e/fixtures")
}

/// The folders of `dir`, by name.
fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> =
        fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    found.sort();
    found
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// What every fixture holds, whatever release wrote it: the titles, kinds, and what the first task says.
fn check_entries(brain: &Path, version: &str) {
    let (tasks, skipped) = Store::at(brain).unwrap().load_entries().unwrap();
    assert!(skipped.is_empty(), "{version}: skipped files: {skipped:?}");
    let mut found: Vec<(u32, Kind, &str)> = tasks.iter().map(|t| (t.id, t.kind, t.title.as_str())).collect();
    found.sort_by_key(|f| f.0);
    let titles: Vec<&str> = found.iter().map(|f| f.2).collect();
    assert_eq!(
        titles,
        ["Orders endpoint", "Fix a flaky test \u{2615}", "Ship it", "A note", "A decision"],
        "{version}"
    );
    // A release too old to know notes and decisions wrote them as tasks: read as what the file says.
    assert!(found[0].1 == Kind::Task && found[2].1 == Kind::Task, "{version}: kinds {found:?}");
    let first = tasks.iter().find(|t| t.id == 1).unwrap();
    assert_eq!(first.tags, ["backend"], "{version}");
    assert!(first.description.contains("Implement `/orders`."), "{version}: {}", first.description);
    assert_eq!(first.comments.len(), 1, "{version}");
    assert_eq!(first.comments[0].body, "first **comment**", "{version}");
    assert!(!first.history.is_empty(), "{version}: history");
}

#[test]
fn every_released_brain_format_is_read_and_brought_up_to_date_by_init_all() {
    let versions = folders(&fixtures().join("brains"));
    assert!(versions.len() >= 5, "the fixtures of the formats released: {versions:?}");
    for version in versions {
        let name = version.file_name().unwrap().to_string_lossy().to_string();
        let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let brain = code.path().join("demo/.brain");
        copy(&version, &brain);
        let at_first = format_of(&brain).unwrap();
        assert!(at_first <= FORMAT, "{name}: a format this build doesn't know");
        // Read as it is, untouched.
        check_entries(&brain, &name);
        // As `kb update` does it: registered, then `init --all`, which migrates (with a backup when a step runs).
        projects::register(central.path(), "demo", &brain).unwrap();
        init_all(central.path()).unwrap_or_else(|e| panic!("{name}: init --all: {e:#}"));
        assert_eq!(format_of(&brain).unwrap(), FORMAT, "{name}: brought to this build's format");
        check_entries(&brain, &name);
        // What users came with after the first brains: the list is made from the names in use, once.
        assert!(crate::users::exists(central.path(), "demo"), "{name}: no list of users after init --all");
        assert!(crate::users::exists(central.path(), projects::CENTRAL), "{name}: none for the central brain");
        // Nothing it wrote is a format this build refuses, and a second run changes nothing.
        let before = snapshot(&brain);
        init_all(central.path()).unwrap();
        assert_eq!(before, snapshot(&brain), "{name}: a second init --all changed the brain");
        assert!(brain.join(FORMAT_FILE).is_file() || FORMAT == 1, "{name}");
        // References in items are plain markdown links: one imported and one referenced are written and read back as
        // text by this build, in a brain of every format, which gets only an `assets/` folder.
        references_are_plain_markdown(&brain, &name);
    }
}

/// Attaches an image (imported) and a file of the repository (referenced) to task 1 of `brain`, a `.brain/` of the
/// format `name`, and reads it back: the entries are read as before, the links are in the text, and nothing else of
/// the brain's files changed but that entry's.
fn references_are_plain_markdown(brain: &Path, name: &str) {
    use crate::attach::{Mode, Place, Source};
    let repo = brain.parent().unwrap();
    fs::write(repo.join("README.md"), "readme").unwrap();
    let image = repo.join("shot.png");
    fs::write(&image, b"\x89PNG\r\n\x1a\npixels").unwrap();
    let before = snapshot(brain);
    let mut opened = crate::brain::Brain::open(Store::at(brain).unwrap()).unwrap();
    opened.attach(1, Source::Path(&image), Mode::Import, None, Place::Description).unwrap();
    opened.attach(1, Source::Path(&repo.join("README.md")), Mode::Auto, None, Place::Description).unwrap();
    let first = Store::at(brain).unwrap().load_entries().unwrap().0.into_iter().find(|t| t.id == 1).unwrap();
    assert!(first.description.contains("![shot.png](assets/images/shot.png)"), "{name}: {}", first.description);
    assert!(first.description.ends_with("[README.md](README.md)"), "{name}: {}", first.description);
    assert_eq!(first.comments.len(), 1, "{name}");
    let after = snapshot(brain);
    let changed: Vec<_> = after.iter().filter(|f| !before.contains(f)).map(|f| f.0.file_name().unwrap()).collect();
    assert_eq!(changed.len(), 1, "{name}: only task 1's file changed: {changed:?}");
    assert!(brain.join("assets/images/shot.png").is_file(), "{name}");
}

/// Every file of `dir` and what it holds, in order.
fn snapshot(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut all = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            all.push((path.clone(), fs::read_to_string(&path).unwrap()));
        }
    }
    all.sort();
    all
}

#[test]
fn the_state_the_apps_before_left_is_read_by_the_hooks_and_the_profile() {
    let state = fixtures().join("state");
    let stages = folders(&state);
    assert!(stages.len() >= 3, "a fixture per stage of the state folder: {stages:?}");
    // The profile: the first line is the name.
    let latest = state.join("3-profile-and-sessions");
    assert_eq!(crate::profile::read(&latest), Some(crate::profile::Profile { name: "Ana".into() }));
    for stage in &stages {
        let wrote_a_profile = stage.join("profile").is_file();
        assert_eq!(crate::profile::read(stage).is_some(), wrote_a_profile, "{}", stage.display());
    }
    // A session's claims, as the hooks read them: the fixture names `@DIR@` for the brain's folder.
    let work = tempfile::tempdir().unwrap();
    let folder = work.path().join("state");
    copy(&latest, &folder);
    let dir = work.path().join("proj/.brain");
    fs::create_dir_all(&dir).unwrap();
    let key = dir.canonicalize().unwrap().display().to_string();
    let file = folder.join("sessions/claude-session-1");
    fs::write(&file, fs::read_to_string(&file).unwrap().replace("@DIR@", &key)).unwrap();
    let doing = |id: u32, at: i64, by| {
        let mut t = crate::model::Task::new(id, format!("Task {id}"), jiff::Timestamp::from_second(at - 10).unwrap());
        t.status = crate::model::Status::Doing;
        t.history.push(crate::model::StatusChange {
            at: jiff::Timestamp::from_second(at).unwrap(),
            from: crate::model::Status::Todo,
            to: crate::model::Status::Doing,
            by,
        });
        t
    };
    let tasks = [doing(3, 1, crate::model::Author::Human), doing(9, 1_700_000_005, crate::model::Author::Agent)];
    let owned = super::session::doing(Some(&folder), Some("claude-session-1"), &dir, &tasks);
    assert_eq!(owned.iter().map(|t| t.id).collect::<Vec<_>>(), [3, 9], "its `start 3` and its `add --start`");
}
