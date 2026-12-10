use super::*;

/// The edges and corners of a window tiled as `tiling` that resize it, by their names.
fn free_edges(tiling: Tiling) -> Vec<&'static str> {
    EDGES.iter().filter(|&&(edge, ..)| free(edge, tiling)).map(|&(_, name, _)| name).collect()
}

#[test]
fn every_edge_and_corner_of_a_window_tiled_nowhere_resizes_it() {
    assert_eq!(
        free_edges(Tiling::default()),
        ["top", "bottom", "left", "right", "top-left", "top-right", "bottom-left", "bottom-right"]
    );
}

#[test]
fn neither_a_tiled_edge_nor_the_corners_on_it_resize_the_window() {
    let top = Tiling { top: true, ..Tiling::default() };
    assert_eq!(free_edges(top), ["bottom", "left", "right", "bottom-left", "bottom-right"]);
    let bottom = Tiling { bottom: true, ..Tiling::default() };
    assert_eq!(free_edges(bottom), ["top", "left", "right", "top-left", "top-right"]);
    let left = Tiling { left: true, ..Tiling::default() };
    assert_eq!(free_edges(left), ["top", "bottom", "right", "top-right", "bottom-right"]);
    let right = Tiling { right: true, ..Tiling::default() };
    assert_eq!(free_edges(right), ["top", "bottom", "left", "top-left", "bottom-left"]);
}

#[test]
fn nothing_resizes_a_window_tiled_on_every_side_as_a_maximized_one() {
    assert_eq!(free_edges(Tiling::tiled()), Vec::<&str>::new());
}

#[test]
fn the_app_decorates_the_window_only_where_the_window_system_leaves_it_to() {
    let chrome = |decorations| Chrome { decorations, controls: WindowControls::default(), maximized: false };
    assert_eq!(chrome(Decorations::Server).tiling(), None);
    let left = Tiling { left: true, ..Tiling::default() };
    assert_eq!(chrome(Decorations::Client { tiling: left }).tiling(), Some(left), "with its tiled edges");
}
