//! The profile: made once, renamed, never another person's name, and what it gives the People menu.

use super::*;
use kanbrain_core::users;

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
fn the_users_are_those_acting_or_assigned_once_each_whatever_the_case() {
    let mut f = fixture();
    f.board.brain_mut(0).assign(2, &["ANA".into()]).unwrap();
    assert_eq!(f.board.users(), ["Ana", "Bo"], "made users as they were assigned or spoke");
}

#[test]
fn a_name_only_entries_carry_is_no_user() {
    let mut f = fixture();
    users::delete(&f.board.central, "central", "Ana").unwrap();
    assert_eq!(f.board.users(), ["Bo"]);
    assert_eq!(f.board.brain(0).task(1).unwrap().assigned, ["Ana"], "still assigned");
    enter(&mut f, "Cy");
    enter(&mut f, "ana");
    assert_eq!(name(&f), Some("ana"), "a rename to a name no user has, though entries still name it");
    assert_eq!(f.board.users(), ["Bo", "ana"]);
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
    assert_eq!(board.users(), ["Dee", "Bo"], "no one is Cy any more: its entry became Dee's, in each project's list");
    assert_eq!(users::list(central.path(), "central"), ["Dee", "Bo"]);
    assert_eq!(users::list(central.path(), "shop"), ["Dee"]);
    assert_eq!(users::list(central.path(), "blog"), ["Dee"]);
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
    assert_eq!(f.board.person_rows(&picker), [PersonRow::NewUser, PersonRow::Profile]);
    enter(&mut f, "Cy");
    assert_eq!(f.board.person_rows(&picker), [PersonRow::Mine("Cy".into()), PersonRow::NewUser, PersonRow::Profile]);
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
    assert!(matches!(&f.board.mode, Mode::NewUser(input) if input.text().is_empty()));
    f.press(KeyCode::Esc);
    f.board.open_people();
    f.board.choose_person(people + 2);
    assert!(matches!(&f.board.mode, Mode::Profile(input) if input.text() == "Cy"));
    f.board.open_people();
    f.board.choose_person(people + 3);
    assert!(matches!(f.board.mode, Mode::People(_)), "no row there");
}

#[test]
fn the_arrows_reach_the_rows_after_the_people_and_enter_runs_the_last() {
    let mut f = fixture();
    // Everyone, then Ana, Bo (from a comment), Cy (the profile) and Dan, users all: five rows before the three after them.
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
    for _ in 0..6 {
        f.press(KeyCode::Down);
    }
    f.press(KeyCode::Enter);
    assert!(matches!(f.board.mode, Mode::NewUser(_)), "New user is the row before it");
    f.press(KeyCode::Esc);
    f.board.open_people();
    let people = f.board.people_candidates(&Picker::default()).len();
    assert_eq!(people, 5);
    for _ in 0..people {
        f.press(KeyCode::Down);
    }
    f.press(KeyCode::Enter);
    assert_eq!(f.board.search.text(), "@Cy", "Mine is the row after the people");
}

/// Types `name` in the new user's dialog, then `enter`.
fn create(f: &mut Fixture, name: &str) {
    f.board.open_new_user();
    f.type_text(name);
    f.press(KeyCode::Enter);
}

#[test]
fn any_number_of_users_are_made_from_the_dialog_and_listed() {
    let mut f = fixture();
    create(&mut f, " Cy ");
    assert!(matches!(f.board.mode, Mode::Normal), "closed once made");
    assert_eq!(f.board.message(), Some("Cy is a user now"));
    create(&mut f, "dee");
    create(&mut f, "Eve");
    assert_eq!(f.board.users(), ["Ana", "Bo", "Cy", "dee", "Eve"]);
    assert_eq!(users::list(&f.board.central, "central"), ["Ana", "Bo", "Cy", "dee", "Eve"], "kept on disk");
    assert!(name(&f).is_none(), "a user isn't the profile");
}

