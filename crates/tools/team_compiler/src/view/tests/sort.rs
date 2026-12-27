//! The Sort control: `order`'s four sorts over rows, and the legend's combo
//! ordering the grid's rows through the window, kept across a second check.

use export_grid::{CellSize, Line, SizeKind, Unit};
use studio_core::Severity;

use super::id_cell::enter_id;
use super::*;
use crate::view::sort::{Sort, order};

/// A row for the sort tests: `key`'s label measuring `export` bytes (`export_vram`
/// in VRAM, `None` unmeasured), one player cell measuring `player` bytes the same
/// way, `label_messages` on the label and `cell_messages` on the player cell.
fn sized_row(
    key: &str,
    export: Option<u64>,
    player: Option<u64>,
    export_vram: Option<u64>,
    player_vram: Option<u64>,
    label_messages: Vec<Message>,
    cell_messages: Vec<Message>,
) -> Row {
    let label = Cell {
        size: export.map(|disk| CellSize {
            kind: SizeKind::Export,
            disk,
            vram: export_vram,
        }),
        messages: label_messages,
        ..Cell::new(key, CellState::FullOk)
    };
    let player = Cell {
        size: player.map(|disk| CellSize {
            kind: SizeKind::Player,
            disk,
            vram: player_vram,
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
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }
}

// C's Error sits on a player cell alone, so a sort reading the label alone would
// miss it; D has no size, so it is last under both size orders; E1 and E2 measure
// the same under every sort and keep the folder's order between them; A, D, E1
// and E2, equal under Errors first though E1 alone has an Info, keep the folder's
// order.
#[test]
fn order_sorts_the_rows_by_the_picked_key() {
    let mb = 1_048_576_u64;
    let rows = || {
        vec![
            sized_row(
                "A",
                Some(100 * mb),
                Some(40 * mb),
                None,
                None,
                vec![],
                vec![],
            ),
            sized_row(
                "B",
                Some(400 * mb),
                Some(8 * mb),
                None,
                None,
                vec![finding("player_unlisted", Severity::Warning)],
                vec![],
            ),
            sized_row(
                "C",
                Some(200 * mb),
                Some(12 * mb),
                None,
                None,
                vec![],
                vec![finding("fpc_conflict", Severity::Error)],
            ),
            sized_row(
                "E1",
                Some(150 * mb),
                Some(20 * mb),
                None,
                None,
                vec![finding("export_identified", Severity::Info)],
                vec![],
            ),
            sized_row(
                "E2",
                Some(150 * mb),
                Some(20 * mb),
                None,
                None,
                vec![],
                vec![],
            ),
            sized_row("D", None, None, None, None, vec![], vec![]),
        ]
    };
    for (sort, expected) in [
        (Sort::ErrorsFirst, ["C", "B", "A", "E1", "E2", "D"]),
        (Sort::LargestExport, ["B", "C", "E1", "E2", "A", "D"]),
        (Sort::LargestPlayer, ["A", "E1", "E2", "C", "B", "D"]),
        (Sort::FolderOrder, ["A", "B", "C", "E1", "E2", "D"]),
    ] {
        let mut rows = rows();
        order(&mut rows, sort, Unit::Disk);
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, expected, "{sort:?}");
    }
}

/// A cell of `kind` measuring `disk` bytes on disk.
fn measured(text: &str, kind: SizeKind, disk: u64) -> Cell {
    Cell {
        size: Some(CellSize {
            kind,
            disk,
            vram: None,
        }),
        ..Cell::new(text, CellState::FullOk)
    }
}

/// A row of one line for the cases `sized_row` cannot spell: `players` then `kits`, in
/// their column groups.
fn cells_row(key: &str, players: Vec<Cell>, kits: Vec<Cell>) -> Row {
    let group = |cells: Vec<Cell>, width: usize| {
        let mut group: Vec<Position> = cells
            .into_iter()
            .map(|cell| Position::Cell(Box::new(cell)))
            .collect();
        group.resize(width, Position::Empty);
        group
    };
    Row {
        key: key.to_owned(),
        label: Cell::new(key, CellState::FullOk),
        id: None,
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![group(players, 23), vec![Position::Empty], group(kits, 10)],
        }]),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }
}

