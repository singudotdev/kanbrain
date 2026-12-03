//! The new / edit form: the project a new entry goes in, its title, tags and people, related entries and column.

use super::{DIALOG_WIDTH, check, dialog, labeled, list_box, titled};
use crate::state::{Board, COLUMNS, Field, Form, FormTarget, Picker};
use crate::text::editor::LineInput;
use crate::text::event::KeyCode;
use crate::ui::drawer::who;
use crate::ui::dropdown::{list, row};
use crate::ui::pointer::TextBox;
use crate::ui::theme::{self, ACCENT, BORDER};
use crate::ui::widgets::{self, Kind, button, dim, dim_small, entry_pill, person_chip, tag_chip, text_field};
use crate::ui::{BrainView, Scrolls, action, truncate, when};
use gpui::{ClickEvent, Context, Div, ElementId, FontWeight, ScrollHandle, Stateful, div, prelude::*, px, rgb};
use kanbrain_core::model::{Changed, Status, counted};

/// Rows the form's related field shows before it scrolls: fewer than other lists, since it's inside
/// the form, under its other fields.
const FORM_LINK_ROWS: usize = 6;

/// The new / edit form: the project a new entry goes in, title and tags, and the tags already in use.
pub(super) fn draw(board: &Board, form: &Form, scroll: &Scrolls, follow: bool, cx: &mut Context<BrainView>) -> Div {
    let (title, submit) = match form.target {
        FormTarget::New(_, kind, _) => (format!("New {}", kind.as_str()), "Create"),
        FormTarget::Edit(key) => (format!("Edit {}", board.entry_name(key)), "Save"),
    };
    let field = |which: Field, input: &LineInput, text_box: TextBox, placeholder: &str, cx: &mut Context<BrainView>| {
        text_field(text_box, input, form.field == which, placeholder, cx)
    };
    let content = div()
        .flex()
        .flex_col()
        .gap_3()
        .children(form.project.as_ref().map(|picker| {
            let search = field(Field::Project, &picker.search, TextBox::Project, "Search projects", cx);
            labeled("Project", project_field(board, form, picker, search, (&scroll.form_projects, follow), cx))
        }))
        .child(labeled("Title", field(Field::Title, &form.title, TextBox::Title, "What is it about?", cx)))
        .when(form.title_missed && form.title.text().trim().is_empty(), |d| {
            d.child(div().text_size(px(12.)).text_color(rgb(theme::RED)).child("A title is needed to save."))
        })
        .children(form.theirs_title.as_deref().map(|theirs| theirs_title(board, form, theirs, cx)))
        .child(labeled(
            "Tags",
            tags_field(
                board,
                form,
                field(Field::Tags, &form.tag_input, TextBox::Tags, "e.g. prod, support", cx),
                (&scroll.form_tags, follow),
                cx,
            ),
        ))
        .child(dim_small("A comma or space adds the tag typed; its × takes it off. Tab switches fields."))
        .child(labeled(
            "People",
            people_field(
                board,
                form,
                field(Field::People, &form.person_input, TextBox::People, "e.g. ana, bo", cx),
                (&scroll.form_people, follow),
                cx,
            ),
        ))
        .child(labeled(
            "Related",
            related_field(
                board,
                form,
                field(Field::Links, &form.related.search, TextBox::Links, "Search to link, or leave empty", cx),
                (&scroll.form_links, follow),
                cx,
            ),
        ))
        .children(
            form.status().map(|status| labeled("Column", column_picker(status, form.field == Field::Status, cx))),
        );
    let buttons = vec![
        action("cancel", "Cancel", Kind::Secondary, KeyCode::Esc, cx),
        // Not `enter`'s action: in the related field, enter checks an entry.
        button("submit", submit, Kind::Primary)
            .debug_selector(|| "form-save".into())
            .tooltip(widgets::tooltip("Shortcut: Enter (outside the related field)"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.act(cx, Board::save_form))),
    ];
    dialog(titled(title, form.changed_on_disk), content, buttons).w(px(DIALOG_WIDTH))
}

/// The title `kb` gave the entry while the form changed it too: who gave it and when, as its activity says, and a
/// button to take it, which saving again otherwise replaces with the form's.
fn theirs_title(board: &Board, form: &Form, theirs: &str, cx: &mut Context<BrainView>) -> Div {
    let given = form.target.key().and_then(|key| board.task(key)).and_then(|task| {
        task.activity.iter().rev().find(|a| matches!(&a.change, Changed::Title { to, .. } if to == theirs))
    });
    let by = given.map_or_default(|a| format!(", by {} · {}", who(a.by).to_lowercase(), when(a.at)));
    let take = widgets::small(button("take-title", "Use it", Kind::Secondary))
        .tooltip(widgets::tooltip("Shortcut: Ctrl+T"))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.act(cx, Board::take_theirs_title)));
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(12.))
        .text_color(rgb(theme::YELLOW))
        .debug_selector(|| "theirs-title".into())
        .child(div().flex_1().min_w_0().child(format!("Changed meanwhile to “{theirs}”{by}. Saving keeps yours.")))
        .child(take)
}

