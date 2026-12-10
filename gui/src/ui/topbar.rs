//! The top of the window: tabs, the search box and the window's buttons; under them, the projects filter, with
//! today's tracked total (time is always tracked). Where the window system draws no title bar, the first row is the
//! window's ([`decorations`]).

use super::decorations::{self, Chrome, control};
use super::dropdown::{Dropdown, Row};
use super::markdown;
use super::pointer::TextBox;
use super::theme::{self, BORDER};
use super::widgets::{self, Kind, dim, dim_small, segment, segmented, small};
use super::{BrainView, Scrolls, action};
use crate::state::{Board, Layout, Mode, PersonRow, Picker, Scope, Tab, When};
use crate::text::event::KeyCode;
use gpui::{
    ClickEvent, Context, Div, ElementId, FontWeight, Image, ImageFormat, ScrollHandle, SharedString, Stateful, div,
    img, prelude::*, px, rgb,
};
use kanbrain_core::model::{Kind as EntryKind, counted, fmt_dur, now, worked};
use kanbrain_core::period::{Period, Unit};

/// The New button's longest label, whose width it keeps on every tab.
const NEW_LONGEST: &str = "+ New decision";

/// Width of the project dropdown.
const SCOPE_DROPDOWN_WIDTH: f32 = 300.;

/// Widest the project button and its chips get before the chips wrap to another line.
const SCOPE_ROW_MAX: f32 = 520.;

/// Narrowest the search box gets, as the window narrows, before the bar's buttons wrap to a second line.
const SEARCH_MIN: f32 = 160.;
/// Widest the search box gets: enough for a few words and tags.
const SEARCH_MAX: f32 = 260.;

/// Most lines the project card's description or role takes in the bar; the rest is cut with an ellipsis.
const CARD_LINES: usize = 3;

/// Side of the logo that starts the bar: the height of the tabs beside it.
const LOGO_SIZE: f32 = 28.;

/// The logo, in place of the app's name. One image for the whole run, since GPUI caches its render by the image's id.
static LOGO: std::sync::LazyLock<std::sync::Arc<Image>> = std::sync::LazyLock::new(|| {
    std::sync::Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../../../docs/images/logo.svg").to_vec()))
});

/// Tabs, search, new entry and the window's buttons; the projects filter, with the shown project's
/// card and today's total. The running tasks show only in Doing, which the columns have room for. `chrome` says
/// whether the first row is the window's title bar, and `moving` whether it's pressed (see
/// [`decorations::title_bar`]).
pub fn draw(
    board: &Board,
    scroll: &Scrolls,
    follow: bool,
    chrome: Chrome,
    moving: bool,
    cx: &mut Context<BrainView>,
) -> Div {
    div()
        .debug_selector(|| "top bar".into())
        .flex()
        .flex_col()
        .flex_none()
        .child(toolbar(board, scroll, follow, chrome, moving, cx))
        .child(scope_bar(board, scroll, follow, cx))
}

