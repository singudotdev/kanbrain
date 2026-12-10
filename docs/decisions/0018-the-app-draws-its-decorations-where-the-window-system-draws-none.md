# 18. The app draws its decorations where the window system draws none

Date: 2026-12-10. Status: accepted.

## Context

On Wayland a window's title bar and borders are drawn by the compositor only when it implements
[`xdg-decoration`](https://wayland.app/protocols/xdg-decoration-unstable-v1) and agrees to; otherwise the client
draws them. Weston, which WSLg runs (its globals list no `zxdg_decoration_manager_v1`), and GNOME's Mutter draw none.
GPUI from Zed 1.29.2 asks for the compositor's decorations, the default the app kept, and with no
`xdg-decoration` it falls back to the client's
([`WaylandWindow::request_decorations`](https://github.com/zed-industries/zed/blob/v1.29.2/crates/gpui_linux/src/linux/wayland/window.rs)),
which `Window::window_decorations` then says as `Decorations::Client`. The app drew nothing in their place, so its
window opened with no title bar and no border: it couldn't be moved, resized, maximized or closed but by the keyboard
or the desktop's own shortcuts. On X11 the window manager frames it, and KDE's compositor decorates it.

Zed, on the same GPUI, draws its own when the window system says so: `workspace::client_side_decorations` (a
transparent margin with a shadow, whose edges resize the window) and `platform_title_bar` (a press that moves the
window on the pointer's first move, a double-click that zooms it, a right click for the window system's menu, and
buttons for what `Window::window_controls` says the window system can do).

## Decision

- The app reads `Window::window_decorations`, `window_controls` and `is_maximized` every frame (`decorations::chrome`)
  and draws nothing new while the window system decorates the window: X11, KDE's Wayland, Windows and macOS are as
  they were.
- Where it says `Decorations::Client`, the top bar is the title bar: a press on its own background (or the logo) moves
  the window on the pointer's first move with the button down, as Zed's does, so a press let go is no move and two make
  a double-click, which maximizes or restores it; a right click opens the window system's menu. The bar's controls
  take their own presses (`block_mouse_except_scroll`): a press on a tab, the search box or a button never moves the
  window, nor does a drag that selects text in the search box.
- Buttons end the top bar: minimize and maximize (restore once maximized), each only where `window_controls` says the
  window system can, and close, which removes the window as the window system's own close does (the app then quits,
  as ever). They're drawn in the theme's colors, close red under the pointer.
- The window's edges and corners resize it: 6 px strips along the edges and 12 px squares at the corners, inside the
  window, over everything drawn there (the window's padding and the bars' backgrounds), with the pointer each takes.
  Not in a transparent margin around the window as Zed's: the window stays opaque and square, with nothing for the
  compositor to blend, and the app lays out as it did. An edge tiled against the screen or another window doesn't
  resize, nor a corner on one, and a maximized window (tiled everywhere) has none.
- A 1 px line in the borders' color outlines a window tiled nowhere, drawn over its edge so nothing moves inside it.
- What the app asks the window system for goes through `decorations::ask`: GPUI's test window has no window system
  (it panics on a move, a zoom, a minimize or the menu). In tests `ask` takes note of what's asked, and
  `decorations::pretend` makes the test window say what Weston would; the window tests drive the title bar, its
  buttons and the edges with them.

## Consequences

- On WSLg and GNOME the window moves, resizes, maximizes, minimizes and closes with the mouse, as any other.
- While a dialog is open, its dimmed backdrop covers the top bar, as on every system: the window resizes by its edges
  but doesn't move until the dialog closes.
- In a window narrow enough for the top bar to wrap, the window buttons wrap with New, Reload and Commands, staying on
  the right.
- The `ask` built for the app is never compiled into a test, so its mutant is excluded in `.cargo/mutants.toml`, as
  the remembered folder's is.