// Largest player compares each row's heaviest player: R's is its second, over T's two, whose
// sum is more, and S's kit, the heaviest cell of the three rows, lifts nothing.
#[test]
fn largest_player_compares_each_row_s_heaviest_player_and_no_kit() {
    let mb = 1_048_576_u64;
    let player = |text, megabytes| measured(text, SizeKind::Player, megabytes * mb);
    let mut rows = vec![
        cells_row(
            "S",
            vec![player("01", 10)],
            vec![measured("K1", SizeKind::Kit, 50 * mb)],
        ),
        cells_row("T", vec![player("01", 20), player("02", 20)], vec![]),
        cells_row("R", vec![player("01", 1), player("02", 30)], vec![]),
    ];
    order(&mut rows, Sort::LargestPlayer, Unit::Disk);
    let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["R", "T", "S"]);
}

// An Error on a blocked cell ranks its row first: most exports with an Error are blocked.
#[test]
fn errors_first_reads_an_error_on_a_blocked_cell() {
    let blocked = Cell {
        messages: vec![finding("fpc_conflict", Severity::Error)],
        ..Cell::new("01", CellState::Blocked)
    };
    let warned = Cell {
        messages: vec![finding("player_unlisted", Severity::Warning)],
        ..Cell::new("01", CellState::FullOk)
    };
    let mut rows = vec![
        cells_row("C", vec![Cell::new("01", CellState::FullOk)], vec![]),
        cells_row("W", vec![warned], vec![]),
        cells_row("B", vec![blocked], vec![]),
    ];
    order(&mut rows, Sort::ErrorsFirst, Unit::Disk);
    let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["B", "W", "C"]);
}

// The VRAM unit: the size sorts compare `bytes(Unit::Vram)`, whose order here
// differs from disk's under both keys; E has disk sizes and no VRAM ones, so
// under VRAM it comes after every measured row, in folder order with D.
#[test]
fn order_compares_vram_sizes_in_the_vram_unit() {
    let mb = 1_048_576_u64;
    let make_rows = || {
        vec![
            sized_row(
                "A",
                Some(100 * mb),
                Some(40 * mb),
                Some(900),
                Some(10),
                vec![],
                vec![],
            ),
            sized_row(
                "B",
                Some(400 * mb),
                Some(8 * mb),
                Some(10),
                Some(900),
                vec![],
                vec![],
            ),
            sized_row(
                "C",
                Some(200 * mb),
                Some(12 * mb),
                Some(500),
                Some(400),
                vec![],
                vec![],
            ),
            sized_row("E", Some(50 * mb), Some(5 * mb), None, None, vec![], vec![]),
            sized_row("D", None, None, None, None, vec![], vec![]),
        ]
    };
    for (unit, sort, expected) in [
        (Unit::Vram, Sort::LargestExport, ["A", "C", "B", "E", "D"]),
        (Unit::Vram, Sort::LargestPlayer, ["B", "C", "A", "E", "D"]),
        (Unit::Disk, Sort::LargestExport, ["B", "C", "A", "E", "D"]),
        (Unit::Disk, Sort::LargestPlayer, ["A", "C", "B", "E", "D"]),
    ] {
        let mut rows = make_rows();
        order(&mut rows, sort, unit);
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, expected, "{sort:?} in {unit:?}");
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
    add_sparse_file(root, "co Midcup Sort/Players/01 - A/big.bin", 40);
    temp
}

/// The scene of the four-sorts window test: /a/ holds the heaviest player (a
/// 30 MB `big.bin` in its player folder), /co/ the heaviest export (a 60 MB
/// `big.bin` at its root, outside every player), /egg/ an Error — a player
/// folder's `fpc_on` and `fpc_off` both — and a middling player. The four
/// orders differ.
fn quad_sandbox(test: &str) -> ScratchFolder {
    // `scratch`, not `sandbox`: the four orders are read off every row, and
    // `sandbox`'s tracer export would add a fourth, /egg/'s second.
    let temp = crate::testing::scratch(test);
    let root = temp.path();
    std::fs::create_dir_all(root.join("data")).unwrap();
    write_teams_list(root, "792\t/egg/\n");
    for (export, big, megabytes) in [
        ("a Midcup Quad", "Players/01 - A/big.bin", 30),
        ("co Midcup Quad", "big.bin", 60),
        ("egg Midcup Quad", "Players/01 - A/big.bin", 20),
    ] {
        add_player(root, export, "01 - A");
        add_sparse_file(root, &format!("{export}/{big}"), megabytes);
        complete(&root.join("exports").join(export), PesVersion::Pes21, &[]);
    }
    add_file(root, "egg Midcup Quad/Players/01 - A/fpc_on", b"");
    add_file(root, "egg Midcup Quad/Players/01 - A/fpc_off", b"");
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

/// The legend's Sort combo.
fn sort_combo(nodes: &[accesskit::Node]) -> &accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::ComboBox)
        .expect("the Sort combo")
}