/// Which brains are shown: a button naming the scope (all, the central brain, a project, or one
/// repository of a project with several) that opens a dropdown with a search box, so it works with
/// many projects; for a project, what it's about, with buttons to describe it; and a button to add a
/// project; then today's total. While there are none, only that button, with what a project is, and the total.
fn scope_bar(board: &Board, scroll: &Scrolls, follow: bool, cx: &mut Context<BrainView>) -> Div {
    let add = action("add-project", "+ Add project", Kind::Ghost, KeyCode::Char('A'), cx)
        .debug_selector(|| "add-project-button".into());
    let bar = div()
        .debug_selector(|| "scope bar".into())
        .flex()
        .items_start()
        .gap_3()
        .px_3()
        .py_1p5()
        .border_b_1()
        .border_color(rgb(BORDER));
    if board.sources.len() < 2 {
        let hint = "No projects yet: add a code folder to keep its tasks, notes and decisions next to its code.";
        return bar
            .items_center()
            .child(add)
            .child(dim_small(hint).flex_1().min_w_0().truncate())
            .child(today(board, cx));
    }
    // What's picked, in the dropdown's order, each a chip whose × takes just it out (an empty pick is All).
    let chosen: Vec<(Scope, String)> = board.scopes().into_iter().filter(|(s, _)| board.scope.contains(s)).collect();
    let label = if chosen.is_empty() { "Project: All  ▾" } else { "Project  ▾" };
    let button = action("scope", label, Kind::Secondary, KeyCode::Char('P'), cx);
    let chips = chosen.into_iter().map(|(scope, name)| {
        let selector = format!("scope chip {name}");
        let x_selector = format!("unscope {name}");
        let x = div()
            .id(ElementId::Name(format!("unscope {name}").into()))
            .cursor_pointer()
            .opacity(0.7)
            .hover(|s| s.opacity(1.))
            .debug_selector(|| x_selector)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.toggle_scope(scope.clone()))))
            .tooltip(widgets::tooltip("Take it out of the pick"))
            .child("×");
        widgets::scope_chip(name).debug_selector(|| selector).child(x)
    });
    let row = div().flex().flex_wrap().items_center().gap_1p5().max_w(px(SCOPE_ROW_MAX)).child(button).children(chips);
    let picker = div().flex().flex_col().child(row).children(match &board.mode {
        Mode::Scopes(picker) => Some(scope_dropdown(board, picker, &scroll.dropdown, follow, cx)),
        _ => None,
    });
    bar.child(picker)
        .child(project_card(board, cx).unwrap_or_else(div).flex_1().min_w_0().pt_1())
        .children(board.project_src().map(|_| {
            // Named for what it's mostly opened for, and drawn as a button: as "Project info", without a border,
            // it read as a label, and nothing said the project is managed there.
            action("manage-project", "Manage project", Kind::Secondary, KeyCode::Char('I'), cx)
                .debug_selector(|| "manage-project-button".into())
        }))
        .child(add)
        .child(today(board, cx))
}

/// The dropdown under the project button: every scope matching its search, a project's repositories
/// indented under it, those shown checked (All with none picked).
fn scope_dropdown(
    board: &Board,
    picker: &Picker,
    scroll: &ScrollHandle,
    follow: bool,
    cx: &mut Context<BrainView>,
) -> impl IntoElement {
    let rows = board
        .scope_candidates(picker)
        .into_iter()
        .map(|(scope, name)| Row {
            checked: board.scope_checked(&scope),
            nested: matches!(scope, Scope::Repo(_)),
            content: div().truncate().child(name).into_any_element(),
        })
        .collect();
    Dropdown {
        name: "project",
        picker,
        search: TextBox::ScopeSearch,
        rows,
        choose: Board::choose_scope,
        width: SCOPE_DROPDOWN_WIDTH,
    }
    .draw(scroll, follow, cx)
}

/// The shown project's description, shared by its repositories, and the shown repository's role, each as plain text
/// clamped to [`CARD_LINES`] lines and ended with an ellipsis when cut (all of it is in Manage project, and in a
/// tooltip), with an Edit button.
fn project_card(board: &Board, cx: &mut Context<BrainView>) -> Option<Div> {
    let src = board.project_src()?;
    let project = board.brain(src).project.as_ref()?;
    // The chip already names what is shown alone: a project's line goes without its name, and a repository's without its.
    let alone_repo = matches!(board.shown_alone(), Some(Scope::Repo(_)));
    let card = div().flex().flex_col().gap_1().child(card_line(
        alone_repo.then(|| project.name.clone()),
        format!("card project {src}"),
        &project.description,
        action("edit-project", "Edit", Kind::Ghost, KeyCode::Char('E'), cx),
    ));
    let repo = alone_repo.then(|| {
        let edit = action("edit-repo-notes", "Edit", Kind::Ghost, KeyCode::Char('N'), cx);
        card_line(None, format!("card repo {src}"), &project.notes, edit)
    });
    Some(card.children(repo))
}

