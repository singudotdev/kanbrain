//! The profile: made once, renamed, never another person's name, and what it gives the People menu.

use super::*;
use crate::text::editor::LineInput;
use kanbrain_core::users;

/// The board with Ana assigned the first task and Bo speaking in a comment on the second.
fn fixture() -> Fixture {
    let mut f = Fixture::new(&["feature", "other"]);
    let brain = f.board.brain_mut(0);
    brain.assign(1, &["Ana".into()]).unwrap();
    brain.add_comment_as(2, "hi", "Bo").unwrap();
    f
}

/// Presses ctrl+`c`: the users' dialog's chords, as its letters type in its search box.
fn chord(f: &mut Fixture, c: char) {
    f.board.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    f.board.input_done();
}

/// The highlighted row of the users' dialog, if it is open on its list.
fn users_sel(board: &Board) -> Option<usize> {
    match &board.mode {
        Mode::Users(Users::List { picker }) => Some(picker.sel),
        _ => None,
    }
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
    assert_eq!(f.board.person_rows(&picker), [PersonRow::NewUser, PersonRow::Users, PersonRow::Profile]);
    enter(&mut f, "Cy");
    assert_eq!(
        f.board.person_rows(&picker),
        [PersonRow::Mine("Cy".into()), PersonRow::NewUser, PersonRow::Users, PersonRow::Profile]
    );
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
    assert_eq!(users_sel(&f.board), Some(0), "{:?}", f.board.mode);
    f.press(KeyCode::Esc);
    f.board.open_people();
    f.board.choose_person(people + 3);
    assert!(matches!(&f.board.mode, Mode::Profile(input) if input.text() == "Cy"));
    f.board.open_people();
    f.board.choose_person(people + 4);
    assert!(matches!(f.board.mode, Mode::People(_)), "no row there");
}

#[test]
fn the_arrows_reach_the_rows_after_the_people_and_enter_runs_the_last() {
    let mut f = fixture();
    // Everyone, then Ana, Bo (from a comment), Cy (the profile) and Dan, users all: five rows before the four after them.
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
    assert!(matches!(f.board.mode, Mode::NewUser(_)), "New user is the row 7th row down");
    f.press(KeyCode::Esc);
    f.board.open_people();
    for _ in 0..7 {
        f.press(KeyCode::Down);
    }
    f.press(KeyCode::Enter);
    assert!(matches!(f.board.mode, Mode::Users(_)), "Users is the row before Profile");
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
    assert_eq!(f.board.message(), Some("Cy is a user of central now"));
    create(&mut f, "dee");
    create(&mut f, "Eve");
    assert_eq!(f.board.users(), ["Ana", "Bo", "Cy", "dee", "Eve"]);
    assert_eq!(users::list(&f.board.central, "central"), ["Ana", "Bo", "Cy", "dee", "Eve"], "kept on disk");
    assert!(name(&f).is_none(), "a user isn't the profile");
}

