//! The window's decorations where the window system leaves them to the app, as Weston (on WSL too) and GNOME do on
//! Wayland: the top bar is the title bar, which moves the window when dragged, maximizes or restores it when
//! double-clicked and opens the window system's menu when right-clicked, ended by buttons that minimize, maximize and
//! close it; the window's edges and corners resize it, and a line borders it. Where the window system decorates the
//! window (X11, KDE's Wayland, Windows, macOS) none of it is drawn. See
//! `docs/decisions/0018-the-app-draws-its-decorations-where-the-window-system-draws-none.md`.

use super::BrainView;
use super::theme::{self, BORDER, TEXT};
use super::widgets;
use gpui::{
    Context, CursorStyle, Decorations, Div, InteractiveElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ResizeEdge, Stateful, Tiling, Window, WindowControls, canvas, div, prelude::*, px,
    rgb,
};

/// How far in from the window's edge a press resizes it, rather than reaching what's drawn there.
const EDGE: Pixels = px(6.);

/// The side of the square at each corner where a press resizes the window both ways. As wide as the window's padding,
/// so it covers nothing drawn but the bars' backgrounds.
const CORNER: Pixels = px(12.);

/// Side of the window buttons, about the height of the top bar's own.
const BUTTON: Pixels = px(28.);

/// Side of the icons drawn in the window buttons.
const ICON: Pixels = px(10.);

/// Side of each of the two windows in Restore's icon, one up and right of the other within [`ICON`].
const RESTORED: Pixels = px(8.);

/// The edges and corners that resize the window, each with its name (for the window tests) and the pointer over it.
const EDGES: [(ResizeEdge, &str, CursorStyle); 8] = [
    (ResizeEdge::Top, "top", CursorStyle::ResizeUpDown),
    (ResizeEdge::Bottom, "bottom", CursorStyle::ResizeUpDown),
    (ResizeEdge::Left, "left", CursorStyle::ResizeLeftRight),
    (ResizeEdge::Right, "right", CursorStyle::ResizeLeftRight),
    (ResizeEdge::TopLeft, "top-left", CursorStyle::ResizeUpLeftDownRight),
    (ResizeEdge::TopRight, "top-right", CursorStyle::ResizeUpRightDownLeft),
    (ResizeEdge::BottomLeft, "bottom-left", CursorStyle::ResizeUpRightDownLeft),
    (ResizeEdge::BottomRight, "bottom-right", CursorStyle::ResizeUpLeftDownRight),
];

/// What the window system says of the window, read every frame: whether it decorates it, and, when it leaves that to
/// the app, what the app's decorations offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chrome {
    /// Who decorates the window; with the app, which of its edges are tiled (against the screen's or another
    /// window's), which don't resize it.
    pub decorations: Decorations,
    /// What the window system can do with the window: maximize, minimize, show its menu.
    pub controls: WindowControls,
    /// Whether the window is maximized: the maximize button restores it then.
    pub maximized: bool,
}

impl Chrome {
    /// The window's tiled edges when the app decorates it; none when the window system does.
    pub fn tiling(self) -> Option<Tiling> {
        match self.decorations {
            Decorations::Client { tiling } => Some(tiling),
            Decorations::Server => None,
        }
    }
}

/// What the window system says of `window` now; in tests, what `pretend` made it say, if anything.
pub fn chrome(window: &Window) -> Chrome {
    #[cfg(test)]
    if let Some(pretended) = PRETENDED.get() {
        return pretended;
    }
    Chrome {
        decorations: window.window_decorations(),
        controls: window.window_controls(),
        maximized: window.is_maximized(),
    }
}

/// What the app asks the window system to do with the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// Move it with the pointer, until the button that pressed it comes up.
    Move,
    /// Resize it from that edge or corner with the pointer, until the button comes up.
    Resize(ResizeEdge),
    /// Minimize it.
    Minimize,
    /// Maximize it, or restore it once it is.
    Zoom,
    /// Open the window system's menu for it, at that point of the window.
    Menu(Point<Pixels>),
}

/// Asks the window system for `ask`. Compiled out of the tests, whose window has no window system to ask: GPUI's
/// test window panics on a move, a zoom, a minimize or the menu, and takes a resize as nothing.
#[cfg(not(test))]
fn ask(window: &Window, ask: Ask) {
    match ask {
        Ask::Move => window.start_window_move(),
        Ask::Resize(edge) => window.start_window_resize(edge),
        Ask::Minimize => window.minimize_window(),
        Ask::Zoom => window.zoom_window(),
        Ask::Menu(at) => window.show_window_menu(at),
    }
}