/// One line of the card: its `label` if the chip doesn't already say it, the `text` without its markdown, cut to [`CARD_LINES`] lines with an ellipsis,
/// whole in a tooltip, and the Edit `button`.
fn card_line(label: Option<String>, id: String, text: &str, button: Stateful<Div>) -> Div {
    let selector = id.clone();
    let named = id.clone();
    let said = if text.is_empty() {
        dim("Not described yet.").id(SharedString::from(id))
    } else {
        let lines = text.lines().filter(|l| !l.trim().is_empty());
        let shown = lines.map(markdown::plain).collect::<Vec<_>>().join("\n");
        dim(shown)
            .id(SharedString::from(id))
            .debug_selector(move || format!("text {selector}"))
            .line_clamp(CARD_LINES)
            .text_ellipsis()
            .tooltip(widgets::tooltip(text.trim().to_string()))
    };
    div()
        .flex()
        .items_start()
        .gap_2()
        .text_size(px(12.))
        .children(label.map(|label| {
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .debug_selector(move || format!("name {named}"))
                .child(label)
        }))
        .child(said.flex_1().min_w_0())
        .child(small(button))
}

/// The tabs with their counts, the search box, and New / Reload / Shortcuts; as the window's title bar, which
/// `chrome` says it is when the window system draws none, the window's buttons after them.
fn toolbar(
    board: &Board,
    scroll: &Scrolls,
    follow: bool,
    chrome: Chrome,
    moving: bool,
    cx: &mut Context<BrainView>,
) -> Div {
    let title = chrome.tiling().is_some();
    let showing = board.showing();
    let count = |kind: EntryKind| showing.kinds[kind.position()];
    let active = showing.active;
    let tabs: Vec<_> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(index, &tab)| {
            let label = match tab {
                Tab::Board => format!("Board  {active}"),
                Tab::Notes => format!("Notes  {}", count(EntryKind::Note)),
                Tab::Decisions => format!("Decisions  {}", count(EntryKind::Decision)),
                Tab::Report | Tab::Calendar => tab.label().to_string(),
            };
            segment(("tab", index), label, board.tab == tab)
                .tooltip(widgets::tooltip(format!("Shortcut: {}", index + 1)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.switch_tab(tab))))
        })
        .collect();
    let searching = matches!(board.mode, Mode::Search);
    // It gives up width first, down to SEARCH_MIN, so a narrower window keeps the bar on one line.
    let search = widgets::text_field(TextBox::Search, &board.search, searching, "Search, #tag, @person", cx)
        .flex_1()
        .min_w(px(SEARCH_MIN))
        .max_w(px(SEARCH_MAX));
    let filtered = !board.search.is_empty();
    let clear = filtered.then(|| control(small(action("clear-search", "Clear", Kind::Ghost, KeyCode::Esc, cx)), title));
    let new_label = match board.tab {
        Tab::Notes => "+ New note",
        Tab::Decisions => "+ New decision",
        Tab::Board | Tab::Report | Tab::Calendar => "+ New task",
    };
    let bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(rgb(BORDER))
        .bg(rgb(theme::SURFACE))
        .child(img(LOGO.clone()).size(px(LOGO_SIZE)).flex_none().mr_2().debug_selector(|| "logo".into()))
        .child(control(segmented(tabs), title))
        .child(control(layout_switch(board, cx), title))
        // Text and tag filter every tab, like the project filter under them.
        .child(control(search, title))
        .child(control(tag_filter(board, scroll, follow, cx), title))
        .child(control(people_filter(board, scroll, follow, cx), title))
        .children(clear)
        // One group, pushed right: in a window too narrow for the bar it wraps whole, still on the right, the
        // window's buttons last.
        .child(control(
            div()
                .flex()
                .items_center()
                .gap_2()
                .ml_auto()
                .children(waiting_button(board, cx))
                // As wide on every tab as its longest label, held by that label unseen under the shown one, so the
                // bar wraps alike as tabs change, in whatever font.
                .child(
                    action("new", "", Kind::Primary, KeyCode::Char('n'), cx).child(
                        div()
                            .relative()
                            .child(div().invisible().child(NEW_LONGEST))
                            .child(div().absolute().inset_0().flex().justify_center().child(new_label)),
                    ),
                )
                .child(action("reload", "Reload", Kind::Ghost, KeyCode::Char('R'), cx))
                .child(action("commands", "Commands", Kind::Ghost, KeyCode::Char('?'), cx))
                .children(title.then(|| decorations::buttons(chrome))),
            title,
        ));
    if title { decorations::title_bar(bar, chrome, moving, cx) } else { bar }
}