#[test]
fn a_new_user_that_exists_or_is_no_name_is_refused_and_the_dialog_stays() {
    let mut f = fixture();
    for taken in ["Ana", "ana", "BO"] {
        create(&mut f, taken);
        assert!(matches!(f.board.mode, Mode::NewUser(_)), "{taken}");
        assert_eq!(f.board.message().map(|m| m.ends_with("is a user of central already")), Some(true), "{taken}");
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

/// Opens the users' dialog with its key.
fn users_dialog(f: &mut Fixture) {
    f.press(KeyCode::Char('H'));
    assert_eq!(users_sel(&f.board), Some(0), "H opens it");
}

#[test]
fn the_users_dialog_lists_the_users_and_the_arrows_move_within_them() {
    let mut f = fixture();
    f.board.brain_mut(0).assign(2, &["cy".into()]).unwrap();
    users_dialog(&mut f);
    assert_eq!(f.board.user_names(), ["Ana", "Bo", "cy"]);
    f.press(KeyCode::Up);
    assert_eq!(users_sel(&f.board), Some(0), "not above the first");
    for _ in 0..5 {
        f.press(KeyCode::Down);
    }
    assert_eq!(users_sel(&f.board), Some(2), "not below the last");
    f.press(KeyCode::Up);
    assert_eq!(users_sel(&f.board), Some(1));
    f.press(KeyCode::Esc);
    assert!(matches!(f.board.mode, Mode::Normal), "esc closes it");
    users_dialog(&mut f);
    chord(&mut f, 'n');
    assert!(matches!(f.board.mode, Mode::NewUser(_)), "ctrl+n makes a new user");
}

#[test]
fn typing_in_the_users_dialog_filters_the_list_whatever_the_case_and_the_chords_still_act() {
    let mut f = fixture();
    f.board.brain_mut(0).assign(2, &["cy".into(), "Abel".into()]).unwrap();
    users_dialog(&mut f);
    assert_eq!(f.board.user_names(), ["Abel", "Ana", "Bo", "cy"]);
    f.type_text("A");
    let Mode::Users(Users::List { picker }) = &f.board.mode else { panic!("the list is open") };
    assert_eq!(picker.search.text(), "A", "letters type, none of them an action");
    assert_eq!(f.board.user_rows(picker), ["Abel", "Ana"], "case ignored, substring");
    f.press(KeyCode::Down);
    assert_eq!(users_sel(&f.board), Some(1));
    f.press(KeyCode::Down);
    assert_eq!(users_sel(&f.board), Some(1), "not below the filtered last");
    f.type_text("n");
    assert_eq!(users_sel(&f.board), Some(0), "typing goes back to the top");
    // Enter renames the chosen of the filtered users.
    f.press(KeyCode::Enter);
    assert!(matches!(&f.board.mode, Mode::Users(Users::Rename { user, .. }) if user == "Ana"));
    f.press(KeyCode::Esc);
    // Ctrl+d asks to delete the chosen one, ctrl+r renames it.
    f.type_text("x");
    f.press(KeyCode::Enter);
    assert!(matches!(&f.board.mode, Mode::Users(Users::List { .. })), "nobody matches: Enter does nothing");
    chord(&mut f, 'd');
    chord(&mut f, 'r');
    assert!(matches!(&f.board.mode, Mode::Users(Users::List { .. })), "nor do the chords");
    // Esc clears the search first, then closes.
    f.press(KeyCode::Esc);
    let Mode::Users(Users::List { picker }) = &f.board.mode else { panic!("still open") };
    assert!(picker.search.text().is_empty() && picker.sel == 0);
    assert_eq!(f.board.user_rows(picker).len(), 4, "all of them again");
    f.type_text("bo");
    chord(&mut f, 'd');
    assert!(matches!(&f.board.mode, Mode::Users(Users::Delete { user, .. }) if user == "Bo"));
    f.press(KeyCode::Esc);
    assert_eq!(users_sel(&f.board), Some(2), "back on Bo, in the whole list");
    f.press(KeyCode::Esc);
    assert!(matches!(f.board.mode, Mode::Normal), "esc with nothing typed closes it");
    // Other ctrl+letters do nothing, and the search box takes no letter for one.
    users_dialog(&mut f);
    chord(&mut f, 'q');
    let Mode::Users(Users::List { picker }) = &f.board.mode else { panic!("still open") };
    assert_eq!(picker.search.text(), "");
}

#[test]
fn the_search_box_of_the_users_dialog_has_the_keys_from_the_start_and_is_edited_like_any() {
    let mut f = fixture();
    users_dialog(&mut f);
    assert!(f.board.is_typing(), "the search box has the keys from the start");
    f.type_text("ab");
    f.board.select_all();
    f.type_text("an");
    let Mode::Users(Users::List { picker }) = &f.board.mode else { panic!("the list is open") };
    assert_eq!(f.board.user_rows(picker), ["Ana"]);
}

#[test]
fn renaming_rewrites_the_references_and_keeps_the_profile_following() {
    let mut f = fixture();
    f.press(KeyCode::Char('H'));
    f.press(KeyCode::Down);
    f.press(KeyCode::Enter);
    f.board.select_all();
    f.type_text("Cy");
    f.press(KeyCode::Enter);
    assert_eq!(users_sel(&f.board), Some(1), "back on the list, on the new name");
    assert_eq!(f.board.user_names(), ["Ana", "Cy"]);
    assert_eq!(f.board.message(), Some("renamed Bo to Cy in central: 1 entry"));
    assert_eq!(f.board.brain(0).task(2).unwrap().comments[0].by.as_deref(), Some("Cy"));
    assert_eq!(users::list(&f.board.central, "central"), ["Ana", "Cy"], "on disk");
    assert!(name(&f).is_none(), "no profile to follow");
    // The profile is one name for every project: it is renamed in its own dialog, not here.
    enter(&mut f, "Dee");
    f.press(KeyCode::Char('H'));
    let at = f.board.user_names().iter().position(|n| n == "Dee").unwrap();
    for _ in 0..at {
        f.press(KeyCode::Down);
    }
    chord(&mut f, 'r');
    assert!(matches!(f.board.mode, Mode::Users(Users::List { .. })), "not asked");
    assert_eq!(name(&f), Some("Dee"));
}

#[test]
fn a_rename_to_a_user_or_no_name_is_refused_and_asking_goes_back_with_esc() {
    let mut f = fixture();
    f.press(KeyCode::Char('H'));
    chord(&mut f, 'r');
    for bad in ["bo", "BO", "cy dee", ""] {
        f.board.select_all();
        f.type_text(bad);
        f.press(KeyCode::Enter);
        assert!(matches!(f.board.mode, Mode::Users(Users::Rename { .. })), "{bad}: stays, saying why");
        assert!(f.board.message().is_some(), "{bad}");
    }
    assert_eq!(f.board.brain(0).task(1).unwrap().assigned, ["Ana"], "nothing rewritten");
    f.press(KeyCode::Esc);
    assert_eq!(users_sel(&f.board), Some(0), "back on the user");
    // Its own name in another case is a rename.
    chord(&mut f, 'r');
    f.board.select_all();
    f.type_text("ANA");
    f.press(KeyCode::Enter);
    assert_eq!(f.board.user_names(), ["ANA", "Bo"]);
}

#[test]
fn a_user_is_deleted_by_typing_its_name_and_only_the_entry_goes() {
    let mut f = fixture();
    f.press(KeyCode::Char('H'));
    chord(&mut f, 'd');
    assert!(
        matches!(&f.board.mode, Mode::Users(Users::Delete { user, list, input, .. }) if user == "Ana" && list == "central" && input.text().is_empty())
    );
    for wrong in ["", "ana", "Bo", "Ana x"] {
        f.board.select_all();
        f.type_text(wrong);
        f.press(KeyCode::Enter);
        assert!(matches!(f.board.mode, Mode::Users(Users::Delete { .. })), "{wrong}: not confirmed");
        assert_eq!(f.board.message(), Some("type Ana to confirm: nothing changed"));
    }
    assert_eq!(f.board.user_names(), ["Ana", "Bo"]);
    f.press(KeyCode::Esc);
    assert_eq!(users_sel(&f.board), Some(0), "esc goes back");
    chord(&mut f, 'd');
    f.type_text(" Ana ");
    f.press(KeyCode::Enter);
    assert_eq!(users_sel(&f.board), Some(0));
    assert_eq!(f.board.message(), Some("deleted the user Ana from central: what names them is as it was"));
    assert_eq!(f.board.user_names(), ["Bo"]);
    assert_eq!(f.board.brain(0).task(1).unwrap().assigned, ["Ana"], "still assigned");
    assert_eq!(users::list(&f.board.central, "central"), ["Bo"]);
    // Last row: the selection stays on the list.
    chord(&mut f, 'd');
    f.type_text("Bo");
    f.press(KeyCode::Enter);
    assert_eq!(f.board.user_names().len(), 0);
    chord(&mut f, 'd');
    chord(&mut f, 'r');
    f.press(KeyCode::Enter);
    assert_eq!(users_sel(&f.board), Some(0), "nothing to act on");
}

#[test]
fn the_deleted_user_row_leaves_the_selection_on_the_next_and_clamps_at_the_end() {
    let mut f = fixture();
    f.board.brain_mut(0).assign(2, &["Cy".into()]).unwrap();
    f.press(KeyCode::Char('H'));
    f.press(KeyCode::Down);
    chord(&mut f, 'd');
    f.type_text("Bo");
    f.press(KeyCode::Enter);
    assert_eq!(users_sel(&f.board), Some(1), "Cy is now there");
    chord(&mut f, 'd');
    f.type_text("Cy");
    f.press(KeyCode::Enter);
    assert_eq!(users_sel(&f.board), Some(0), "clamped");
}

#[test]
fn the_app_cannot_delete_its_own_profile() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    f.press(KeyCode::Char('H'));
    let at = f.board.user_names().iter().position(|n| n == "Cy").unwrap();
    for _ in 0..at {
        f.press(KeyCode::Down);
    }
    chord(&mut f, 'd');
    assert!(matches!(f.board.mode, Mode::Users(Users::List { .. })), "no confirmation is even asked");
    assert!(f.board.message().unwrap().contains("is you"), "{:?}", f.board.message());
    assert_eq!(f.board.user_names(), ["Ana", "Bo", "Cy"]);
    // Nor by a confirmation typed before the profile was set to it.
    f.board.mode = Mode::Users(Users::Delete {
        user: "cy".into(),
        list: "central".into(),
        input: crate::text::editor::LineInput::new("cy"),
        back: None,
    });
    f.press(KeyCode::Enter);
    assert!(f.board.message().unwrap().contains("is you"));
    assert_eq!(f.board.user_names(), ["Ana", "Bo", "Cy"]);
}

#[test]
fn a_user_gone_meanwhile_cannot_be_renamed() {
    let mut f = fixture();
    f.press(KeyCode::Char('H'));
    chord(&mut f, 'r');
    users::delete(&f.board.central, "central", "Ana").unwrap();
    f.type_text("x");
    f.press(KeyCode::Enter);
    assert!(f.board.message().unwrap().contains("Ana"), "{:?}", f.board.message());
    assert!(matches!(f.board.mode, Mode::Users(Users::Rename { .. })));
}

#[test]
fn esc_goes_back_to_the_row_of_the_user_asked_about_and_a_click_chooses_a_row() {
    let mut f = fixture();
    f.press(KeyCode::Char('H'));
    f.press(KeyCode::Down);
    chord(&mut f, 'r');
    f.press(KeyCode::Esc);
    assert_eq!(users_sel(&f.board), Some(1), "Bo's row, not the first");
    chord(&mut f, 'd');
    f.press(KeyCode::Esc);
    assert_eq!(users_sel(&f.board), Some(1));
    f.board.choose_user(0);
    assert_eq!(users_sel(&f.board), Some(0));
    f.board.choose_user(1);
    assert_eq!(users_sel(&f.board), Some(1));
}

/// Types `text` and presses `enter`, on the board alone.
fn type_enter(board: &mut Board, text: &str) {
    text.chars().for_each(|c| press(board, KeyCode::Char(c)));
    press(board, KeyCode::Enter);
}

/// Presses ctrl+`c` on the board alone.
fn chord_on(board: &mut Board, c: char) {
    board.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    board.input_done();
}

/// A board of the projects `shop` (two repositories) and `blog`, `Cy` a user of both, each with a task assigned to them.
fn cy_in_two_projects() -> (TempDir, TempDir, Board) {
    let (central, code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    for list in ["shop", "blog"] {
        users::add(central.path(), list, "Cy").unwrap();
    }
    for src in 1..board.sources.len() {
        board.brain_mut(src).assign(1, &["Cy".into()]).unwrap();
    }
    (central, code, board)
}

#[test]
fn the_same_name_in_two_projects_is_renamed_and_deleted_in_one_alone() {
    let (central, _code, mut board) = cy_in_two_projects();
    let c = central.path();
    board.set_scope(Scope::Project("shop".into()));
    board.open_users();
    assert_eq!(board.user_names(), ["Cy"]);
    chord_on(&mut board, 'r');
    board.select_all();
    type_enter(&mut board, "Dee");
    assert!(matches!(board.mode, Mode::Users(Users::List { .. })), "{:?}", board.message());
    assert_eq!(users::list(c, "shop"), ["Dee"]);
    assert_eq!(users::list(c, "blog"), ["Cy"], "the other project's list is untouched");
    for src in [1, 2] {
        assert_eq!(board.brain(src).task(1).unwrap().assigned, ["Dee"], "both repositories of shop: {src}");
    }
    assert_eq!(board.brain(3).task(1).unwrap().assigned, ["Cy"], "nor its entries");
    board.set_scope(Scope::Project("blog".into()));
    board.open_users();
    assert_eq!(board.user_names(), ["Cy"], "blog still has Cy");
    chord_on(&mut board, 'd');
    type_enter(&mut board, "Cy");
    assert_eq!(users::list(c, "blog"), Vec::<String>::new());
    assert_eq!(users::list(c, "shop"), ["Dee"], "shop keeps its user");
    assert_eq!(board.brain(3).task(1).unwrap().assigned, ["Cy"], "the entry keeps the name");
}

#[test]
fn a_new_user_in_one_project_is_not_in_the_other() {
    let (central, _code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    board.set_scope(Scope::Project("shop".into()));
    board.open_new_user();
    type_enter(&mut board, "Cy");
    assert!(matches!(board.mode, Mode::Normal), "made at once: only one project is in view");
    assert_eq!(board.message(), Some("Cy is a user of shop now"));
    assert_eq!(users::list(central.path(), "shop"), ["Cy"]);
    assert!(users::list(central.path(), "blog").is_empty() && users::list(central.path(), "central").is_empty());
    // A name the other project has is fine here; one this project has is not.
    users::add(central.path(), "blog", "Bo").unwrap();
    board.open_new_user();
    type_enter(&mut board, "bo");
    assert_eq!(users::list(central.path(), "shop"), ["Cy", "bo"]);
    board.open_new_user();
    type_enter(&mut board, "CY");
    assert!(matches!(board.mode, Mode::NewUser(_)));
    assert_eq!(board.message(), Some("CY is a user of shop already"));
    // A repository shown alone is its project's list.
    board.set_scope(Scope::Repo(3));
    board.open_new_user();
    type_enter(&mut board, "Dee");
    assert_eq!(users::list(central.path(), "blog"), ["Bo", "Dee"]);
}

#[test]
fn people_and_users_show_one_projects_users_or_the_union_under_all() {
    let (central, _code) = projects();
    users::add(central.path(), "shop", "Ann").unwrap();
    users::add(central.path(), "blog", "Bo").unwrap();
    users::add(central.path(), "blog", "ann").unwrap();
    users::add(central.path(), "central", "Cy").unwrap();
    let mut board = Board::open(central.path(), None).unwrap();
    let people = |board: &Board| board.people_candidates(&Picker::default()).into_iter().flatten().collect::<Vec<_>>();
    assert_eq!(people(&board), ["Ann", "Bo", "Cy"], "All: the union, once each whatever the case");
    assert_eq!(board.user_names(), ["Ann", "Bo", "Cy"]);
    board.set_scope(Scope::Project("shop".into()));
    assert_eq!(people(&board), ["Ann"]);
    assert_eq!(board.user_names(), ["Ann"]);
    board.set_scope(Scope::Central);
    assert_eq!(board.user_names(), ["Cy"]);
    board.set_scope(Scope::Repo(3));
    assert_eq!(board.user_names(), ["ann", "Bo"].map(String::from), "a repository shows its project's");
    board.toggle_scope(Scope::Project("shop".into()));
    assert_eq!(board.user_names(), ["Ann", "Bo"], "two projects shown: their union");
}

#[test]
fn with_several_projects_shown_rename_and_delete_ask_which_and_never_do_all() {
    let (central, _code, mut board) = cy_in_two_projects();
    let c = central.path();
    board.open_users();
    chord_on(&mut board, 'd');
    assert!(matches!(&board.mode, Mode::Users(Users::Choose { user, delete: true, .. }) if user == "Cy"));
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Down);
    assert!(matches!(board.mode, Mode::Users(Users::Choose { sel: 1, .. })), "not past the last");
    press(&mut board, KeyCode::Up);
    assert!(matches!(board.mode, Mode::Users(Users::Choose { sel: 0, .. })));
    press(&mut board, KeyCode::Up);
    assert!(matches!(board.mode, Mode::Users(Users::Choose { sel: 0, .. })), "nor above the first");
    press(&mut board, KeyCode::Esc);
    assert!(matches!(board.mode, Mode::Users(Users::List { .. })), "esc goes back");
    board.ask_user(Some("Nobody".into()), false);
    assert!(matches!(board.mode, Mode::Users(Users::List { .. })), "no project has them: nothing to ask");
    chord_on(&mut board, 'd');
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Enter);
    assert!(
        matches!(&board.mode, Mode::Users(Users::Delete { list, .. }) if list == "blog"),
        "the second project that has Cy"
    );
    type_enter(&mut board, "Cy");
    assert_eq!(users::list(c, "blog"), Vec::<String>::new());
    assert_eq!(users::list(c, "shop"), ["Cy"]);
    // Only one project has it now: asked at once, in that project.
    chord_on(&mut board, 'r');
    assert!(matches!(&board.mode, Mode::Users(Users::Rename { list, .. }) if list == "shop"), "{:?}", board.mode);
    board.select_all();
    type_enter(&mut board, "Dee");
    assert_eq!(users::list(c, "shop"), ["Dee"]);
    assert_eq!(board.brain(3).task(1).unwrap().assigned, ["Cy"], "blog's entries are not renamed");
    // A click on a row of the chooser picks it.
    users::add(c, "blog", "Dee").unwrap();
    board.open_users();
    chord_on(&mut board, 'r');
    board.pick_users_row(1);
    assert!(matches!(&board.mode, Mode::Users(Users::Rename { list, .. }) if list == "blog"));
}

#[test]
fn a_new_user_under_several_projects_asks_which_and_needs_one() {
    let (central, _code) = projects();
    let c = central.path();
    users::add(c, "shop", "Bo").unwrap();
    let mut board = Board::open(c, None).unwrap();
    board.open_new_user();
    type_enter(&mut board, "Cy");
    assert!(matches!(&board.mode, Mode::Users(Users::Create { name, picks, .. }) if name == "Cy" && picks.is_empty()));
    press(&mut board, KeyCode::Enter);
    assert!(matches!(board.mode, Mode::Users(Users::Create { .. })), "none checked: stays");
    assert!(board.message().unwrap().contains("pick the projects"), "{:?}", board.message());
    // Rows: central, shop, blog. Check blog, check then uncheck shop.
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Char(' '));
    press(&mut board, KeyCode::Char(' '));
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Char(' '));
    press(&mut board, KeyCode::Enter);
    assert!(matches!(board.mode, Mode::Normal), "{:?}", board.message());
    assert_eq!(board.message(), Some("Cy is a user of blog now"));
    assert_eq!(users::list(c, "blog"), ["Cy"]);
    assert_eq!(users::list(c, "shop"), ["Bo"], "only where it was checked");
    assert_eq!(users::list(c, "central"), Vec::<String>::new());
    // A project that has the name refuses, and nothing is made anywhere.
    board.open_new_user();
    type_enter(&mut board, "bo");
    board.pick_users_row(0);
    board.pick_users_row(1);
    press(&mut board, KeyCode::Enter);
    assert_eq!(board.message(), Some("bo is a user of shop already"));
    assert!(users::list(c, "central").is_empty(), "nothing made in the others either");
    // Esc goes back to the name typed.
    press(&mut board, KeyCode::Esc);
    assert!(matches!(&board.mode, Mode::NewUser(input) if input.text() == "bo"));
}