/// Picks `choice` in the legend's Sort combo: opens it, which lists the four
/// sorts in their order, and clicks the item; the nodes of the frame after.
fn pick_sort(
    window: &mut Headless,
    nodes: &[accesskit::Node],
    tool: &mut Tool,
    ctx: &ToolContext,
    choice: &str,
) -> Vec<accesskit::Node> {
    let opened = click_on(window, sort_combo(nodes), |window, events| {
        frame(window, tool, ctx, events)
    });
    let names = [
        "Folder order",
        "Errors first",
        "Largest export",
        "Largest player",
    ];
    let items = names.map(|name| {
        opened
            .iter()
            .find(|node| node.role() != accesskit::Role::ComboBox && node.label() == Some(name))
            .unwrap_or_else(|| panic!("no {name:?} in the open list"))
    });
    let tops = items.map(|item| node_rect(item).unwrap().top());
    assert!(tops.is_sorted(), "{names:?}, top to bottom: {tops:?}");
    let item = items[names.iter().position(|name| *name == choice).unwrap()];
    click_on(window, item, |window, events| {
        frame(window, tool, ctx, events)
    })
}

/// The top of the row whose label reads `team`, the grid drawing rows top to
/// bottom in their order.
fn label_top(nodes: &[accesskit::Node], team: &str) -> f32 {
    cell_rect(nodes, team).top()
}

/// The row labels top to bottom, each team's `/…/` cell read off its position.
fn label_order(nodes: &[accesskit::Node]) -> Vec<String> {
    let mut tops: Vec<(f32, &str)> = ["/a/", "/co/", "/egg/"]
        .into_iter()
        .map(|team| (cell_rect(nodes, team).top(), team))
        .collect();
    tops.sort_by(|a, b| a.0.total_cmp(&b.0));
    tops.into_iter().map(|(_, team)| team.to_owned()).collect()
}

/// The Sort combo's shown text.
fn combo_text(nodes: &[accesskit::Node]) -> String {
    let combo = sort_combo(nodes);
    combo
        .value()
        .or_else(|| combo.label())
        .expect("the combo shows its pick")
        .to_owned()
}

// Each pick of the combo orders the rows its way, Folder order last, the
// closed combo naming the pick, its tooltip and place read once.
// TC-GUI-30
#[test]
fn picking_each_sort_draws_its_order() {
    let temp = quad_sandbox("view_sort_each");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let mut nodes = first_check(&mut tool, &ctx, &mut window);
    assert_eq!(
        label_order(&nodes),
        ["/a/", "/co/", "/egg/"],
        "premise: folder order draws /a/, /co/, /egg/"
    );
    let combo = sort_combo(&nodes);
    tooltip_is(
        &mut window,
        combo,
        "The order of the rows",
        |window, events| frame(window, &mut tool, &ctx, events),
    );
    let sort_label = nodes
        .iter()
        .find(|node| node.value() == Some("Sort"))
        .and_then(node_rect)
        .expect("the Sort label is drawn");
    let combo_rect = node_rect(combo).expect("the combo has bounds");
    assert!(
        combo_rect.left() >= sort_label.right(),
        "the combo sits right of its Sort label"
    );

    for (choice, expected) in [
        ("Errors first", ["/egg/", "/a/", "/co/"]),
        ("Largest export", ["/co/", "/a/", "/egg/"]),
        ("Largest player", ["/a/", "/egg/", "/co/"]),
        ("Folder order", ["/a/", "/co/", "/egg/"]),
    ] {
        nodes = pick_sort(&mut window, &nodes, &mut tool, &ctx, choice);
        assert_eq!(label_order(&nodes), expected, "{choice}");
        assert_eq!(combo_text(&nodes), choice, "{choice}");
    }
}