/// How many tasks wait for the user's answer, when any do; each click opens the next one.
fn waiting_button(board: &Board, cx: &mut Context<BrainView>) -> Option<Stateful<Div>> {
    let waiting = board.waiting().len();
    let label = format!("{waiting} waiting for you");
    (waiting > 0).then(|| {
        let tip = match board.shortcut(When::Waiting) {
            Some(key) => format!("Tasks an agent asked you about · Shortcut: {key}"),
            None => "Tasks an agent asked you about".to_string(),
        };
        widgets::button("waiting", label, Kind::Secondary)
            .tooltip(widgets::tooltip(tip))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.act(cx, Board::next_waiting)))
    })
}

/// Kanban or List, for the board tab. Its room is kept, empty, on the others, so the bar wraps the same on every tab
/// rather than jumping as they're switched.
fn layout_switch(board: &Board, cx: &mut Context<BrainView>) -> Div {
    let shown = board.tab == Tab::Board;
    let segments = [(Layout::Kanban, "Kanban"), (Layout::List, "List")].map(|(layout, label)| {
        let segment = segment(("layout", layout as usize), label, board.layout == layout);
        if shown {
            segment
                .tooltip(widgets::tooltip("Shortcut: v"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.act(cx, |b| b.layout = layout)))
        } else {
            segment
        }
    });
    segmented(segments).when(!shown, Styled::invisible)
}

/// Today's tracked total and, while a task of yours runs, Park & quit, which leaves agents' tasks running: the running
/// tasks themselves show in Doing.
fn today(board: &Board, cx: &mut Context<BrainView>) -> Div {
    let (from, to) = Period::current(Unit::Day).bounds();
    // By the clock: tasks that ran at once (yours beside an agent's) count that time once.
    let today = worked(board.sources.iter().flat_map(|s| &s.brain().tasks), from, to, now());
    let mine = board.any_mine_running();
    // As tall as the row's buttons, so it lines up with them in a row aligned to its top.
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(30.))
        .pl_3()
        .border_l_1()
        .border_color(rgb(BORDER))
        .child(dim(format!("Today {}", fmt_dur(today))).debug_selector(|| "today total".into()))
        .children(mine.then(|| small(action("park-quit", "Park & quit", Kind::Ghost, KeyCode::Char('Q'), cx))))
}

/// Width of the tag filters' dropdown.
const TAG_DROPDOWN_WIDTH: f32 = 260.;