#[test]
fn the_projects_of_a_user_are_toggled_in_the_dialog_and_leaving_one_leaves_the_other() {
    let (central, _code) = projects();
    let c = central.path();
    users::add(c, "shop", "Cy").unwrap();
    let mut board = Board::open(c, None).unwrap();
    board.set_scope(Scope::Project("shop".into()));
    board.open_users();
    chord_on(&mut board, 'p');
    assert!(matches!(&board.mode, Mode::Users(Users::Projects { user, sel: 0 }) if user == "Cy"));
    // Rows: central, shop, blog. Add to blog.
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Up);
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Char(' '));
    assert_eq!(users::list(c, "blog"), ["Cy"]);
    assert_eq!(board.message(), Some("Cy is a user of blog now"));
    assert!(matches!(board.mode, Mode::Users(Users::Projects { .. })), "stays, to set more");
    // Taking it out of shop asks to type the name, as a delete does; blog keeps it.
    board.pick_users_row(1);
    assert!(matches!(&board.mode, Mode::Users(Users::Delete { list, .. }) if list == "shop"));
    type_enter(&mut board, "Cy");
    assert_eq!(users::list(c, "shop"), Vec::<String>::new());
    assert_eq!(users::list(c, "blog"), ["Cy"]);
    // Esc from the checklist goes back to the list.
    board.open_users();
    assert!(board.user_names().is_empty(), "shop has nobody now");
    chord_on(&mut board, 'p');
    assert!(matches!(board.mode, Mode::Users(Users::List { .. })), "no user to set");
    board.set_scope(Scope::All);
    board.open_users();
    chord_on(&mut board, 'p');
    press(&mut board, KeyCode::Enter);
    assert_eq!(users::list(c, "central"), ["Cy"], "enter checks too");
    press(&mut board, KeyCode::Esc);
    assert!(matches!(board.mode, Mode::Users(Users::List { .. })));
}

