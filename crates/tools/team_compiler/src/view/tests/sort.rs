//! The Sort control: `order`'s four sorts over rows, and the legend's combo
//! ordering the grid's rows through the window, kept across a second check.

use std::fs::File;

use export_grid::{CellSize, Line, SizeKind};
use studio_core::Severity;

use super::toolbar::colour_of;
use super::*;
use crate::view::sort::{Sort, order};

/// A row for the sort tests: `key`'s label measuring `export` bytes on disk
/// (`None` unmeasured), one player cell measuring `player` bytes, `label_messages`
/// on the label and `cell_messages` on the player cell.
fn sized_row(
    key: &str,
    export: Option<u64>,
    player: Option<u64>,
    label_messages: Vec<Message>,
    cell_messages: Vec<Message>,
) -> Row {
    let label = Cell {
        size: export.map(|disk| CellSize {
            kind: SizeKind::Export,
            disk,
        }),
        messages: label_messages,
        ..Cell::new(key, CellState::FullOk)
    };
    let player = Cell {
        size: player.map(|disk| CellSize {
            kind: SizeKind::Player,
            disk,
        }),
        messages: cell_messages,
        ..Cell::new("01", CellState::FullOk)
    };
    let mut players = vec![Position::Cell(Box::new(player))];
    players.extend(vec![Position::Empty; 22]);
    Row {
        key: key.to_owned(),
        label,
        id: None,
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![players, vec![Position::Empty], vec![Position::Empty; 10]],
        }]),
        log_lines: Vec::new(),
    }
}

// C's Error sits on a player cell alone, so a sort reading the label alone would
// miss it; D has no size, so it is last under both size orders; A and D, equal
// under Errors first, keep the folder's order.
#[test]
fn order_sorts_the_rows_by_the_picked_key() {
    let mb = 1_048_576_u64;
    let rows = || {
        vec![
            sized_row("A", Some(100 * mb), Some(40 * mb), vec![], vec![]),
            sized_row(
                "B",
                Some(400 * mb),
                Some(8 * mb),
                vec![finding("player_unlisted", Severity::Warning)],
                vec![],
            ),
            sized_row(
                "C",
                Some(200 * mb),
                Some(12 * mb),
                vec![],
                vec![finding("fpc_conflict", Severity::Error)],
            ),
            sized_row("D", None, None, vec![], vec![]),
        ]
    };
    for (sort, expected) in [
        (Sort::ErrorsFirst, ["C", "B", "A", "D"]),
        (Sort::LargestExport, ["B", "C", "A", "D"]),
        (Sort::LargestPlayer, ["A", "C", "B", "D"]),
        (Sort::FolderOrder, ["A", "B", "C", "D"]),
    ] {
        let mut rows = rows();
        order(&mut rows, sort);
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, expected, "{sort:?}");
    }
}

/// The scene of the window tests: /a/'s export first in folder order, /co/'s
/// second with a sparse 40 MB file in its player (`sizes.rs`'s `big.bin`), so
/// Largest export lifts it over /a/.
fn sort_sandbox(test: &str) -> ScratchFolder {
    let temp = sandbox(test);
    let root = temp.path();
    list_teams(root);
    add_player(root, "a Midcup Sort", "01 - A");
    add_player(root, "co Midcup Sort", "01 - A");
    let big = root.join("exports/co Midcup Sort/Players/01 - A/big.bin");
    File::create(&big).unwrap().set_len(40 * 1_048_576).unwrap();
    temp
}

/// One frame of `tool`'s window with `events` as its input; its nodes.
fn frame(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    events: Vec<egui::Event>,
) -> Vec<accesskit::Node> {
    window.frame(events, |ui| tool.view(ui, ctx)).1
}

/// Picks `choice` in the legend's Sort combo: opens it, clicks the item; the
/// nodes of the frame after.
fn pick_sort(
    window: &mut Headless,
    nodes: &[accesskit::Node],
    tool: &mut Tool,
    ctx: &ToolContext,
    choice: &str,
) -> Vec<accesskit::Node> {
    let combo = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::ComboBox)
        .expect("the Sort combo");
    let opened = click_on(window, combo, |window, events| {
        frame(window, tool, ctx, events)
    });
    let item = opened
        .iter()
        .find(|node| node.role() != accesskit::Role::ComboBox && node.label() == Some(choice))
        .unwrap_or_else(|| panic!("no {choice:?} in the open list"));
    click_on(window, item, |window, events| {
        frame(window, tool, ctx, events)
    })
}

/// The top of the row whose label reads `team`, the grid drawing rows top to
/// bottom in their order.
fn label_top(nodes: &[accesskit::Node], team: &str) -> f32 {
    cell_rect(nodes, team).top()
}

// TC-GUI-30
#[test]
fn picking_largest_export_draws_the_heavier_export_first() {
    let temp = sort_sandbox("view_sort_largest_export");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    assert!(
        label_top(&nodes, "/a/") < label_top(&nodes, "/co/"),
        "premise: folder order draws /a/ first"
    );

    let nodes = pick_sort(&mut window, &nodes, &mut tool, &ctx, "Largest export");

    assert!(
        label_top(&nodes, "/co/") < label_top(&nodes, "/a/"),
        "Largest export draws /co/, the heavier export, first"
    );
}

// TC-GUI-30
#[test]
fn the_sort_label_is_drawn_in_the_legend_s_weak_text() {
    let temp = sort_sandbox("view_sort_label_colour");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let weak = colour_of(&window, "Legend");
    assert_ne!(
        weak,
        colour_of(&window, "Sizes"),
        "premise: the legend's weak text differs from a control's"
    );
    assert_eq!(colour_of(&window, "Sort"), weak);
}

// TC-GUI-30
#[test]
fn a_second_check_keeps_the_picked_sort() {
    let temp = sort_sandbox("view_sort_second_check");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    pick_sort(&mut window, &nodes, &mut tool, &ctx, "Largest export");

    // A second check, started the way the log panel's tests start one again:
    // `live_check.start`, then `finish_check`.
    tool.live_check.start(&ctx);
    finish_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());

    assert!(
        label_top(&nodes, "/co/") < label_top(&nodes, "/a/"),
        "the second check's rows keep Largest export's order"
    );
}
