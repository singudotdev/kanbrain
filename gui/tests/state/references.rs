//! Images and files in texts: where they're looked for, previews turned on and off, and what is pasted or dropped into
//! the editor.

use super::*;

/// A PNG's first bytes: enough to be taken as one.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0000IHDR0000";

#[test]
fn images_are_looked_for_in_the_brain_and_in_the_repository() {
    let (central, code) = projects();
    let board = Board::open(central.path(), None).unwrap();
    let central_images = board.images(0);
    assert_eq!(central_images.brain, central.path());
    assert_eq!(central_images.root, None, "the central brain has no repository");
    let api = code.path().join("api").join(".brain");
    let src = board.sources.iter().position(|s| s.brain().store.dir() == api).unwrap();
    let images = board.images(src);
    assert_eq!(images.brain, api);
    assert_eq!(images.root, Some(code.path().join("api").canonicalize().unwrap()));
    assert!(images.enabled);
}

#[test]
fn previews_of_urls_toggle_and_say_so() {
    let mut f = Fixture::new(&["a"]);
    assert!(f.board.url_previews, "on unless turned off");
    f.press(KeyCode::Char('V'));
    assert!(!f.board.url_previews && !f.board.images(0).enabled);
    assert_eq!(f.board.message(), Some("Previews of image URLs off"));
    f.press(KeyCode::Char('V'));
    assert!(f.board.url_previews);
    assert_eq!(f.board.message(), Some("Previews of image URLs on"));
}

#[test]
fn turning_previews_back_on_tries_the_failed_ones_again() {
    let mut f = Fixture::new(&["a"]);
    let folder = tempfile::tempdir().unwrap();
    f.board.previews = crate::previews::Previews::new(Some(folder.path().to_path_buf()));
    let url = "https://example.com/a.png";
    f.board.previews.want(url);
    f.board.previews.finish(url, Err("down".into()));
    assert_eq!(f.board.previews.want(url), crate::previews::Preview::Failed("down".into()));
    f.board.toggle_url_previews();
    assert_eq!(f.board.previews.want(url), crate::previews::Preview::Failed("down".into()), "off: nothing is retried");
    f.board.toggle_url_previews();
    assert_eq!(f.board.previews.want(url), crate::previews::Preview::Loading, "on again: asked for again");
}

#[test]
fn a_pasted_image_is_imported_and_linked_at_the_cursor() {
    let mut f = Fixture::new(&["a"]);
    f.press(KeyCode::Char('c'));
    f.type_text("see ");
    f.board.paste_image(PNG);
    let Mode::Edit(edit) = &f.board.mode else { panic!("still editing") };
    let text = edit.editor.text();
    assert!(text.starts_with("see ![") && text.contains("](assets/images/") && text.ends_with(".png)"), "{text}");
    let file = text.split("](").nth(1).unwrap().trim_end_matches(')');
    assert_eq!(std::fs::read(f.dir.path().join(file)).unwrap(), PNG, "copied into the brain's assets");
    // The same bytes again reuse the file rather than copying it twice.
    f.board.paste_image(PNG);
    let images: Vec<_> = std::fs::read_dir(f.dir.path().join("assets/images")).unwrap().collect();
    assert_eq!(images.len(), 1);
}

#[test]
fn a_dropped_file_is_referenced_in_the_project_and_imported_outside_it() {
    let (central, code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    let api = code.path().join("api").join(".brain");
    let src = board.sources.iter().position(|s| s.brain().store.dir() == api).unwrap();
    let inside = code.path().join("api").join("spec.pdf");
    std::fs::write(&inside, b"%PDF-1.4").unwrap();
    let outside = tempfile::tempdir().unwrap();
    let elsewhere = outside.path().join("shot.png");
    std::fs::write(&elsewhere, PNG).unwrap();

    board.set_scope(Scope::Repo(src));
    press(&mut board, KeyCode::Char('c'));
    board.drop_files(&[inside, elsewhere]);
    let Mode::Edit(edit) = &board.mode else { panic!("still editing") };
    assert_eq!(edit.editor.text(), "[spec.pdf](spec.pdf)\n![shot.png](assets/images/shot.png)");
    assert!(api.join("assets/images/shot.png").is_file(), "imported into this repository's brain");
    assert!(!api.join("assets/documents").exists(), "the file in the project wasn't copied");
}

#[test]
fn in_the_central_brain_everything_is_imported() {
    let mut f = Fixture::new(&["a"]);
    let outside = tempfile::tempdir().unwrap();
    let doc = outside.path().join("notes.txt");
    std::fs::write(&doc, "hi").unwrap();
    f.press(KeyCode::Char('m'));
    f.board.drop_files(&[doc]);
    let Mode::Edit(edit) = &f.board.mode else { panic!("still editing") };
    assert_eq!(edit.editor.text(), "[notes.txt](assets/documents/notes.txt)");
    assert!(f.dir.path().join("assets/documents/notes.txt").is_file());
}

#[test]
fn a_file_too_big_is_said_in_the_status_bar_and_the_rest_still_go_in() {
    let mut f = Fixture::new(&["a"]);
    let store = Store::at(f.dir.path()).unwrap();
    let mut settings = store.load_settings().unwrap();
    settings.import_limit = Some(10);
    store.save_settings(&settings).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let (big, small) = (outside.path().join("big.txt"), outside.path().join("small.txt"));
    std::fs::write(&big, "x".repeat(50)).unwrap();
    std::fs::write(&small, "ok").unwrap();
    f.press(KeyCode::Char('c'));
    f.board.drop_files(&[big, small]);
    let Mode::Edit(edit) = &f.board.mode else { panic!("still editing") };
    assert_eq!(edit.editor.text(), "[small.txt](assets/documents/small.txt)");
    let said = f.board.message().unwrap();
    assert!(said.contains("big.txt") && said.contains("kb import-limit"), "{said}");
    assert!(!f.dir.path().join("assets/documents/big.txt").exists());
}

#[test]
fn a_file_that_cant_be_read_is_said_and_nothing_is_inserted() {
    let mut f = Fixture::new(&["a"]);
    f.press(KeyCode::Char('c'));
    f.board.drop_files(&[f.dir.path().join("gone.png")]);
    let Mode::Edit(edit) = &f.board.mode else { panic!("still editing") };
    assert_eq!(edit.editor.text(), "");
    assert!(f.board.message().unwrap().contains("gone.png"));
}

#[test]
fn with_no_editor_open_a_drop_or_paste_says_where_to() {
    let mut f = Fixture::new(&["a"]);
    f.board.paste_image(PNG);
    assert!(f.board.message().unwrap().starts_with("Open a description or a comment"));
    assert!(!f.dir.path().join("assets").exists(), "nothing was imported");
}

#[test]
fn while_conflicts_are_shown_nothing_is_added() {
    use kanbrain_core::brain::Brain;
    let mut f = Fixture::new(&["a"]);
    f.press(KeyCode::Char('m'));
    f.type_text("mine");
    Brain::open(Store::at(f.dir.path()).unwrap()).unwrap().set_description(1, "theirs").unwrap();
    f.board.reload().unwrap();
    f.press(KeyCode::Esc);
    assert!(matches!(&f.board.mode, Mode::Edit(edit) if edit.merge.is_some()));
    f.board.paste_image(PNG);
    assert!(f.board.message().unwrap().starts_with("Settle the conflicts"));
    assert!(!f.dir.path().join("assets").exists());
}