// TC-GUI-30
#[test]
fn a_notch_of_the_wheel_over_sort_takes_the_order_below_or_above() {
    let temp = quad_sandbox("view_sort_wheel");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let at = centre(sort_combo(&nodes));
    for (notches, choice, first) in [
        (1.0, "Folder order", "/a/"),
        (-1.0, "Errors first", "/egg/"),
        (-1.0, "Largest export", "/co/"),
        (1.0, "Errors first", "/egg/"),
    ] {
        frame(&mut window, &mut tool, &ctx, wheel_notches(at, notches));
        let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
        assert_eq!(combo_text(&nodes), choice);
        assert_eq!(label_order(&nodes)[0], first, "{choice}");
    }
}

#[test]
fn the_sort_label_is_drawn_in_the_legend_s_weak_text() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = view_frame(&ctx, &log, &mut panel, &mut detail);
    // egui styles a widget from its state on the frame before.
    frame(&mut window, Vec::new());
    frame(&mut window, Vec::new());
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
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());

    assert!(
        label_top(&nodes, "/co/") < label_top(&nodes, "/a/"),
        "the second check's rows keep Largest export's order"
    );
}

// The VRAM sort's window test: `sort_sandbox`'s scene plus eight of the flat
// PNGs in /a/'s player — /co/ stays the heavier export on disk (its 40 MB
// `big.bin`, a file the check never opens so its VRAM falls back to its disk
// size), /a/ the heavier in VRAM (8 x 5,592,432 bytes). With Sizes on and
// Largest export picked, /co/ leads on disk; a click on VRAM re-sorts the
// shown rows, /a/ leading, and the order holds on Status.
// TC-GUI-30
#[test]
fn picking_vram_re_sorts_the_rows_by_vram_size() {
    let temp = sort_sandbox("view_sort_vram");
    add_png_copies(temp.path(), "a Midcup Sort", "01 - A", "vram", 8);
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    let nodes = pick_sort(&mut window, &nodes, &mut tool, &ctx, "Largest export");
    assert!(
        label_top(&nodes, "/co/") < label_top(&nodes, "/a/"),
        "premise: Largest export on disk draws /co/ first"
    );

    let nodes = click_labeled(&mut window, &nodes, "VRAM", &mut tool, &ctx);

    assert!(
        label_top(&nodes, "/a/") < label_top(&nodes, "/co/"),
        "Largest export on VRAM draws /a/, the heavier in video memory, first"
    );

    let nodes = click_labeled(&mut window, &nodes, "Status", &mut tool, &ctx);
    assert!(
        label_top(&nodes, "/a/") < label_top(&nodes, "/co/"),
        "the order holds on Status"
    );
}

// An ID another team holds, typed for a team the teams list lacks, puts the question in
// place of the row's cells: the row, which Largest player drew first, keeps its place, so the
// question shows where the member typed.
// TC-GUI-30
#[test]
fn a_row_that_asks_about_its_id_keeps_its_place_under_the_sort() {
    let temp = sandbox("view_sort_id_question");
    let root = temp.path();
    list_teams_but_egg(root);
    add_player(root, "a Midcup Sort", "01 - A");
    add_player(root, "egg Midcup Tracer", "01 - A");
    add_sparse_file(root, "egg Midcup Tracer/Players/01 - A/big.bin", 20);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    assert!(
        label_top(&nodes, "/a/") < label_top(&nodes, "/egg/"),
        "premise: the folder's order draws /a/ first"
    );
    let nodes = pick_sort(&mut window, &nodes, &mut tool, &ctx, "Largest player");
    assert!(
        label_top(&nodes, "/egg/") < label_top(&nodes, "/a/"),
        "premise: /egg/ holds the heavier player"
    );

    let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
    assert!(
        shows_text(&nodes, "702 is in use by /a/; reassign?"),
        "premise: the row asks"
    );
    assert!(
        label_top(&nodes, "/egg/") < label_top(&nodes, "/a/"),
        "the row that asks is still first"
    );
}
