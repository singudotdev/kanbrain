use super::*;

#[test]
fn a_width_remembered_is_read_back_and_nothing_remembered_reads_as_none() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("state/kanbrain-app");
    assert_eq!(drawer_width(&folder), None, "nothing remembered yet");
    remember_drawer_width(&folder, 520.5).unwrap();
    assert_eq!(drawer_width(&folder), Some(520.5), "the folder is made");
    remember_drawer_width(&folder, 700.).unwrap();
    assert_eq!(drawer_width(&folder), Some(700.));
    let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(files, ["drawer-width"], "no temporary file is left");
}

#[test]
fn a_width_unreadable_or_no_width_reads_as_none() {
    let tmp = tempfile::tempdir().unwrap();
    for (text, read) in [("520\n", Some(520.)), (" 480 ", Some(480.))] {
        std::fs::write(tmp.path().join("drawer-width"), text).unwrap();
        assert_eq!(drawer_width(tmp.path()), read, "{text:?}");
    }
    for text in ["", "wide", "NaN", "inf", "-inf", "-300", "0", "1e40"] {
        std::fs::write(tmp.path().join("drawer-width"), text).unwrap();
        assert_eq!(drawer_width(tmp.path()), None, "{text:?}");
    }
}

#[test]
fn tests_remember_nothing_unless_they_name_a_folder() {
    assert_eq!(folder(), None, "never the real one");
    let tmp = tempfile::tempdir().unwrap();
    remember_in(tmp.path());
    assert_eq!(folder().as_deref(), Some(tmp.path()));
}

#[test]
fn minimized_columns_remembered_are_read_back() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("state/kanbrain-app");
    assert_eq!(collapsed_columns(&folder), [false; 4], "nothing remembered yet");
    remember_collapsed_columns(&folder, [true, false, false, true]).unwrap();
    assert_eq!(std::fs::read_to_string(folder.join("collapsed-columns")).unwrap(), "todo\ndone\n");
    assert_eq!(collapsed_columns(&folder), [true, false, false, true]);
    remember_collapsed_columns(&folder, [false; 4]).unwrap();
    assert_eq!(collapsed_columns(&folder), [false; 4]);
    let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(files, ["collapsed-columns"], "no temporary file is left");
    std::fs::write(folder.join("collapsed-columns"), " parked \nwide\n\nparked\n").unwrap();
    assert_eq!(collapsed_columns(&folder), [false, false, true, false], "a line naming no status is left out");
}

/// The folders under `e2e/fixtures/state/`: what each stage of the app's state folder held (see docs/data-format.md).
/// A format that stops being read breaks this, which is what upgrading from an older app must never do.
fn state_fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../e2e/fixtures/state").join(name)
}

#[test]
fn the_state_every_older_app_left_is_still_read() {
    // The details' width only: the first thing the app remembered.
    let old = state_fixture("1-width-only");
    assert_eq!(drawer_width(&old), Some(420.));
    assert_eq!(collapsed_columns(&old), [false; 4], "no columns file: none minimized");
    // Minimized columns too, and a width that isn't whole.
    let old = state_fixture("2-columns");
    assert_eq!(drawer_width(&old), Some(512.5));
    assert_eq!(collapsed_columns(&old), [true, false, false, true]);
    // The profile and the sessions beside them are not the app's to read here, but the files are all there as left.
    let old = state_fixture("3-profile-and-sessions");
    assert_eq!(drawer_width(&old), Some(360.));
    assert_eq!(collapsed_columns(&old), [false, false, true, false]);
    assert_eq!(kanbrain_core::profile::read(&old), Some(kanbrain_core::profile::Profile { name: "Ana".into() }));
}

#[test]
fn previews_of_urls_are_on_unless_remembered_off() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("state/kanbrain-app");
    assert!(url_previews(&folder), "on with nothing remembered, as the state every older app left");
    remember_url_previews(&folder, false).unwrap();
    assert_eq!(std::fs::read_to_string(folder.join("url-previews")).unwrap(), "off\n");
    assert!(!url_previews(&folder));
    remember_url_previews(&folder, true).unwrap();
    assert_eq!(std::fs::read_to_string(folder.join("url-previews")).unwrap(), "on\n");
    assert!(url_previews(&folder));
    std::fs::write(folder.join("url-previews"), " off \n").unwrap();
    assert!(!url_previews(&folder));
    std::fs::write(folder.join("url-previews"), "maybe").unwrap();
    assert!(url_previews(&folder), "anything but off is on");
    let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(files, ["url-previews"], "no temporary file is left");
}
