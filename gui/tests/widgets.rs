use super::*;
use jiff::civil::date;
use kanbrain_core::model::{Kind, local_moment};

/// A note made on 2026-09-24, in the local time zone.
fn note() -> Task {
    let mut note = Task::new(1, "n".into(), local_moment(date(2026, 9, 24).at(12, 0, 0, 0)).unwrap());
    note.kind = Kind::Note;
    note
}

#[test]
fn a_retired_note_says_so_and_one_left_for_90_days_is_not_reviewed() {
    let mut note = note();
    assert_eq!(state_label(&note, date(2026, 12, 23)), None, "90 days");
    assert_eq!(state_label(&note, date(2026, 12, 24)), Some(("Not reviewed", theme::YELLOW)), "91 days");
    note.retired = Some(date(2026, 12, 1));
    assert_eq!(state_label(&note, date(2026, 12, 24)), Some(("Retired", theme::DIM)), "retired comes first");
    assert_eq!(state_label(&note, date(2026, 9, 24)), Some(("Retired", theme::DIM)));
}

#[test]
fn other_states_are_as_they_were() {
    let mut decision = note();
    decision.kind = Kind::Decision;
    assert_eq!(state_label(&decision, date(2030, 1, 1)), None, "a decision is never stale");
    decision.decision = DecisionState::Rejected;
    assert_eq!(state_label(&decision, date(2030, 1, 1)), Some(("Rejected", theme::RED)));
}

#[test]
fn a_state_pill_is_drawn_only_for_an_entry_with_a_state() {
    let mut note = note();
    assert!(state_pill(&Task::new(2, "t".into(), note.created)).is_none(), "a plain task says nothing");
    note.retired = Some(date(2026, 12, 1));
    assert!(state_pill(&note).is_some(), "a retired note does");
}
