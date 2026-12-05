//! The profile: made once, renamed, never another person's name, and what it gives the People menu.

use super::*;

/// The board with Ana assigned the first task and Bo speaking in a comment on the second.
fn fixture() -> Fixture {
    let mut f = Fixture::new(&["feature", "other"]);
    let brain = f.board.brain_mut(0);
    brain.assign(1, &["Ana".into()]).unwrap();
    brain.add_comment_as(2, "hi", "Bo").unwrap();
    f
}

/// Opens the profile's dialog and types `name` over what's there, then `enter`.
fn enter(f: &mut Fixture, name: &str) {
    f.board.open_profile();
    f.board.select_all();
    f.type_text(name);
    f.press(KeyCode::Enter);
}

fn name(f: &Fixture) -> Option<&str> {
    f.board.profile.as_ref().map(|p| p.name.as_str())
}

#[test]
fn the_board_people_are_the_assigned_and_the_authors_once_each() {
    let mut f = fixture();
    f.board.brain_mut(0).assign(2, &["ANA".into()]).unwrap();
    assert_eq!(f.board.board_people(), ["Ana", "Bo"]);
}

#[test]
fn a_profile_is_made_from_a_name_nobody_has() {
    let mut f = fixture();
    f.board.open_profile();
    assert!(matches!(&f.board.mode, Mode::Profile(input) if input.text().is_empty()), "nothing to start from");
    f.type_text(" Cy ");
    f.press(KeyCode::Enter);
    assert!(matches!(f.board.mode, Mode::Normal), "closed once made");
    assert_eq!(f.board.profile, Some(Profile { name: "Cy".into() }));
}

#[test]
fn a_first_profile_may_take_an_existing_persons_name() {
    let mut f = fixture();
    enter(&mut f, "ana");
    assert_eq!(f.board.profile, Some(Profile { name: "ana".into() }), "as typed, the person's own");
    assert!(matches!(f.board.mode, Mode::Normal));
}

#[test]
fn a_rename_to_another_persons_name_is_refused_whatever_its_case() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    for taken in ["Ana", "ana", "ANA", "bo", "BO"] {
        enter(&mut f, taken);
        assert_eq!(name(&f), Some("Cy"), "{taken}");
        assert!(matches!(f.board.mode, Mode::Profile(_)), "the dialog stays open, saying why: {taken}");
        assert!(f.board.message().unwrap().contains("someone else's name"), "{:?}", f.board.message());
    }
}

#[test]
fn a_name_that_is_not_one_name_or_is_empty_is_refused() {
    let mut f = fixture();
    enter(&mut f, "cy dee");
    assert_eq!(f.board.message(), Some("\"cy dee\" isn't one name, as ana"));
    enter(&mut f, "  ");
    assert_eq!(f.board.message(), Some("type the name you go by"));
    assert_eq!(name(&f), None);
}

#[test]
fn a_rename_to_an_existing_name_is_refused_and_the_old_name_stays() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    enter(&mut f, "bo");
    assert_eq!(name(&f), Some("Cy"));
    assert!(matches!(f.board.mode, Mode::Profile(_)));
    enter(&mut f, "Ana");
    assert_eq!(name(&f), Some("Cy"));
}

