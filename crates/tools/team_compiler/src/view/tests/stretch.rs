//! The view in a window larger than the default: the log spans it, the grid shows more rows, and
//! everything else keeps the size it has in the default window, centred across the pane.

use super::exports_drop::outline;
use super::toolbar::listed_rows;
use super::*;

/// How much wider and taller the larger window is.
const EXTRA: egui::Vec2 = egui::vec2(640.0, 229.0);

/// The bounds of the first widget reading `text`.
fn place(nodes: &[accesskit::Node], text: &str) -> egui::Rect {
    nodes
        .iter()
        .find(|node| node.value() == Some(text) || node.label() == Some(text))
        .and_then(node_rect)
        .unwrap_or_else(|| panic!("no widget reads {text:?}"))
}

#[test]
fn a_larger_window_widens_the_log_alone_and_shows_more_rows() {
    let rows = listed_rows(60);
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    // The rows would collapse the log at their first frame.
    detail.log_start_decided = true;
    let mut window = Headless::new();
    window.hovered = vec![egui::HoveredFile::default()];
    let mut draw = |window: &mut Headless| {
        let mut nodes = Vec::new();
        for _ in 0..3 {
            nodes = window
                .frame(Vec::new(), |ui| {
                    show(
                        ui,
                        &ctx,
                        &log,
                        &mut panel,
                        &rows,
                        Checking::NoRow,
                        &mut detail,
                    )
                })
                .1;
        }
        nodes
    };
    let default = draw(&mut window);
    window.screen += EXTRA;
    let larger = draw(&mut window);

    let first = &rows[0].label.text;
    for (text, moved) in [
        ("Legend", egui::vec2(EXTRA.x / 2.0, 0.0)),
        ("Status", egui::vec2(EXTRA.x / 2.0, 0.0)),
        ("Sort", egui::vec2(EXTRA.x / 2.0, 0.0)),
        (first, egui::vec2(EXTRA.x / 2.0, 0.0)),
        ("60 exports", egui::vec2(EXTRA.x / 2.0, EXTRA.y)),
        ("Compile", egui::vec2(EXTRA.x / 2.0, EXTRA.y)),
        ("All", egui::vec2(0.0, EXTRA.y)),
        ("0 lines", EXTRA),
    ] {
        let expected = place(&default, text).translate(moved);
        assert_eq!(place(&larger, text), expected, "{text}");
    }

    let toolbar = place(&larger, "Compile").top();
    let bars: Vec<[f32; 2]> = panel_lines(&window)
        .into_iter()
        .filter(|[from, to]| from.y == to.y && from.y <= toolbar)
        .map(|[from, to]| [from.x, to.x])
        .collect();
    let column = [EXTRA.x / 2.0, EXTRA.x / 2.0 + DEFAULT_PANE_WIDTH];
    assert_eq!(bars, [column; 2], "the legend's line and the toolbar's");
    let edge = outline(&window).expect("files are dragged over the window");
    // 4 points inside the grid, and `dashed_rect` draws half a point further in.
    assert_eq!(
        [edge.left(), edge.right()],
        [column[0] + 4.5, column[1] - 4.5]
    );

    let shown = |nodes: &[accesskit::Node]| {
        rows.iter()
            .filter(|row| shows_text(nodes, &row.label.text))
            .count()
    };
    assert!(shown(&default) < rows.len(), "premise: some out of view");
    // Each row is 28 points high.
    let more = shown(&larger) - shown(&default);
    assert!((8..=9).contains(&more), "{more} more rows");
}