#[test]
fn esc_from_the_name_asked_to_leave_a_project_goes_back_to_the_checklist_on_the_same_row() {
    let (central, _code, mut board) = cy_in_two_projects();
    board.open_users();
    chord_on(&mut board, 'p');
    // Rows: central, shop, blog. Uncheck blog.
    board.pick_users_row(2);
    assert!(matches!(&board.mode, Mode::Users(Users::Delete { list, back: Some(2), .. }) if list == "blog"));
    press(&mut board, KeyCode::Esc);
    assert!(matches!(&board.mode, Mode::Users(Users::Projects { user, sel: 2 }) if user == "Cy"), "{:?}", board.mode);
    assert_eq!(users::list(central.path(), "blog"), ["Cy"], "nothing was taken out");
    // A delete asked from the list of users still goes back to it.
    press(&mut board, KeyCode::Esc);
    board.open_users();
    board.set_scope(Scope::Project("shop".into()));
    chord_on(&mut board, 'd');
    press(&mut board, KeyCode::Esc);
    assert!(matches!(board.mode, Mode::Users(Users::List { .. })));
}

#[test]
fn the_profile_is_one_name_that_users_cannot_rename_or_leave_from_the_dialog() {
    let (central, _code, mut board) = cy_in_two_projects();
    board.profile = Some(Profile { name: "Cy".into() });
    board.set_scope(Scope::Project("shop".into()));
    board.open_users();
    chord_on(&mut board, 'r');
    assert!(matches!(board.mode, Mode::Users(Users::List { .. })));
    assert!(board.message().unwrap().contains("rename it in your profile"), "{:?}", board.message());
    chord_on(&mut board, 'p');
    press(&mut board, KeyCode::Down);
    press(&mut board, KeyCode::Enter);
    assert!(board.message().unwrap().contains("is you"), "{:?}", board.message());
    assert_eq!(users::list(central.path(), "shop"), ["Cy"]);
    board.mode = Mode::Users(Users::Rename { user: "Cy".into(), list: "shop".into(), input: LineInput::new("Dee") });
    press(&mut board, KeyCode::Enter);
    assert!(board.message().unwrap().contains("rename it in your profile"));
    // Made a profile while one project is shown: only that project lists it.
    let (central, _code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    board.set_scope(Scope::Project("blog".into()));
    board.open_profile();
    type_enter(&mut board, "Zed");
    assert_eq!(users::list(central.path(), "blog"), ["Zed"]);
    assert_eq!(users::list(central.path(), "shop"), Vec::<String>::new());
}
