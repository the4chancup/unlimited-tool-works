use super::*;
use crate::cells::{CellSize, SizeKind};

/// `icon_row` with its label and player 01 ringed by an Error and sized for the large
/// colour, and player 03 blocked; `off` as given.
fn decorated_row(key: &str, off: bool) -> Row {
    let mut row = icon_row();
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("icon_row has lines")
    };
    let decorate = |cell: &mut Cell, kind| {
        cell.outline = Some(Outline::Error);
        cell.size = Some(CellSize {
            kind,
            disk: 600 * 1_048_576,
            vram: None,
        });
    };
    let Position::Cell(first) = &mut lines[0].groups[0][0] else {
        unreachable!("player 01 is a cell")
    };
    decorate(first, SizeKind::Player);
    let Position::Cell(third) = &mut lines[0].groups[0][2] else {
        unreachable!("player 03 is a cell")
    };
    third.state = CellState::Blocked;
    decorate(&mut row.label, SizeKind::Export);
    Row {
        key: key.to_owned(),
        off,
        ..row
    }
}

/// The centre and the colour of the text painted inside `cell`.
fn text_in(drawn: &Drawn, cell: Rect) -> (Pos2, Color32) {
    drawn
        .shapes
        .iter()
        .find_map(|shape| match shape {
            egui::Shape::Text(text) => {
                let centre = text.pos + text.galley.rect.center().to_vec2();
                let colour = text.galley.job.sections[0].format.color;
                cell.contains(centre).then_some((centre, colour))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text in {cell:?}"))
}

/// Whether a ring is painted on `cell`.
fn ringed(drawn: &Drawn, cell: Rect) -> bool {
    drawn.shapes.iter().any(|shape| {
        matches!(shape, egui::Shape::Rect(rect)
            if rect.rect == cell && rect.stroke != egui::Stroke::NONE)
    })
}

/// Whether a dash is painted on the edge of `cell`.
fn dashed(drawn: &Drawn, cell: Rect) -> bool {
    drawn.shapes.iter().any(|shape| {
        matches!(shape, egui::Shape::LineSegment { points, .. }
            if points.iter().all(|point| cell.contains(*point)))
    })
}

/// Whether `cell` shows `icon_row`'s kit icon.
fn has_icon(drawn: &Drawn, cell: Rect) -> bool {
    let pattern = pattern_shapes(icon_strip(cell), 7, [Color32::RED, Color32::WHITE]);
    drawn
        .shapes
        .windows(pattern.len())
        .any(|window| window == pattern)
}

// TC-GUI-40
#[test]
fn a_row_that_is_off_is_flat_grey_in_both_colourings_and_while_a_check_runs() {
    let visuals = dark();
    let colours = palette(&visuals);
    let rows = [decorated_row("off", true), decorated_row("on", false)];
    for (colouring, checking) in [
        (Colouring::Status, false),
        (Colouring::Status, true),
        (Colouring::Sizes, false),
        (Colouring::Sizes, true),
    ] {
        let case = format!("{colouring:?}, checking {checking}");
        let painting = Painting {
            checking: all_or_none(checking),
            colouring,
            ..Painting::default()
        };
        let drawn =
            Headless::new().frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, &rows, painting));
        // Each text's two cells, the off row's first: it is the upper row.
        let both = |text: &str| {
            let mut found = drawn.all(text);
            assert_eq!(found.len(), 2, "{case}: {text}");
            found.sort_by(|a, b| a.top().total_cmp(&b.top()));
            (found[0], found[1])
        };
        for text in ["/a/", "01", "03", "1/2", "GK"] {
            let (off, on) = both(text);
            assert_eq!(drawn.fill_at(off), Some(colours.grid_off), "{case}: {text}");
            assert_eq!(
                text_in(&drawn, off).1,
                colours.grid_off_text,
                "{case}: {text}'s text"
            );
            assert!(!ringed(&drawn, off), "{case}: {text}'s ring");
            assert!(!dashed(&drawn, off), "{case}: {text}'s dashed edge");
            assert_ne!(drawn.fill_at(on), Some(colours.grid_off), "{case}: {text}");
        }
        let (off_id, on_id) = both("702");
        assert_eq!(
            drawn.fill_at(off_id),
            Some(visuals.widgets.inactive.bg_fill),
            "{case}: the ID's own fill"
        );
        assert_eq!(text_in(&drawn, off_id).1, colours.grid_off_text, "{case}");
        assert_ne!(text_in(&drawn, on_id).1, colours.grid_off_text, "{case}");
        let (off_kit, on_kit) = both("GK");
        assert!(!has_icon(&drawn, off_kit), "{case}: no icon");
        let shift = text_in(&drawn, off_kit).0 - off_kit.center();
        assert!(shift.length() < 0.5, "{case}: GK centred, {shift:?}");
        // The row that is not off draws what the off one leaves out.
        assert_eq!(has_icon(&drawn, on_kit), !checking, "{case}: the icon");
        let decorated = colouring == Colouring::Status && !checking;
        assert_eq!(ringed(&drawn, both("01").1), decorated, "{case}: the ring");
        assert_eq!(
            dashed(&drawn, both("03").1),
            decorated,
            "{case}: the dashes"
        );
    }
}