#[cfg(test)]
thread_local! {
    /// What the app asked the window system in this test (this thread), in order.
    static ASKED: std::cell::RefCell<Vec<Ask>> = const { std::cell::RefCell::new(Vec::new()) };
    /// What the window system says in this test (this thread), in place of what the test window says.
    static PRETENDED: std::cell::Cell<Option<Chrome>> = const { std::cell::Cell::new(None) };
}

/// In tests, takes note of `ask`, for [`asked`].
#[cfg(test)]
fn ask(_: &Window, ask: Ask) {
    ASKED.with_borrow_mut(|asked| asked.push(ask));
}

/// What the app asked the window system in this test since the last call, in order.
#[cfg(test)]
pub fn asked() -> Vec<Ask> {
    ASKED.take()
}

/// Makes [`chrome`] say `chrome` in this test (this thread), whatever the test window says.
#[cfg(test)]
pub fn pretend(chrome: Chrome) {
    PRETENDED.set(Some(chrome));
}

/// `root`, the whole window, with what the app draws where the window system draws nothing, over everything: a line
/// around it while none of its edges is tiled, and, at its edges and corners that aren't, what resizes it.
pub fn frame(root: Div, chrome: Chrome) -> Div {
    let Some(tiling) = chrome.tiling() else { return root };
    // Drawn over the window's edge rather than as its border, which would lay the rest out inside it: the edges that
    // resize it then reach its last pixel.
    let line = div().debug_selector(|| "window line".into()).absolute().inset_0().border_1().border_color(rgb(BORDER));
    root.when(!tiling.is_tiled(), |root| root.child(line)).children(
        EDGES
            .into_iter()
            .filter(|&(edge, ..)| free(edge, tiling))
            .map(|(edge, name, cursor)| resizer(edge, name, cursor)),
    )
}

/// Whether `edge` of a window tiled as `tiling` resizes it: an edge tiled against something doesn't move, nor does a
/// corner on one.
fn free(edge: ResizeEdge, tiling: Tiling) -> bool {
    match edge {
        ResizeEdge::Top => !tiling.top,
        ResizeEdge::Bottom => !tiling.bottom,
        ResizeEdge::Left => !tiling.left,
        ResizeEdge::Right => !tiling.right,
        ResizeEdge::TopLeft => !(tiling.top || tiling.left),
        ResizeEdge::TopRight => !(tiling.top || tiling.right),
        ResizeEdge::BottomLeft => !(tiling.bottom || tiling.left),
        ResizeEdge::BottomRight => !(tiling.bottom || tiling.right),
    }
}

/// The strip along `edge`, or the square at that corner, where a press resizes the window: over what's drawn there,
/// the top bar too, which it keeps from moving the window instead.
fn resizer(edge: ResizeEdge, name: &'static str, cursor: CursorStyle) -> Div {
    let strip = div().debug_selector(move || format!("resize {name}")).absolute().cursor(cursor).on_mouse_down(
        MouseButton::Left,
        move |_, window, cx| {
            ask(window, Ask::Resize(edge));
            cx.stop_propagation();
        },
    );
    match edge {
        ResizeEdge::Top => strip.top_0().left(CORNER).right(CORNER).h(EDGE),
        ResizeEdge::Bottom => strip.bottom_0().left(CORNER).right(CORNER).h(EDGE),
        ResizeEdge::Left => strip.left_0().top(CORNER).bottom(CORNER).w(EDGE),
        ResizeEdge::Right => strip.right_0().top(CORNER).bottom(CORNER).w(EDGE),
        ResizeEdge::TopLeft => strip.top_0().left_0().size(CORNER),
        ResizeEdge::TopRight => strip.top_0().right_0().size(CORNER),
        ResizeEdge::BottomLeft => strip.bottom_0().left_0().size(CORNER),
        ResizeEdge::BottomRight => strip.bottom_0().right_0().size(CORNER),
    }
}

/// `control`, one of the top bar's, taking its own presses while the top bar is the title bar (`title`): a press on
/// it then never moves the window, whatever it does with the press.
pub fn control<E: InteractiveElement>(control: E, title: bool) -> E {
    if title { control.block_mouse_except_scroll() } else { control }
}