/// The tag dropdown of every tab (`#`): "Tags", with the chips of the `#tags` in the search box in
/// the color they have on the board. Picking a tag adds it to the search box (or takes it out), which
/// holds every filter.
fn tag_filter(board: &Board, scroll: &Scrolls, follow: bool, cx: &mut Context<BrainView>) -> Div {
    let chosen = board.search_tags();
    let button = action("filter", "Tags", Kind::Secondary, KeyCode::Char('#'), cx)
        .debug_selector(|| "tag-filter".into())
        .gap_1p5()
        .children(chosen.iter().map(|tag| widgets::labeled_chip(board, tag, format!("#{tag}"))))
        .child("▾");
    let open = match &board.mode {
        Mode::Tags(picker) => Some(picker),
        _ => None,
    };
    div().flex().flex_col().child(button).children(open.map(|picker| {
        let rows = board
            .tag_candidates(picker)
            .into_iter()
            .map(|candidate| Row {
                checked: candidate.as_ref().map_or(chosen.is_empty(), |t| chosen.contains(t)),
                nested: false,
                content: match &candidate {
                    Some(t) => div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(widgets::labeled_chip(board, t, format!("#{t}")))
                        .child(widgets::dim_small(uses(board.tag_uses(t))))
                        .into_any_element(),
                    None => div().child("All tags").into_any_element(),
                },
            })
            .collect();
        Dropdown {
            name: "tag",
            picker,
            search: TextBox::TagSearch,
            rows,
            choose: Board::choose_tag,
            width: TAG_DROPDOWN_WIDTH,
        }
        .draw(&scroll.dropdown, follow, cx)
    }))
}

/// The people dropdown of every tab (`@`), next to the tags': "People", with the chips of the `@names` in the search
/// box. Picking a person adds `@name` to the search box (or takes it out), as tags do. Always drawn: it also holds
/// "Profile…", "Users…" and "New user…", which a board nobody is assigned on still needs.
fn people_filter(board: &Board, scroll: &Scrolls, follow: bool, cx: &mut Context<BrainView>) -> Div {
    let chosen = board.search_people();
    let open = match &board.mode {
        Mode::People(picker) => Some(picker),
        _ => None,
    };
    let button = action("people-filter", "People", Kind::Secondary, KeyCode::Char('@'), cx)
        .debug_selector(|| "people-filter".into())
        .gap_1p5()
        .children(chosen.iter().map(|name| widgets::person_chip(format!("@{name}"))))
        .child("▾");
    div().flex().flex_col().child(button).children(open.map(|picker| {
        let rows = board
            .people_candidates(picker)
            .into_iter()
            .map(|candidate| Row {
                checked: candidate.as_ref().map_or(chosen.is_empty(), |n| chosen.contains(&n.to_lowercase())),
                nested: false,
                content: match &candidate {
                    Some(name) => div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(widgets::person_chip(format!("@{name}")))
                        .child(widgets::dim_small(person_uses(board.person_uses(name))))
                        .into_any_element(),
                    None => div().child("Everyone").into_any_element(),
                },
            })
            .chain(board.person_rows(picker).into_iter().map(|row| {
                Row {
                    checked: false,
                    nested: false,
                    content: match row {
                        PersonRow::Mine(name) => div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child("Mine")
                            .child(widgets::person_chip(format!("@{name}")))
                            .into_any_element(),
                        PersonRow::Profile => div().child("Profile…").into_any_element(),
                        PersonRow::NewUser => div().child("New user…").into_any_element(),
                        PersonRow::Users => div().child("Users…").into_any_element(),
                    },
                }
            }))
            .collect();
        Dropdown {
            name: "assignee",
            picker,
            search: TextBox::PeopleSearch,
            rows,
            choose: Board::choose_person,
            width: TAG_DROPDOWN_WIDTH,
        }
        .draw(&scroll.dropdown, follow, cx)
    }))
}

/// Where a person is assigned, or that nothing is yet (a user just made).
pub(super) fn person_uses(counts: [usize; kanbrain_core::model::Kind::ALL.len()]) -> String {
    if counts.iter().all(|&n| n == 0) { "nothing assigned yet".to_string() } else { uses(counts) }
}

/// Where a tag is used: `2 tasks · 1 note`, so one that isn't on any card can be found.
pub(super) fn uses(counts: [usize; kanbrain_core::model::Kind::ALL.len()]) -> String {
    counts
        .iter()
        .zip(kanbrain_core::model::Kind::ALL)
        .filter(|(n, _)| **n > 0)
        .map(|(&n, kind)| counted(n, kind.as_str(), &format!("{}s", kind.as_str())))
        .collect::<Vec<_>>()
        .join(" · ")
}