/// Where a new task starts: To do · Doing · Parked · Done, the one picked highlighted. Clicked, or with
/// `←` `→` once `tab` reaches it, which `active` marks with a ring.
fn column_picker(status: Status, active: bool, cx: &mut Context<BrainView>) -> Div {
    let segments = COLUMNS.map(|column| {
        widgets::segment(("form-status", column as usize), theme::status_label(column), column == status)
            .debug_selector(move || format!("form-status {}", column.as_str()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.set_form_status(column))))
    });
    widgets::segmented(segments).self_start().when(active, |d| d.border_color(rgb(ACCENT)))
}

/// The project field: the brain the new entry goes in, which a click or `tab` turns into a search box
/// with every brain dropping down below, the current one checked.
fn project_field(
    board: &Board,
    form: &Form,
    picker: &Picker,
    search: Stateful<Div>,
    (scroll, follow): (&ScrollHandle, bool),
    cx: &mut Context<BrainView>,
) -> Div {
    let src = form.src();
    if form.field != Field::Project {
        let dir = board.brain(src).store.dir().display().to_string();
        let current = div()
            .id("form-project")
            .flex()
            .items_center()
            .gap_3()
            .h(px(32.))
            .px_2()
            .rounded_md()
            .bg(rgb(theme::INPUT))
            .border_1()
            .border_color(rgb(BORDER))
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.act(cx, |b| b.focus_field(Field::Project))))
            .child(div().flex_none().child(board.brain_name(src).to_string()))
            .child(dim_small(dir).min_w_0().truncate())
            .child(div().flex_1())
            .child(dim("▾"));
        return div().child(current);
    }
    let options = board.form_projects(form);
    let draw = |index: usize| {
        let (option, name) = &options[index];
        let option = *option;
        let dir = board.brain(option).store.dir().display().to_string();
        row(("project-option", index), format!("project option {index}"), index == picker.sel, true)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.act(cx, |b| b.choose_form_project(index));
            }))
            .child(check(option == src))
            .child(div().flex_none().font_weight(FontWeight::MEDIUM).child(name.clone()))
            .child(dim_small(dir).min_w_0().truncate())
    };
    let empty = options.is_empty();
    let options = list_box(list("project-options", options.len(), picker.sel, FORM_LINK_ROWS, scroll, follow, draw))
        .text_size(px(13.))
        .when(empty, |d| d.child(dim("No project matches.").px_2()));
    div().flex().flex_col().gap_1().child(search).child(options)
}

/// The tags field: the tags held, each a chip in its color with ×, then the box to type one; while it has the keys,
/// the tags in use by entries of the form's kind drop down below it, those held left out and filtered by the one
/// typed, to pick with a click or `↓` and `enter`; or a line saying the tag typed is a new one.
fn tags_field(
    board: &Board,
    form: &Form,
    search: Stateful<Div>,
    (scroll, follow): (&ScrollHandle, bool),
    cx: &mut Context<BrainView>,
) -> Div {
    let chips = form.tags.iter().map(|tag| {
        let untag = tag.clone();
        let x = div()
            .id(ElementId::Name(format!("untag {tag}").into()))
            .cursor_pointer()
            .opacity(0.7)
            .hover(|s| s.opacity(1.))
            .debug_selector(|| format!("untag {untag}"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.untag_in_form(&untag))))
            .child("×");
        let selector = format!("form tag {tag}");
        tag_chip(board, tag).flex().items_center().gap_1().debug_selector(|| selector).child(x)
    });
    let field = div()
        .flex()
        .flex_col()
        .gap_1()
        .when(!form.tags.is_empty(), |d| d.child(div().flex().flex_wrap().gap_1().children(chips)))
        .child(search);
    if form.field != Field::Tags {
        return field;
    }
    let (kind, tags) = board.form_tags(form);
    let typed = form.typed_tag();
    let field = field.when(form.typed_tag_held(), |d| {
        d.child(dim_small(format!("#{typed} is on it already.")).debug_selector(|| "held tag".into()))
    });
    if tags.is_empty() {
        return field.when(!typed.is_empty() && !form.typed_tag_held(), |d| {
            let says = format!("No tag in use in {}s matches {typed}: it'll be a new one.", kind.as_str());
            d.child(dim_small(says).debug_selector(|| "new tag".into()))
        });
    }
    let (one, many) = (kind.as_str(), format!("{}s", kind.as_str()));
    let draw = |index: usize| {
        let (tag, uses) = &tags[index];
        let chosen = tag.clone();
        row(("tag-option", index), format!("tag option {index}"), form.tag_sel.as_ref() == Some(tag), true)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.choose_form_tag(&chosen))))
            .child(tag_chip(board, tag))
            .child(dim_small(counted(*uses, one, &many)))
    };
    let sel = form.tag_sel.as_ref().and_then(|sel| tags.iter().position(|(tag, _)| tag == sel)).unwrap_or(0);
    let list = list("tag-options", tags.len(), sel, FORM_LINK_ROWS, scroll, follow, draw);
    field.child(list_box(list).text_size(px(13.)))
}

