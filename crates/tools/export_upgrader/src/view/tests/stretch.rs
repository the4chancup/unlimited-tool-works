//! The view in a window larger than the default: the log and the Files look's maps span it, and
//! everything else keeps the size it has in the default window, centred across the pane.

use egui::accesskit::Node;
use pes_version::PesVersion;
use studio_core::shell::DEFAULT_PANE_WIDTH;

use super::exports_drop::outline;
use super::{Window, all, clean_old_export, draw_empty, game_save, open, read_to_end};
use crate::view::Look;

/// How much wider and taller the larger window is.
const EXTRA: egui::Vec2 = egui::vec2(640.0, 229.0);

/// What everything but the log and the maps moves by: half the extra width.
const SHIFT: f32 = EXTRA.x / 2.0;

/// The bounds of the leftmost widget reading `text`.
fn place(nodes: &[Node], text: &str) -> egui::Rect {
    let found = all(nodes, text);
    let node = found
        .first()
        .unwrap_or_else(|| panic!("no widget reads {text:?}"));
    let bounds = node.bounds().expect("a drawn node has bounds");
    egui::Rect::from_min_max(
        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
    )
}

/// One export read, shown in `look`: the frame in the default window, then the one in the larger
/// window, which `Window` keeps the shapes of, drawn while files are dragged over both.
fn drawn(test: &str, look: Look) -> (Window, [Vec<Node>; 2]) {
    let mut w = open(test, PesVersion::Pes21);
    w.tool.look = Some(look);
    clean_old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    w.window.hovered = vec![egui::HoveredFile::default()];
    draw_empty(&mut w);
    let default = draw_empty(&mut w);
    w.window.screen += EXTRA;
    draw_empty(&mut w);
    let larger = draw_empty(&mut w);
    (w, [default, larger])
}

/// Asserts what both looks have in common: the arguments and the toolbar centred at their own
/// size, the log across the window.
fn assert_bars(default: &[Node], larger: &[Node]) {
    for (text, moved) in [
        ("Save", egui::vec2(SHIFT, 0.0)),
        ("Browse…", egui::vec2(SHIFT, 0.0)),
        ("Grid", egui::vec2(SHIFT, 0.0)),
        ("Upgrade", egui::vec2(SHIFT, EXTRA.y)),
        ("All", egui::vec2(0.0, EXTRA.y)),
        ("1 line", EXTRA),
    ] {
        let expected = place(default, text).translate(moved);
        assert_eq!(place(larger, text), expected, "{text}");
    }
}

/// The edges the drop's outline has inside an area spanning `left` to `right`: 4 points in, and
/// half a point more, as `dashed_rect` draws.
fn outline_in(left: f32, right: f32) -> [f32; 2] {
    [left + 4.5, right - 4.5]
}

#[test]
fn a_larger_window_keeps_the_grid_look_at_its_size_centred() {
    let (w, [default, larger]) = drawn("stretch_grid", Look::Grid);
    assert_bars(&default, &larger);
    for text in ["Legend", "/co/", "K1"] {
        let expected = place(&default, text).translate(egui::vec2(SHIFT, 0.0));
        assert_eq!(place(&larger, text), expected, "{text}");
    }
    let edge = outline(&w).expect("files are dragged over the window");
    assert_eq!(
        [edge.left(), edge.right()],
        outline_in(SHIFT, SHIFT + DEFAULT_PANE_WIDTH)
    );
}

#[test]
fn a_larger_window_widens_the_files_look_s_two_columns_alike() {
    let (w, [default, larger]) = drawn("stretch_files", Look::Files);
    assert_bars(&default, &larger);
    let legend = "boots and gloves";
    let expected = place(&default, legend).translate(egui::vec2(SHIFT, 0.0));
    assert_eq!(place(&larger, legend), expected, "the maps' legend");

    // The old side stays at the window's left edge and the upgraded one at its right, each
    // taking 38 hundredths of the extra width.
    let grown = 0.38 * EXTRA.x;
    let map = &w.tool.reads.maps()[0];
    let first = [&map.old, &map.upgraded].map(|side| side[0].text.as_str());
    let boxes = [&default, &larger].map(|nodes| {
        // A text on both sides is the old one's at the left, the upgraded one's at the right.
        let (old, upgraded) = (all(nodes, first[0]), all(nodes, first[1]));
        [old.first(), upgraded.last()].map(|shown| {
            let bounds = shown.and_then(|node| node.bounds()).expect("drawn");
            [bounds.x0 as f32, bounds.x1 as f32]
        })
    });
    let [[old, upgraded], [old_after, upgraded_after]] = boxes;
    for (edge, before, after, moved) in [
        ("old left", old[0], old_after[0], 0.0),
        ("old right", old[1], old_after[1], grown),
        (
            "upgraded left",
            upgraded[0],
            upgraded_after[0],
            EXTRA.x - grown,
        ),
        ("upgraded right", upgraded[1], upgraded_after[1], EXTRA.x),
    ] {
        assert!((after - before - moved).abs() <= 0.5, "{edge}: {boxes:?}");
    }
    let edge = outline(&w).expect("files are dragged over the window");
    assert_eq!(
        [edge.left(), edge.right()],
        outline_in(0.0, DEFAULT_PANE_WIDTH + EXTRA.x)
    );
}