/// `bar`, the top bar, as the window's title bar: dragged, it moves the window; double-clicked, it maximizes or
/// restores it; right-clicked, it opens the window system's menu (each as far as the window system can). `moving`
/// says it's pressed, the window to move on the pointer's first move.
pub fn title_bar(bar: Div, chrome: Chrome, moving: bool, cx: &mut Context<BrainView>) -> Div {
    let press = cx.listener(move |this, event: &MouseDownEvent, window, cx| {
        let double = event.click_count == 2;
        // Moved on the pointer's first move rather than now: the window system takes the pointer while it moves the
        // window, so the press would never end as a click, nor become a double-click.
        this.moving = !double;
        if double && chrome.controls.maximize {
            ask(window, Ask::Zoom);
        }
        cx.notify();
    });
    bar.debug_selector(|| "title bar".into())
        .on_mouse_down(MouseButton::Left, press)
        .when(chrome.controls.window_menu, |bar| {
            bar.on_mouse_down(MouseButton::Right, |event, window, _| ask(window, Ask::Menu(event.position)))
        })
        .when(moving, |bar| bar.child(follow_press(cx)))
}

/// Window-wide listeners while the title bar is pressed, so they see the pointer anywhere: its first move with the
/// button still down moves the window, and the button let go first leaves the window where it is.
fn follow_press(cx: &mut Context<BrainView>) -> impl IntoElement {
    let view = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, (), window, _| {
            let moved = view.clone();
            // Whichever phase comes first takes the press, once.
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
                _ = moved.update(cx, |this, cx| {
                    if std::mem::take(&mut this.moving) {
                        // Without the button, it came up where the window couldn't see it.
                        if event.dragging() {
                            ask(window, Ask::Move);
                        }
                        cx.notify();
                    }
                });
            });
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                _ = view.update(cx, |this, cx| {
                    if std::mem::take(&mut this.moving) {
                        cx.notify();
                    }
                });
            });
        },
    )
}

/// The buttons that end the title bar: minimize, and maximize (restore once maximized), where the window system can;
/// and close, which closes the window as the window system's own close does.
pub fn buttons(chrome: Chrome) -> Div {
    let controls = chrome.controls;
    let zoom = if chrome.maximized {
        button("window-restore", "Restore", restore_icon(), theme::HOVER)
    } else {
        button("window-maximize", "Maximize", div().size(ICON).border_1().border_color(rgb(TEXT)), theme::HOVER)
    };
    // Red under the pointer, as the window systems' own close button.
    let close = button("window-close", "Close", div().text_size(px(13.)).child("✕"), theme::RED)
        .on_click(|_, window, _| window.remove_window());
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_1()
        .pl_2()
        .border_l_1()
        .border_color(rgb(BORDER))
        .children(controls.minimize.then(|| {
            button("window-minimize", "Minimize", div().w(ICON).h(px(1.)).bg(rgb(TEXT)), theme::HOVER)
                .on_click(|_, window, _| ask(window, Ask::Minimize))
        }))
        .children(controls.maximize.then(|| zoom.on_click(|_, window, _| ask(window, Ask::Zoom))))
        .child(close)
}

/// A window button named `tip` in its tooltip, showing `icon` on `hover` under the pointer; the caller adds what it
/// does.
fn button(id: &'static str, tip: &'static str, icon: impl IntoElement, hover: u32) -> Stateful<Div> {
    div()
        .id(id)
        // `button ID`, as the other buttons, for the window tests; nothing outside them.
        .debug_selector(move || format!("button {id}"))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(BUTTON)
        .rounded_md()
        .text_color(rgb(TEXT))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(hover)))
        .active(|s| s.opacity(0.85))
        .tooltip(widgets::tooltip(tip))
        .child(icon)
}

/// Restore's icon: a window in front of another, as the window systems draw it.
fn restore_icon() -> Div {
    div()
        .relative()
        .size(ICON)
        .child(div().absolute().top_0().right_0().size(RESTORED).border_t_1().border_r_1().border_color(rgb(TEXT)))
        .child(div().absolute().bottom_0().left_0().size(RESTORED).border_1().border_color(rgb(TEXT)))
}

#[cfg(test)]
#[path = "../../tests/decorations.rs"]
mod tests;
