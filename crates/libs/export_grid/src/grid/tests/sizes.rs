use super::*;
use crate::cells::{CellSize, Colouring, SizeKind, Unit};

/// `team_row` sized for the Sizes colouring: player 01 blocked with a 40 MB size,
/// player 03 never measured, the portraits cell 3 MB with no VRAM size, the
/// goalkeeper kit 8 MB with an Error outline, and the label 400 MB, Done with
/// errors, with a Warning outline.
fn sized_row() -> Row {
    let mut row = team_row();
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("team_row has lines")
    };
    let Position::Cell(first) = &mut lines[0].groups[0][0] else {
        unreachable!("player 01 is a cell")
    };
    first.state = CellState::Blocked;
    first.size = Some(CellSize {
        kind: SizeKind::Player,
        disk: 40 * 1_048_576,
        vram: Some(5 * 1_048_576),
    });
    let Position::Cell(portraits) = &mut lines[0].groups[1][0] else {
        unreachable!("the portraits cell")
    };
    portraits.size = Some(CellSize {
        kind: SizeKind::Portraits,
        disk: 3 * 1_048_576,
        vram: None,
    });
    let Position::Cell(kit) = &mut lines[0].groups[2][0] else {
        unreachable!("the goalkeeper kit")
    };
    kit.outline = Some(Outline::Error);
    kit.size = Some(CellSize {
        kind: SizeKind::Kit,
        disk: 8 * 1_048_576,
        vram: Some(9 * 1_048_576),
    });
    row.label.state = CellState::DoneWithErrors;
    row.label.outline = Some(Outline::Warning);
    row.label.size = Some(CellSize {
        kind: SizeKind::Export,
        disk: 400 * 1_048_576,
        vram: Some(6 * 1_048_576),
    });
    row
}

#[test]
fn the_sizes_colour_fills_each_cell_by_its_size_with_no_ring_and_no_blocked_edge() {
    let visuals = dark();
    let colours = palette(&visuals);
    let rows = [sized_row()];
    let mut window = Headless::new();
    let drawn = window.frame(Vec::new(), |ui| {
        plain_with(
            ui,
            &COLUMNS,
            &rows,
            Painting {
                colouring: Colouring::Sizes,
                ..Painting::default()
            },
        )
    });
    let first = drawn.one("01");
    assert_eq!(
        drawn.fill_at(first),
        Some(colours.grid_size_large),
        "40 MB of player is the large colour"
    );
    // 01 is blocked, but its text takes the colour a cell with the size's fill
    // takes, not the blocked red.
    assert_eq!(
        text_shape(&drawn, "01").galley.job.sections[0].format.color,
        colours.grid_text_dark,
        "the blocked cell's text in the size's colour"
    );
    assert!(
        lines(&drawn, egui::Stroke::new(1.0, colours.grid_blocked)).is_empty(),
        "no blocked cell's dashed edge in Sizes"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("03")),
        Some(look(CellState::Unchecked, None, &visuals).fill),
        "a cell never measured takes the Unchecked look"
    );
    // The blends on the log scale, as literals so `size_fill`'s thresholds and
    // scale are held by them: 400 MB of export is ln(400/300)/ln(500/300)
    // amber to red, 3 MB of portraits ln(3/2)/ln(4/2) amber to red, and 8 MB of
    // kit ln(8/6)/ln(10/6) green to amber.
    let label = drawn.one("/a/");
    assert_eq!(
        drawn.fill_at(label),
        Some(Color32::from_rgb(231, 112, 56)),
        "the label's 400 MB blend"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("1/2")),
        Some(Color32::from_rgb(232, 111, 57)),
        "the portraits cell's 3 MB blend"
    );
    let kit = drawn.one("GK");
    assert_eq!(
        drawn.fill_at(kit),
        Some(Color32::from_rgb(146, 167, 54)),
        "the kit cell's 8 MB blend"
    );
    for (cell, what) in [(kit, "kit cell"), (label, "label")] {
        assert!(
            !drawn.shapes.iter().any(|shape| matches!(
                shape,
                egui::Shape::Rect(rect)
                    if rect.rect == cell && rect.stroke != egui::Stroke::NONE
            )),
            "no ring on the sized {what}"
        );
    }
    // The same row in Status keeps its decorations: 01's blocked dashed edge, the kit's
    // Error ring and the label's Warning ring.
    let drawn = window.frame(Vec::new(), |ui| {
        plain_with(ui, &COLUMNS, &rows, Painting::default())
    });
    let edge = lines(&drawn, egui::Stroke::new(1.0, colours.grid_blocked));
    let first = drawn.one("01");
    assert!(
        edge.iter().any(|[a, b]| {
            [*a, *b].iter().all(|point| {
                (point.x - first.left()).abs() < 1.0
                    || (point.x - first.right()).abs() < 1.0
                    || (point.y - first.top()).abs() < 1.0
                    || (point.y - first.bottom()).abs() < 1.0
            })
        }),
        "Status keeps the blocked edge: {edge:?} on {first:?}"
    );
    for (text, ring) in [
        ("GK", visuals.error_fg_color),
        ("/a/", visuals.warn_fg_color),
    ] {
        let cell = drawn.one(text);
        assert!(
            drawn.shapes.iter().any(|shape| matches!(
                shape,
                egui::Shape::Rect(rect)
                    if rect.rect == cell && rect.stroke.color == ring
            )),
            "Status keeps {text}'s ring"
        );
    }
}

