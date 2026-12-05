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
    assert_eq!(f.board.profile, Some(Profile { name: "Cy".into(), before: vec![] }));
}

#[test]
fn a_first_profile_may_take_an_existing_persons_name() {
    let mut f = fixture();
    enter(&mut f, "ana");
    assert_eq!(f.board.profile, Some(Profile { name: "ana".into(), before: vec![] }), "as typed, the person's own");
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
fn a_rename_keeps_the_names_it_had_and_none_of_them_can_be_taken_again() {
    let mut f = fixture();
    enter(&mut f, "Cy");
    enter(&mut f, "Dee");
    assert_eq!(f.board.profile, Some(Profile { name: "Dee".into(), before: vec!["Cy".into()] }));
    enter(&mut f, "cy");
    assert_eq!(name(&f), Some("Dee"), "a name it had before, in any case");
    assert!(f.board.message().unwrap().contains("someone else's name"));
    enter(&mut f, "Eve");
    assert_eq!(f.board.profile.as_ref().unwrap().before, ["Cy", "Dee"]);
}

#[test]
fn the_name_now_can_change_its_case_and_is_not_kept_twice() {
    let mut f = fixture();
    f.board.brain_mut(0).add_comment_as(1, "written", "Cy").unwrap();
    enter(&mut f, "Cy");
    assert_eq!(name(&f), Some("Cy"), "its own comments don't make it someone else's");
    enter(&mut f, "CY");
    assert_eq!(f.board.profile, Some(Profile { name: "CY".into(), before: vec![] }));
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
