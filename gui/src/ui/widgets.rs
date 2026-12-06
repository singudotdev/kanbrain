//! Building blocks shared by the tabs and dialogs: buttons, text fields, status pills, tag chips, cards and tooltips.

use super::caret::caret;
use super::pointer::{Hit, TextBox, pointable};
use super::theme::{self, ACCENT, BORDER, DIM, INPUT, Line, TEXT};
use super::{BrainView, byte_at, edited};
use crate::state::Board;
use crate::text::editor::LineInput;
use gpui::{
    AnyView, App as GpuiApp, Context, Div, ElementId, FontWeight, Global, ScrollHandle, SharedString, Stateful, Window,
    div, point, prelude::*, px, rgb, rgba, transparent_black,
};
use jiff::civil::Date;
use kanbrain_core::model::{Asked, DecisionState, Status, Task, today};
use std::collections::HashMap;

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The main action of a screen or dialog.
    Primary,
    /// Any other action.
    Secondary,
    /// Deletes something.
    Danger,
    /// A quiet action: only outlined until hovered, so it still reads as a button rather than as text.
    Ghost,
}

/// A clickable button; the caller adds what it does with `on_click`.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: Kind) -> Stateful<Div> {
    let (bg, hover, fg, border) = match kind {
        Kind::Primary => (rgb(ACCENT).into(), rgb(theme::ACCENT_HOVER), theme::ON_ACCENT, ACCENT),
        Kind::Secondary => (rgb(theme::HOVER).into(), rgb(BORDER), TEXT, BORDER),
        Kind::Danger => (rgb(theme::RED).into(), rgb(theme::RED_HOVER), theme::ON_ACCENT, theme::RED),
        Kind::Ghost => (transparent_black(), rgb(theme::HOVER), TEXT, BORDER),
    };
    let id = id.into();
    // `button ID` for the window tests, which click buttons by it; nothing outside them.
    let selector = format!("button {id}");
    div()
        .id(id)
        .debug_selector(|| selector)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(30.))
        .px_3()
        .rounded_md()
        .border_1()
        .border_color(rgb(border))
        .bg(bg)
        .text_color(rgb(fg))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(|s| s.opacity(0.85))
        .child(label.into())
}

/// A smaller button, for actions inside a section or a row.
pub fn small(button: Stateful<Div>) -> Stateful<Div> {
    button.h(px(24.)).px_2().text_size(px(12.))
}

/// One option of a segmented control; the selected one stands out.
pub fn segment(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool) -> Stateful<Div> {
    let id = id.into();
    let selector = format!("segment {id}");
    div()
        .id(id)
        .debug_selector(|| selector)
        .flex()
        .items_center()
        .h(px(26.))
        .px_3()
        .rounded_sm()
        .text_size(px(13.))
        .whitespace_nowrap()
        .cursor_pointer()
        .when(selected, |d| d.bg(rgb(ACCENT)).text_color(rgb(theme::ON_ACCENT)).font_weight(FontWeight::MEDIUM))
        .when(!selected, |d| d.text_color(rgb(DIM)).hover(|s| s.bg(rgb(theme::HOVER)).text_color(rgb(TEXT))))
        .child(label.into())
}

/// Segments side by side, in one rounded box.
pub fn segmented(segments: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div()
        .flex()
        .flex_none()
        .gap_0p5()
        .p_0p5()
        .rounded_md()
        .bg(rgb(INPUT))
        .border_1()
        .border_color(rgb(BORDER))
        .children(segments)
}

/// The sideways scroll of each one-line field, kept from frame to frame: GPUI builds the elements anew every frame.
#[derive(Default)]
struct FieldScrolls {
    /// How many times the board's view has been drawn, this time included: every field is drawn in it, so one it
    /// didn't draw last time wasn't on screen.
    frame: u64,
    /// Each field's scroll, with the frame it was last drawn in: one the frame before didn't draw (a dialog's, opened
    /// again) is new on screen, and starts at its start rather than where it was left scrolled.
    fields: HashMap<TextBox, (ScrollHandle, u64)>,
}