/// The people field: the people held, each a round chip with ×, then the box to type a name; while it has the keys,
/// the people already assigned entries of the form's kind in its brain drop down below it, those held left out and
/// filtered by the name typed, to pick with a click or `↓` and `enter`; or a line saying the name typed is a new one.
fn people_field(
    board: &Board,
    form: &Form,
    input: Stateful<Div>,
    (scroll, follow): (&ScrollHandle, bool),
    cx: &mut Context<BrainView>,
) -> Div {
    let chips = form.people.iter().map(|name| {
        let gone = name.clone();
        let x = div()
            .id(ElementId::Name(format!("unassign {name}").into()))
            .cursor_pointer()
            .opacity(0.7)
            .hover(|s| s.opacity(1.))
            .debug_selector(|| format!("unassign {gone}"))
            .on_click(cx.listener({
                let gone = name.clone();
                move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.unassign_in_form(&gone))
            }))
            .child("×");
        let selector = format!("form person {name}");
        person_chip(format!("@{name}")).flex().items_center().gap_1().debug_selector(|| selector).child(x)
    });
    let field = div()
        .flex()
        .flex_col()
        .gap_1()
        .when(!form.people.is_empty(), |d| d.child(div().flex().flex_wrap().gap_1().children(chips)))
        .child(input);
    if form.field != Field::People {
        return field;
    }
    let (kind, people) = board.form_people(form);
    let typed = form.typed_person();
    let field = field.when(form.typed_person_held(), |d| {
        d.child(dim_small(format!("@{typed} is on it already.")).debug_selector(|| "held person".into()))
    });
    if people.is_empty() {
        return field.when(!typed.is_empty() && !form.typed_person_held(), |d| {
            let says = format!("Nobody assigned {}s matches {typed}: it'll be a new name.", kind.as_str());
            d.child(dim_small(says).debug_selector(|| "new person".into()))
        });
    }
    let (one, many) = (kind.as_str(), format!("{}s", kind.as_str()));
    let draw = |index: usize| {
        let (name, uses) = &people[index];
        let chosen = name.clone();
        row(("person-option", index), format!("person option {index}"), form.person_sel.as_ref() == Some(name), true)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.choose_form_person(&chosen))))
            .child(person_chip(format!("@{name}")))
            .child(dim_small(counted(*uses, one, &many)))
    };
    let sel = form.person_sel.as_ref().and_then(|sel| people.iter().position(|(name, _)| name == sel)).unwrap_or(0);
    let list = list("person-options", people.len(), sel, FORM_LINK_ROWS, scroll, follow, draw);
    field.child(list_box(list).text_size(px(13.)))
}

/// The related field: the entries checked, each a chip with ×, then the search box; while it has the
/// keys, the entries matching it drop down below, checked or not.
fn related_field(
    board: &Board,
    form: &Form,
    search: Stateful<Div>,
    (scroll, follow): (&ScrollHandle, bool),
    cx: &mut Context<BrainView>,
) -> Div {
    let src = form.src();
    let chips = form.links.iter().filter_map(|&other| Some((other, board.task(other)?))).map(|(other, task)| {
        div()
            .id(ElementId::Name(format!("linked {}/{}", other.src, other.id).into()))
            .flex()
            .items_center()
            .gap_1()
            .px_1p5()
            .rounded_sm()
            .bg(rgb(theme::SELECTED))
            .text_size(px(12.))
            .child(format!("{} {}", board.link_name(src, other), truncate(&task.title, 32)))
            .child(
                div()
                    .id(ElementId::Name(format!("unlink {}/{}", other.src, other.id).into()))
                    .cursor_pointer()
                    .text_color(rgb(theme::DIM))
                    .hover(|s| s.text_color(rgb(theme::TEXT)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.unlink_in_form(other))))
                    .child("×"),
            )
    });
    let open = form.field == Field::Links;
    let options = open.then(|| {
        let options = board.form_link_options(form);
        let draw = |index: usize| {
            let (key, other) = options[index];
            let checked = form.links.contains(&key);
            row(("link-option", index), format!("link option {index}"), index == form.related.sel, true)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.toggle_form_link(index))))
                .child(check(checked))
                .child(entry_pill(other))
                .child(div().min_w_0().truncate().child(format!("{} {}", board.link_name(src, key), other.title)))
        };
        let empty = options.is_empty();
        list_box(list("link-options", options.len(), form.related.sel, FORM_LINK_ROWS, scroll, follow, draw))
            .text_size(px(13.))
            .when(empty, |d| d.child(dim("Nothing matches.").px_2()))
    });
    div()
        .flex()
        .flex_col()
        .gap_1()
        .when(!form.links.is_empty(), |d| d.child(div().flex().flex_wrap().gap_1().children(chips)))
        .child(search)
        .children(options)
}
