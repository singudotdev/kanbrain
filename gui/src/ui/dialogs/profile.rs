//! The profile's dialog: the name the app's user goes by, asked on opening until there is one, and renamed later.

use super::{DIALOG_WIDTH, dialog};
use crate::state::Board;
use crate::text::editor::LineInput;
use crate::text::event::KeyCode;
use crate::ui::pointer::TextBox;
use crate::ui::widgets::{Kind, dim_small, text_field};
use crate::ui::{BrainView, action};
use gpui::{Context, Div, div, prelude::*, px};

/// Asks for the name, or shows the one now to rename.
pub(super) fn draw(board: &Board, input: &LineInput, cx: &mut Context<BrainView>) -> Div {
    let (title, save) = match &board.profile {
        Some(_) => ("Your profile", "Rename"),
        None => ("Who are you?", "Create"),
    };
    let content = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().child("Comments you write here are from this name, and only from it."))
        .child(text_field(TextBox::ProfileName, input, true, "Your name, e.g. ana", cx))
        .children(rule(board))
        .child(dim_small("Enter saves · Esc closes."));
    let buttons = vec![
        action("cancel", "Close", Kind::Secondary, KeyCode::Esc, cx),
        action("profile-save", save, Kind::Primary, KeyCode::Enter, cx),
    ];
    dialog(title, content, buttons).w(px(DIALOG_WIDTH))
}

/// What the name can be: a first one may be new or an existing person's (listed), a later one only a new name.
fn rule(board: &Board) -> Option<Div> {
    if board.profile.is_some() {
        let rule = dim_small("It can't be another user's name; renaming rewrites the old name everywhere.");
        return Some(rule.debug_selector(|| "profile-rule rename".into()));
    }
    let people = board.users();
    let listed = format!("Users of this board: {}. Type one to be them, or a new name.", people.join(", "));
    (!people.is_empty()).then(|| dim_small(listed).debug_selector(|| "profile-rule people".into()))
}

/// Asks for the name of a new user, someone to assign work to.
pub(super) fn draw_new_user(board: &Board, input: &LineInput, cx: &mut Context<BrainView>) -> Div {
    let users = board.users();
    let listed =
        if users.is_empty() { "No users yet.".to_string() } else { format!("Users now: {}.", users.join(", ")) };
    let content = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().child("Anyone can be assigned work once they are a user."))
        .child(text_field(TextBox::UserName, input, true, "A name, e.g. bo", cx))
        .child(dim_small(listed).debug_selector(|| "user-rule".into()))
        .child(dim_small("Enter creates · Esc closes."));
    let buttons = vec![
        action("cancel", "Close", Kind::Secondary, KeyCode::Esc, cx),
        action("user-save", "Create", Kind::Primary, KeyCode::Enter, cx),
    ];
    dialog("New user", content, buttons).w(px(DIALOG_WIDTH))
}