impl Global for FieldScrolls {}

/// Counts a drawing of the board's view, before anything in it is drawn: [`text_field`] tells by it a field new on
/// screen.
pub(super) fn next_frame(cx: &mut GpuiApp) {
    cx.default_global::<FieldScrolls>().frame += 1;
}

/// How many times the board's view has been drawn: for tests to tell whether something drew it again.
#[cfg(test)]
pub(super) fn frames(cx: &GpuiApp) -> u64 {
    cx.try_global::<FieldScrolls>().map_or(0, |scrolls| scrolls.frame)
}

/// A one-line text field: the text with its cursor while `active`, else the text or `placeholder`.
/// The mouse places the cursor and selects, and first makes it the field being typed into.
pub fn text_field(
    which: TextBox,
    input: &LineInput,
    active: bool,
    placeholder: &str,
    cx: &mut Context<BrainView>,
) -> Stateful<Div> {
    // The placeholder shows while the field is empty even if it has the keys: a dialog's search box
    // has them from the start, and would otherwise be a blank box that doesn't say what it's for.
    let content = if input.is_empty() {
        Line::styled(placeholder, theme::DIM_STYLE)
    } else if active {
        edited(input.text(), input.selection())
    } else {
        Line::raw(input.text())
    };
    let text = content.render();
    let hit = Hit::new(&text, input.text().chars().count());
    let scrolls = cx.default_global::<FieldScrolls>();
    let frame = scrolls.frame;
    let (scroll, drawn) = scrolls.fields.entry(which).or_default();
    // One not typed into shows its start, and so does one new on screen.
    if !active || *drawn + 1 < frame {
        scroll.set_offset(point(px(0.), px(0.)));
    }
    *drawn = frame;
    let scroll = scroll.clone();
    let cursor = active.then(|| caret(&text, byte_at(input.text(), input.cursor()), Some(scroll.clone())));
    let field = div()
        .id(which.id())
        .flex()
        .items_center()
        .h(px(32.))
        .px_2()
        .rounded_md()
        .bg(rgb(INPUT))
        .border_1()
        .border_color(rgb(if active { ACCENT } else { BORDER }))
        .whitespace_nowrap()
        .overflow_x_scroll()
        // A wheel turned over the field scrolls what holds it: taken sideways, it moved the text off the cursor.
        .restrict_scroll_to_axis()
        .track_scroll(&scroll)
        .debug_selector(|| which.id().to_string())
        .child(text)
        .children(cursor);
    pointable(field, which, vec![hit], cx)
}

/// An entry as a small colored label: a task's status, or "Note" / "Decision".
pub fn entry_pill(task: &Task) -> Div {
    if task.is_task() {
        status_pill(task.status)
    } else {
        pill(theme::kind_label(task.kind, false), theme::kind_color(task.kind))
    }
}

/// What an entry's status or kind doesn't say, as a small colored label: a parked task waiting for the
/// user's answer, or answered; a decision proposed or rejected; a note retired, or not reviewed for long.
pub fn state_pill(task: &Task) -> Option<Div> {
    state_label(task, today()).map(|(label, color)| pill(label, color))
}

/// The words and color of [`state_pill`] on `today`.
fn state_label(task: &Task, today: Date) -> Option<(&'static str, u32)> {
    if task.is_retired() {
        return Some(("Retired", theme::DIM));
    }
    if task.stale_since(today).is_some() {
        return Some(("Not reviewed", theme::YELLOW));
    }
    Some(match (task.asked(), task.decision) {
        (Some(Asked::Waiting(_)), _) => ("Waiting for you", ACCENT),
        (Some(Asked::Answered(_)), _) => ("Answered", theme::GREEN),
        (None, DecisionState::Proposed) => ("Proposed", theme::YELLOW),
        (None, DecisionState::Rejected) => ("Rejected", theme::RED),
        (None, DecisionState::Accepted) => return None,
    })
}