// A check leaves the sized cells and the label their size fills, where Status gives them
// the Checking look. The ID cell, which has no size, takes that look in Sizes too.
#[test]
fn the_sizes_colouring_keeps_the_size_colours_while_a_check_runs() {
    let visuals = dark();
    let colours = palette(&visuals);
    let rows = [sized_row()];
    let drawn = Headless::new().frame(Vec::new(), |ui| {
        plain_with(
            ui,
            &COLUMNS,
            &rows,
            Painting {
                checking: Checking::EveryRow,
                colouring: Colouring::Sizes,
                ..Painting::default()
            },
        )
    });
    assert_eq!(
        drawn.fill_at(drawn.one("01")),
        Some(colours.grid_size_large),
        "01 keeps its size's colour while a check runs"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("/a/")),
        Some(Color32::from_rgb(231, 112, 56)),
        "the label keeps its blend"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("03")),
        Some(look(CellState::Unchecked, None, &visuals).fill),
        "03 stays the Unchecked look"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("702")),
        Some(look(CellState::Checking, None, &visuals).fill),
        "the ID cell takes the Checking look"
    );
}

#[test]
fn a_kit_s_icon_goes_by_its_size_in_sizes_and_by_its_state_in_status() {
    // 8 MB on disk, its size in the game not measured.
    let sized = Some(CellSize {
        kind: SizeKind::Kit,
        disk: 8 * 1_048_576,
        vram: None,
    });
    let (status, sizes) = (Colouring::Status, Colouring::Sizes);
    for (colouring, unit, checking, size, shown) in [
        (sizes, Unit::Disk, false, sized, true),
        (sizes, Unit::Disk, true, sized, true),
        (sizes, Unit::Disk, false, None, false),
        (sizes, Unit::Disk, true, None, false),
        (sizes, Unit::Vram, false, sized, false),
        (status, Unit::Disk, false, None, true),
        (status, Unit::Disk, true, sized, false),
    ] {
        let mut row = icon_row();
        let Position::Cell(gk) = &mut kits_mut(&mut row)[0] else {
            unreachable!("GK is a cell")
        };
        gk.size = size;
        let rows = [row];
        let painting = Painting {
            checking: all_or_none(checking),
            colouring,
            unit,
            ..Painting::default()
        };
        let drawn =
            Headless::new().frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, &rows, painting));
        let case = format!("{colouring:?} {unit:?}, checking {checking}, {size:?}");
        assert_eq!(has_icon(&drawn, drawn.one("GK")), shown, "{case}");
    }
}

// The same row in VRAM: 01's 5 MB and the label's 6 MB are the small green,
// and the portraits cell, measured on disk alone, takes the Unchecked look.
#[test]
fn the_sizes_colouring_reads_each_size_in_the_paintings_unit() {
    let visuals = dark();
    let colours = palette(&visuals);
    let rows = [sized_row()];
    let drawn = Headless::new().frame(Vec::new(), |ui| {
        plain_with(
            ui,
            &COLUMNS,
            &rows,
            Painting {
                colouring: Colouring::Sizes,
                unit: Unit::Vram,
                ..Painting::default()
            },
        )
    });
    assert_eq!(
        drawn.fill_at(drawn.one("01")),
        Some(colours.grid_size_small),
        "5 MB of player in VRAM is the small colour"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("/a/")),
        Some(colours.grid_size_small),
        "6 MB of export in VRAM is the small colour"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("1/2")),
        Some(look(CellState::Unchecked, None, &visuals).fill),
        "a cell with no VRAM size takes the Unchecked look"
    );
}