#[test]
fn a_rename_rewrites_every_reference_to_the_old_name_in_every_brain() {
    let (central, code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    assert!(board.sources.len() > 2, "several brains");
    board.profile = Some(Profile { name: "Cy".into() });
    board.brain_mut(0).assign(1, &["cy".into(), "Bo".into()]).unwrap();
    board.brain_mut(0).add_comment_as(1, "mine", "CY").unwrap();
    board.brain_mut(0).add_comment_as(1, "bo's", "Bo").unwrap();
    board.brain_mut(2).add_comment_as(1, "also mine", "cy").unwrap();
    board.brain_mut(3).assign(1, &["Cy".into()]).unwrap();
    board.open_profile();
    board.select_all();
    "Dee".chars().for_each(|c| press(&mut board, KeyCode::Char(c)));
    press(&mut board, KeyCode::Enter);
    assert!(matches!(board.mode, Mode::Normal), "{:?}", board.message());
    assert_eq!(board.profile, Some(Profile { name: "Dee".into() }));
    let task = |board: &Board, src: usize| board.brain(src).task(1).unwrap().clone();
    assert_eq!(task(&board, 0).assigned, ["Dee", "Bo"]);
    let authors: Vec<_> = task(&board, 0).comments.iter().map(|c| c.by.clone()).collect();
    assert_eq!(authors, [Some("Dee".to_string()), Some("Bo".to_string())]);
    assert_eq!(task(&board, 2).comments[0].by.as_deref(), Some("Dee"));
    assert_eq!(task(&board, 3).assigned, ["Dee"]);
    assert_eq!(board.board_people(), ["Bo", "Dee"], "no one is Cy any more");
    // On disk too, in a brain of a repository.
    let dir = board.brain(3).store.dir().to_path_buf();
    let (tasks, _) = Store::at(&dir).unwrap().load_entries().unwrap();
    assert_eq!(tasks[0].assigned, ["Dee"]);
    drop(code);
}

#[test]
fn a_rename_to_a_name_only_another_brain_has_is_refused_before_anything_changes() {
    let (central, _code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    board.profile = Some(Profile { name: "Cy".into() });
    board.brain_mut(0).assign(1, &["Cy".into()]).unwrap();
    board.brain_mut(3).assign(1, &["Bo".into()]).unwrap();
    board.open_profile();
    board.select_all();
    "bo".chars().for_each(|c| press(&mut board, KeyCode::Char(c)));
    press(&mut board, KeyCode::Enter);
    assert!(matches!(board.mode, Mode::Profile(_)), "stays open");
    assert_eq!(board.profile, Some(Profile { name: "Cy".into() }));
    assert_eq!(board.brain(0).task(1).unwrap().assigned, ["Cy"], "nothing renamed");
}

#[test]
fn a_rename_that_cannot_be_written_keeps_the_old_profile() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    f.board.brain_mut(0).assign(1, &["Cy".into()]).unwrap();
    // The entry's file can't be written over: the folder is read-only, or the brain's folder is gone.
    std::fs::remove_dir_all(f.dir.path()).unwrap();
    enter(&mut f, "Dee");
    assert_eq!(name(&f), Some("Cy"), "not renamed where the entries weren't");
    assert!(matches!(f.board.mode, Mode::Profile(_)));
}

#[test]
fn only_a_changed_name_renames_and_a_new_profile_rewrites_nothing() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    f.board.brain_mut(0).assign(1, &["Cy".into()]).unwrap();
    enter(&mut f, "Cy");
    assert_eq!(f.board.brain(0).task(1).unwrap().assigned, ["Ana", "Cy"], "the same name: nothing to do");
    let mut g = fixture();
    enter(&mut g, "ana");
    assert_eq!(g.board.brain(0).task(1).unwrap().assigned, ["Ana"], "the first profile takes a name as it is");
}

#[test]
fn esc_closes_the_dialog_without_a_profile() {
    let mut f = fixture();
    f.board.open_profile();
    f.type_text("Cy");
    f.press(KeyCode::Esc);
    assert!(matches!(f.board.mode, Mode::Normal));
    assert_eq!(name(&f), None, "nothing made");
}

#[test]
fn the_dialog_starts_from_the_name_now_and_opens_from_the_palette_key() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    f.press(KeyCode::Char('S'));
    assert!(matches!(&f.board.mode, Mode::Profile(input) if input.text() == "Cy"));
}

#[test]
fn the_people_menu_has_mine_once_there_is_a_profile_and_the_profile_row_always() {
    let mut f = fixture();
    let picker = Picker::default();
    assert_eq!(f.board.person_rows(&picker), [PersonRow::Profile]);
    enter(&mut f, "Cy");
    assert_eq!(f.board.person_rows(&picker), [PersonRow::Mine("Cy".into()), PersonRow::Profile]);
    let searched = Picker::named("a");
    assert!(f.board.person_rows(&searched).is_empty(), "not while searching people");
}

#[test]
fn mine_filters_by_the_profile_alone_and_profile_opens_its_dialog() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    f.board.search = crate::text::editor::LineInput::new("words @Ana");
    f.board.open_people();
    let people = f.board.people_candidates(&Picker::default()).len();
    f.board.choose_person(people);
    assert_eq!(f.board.search.text(), "words @Cy", "other people's filters go, the words stay");
    assert!(matches!(f.board.mode, Mode::People(_)), "the menu stays open");
    f.board.choose_person(people + 1);
    assert!(matches!(&f.board.mode, Mode::Profile(input) if input.text() == "Cy"));
    f.board.open_people();
    f.board.choose_person(people + 2);
    assert!(matches!(f.board.mode, Mode::People(_)), "no row there");
}

#[test]
fn the_arrows_reach_the_rows_after_the_people_and_enter_runs_the_last() {
    let mut f = fixture();
    // Two assigned people and "everyone": three rows before the two after them (2 + 2 is also 2 * 2).
    f.board.brain_mut(0).assign(2, &["Dan".into()]).unwrap();
    enter(&mut f, "Cy");
    f.board.open_people();
    for _ in 0..20 {
        f.press(KeyCode::Down);
    }
    f.press(KeyCode::Enter);
    assert!(matches!(&f.board.mode, Mode::Profile(input) if input.text() == "Cy"), "the Profile row is the last");
    f.press(KeyCode::Esc);
    f.board.open_people();
    let people = f.board.people_candidates(&Picker::default()).len();
    assert_eq!(people, 3);
    for _ in 0..people {
        f.press(KeyCode::Down);
    }
    f.press(KeyCode::Enter);
    assert_eq!(f.board.search.text(), "@Cy", "Mine is the row after the people");
}
