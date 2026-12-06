//! The profile's dialog: the name the app's user goes by, asked on opening until there is one, and renamed later.

use super::{DIALOG_WIDTH, dialog, list_box};
use crate::state::{Board, Picker, Users};
use crate::text::editor::LineInput;
use crate::text::event::{KeyCode, KeyEvent, KeyModifiers};
use crate::ui::dropdown::row;
use crate::ui::pointer::TextBox;
use crate::ui::widgets::{Kind, dim, dim_small, text_field};
use crate::ui::{BrainView, action, action_chord};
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

/// The board's users, to rename or delete; or the name asked for one of them.
pub(super) fn draw_users(board: &Board, users: &Users, cx: &mut Context<BrainView>) -> Div {
    match users {
        Users::List { picker } => user_list(board, picker, cx),
        Users::Rename { user, input } => {
            let content = div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().child(format!("Rename {user} to:")))
                .child(text_field(TextBox::UserName, input, true, "The new name, e.g. bo", cx))
                .child(
                    dim_small("It can't be another user's name. Every task, comment and activity entry that names them is rewritten, after a backup.")
                        .debug_selector(|| "users-rename-rule".into()),
                )
                .child(dim_small("Enter renames · Esc goes back."));
            let buttons = vec![
                action("cancel", "Back", Kind::Secondary, KeyCode::Esc, cx),
                action("user-rename", "Rename", Kind::Primary, KeyCode::Enter, cx),
            ];
            dialog(format!("Rename user {user}"), content, buttons).w(px(DIALOG_WIDTH))
        }
        Users::Delete { user, input } => {
            let content = div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().child(format!("Type {user} to confirm.")))
                .child(text_field(TextBox::UserName, input, true, user, cx))
                .child(
                    dim_small("Only the user goes: tasks, comments and activity keep the name, which can be made a user again.")
                        .debug_selector(|| "users-delete-rule".into()),
                )
                .child(dim_small("Enter deletes · Esc goes back."));
            let buttons = vec![
                action("cancel", "Back", Kind::Secondary, KeyCode::Esc, cx),
                action("user-delete", "Delete", Kind::Danger, KeyCode::Enter, cx),
            ];
            dialog(format!("Delete user {user}"), content, buttons).w(px(DIALOG_WIDTH))
        }
    }
}

/// The list of users, filtered by the search box at its top, the one the keys act on highlighted.
fn user_list(board: &Board, picker: &Picker, cx: &mut Context<BrainView>) -> Div {
    let names = board.user_rows(picker);
    let sel = picker.sel.min(names.len().saturating_sub(1));
    let search = text_field(TextBox::UserSearch, &picker.search, true, "Search users", cx);
    let rows = names.iter().enumerate().map(|(index, name)| {
        let me = board.profile.as_ref().is_some_and(|p| p.name.eq_ignore_ascii_case(name));
        let on = index == sel;
        row(("user-row", index), format!("user row {index}{}", if on { " selected" } else { "" }), on, true)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                this.act(cx, |b| b.choose_user(index));
            }))
            .child(div().min_w_0().truncate().child(name.clone()))
            .children(me.then(|| dim_small("you").debug_selector(move || format!("user you {index}"))))
    });
    let empty = if board.user_names().is_empty() { "No users yet." } else { "No user matches" };
    let content = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(search)
        .child(
            list_box(div().flex().flex_col().children(rows))
                .text_size(px(13.))
                .when(names.is_empty(), |d| d.child(dim(empty).px_2().debug_selector(|| "users-empty".into()))),
        )
        .child(dim_small(
            "Type to filter · ↑ ↓ choose · Enter or Ctrl+R renames · Ctrl+D deletes · Ctrl+N new user · Esc clears, then closes.",
        ));
    let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
    let buttons = vec![
        action("cancel", "Close", Kind::Secondary, KeyCode::Esc, cx),
        action_chord("user-new", "New user…", Kind::Secondary, ctrl('n'), cx),
        action_chord("user-rename-open", "Rename", Kind::Primary, ctrl('r'), cx),
        action_chord("user-delete-open", "Delete", Kind::Danger, ctrl('d'), cx),
    ];
    dialog("Users", content, buttons).w(px(DIALOG_WIDTH))
}