#[test]
fn a_new_user_is_made_in_every_project_of_the_board_and_never_twice() {
    let (central, _code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    board.open_new_user();
    "Cy".chars().for_each(|c| press(&mut board, KeyCode::Char(c)));
    press(&mut board, KeyCode::Enter);
    for list in ["central", "shop", "blog"] {
        assert_eq!(users::list(central.path(), list), ["Cy"], "{list}");
    }
    assert_eq!(board.users(), ["Cy"], "once");
}

#[test]
fn a_new_user_that_exists_or_is_no_name_is_refused_and_the_dialog_stays() {
    let mut f = fixture();
    for taken in ["Ana", "ana", "BO"] {
        create(&mut f, taken);
        assert!(matches!(f.board.mode, Mode::NewUser(_)), "{taken}");
        assert_eq!(f.board.message().map(|m| m.ends_with("is a user of this board already")), Some(true), "{taken}");
        f.press(KeyCode::Esc);
    }
    create(&mut f, "cy dee");
    assert_eq!(f.board.message(), Some("\"cy dee\" isn't one name, as ana"));
    f.board.select_all();
    f.type_text("  ");
    f.press(KeyCode::Enter);
    assert_eq!(f.board.message(), Some("type the new user's name"));
    assert!(matches!(f.board.mode, Mode::NewUser(_)));
    f.press(KeyCode::Esc);
    assert!(matches!(f.board.mode, Mode::Normal));
    assert_eq!(f.board.users(), ["Ana", "Bo"], "none made");
}

#[test]
fn a_new_user_that_cannot_be_kept_is_said() {
    let mut f = fixture();
    // The central brain's folder holds a file where the list's folder goes.
    std::fs::remove_dir_all(f.dir.path().join("projects")).ok();
    std::fs::write(f.dir.path().join("projects"), "").unwrap();
    create(&mut f, "Cy");
    assert!(matches!(f.board.mode, Mode::NewUser(_)), "stays open");
    assert!(f.board.message().is_some_and(|m| m.contains("projects")), "{:?}", f.board.message());
}

#[test]
fn a_profile_name_made_or_renamed_is_a_user() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    assert_eq!(f.board.users(), ["Ana", "Bo", "Cy"], "made with the profile");
    enter(&mut f, "Dee");
    assert_eq!(f.board.users(), ["Ana", "Bo", "Dee"], "its entry became the new name");
    assert_eq!(users::list(&f.board.central, "central"), ["Ana", "Bo", "Dee"], "in place");
    // A profile that wasn't listed (made by `kb profile`) is added by its rename.
    f.board.profile = Some(Profile { name: "Zed".into() });
    enter(&mut f, "Zee");
    assert_eq!(f.board.users(), ["Ana", "Bo", "Dee", "Zee"]);
}

#[test]
fn a_comment_written_as_the_profile_makes_it_a_user() {
    let mut f = fixture();
    f.board.brain_mut(0).add_comment_as(1, "from the app", "Cy").unwrap();
    assert!(f.board.users().contains(&"Cy".to_string()));
}

#[test]
fn a_rename_that_cannot_keep_the_list_says_so_and_keeps_the_old_profile() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    std::fs::remove_dir_all(f.dir.path().join("projects")).unwrap();
    std::fs::write(f.dir.path().join("projects"), "").unwrap();
    enter(&mut f, "Dee");
    assert_eq!(name(&f), Some("Cy"));
    assert!(matches!(f.board.mode, Mode::Profile(_)));
}

#[test]
fn a_new_user_is_offered_by_the_people_filter_and_the_forms_list_before_anything_is_assigned() {
    let mut f = Fixture::new(&["feature"]);
    f.board.open_new_user();
    f.type_text("Zed");
    f.press(KeyCode::Enter);
    let offered = f.board.people_candidates(&Picker::default());
    assert_eq!(offered, [None, Some("Zed".to_string())], "a user with nothing assigned");
    assert_eq!(f.board.person_uses("Zed"), [0, 0, 0]);
    assert_eq!(f.board.people_candidates(&Picker::named("ze")), [Some("Zed".to_string())]);
    f.board.switch_tab(Tab::Notes);
    assert_eq!(f.board.people_candidates(&Picker::default()).len(), 2, "on any tab");
    f.board.switch_tab(Tab::Board);
    f.press(KeyCode::Char('n'));
    f.type_text("x");
    f.press(KeyCode::Tab);
    f.press(KeyCode::Tab);
    let Mode::Form(form) = &f.board.mode else { panic!("the form is open") };
    assert_eq!(f.board.form_people(form).1, [("Zed".to_string(), 0)], "offered with no entries");
    f.type_text("q");
    let Mode::Form(form) = &f.board.mode else { panic!("the form is open") };
    assert!(f.board.form_people(form).1.is_empty(), "filtered by what's typed");
}