/// A small padlock in `color`: a shackle over a body, drawn since GPUI has no emoji fallback to show one.
pub fn lock(color: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_col()
        .items_center()
        .child(div().w(px(6.)).h(px(4.)).border_1().border_color(rgb(color)).rounded_t_sm().border_b_0())
        .child(div().w(px(9.)).h(px(6.)).bg(rgb(color)).rounded_sm())
}
#[cfg(test)]
#[path = "../../tests/widgets.rs"]
mod tests;

/// A task's status as a small colored label.
pub fn status_pill(status: Status) -> Div {
    pill(theme::status_label(status), theme::status_color(status))
}

/// A small label in `color` on a tint of it.
fn pill(label: &'static str, color: u32) -> Div {
    tinted(color).h(px(20.)).font_weight(FontWeight::MEDIUM).child(label)
}

/// A rounded chip in `color` on a tint of it, to put a label in.
fn tinted(color: u32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .px_2()
        .rounded_full()
        .bg(rgba((color << 8) | 0x26))
        .text_color(rgb(color))
        .text_size(px(12.))
}

/// A tag as a colored chip.
pub fn tag_chip(board: &Board, tag: &str) -> Div {
    labeled_chip(board, tag, tag.to_string())
}

/// `tag`'s chip, in its color (see [`Board::tag_colors`]), reading `label` instead of the bare name, e.g. `#devops`.
pub fn labeled_chip(board: &Board, tag: &str, label: impl IntoElement) -> Div {
    let (bg, fg) = board.tag_colors(tag).unwrap_or((theme::HOVER, TEXT));
    div()
        .flex_none()
        .px_1p5()
        .rounded_sm()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(12.))
        .whitespace_nowrap()
        .child(label)
}

/// Tags as chips in a row that wraps.
pub fn tag_chips(board: &Board, tags: &[String]) -> Div {
    div().flex().flex_wrap().gap_1().children(tags.iter().map(|tag| tag_chip(board, tag)))
}

/// A person an entry is assigned to as a chip, `@ana`: round and in purple, apart from the tags' squarer chips in their
/// own colors. `label` reads the name, e.g. as text the mouse selects.
pub fn person_chip(label: impl IntoElement) -> Div {
    tinted(theme::PURPLE).whitespace_nowrap().child(label)
}

/// A project or repository picked in the project filter as a chip: round and in cyan, apart from the tags' and the
/// people's. `label` is its name, cut short when it is long; the caller adds the × that takes it out.
pub fn scope_chip(label: impl IntoElement) -> Div {
    tinted(theme::CYAN).h(px(24.)).gap_1().max_w(px(200.)).child(div().truncate().child(label))
}

/// People as chips in a row that wraps.
pub fn people_chips(people: &[String]) -> Div {
    div().flex().flex_wrap().gap_1().children(people.iter().map(|name| person_chip(format!("@{name}"))))
}

/// A bordered panel.
pub fn card() -> Div {
    div().flex().flex_col().min_h_0().rounded_lg().border_1().border_color(rgb(BORDER)).bg(rgb(theme::SURFACE))
}

/// A section heading with actions on the right: `Comments (2)          [Add]`.
pub fn section(title: impl Into<SharedString>, actions: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(div().flex().gap_1().children(actions))
}

/// Secondary text: a string, or text the mouse selects.
pub fn dim(text: impl IntoElement) -> Div {
    div().text_color(rgb(DIM)).child(text)
}

/// Secondary text in the small size: hints under fields, counts, dates.
pub fn dim_small(text: impl IntoElement) -> Div {
    dim(text).text_size(px(12.))
}

/// A tooltip builder for `.tooltip(…)` showing `text`.
pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut GpuiApp) -> AnyView + 'static {
    let text = text.into();
    move |_window, cx| cx.new(|_| Tooltip(text.clone())).into()
}

/// A tooltip's content.
struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(theme::POPUP))
            .border_1()
            .border_color(rgb(BORDER))
            .text_color(rgb(TEXT))
            .text_size(px(12.))
            .font_family(theme::UI_FONT)
            .child(self.0.clone())
    }
}
