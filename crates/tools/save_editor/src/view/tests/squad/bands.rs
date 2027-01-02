//! Where the Squad table's parts are painted, read from the shapes: each
//! part against the cells and the texts beside it, the table scrolled or
//! not.

use team_widgets::tactics::Medal;

use super::super::live_marks::{live_result_held, violation};
use super::super::tactics::medal_outlines;
use super::boxes::gd_cards;
use super::clear::frame;
use super::marks::held_result;
use super::typing::{pick, pick_cells, type_text};
use super::*;

use crate::view::MedalKey;

/// A text painted on the table.
struct Text {
    /// Its place among the frame's shapes: a later one is painted over it.
    at: usize,
    /// The part of the screen it is cut to.
    clip: egui::Rect,
    /// The box it is laid out in, or its glyphs' own for a text that reads
    /// upwards.
    rect: egui::Rect,
    text: String,
}

/// The texts whose middle is in `within`.
fn texts(shapes: &[egui::epaint::ClippedShape], within: egui::Rect) -> Vec<Text> {
    let text = |(at, clipped): (usize, &egui::epaint::ClippedShape)| {
        let egui::Shape::Text(shape) = &clipped.shape else {
            return None;
        };
        let rect = if shape.angle == 0.0 {
            shape.galley.rect.translate(shape.pos.to_vec2())
        } else {
            shape.visual_bounding_rect()
        };
        within.contains(rect.center()).then(|| Text {
            at,
            clip: clipped.clip_rect,
            rect,
            text: shape.galley.job.text.clone(),
        })
    };
    shapes.iter().enumerate().filter_map(text).collect()
}

/// `texts` without those a frozen column's fill hides.
fn seen(
    shapes: &[egui::epaint::ClippedShape],
    visuals: &egui::Visuals,
    within: egui::Rect,
) -> Vec<Text> {
    let mut seen = texts(shapes, within);
    seen.retain(|text| {
        !shapes[text.at..]
            .iter()
            .any(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) => {
                    shape.fill == visuals.extreme_bg_color
                        && shape.rect.contains(text.rect.center())
                }
                _ => false,
            })
    });
    seen
}

/// The one text `wanted` among `texts`.
fn text<'a>(texts: &'a [Text], wanted: &str) -> &'a Text {
    let found: Vec<&Text> = texts.iter().filter(|text| text.text == wanted).collect();
    assert_eq!(found.len(), 1, "{wanted:?} is painted once on the table");
    found[0]
}

/// The rects filled in `fill` inside `within`.
fn fills(
    shapes: &[egui::epaint::ClippedShape],
    within: egui::Rect,
    fill: egui::Color32,
) -> Vec<egui::Rect> {
    let filled = |clipped: &egui::epaint::ClippedShape| match &clipped.shape {
        egui::Shape::Rect(shape)
            if shape.fill == fill && within.expand(0.5).contains_rect(shape.rect) =>
        {
            Some(shape.rect)
        }
        _ => None,
    };
    shapes.iter().filter_map(filled).collect()
}

/// The place among the shapes of the last rect filled in `fill` over `at`.
fn last_fill(
    shapes: &[egui::epaint::ClippedShape],
    fill: egui::Color32,
    at: egui::Pos2,
) -> Option<usize> {
    shapes.iter().rposition(|clipped| match &clipped.shape {
        egui::Shape::Rect(shape) => shape.fill == fill && shape.rect.contains(at),
        _ => false,
    })
}

/// The lines in `color` inside `within`, each its two ends.
fn lines(
    shapes: &[egui::epaint::ClippedShape],
    within: egui::Rect,
    color: egui::Color32,
) -> Vec<[egui::Pos2; 2]> {
    let line = |clipped: &egui::epaint::ClippedShape| match &clipped.shape {
        egui::Shape::LineSegment { points, stroke }
            if stroke.color == color
                && within.expand(0.5).contains(points[0].lerp(points[1], 0.5)) =>
        {
            Some(*points)
        }
        _ => None,
    };
    shapes.iter().filter_map(line).collect()
}

/// The places on the screen of the lines across, from top to bottom.
fn across(lines: &[[egui::Pos2; 2]]) -> Vec<f32> {
    let mut ys: Vec<f32> = lines
        .iter()
        .filter(|[a, b]| a.y == b.y)
        .map(|[a, _]| a.y)
        .collect();
    ys.sort_by(f32::total_cmp);
    ys
}

/// The lines down, each its x, its top and its bottom, from left to right.
fn down(lines: &[[egui::Pos2; 2]]) -> Vec<(f32, f32, f32)> {
    let mut edges: Vec<(f32, f32, f32)> = lines
        .iter()
        .filter(|[a, b]| a.x == b.x)
        .map(|[a, b]| (a.x, a.y.min(b.y), a.y.max(b.y)))
        .collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    edges
}

#[track_caller]
fn assert_near(value: f32, expected: f32, what: &str) {
    assert!(
        (value - expected).abs() < 0.02,
        "{what}: {value}, not {expected}"
    );
}

#[track_caller]
fn assert_same_span(span: egui::Rangef, expected: egui::Rangef, what: &str) {
    assert_near(span.min, expected.min, what);
    assert_near(span.max, expected.max, what);
}

/// The wheel turned by `delta` over the table, and the scroll run to its
/// end.
fn scroll(window: &mut Headless, view: &mut SaveView, delta: egui::Vec2) {
    let wheel = vec![
        egui::Event::PointerMoved(egui::pos2(300.0, 300.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    window.frame(wheel, |ui| show(ui, view, &|| Vec::new()));
    for _ in 0..20 {
        drain_frame(window, view);
        if window.repaint_delay > Duration::ZERO {
            return;
        }
    }
    panic!("the scroll never ended");
}

/// A press on `name`'s cell under `heading`, found by the row's name and the
/// heading: a scrolled table has cells under its frozen ones too.
fn press_cell(window: &mut Headless, view: &mut SaveView, name: &str, heading: &str) {
    let nodes = draw(window, view);
    let cell = table_cell_bounds(&nodes, name, heading);
    let (x, y) = ((cell.x0 + cell.x1) / 2.0, (cell.y0 + cell.y1) / 2.0);
    let at = egui::pos2(x as f32, y as f32);
    press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
}

/// The table's rect, and the part of it left by the scroll bars it has.
fn table_and_view(
    window: &Headless,
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
) -> (egui::Rect, egui::Rect) {
    let table = table_rect(shapes, window.ctx.global_style().visuals.extreme_bg_color);
    let mut view = table;
    let strip = egui::style::ScrollStyle::solid().allocated_width();
    for bar in nodes
        .iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .filter_map(|node| node.bounds())
        .filter(|bar| {
            table
                .expand(1.0)
                .contains(egui::pos2(bar.x0 as f32, bar.y0 as f32))
        })
    {
        if bar.x1 - bar.x0 > bar.y1 - bar.y0 {
            view.max.y = table.max.y - strip;
        } else {
            view.max.x = table.max.x - strip;
        }
    }
    (table, view)
}

/// Squad open on /gd/ in a window `size` large, 72206 on a gold medal, with
/// three cells selected apart: 72208's GK, then 72206's GK and Pos.
fn three_cells(test: &str, size: egui::Vec2) -> (SaveView, Headless) {
    let path = gd_named(test);
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(size.x, size.y);
    draw(&mut window, &mut view);
    // The medals' answer put in place before the table asks for one, so that
    // no worker starts.
    let slot = slot_of(&view, 722, 72206);
    let mut medals = vec![None; 40];
    medals[usize::from(slot)] = Some(Medal::Gold);
    let key = MedalKey {
        revision: view.session.as_ref().unwrap().revision(),
        team: 722,
        ruleset: view.rules.as_ref().expect("the ruleset").key.clone(),
    };
    view.medals.result = Some((key, medals));
    press_squad(&mut window, &mut view);
    pick_cells(
        &mut window,
        &mut view,
        &[
            ("P72208", "GK", false),
            ("P72206", "GK", true),
            ("P72206", "Pos", true),
        ],
    );
    assert!(
        view.medals.pending.is_none(),
        "premise: no worker reads the medals"
    );
    (view, window)
}

/// `three_cells`' washes: 72206's Pos, his GK and 72208's.
fn three_washes(shapes: &[egui::epaint::ClippedShape], visuals: &egui::Visuals) -> [egui::Rect; 3] {
    let (mut washed, _) = selection_paint(shapes, visuals);
    washed.sort_by(|a, b| (a.min.x, a.min.y).partial_cmp(&(b.min.x, b.min.y)).unwrap());
    washed.try_into().expect("three cells are washed")
}

// Scrolled both ways, by no whole number of points, the table still reads as
// one: the frozen columns, the headings, the lines, the selection, the
// sorted column's tint and a medal's outline each stand where the scrolled
// cells and the names say they do. The two GK cells are the scroll area's
// own; everything else is painted over it.
#[test]
fn a_scrolled_tables_parts_line_up() {
    let (mut view, mut window) = three_cells("squad_bands_scrolled", egui::vec2(1224.0, 500.0));
    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, "GK"), &mut view);
    let names = |nodes: &[accesskit::Node]| -> Vec<String> {
        squad_rows(nodes)
            .into_iter()
            .map(|(_, name)| name)
            .collect()
    };
    let nodes = draw(&mut window, &mut view);
    let row = names(&nodes).iter().position(|name| name == "P72206");
    let row = row.expect("72206's row") as f32;
    scroll(&mut window, &mut view, egui::vec2(-61.4, -44.3));
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (table, inner) = table_and_view(&window, &nodes, &shapes);
    assert!(inner.max.y < table.max.y, "premise: a bar under the rows");
    let painted = texts(&shapes, table);
    let [pos, gk, gk_below] = three_washes(&shapes, &visuals);

    // 72206's Pos stands on his row, and his name in the middle of it.
    assert_same_span(pos.y_range(), gk.y_range(), "72206's Pos and GK");
    let name = text(&painted, "P72206").rect;
    assert!((name.center().y - gk.center().y).abs() < 1.0, "his name");

    // The selected rows' # and Name are filled from the frame's left to Pos.
    let mut picked = fills(&shapes, table, visuals.selection.bg_fill);
    picked.sort_by(|a, b| (a.min.y, a.min.x).partial_cmp(&(b.min.y, b.min.x)).unwrap());
    assert_eq!(picked.len(), 4, "two cells on each of the two rows");
    let faint = palette(&visuals).faint_fill;
    let first_line = shapes.iter().position(|clipped| match &clipped.shape {
        egui::Shape::LineSegment { stroke, .. } => stroke.color == faint,
        _ => false,
    });
    for cell in &picked {
        let filled = last_fill(&shapes, visuals.selection.bg_fill, cell.center());
        assert!(filled < first_line, "a filled cell hides no line");
    }
    for (cells, body) in picked.chunks(2).zip([gk, gk_below]) {
        assert_same_span(cells[0].y_range(), body.y_range(), "a filled #");
        assert_same_span(cells[1].y_range(), body.y_range(), "a filled Name");
        assert_near(cells[0].min.x, table.min.x, "#'s left");
        assert_near(cells[0].max.x, name.min.x - 4.0, "#'s right");
        assert_near(cells[1].min.x, name.min.x - 4.0, "Name's left");
        assert_near(cells[1].max.x, pos.min.x, "Name's right");
    }

    // His medal's outline stands inside his Pos cell.
    let outline = egui::Rect::from_min_max(
        pos.min + egui::vec2(1.0, 1.0),
        pos.max - egui::vec2(1.0, 2.0),
    );
    assert_eq!(medal_outlines(&shapes, outline).len(), 1, "the medal");

    // The GK heading stands over the GK cells, and the tint under them, from
    // the first row's top to the last one's bottom.
    let heading = heading_bounds(&nodes, "GK");
    assert_near(heading.x0 as f32, gk.min.x, "the GK heading's left");
    assert_near(heading.x1 as f32, gk.max.x, "the GK heading's right");
    let tint = visuals.extreme_bg_color.lerp_to_gamma(faint, 0.5);
    let tinted: Vec<egui::Rect> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == tint => Some(shape.rect),
            _ => None,
        })
        .collect();
    assert_eq!(tinted.len(), 1, "one sorted column");
    assert_same_span(tinted[0].x_range(), gk.x_range(), "the tint");
    let first = gk.min.y - row * 20.0;
    assert_near(tinted[0].min.y, first, "the tint's top");
    assert_near(tinted[0].max.y, first + 23.0 * 20.0, "the tint's bottom");

    // The frozen columns end at Pos's right, where an edge runs from under
    // the groups' names down; the other edges stand right of it, one of
    // them at GK, its group's first column.
    let edge = visuals.widgets.noninteractive.bg_stroke.color;
    let edges = down(&lines(&shapes, inner, edge));
    let number = heading_bounds(&nodes, "#");
    assert_near(edges[0].0, pos.max.x, "the frozen columns' edge");
    assert_near(edges[0].1, number.y0 as f32, "its top");
    for &(x, _, bottom) in &edges {
        assert!(x >= edges[0].0, "an edge at {x}, under the frozen columns");
        assert_near(bottom, inner.max.y, "an edge's bottom");
    }
    assert!(
        edges.iter().any(|&(x, ..)| (x - gk.min.x).abs() < 0.02),
        "no edge at GK's left in {edges:?}"
    );

    // No group's edge stands past the table's right end, on the scroll bar or
    // in the window's margin.
    let window_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, window.screen);
    for (x, top, _) in down(&lines(&shapes, window_rect.expand(1.0e5), edge)) {
        assert!(
            top < table.min.y - 0.5 || x < inner.max.x,
            "an edge at {x}, past {}",
            inner.max.x
        );
    }

    // Two lines cross the headings, and one runs between each two rows in
    // view, none past the bar.
    let crossing = across(&lines(&shapes, table, faint));
    let mut rows: Vec<f32> = painted
        .iter()
        .filter(|text| text.text.starts_with("P72"))
        .map(|text| text.rect.center().y)
        .collect();
    rows.sort_by(f32::total_cmp);
    let mut expected: Vec<f32> = rows
        .windows(2)
        .map(|pair| (pair[0] + pair[1]) / 2.0)
        .filter(|&y| y > number.y1 as f32)
        .collect();
    let last = rows.last().expect("rows in view") + 10.0;
    assert!(last > inner.max.y + 1.0, "premise: the last row is cut");
    expected.splice(0..0, [number.y0 as f32, number.y1 as f32]);
    assert_eq!(crossing.len(), expected.len(), "{crossing:?} {expected:?}");
    for (line, expected) in crossing.iter().zip(&expected) {
        assert!(
            (line - expected).abs() < 1.0,
            "a line at {line}, not {expected}"
        );
    }

    // The groups' names stand over the line that parts them from the headings,
    // and both are cut at the frozen columns' edge.
    let general = text(&painted, "General info");
    let middle = (table.min.y + number.y0 as f32) / 2.0;
    assert!((general.rect.center().y - middle).abs() < 1.0, "its row");
    for heading in column_headings(&nodes).iter().skip(3) {
        for text in painted.iter().filter(|text| text.text == heading.0) {
            if text.rect.center().y < number.y1 as f32 {
                assert_near(text.clip.min.x, pos.max.x, "where a heading is cut");
            }
        }
    }
    assert_near(general.clip.min.x, pos.max.x, "where a group's name is cut");

    // The players' names are cut where the headings end and at the scroll bar.
    for name in painted.iter().filter(|text| text.text.starts_with("P72")) {
        assert_near(name.clip.min.y, number.y1 as f32, "a name's top cut");
        assert_near(name.clip.max.y, inner.max.y, "a name's bottom cut");
    }

    // The table's border is painted over the headings' band.
    let border = shapes.iter().rposition(|clipped| match &clipped.shape {
        egui::Shape::Rect(shape) => shape.rect == table && shape.stroke.color == edge,
        _ => false,
    });
    let band = last_fill(
        &shapes,
        visuals.panel_fill,
        table.min + egui::vec2(5.0, 5.0),
    );
    assert!(band.is_some() && border > band, "{border:?} over {band:?}");
}

// The active Pos cell half under the headings, or half under the bar, is cut
// there with no border along the cut, its other three sides drawn.
#[test]
fn an_active_pos_cell_that_is_cut_has_no_border_along_the_cut() {
    let (mut view, mut window) = squad_selection_window("squad_bands_active", 1224.0, 500.0);
    let visuals = window.ctx.global_style().visuals.clone();
    for (name, under_headings) in [("P72206", true), ("P72212", false)] {
        // Scrolled to where the cell shows whole, then to where it is cut.
        scroll(&mut window, &mut view, egui::vec2(0.0, 2000.0));
        scroll(&mut window, &mut view, egui::vec2(0.0, -60.0));
        press_cell(&mut window, &mut view, name, "Pos");
        let (nodes, shapes) = frame(&mut window, &mut view);
        let (_, inner) = table_and_view(&window, &nodes, &shapes);
        let cell = table_cell_bounds(&nodes, name, "Pos");
        let cut_at = if under_headings {
            heading_bounds(&nodes, "Pos").y1 as f32
        } else {
            inner.max.y
        };
        let middle = (cell.y0 + cell.y1) as f32 / 2.0;
        scroll(&mut window, &mut view, egui::vec2(0.0, cut_at - middle));

        let (nodes, shapes) = frame(&mut window, &mut view);
        let cell = table_cell_bounds(&nodes, name, "Pos");
        assert!(
            (cell.y0 as f32 + 5.0..cell.y1 as f32 - 5.0).contains(&cut_at),
            "premise: {name}'s cell from {} to {} is cut at {cut_at}",
            cell.y0,
            cell.y1
        );
        let borders: Vec<(egui::Rect, egui::Rect)> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.stroke.width == 2.0
                        && shape.stroke.color == visuals.selection.stroke.color =>
                {
                    Some((shape.rect, clipped.clip_rect))
                }
                _ => None,
            })
            .collect();
        let [(border, clip)] = borders[..] else {
            panic!("one active cell, not {borders:?}");
        };
        // The border runs inside its rect, so a side shows when the clip
        // reaches the rect's edge.
        let sides = [
            ("left", clip.min.x <= border.min.x),
            ("right", clip.max.x >= border.max.x),
            ("top", clip.min.y <= border.min.y),
            ("bottom", clip.max.y >= border.max.y),
        ];
        let cut_side = if under_headings { "top" } else { "bottom" };
        for (side, shows) in sides {
            assert_eq!(shows, side != cut_side, "{name}'s {side} side");
        }
        let clipped_at = if under_headings {
            clip.min.y
        } else {
            clip.max.y
        };
        assert_near(clipped_at, cut_at, "where the border is cut");
    }
}

// A group's name stands inside its own columns, however few and narrow they
// are, beside the frozen columns or at the end of a table that scrolls.
#[test]
fn a_groups_name_stands_inside_its_own_columns() {
    let official = aatf::official_file().replacen("[\"malicia\"]", "[\"malicia\", \"heading\"]", 1);
    let (before, rest) = official.split_once("tricks: [").expect("the tricks");
    let (_, after) = rest.split_once(']').expect("their end");
    let path = gd_named("squad_bands_names");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1224.0, 500.0);
    press_squad(&mut window, &mut view);
    let every_group = crate::settings::default_squad_groups();
    let alone = vec!["aside".to_owned()];
    // Without tricks, the two cards these rules give everyone for free.
    let free = &["Heading", "Malicia"][..];
    for (tricks, group, columns, groups) in [
        ("", "Free cards", free, &alone),
        (
            "\"scissors_feint\"",
            "Tricks",
            &["Scissors Feint"],
            &every_group,
        ),
        ("", "Free cards", free, &every_group),
    ] {
        view.squad_groups.clone_from(groups);
        let rules = format!("{before}tricks: [{tricks}]{after}");
        pick_imported(&mut view, &format!("{group}.4ccrules"), &rules);
        draw(&mut window, &mut view);
        scroll(&mut window, &mut view, egui::vec2(-10_000.0, 0.0));
        let (nodes, shapes) = frame(&mut window, &mut view);
        let (table, inner) = table_and_view(&window, &nodes, &shapes);
        let name = text(&texts(&shapes, table), group).rect;
        let cells: Vec<accesskit::Rect> = columns
            .iter()
            .map(|heading| heading_bounds(&nodes, heading))
            .collect();
        // Every column but the last keeps the width its own cells take, so a
        // lone column cannot show it.
        let own = (cells[0].x1 - cells[0].x0) * cells.len() as f64;
        assert!(
            cells.len() == 1 || own < f64::from(name.width()) + 8.0,
            "premise: {group}'s columns alone take {own}, its name {}",
            name.width()
        );
        let (left, right) = (cells[0].x0 as f32, cells[cells.len() - 1].x1 as f32);
        assert!(
            left >= table.min.x + 254.0 - 0.5 && right <= inner.max.x + 0.5,
            "premise: {group}'s columns are in view"
        );
        assert!(
            name.min.x >= left + 3.5 && name.max.x <= right - 3.5,
            "{group} from {} to {}, its columns from {left} to {right}",
            name.min.x,
            name.max.x
        );
    }
}

// In a window taller than the rows, the Pos cells' tint and the lines run
// from the headings to the last row and stop there, and only the sorted
// column has the tint.
#[test]
fn the_tint_and_the_lines_end_at_the_last_row() {
    let (mut view, mut window) = three_cells("squad_bands_tall", egui::vec2(1224.0, 900.0));
    for sorted in [None, Some("Pos"), Some("GK")] {
        if let Some(heading) = sorted {
            let nodes = draw(&mut window, &mut view);
            click(&mut window, heading_node(&nodes, heading), &mut view);
        }
        let (nodes, shapes) = frame(&mut window, &mut view);
        let visuals = window.ctx.global_style().visuals.clone();
        let (table, inner) = table_and_view(&window, &nodes, &shapes);
        let [pos, gk, _] = three_washes(&shapes, &visuals);
        let painted = texts(&shapes, table);
        let mut rows: Vec<f32> = painted
            .iter()
            .filter(|text| text.text.starts_with("P72"))
            .map(|text| text.rect.center().y)
            .collect();
        rows.sort_by(f32::total_cmp);
        assert_eq!(rows.len(), 23, "premise: every row is in view");
        // The rows' ends, from 72206's: his is one of them.
        let above = rows.iter().filter(|&&y| y < pos.min.y).count() as f32;
        let top = pos.min.y - above * 20.0;
        let bottom = top + 23.0 * 20.0;
        assert!(bottom < inner.max.y - 20.0, "premise: room under the rows");

        let tint = visuals
            .extreme_bg_color
            .lerp_to_gamma(palette(&visuals).faint_fill, 0.5);
        let tinted = fills(&shapes, table, tint);
        let expected: Vec<egui::Rect> = match sorted {
            None => Vec::new(),
            Some("Pos") => vec![pos],
            _ => vec![gk],
        };
        assert_eq!(tinted.len(), expected.len(), "sorted by {sorted:?}");
        if sorted == Some("Pos") {
            let wash = visuals.selection.bg_fill.gamma_multiply(112.0 / 255.0);
            assert!(
                last_fill(&shapes, tint, pos.center()) < last_fill(&shapes, wash, pos.center()),
                "the tint is under the selected Pos's wash"
            );
        }
        for (tinted, cell) in tinted.iter().zip(expected) {
            assert_same_span(tinted.x_range(), cell.x_range(), "the tint");
            let rows = egui::Rangef::new(top, bottom);
            assert_same_span(tinted.y_range(), rows, "the tint");
        }

        let crossing = across(&lines(&shapes, table, palette(&visuals).faint_fill));
        assert_eq!(crossing.len(), 2 + 23, "the headings' two, one a row");
        assert_near(crossing[1], top, "the line under the headings");
        for (index, line) in crossing[2..].iter().enumerate() {
            let expected = top + (index as f32 + 1.0) * 20.0;
            assert_near(*line, expected, "the line under a row");
        }
    }
}

// The group's name waits at the frozen columns' edge while its columns are
// scrolled under them, then goes with the last of them: it never leaves its
// own columns.
#[test]
fn a_groups_name_leaves_with_its_last_column() {
    let (mut view, mut window) =
        squad_selection_window("squad_bands_group", 1224.0, DEFAULT_PANE.y);
    let edge = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke
        .color;
    // Main stats' first column, Captain, just under the frozen ones.
    let nodes = draw(&mut window, &mut view);
    let frozen = heading_bounds(&nodes, "Pos").x1 as f32;
    let captain = heading_bounds(&nodes, "Captain").x0 as f32;
    scroll(
        &mut window,
        &mut view,
        egui::vec2(frozen - captain - 5.0, 0.0),
    );
    let (mut waited, mut left, mut gone) = (0, 0, false);
    for _ in 0..40 {
        let (nodes, shapes) = frame(&mut window, &mut view);
        let (table, inner) = table_and_view(&window, &nodes, &shapes);
        let edges = down(&lines(&shapes, inner, edge));
        // The first edge past the frozen columns' own is the next group's.
        let next = edges.iter().find(|edge| edge.0 > frozen + 0.5);
        let next = next.expect("the next group's edge").0;
        let painted = texts(&shapes, table);
        let Some(name) = painted.iter().find(|text| text.text == "Main stats") else {
            // A screen reader must not find it either.
            gone = nodes.iter().all(|node| node.value() != Some("Main stats"));
            break;
        };
        if next - frozen >= name.rect.width() + 8.0 {
            let off = name.rect.min.x - (frozen + 4.0);
            assert!(off.abs() <= 0.5, "a name that waits, {off} off");
            waited += 1;
        } else {
            let off = name.rect.max.x - (next - 4.0);
            assert!(off.abs() <= 0.5, "a name that leaves, {off} off");
            left += 1;
        }
        scroll(&mut window, &mut view, egui::vec2(-17.0, 0.0));
    }
    assert!(
        waited > 1 && left > 1,
        "premise: {waited} waited, {left} left"
    );
    assert!(gone, "the name goes with its last column");
}

// The headings are painted over their band, and so over the cells scrolled
// under it: every one of them, the frozen columns' and the groups' included.
#[test]
fn every_heading_is_painted_over_the_band() {
    let (mut view, mut window) =
        squad_selection_window("squad_bands_order", 1224.0, DEFAULT_PANE.y);
    scroll(&mut window, &mut view, egui::vec2(-61.4, 0.0));
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (table, _) = table_and_view(&window, &nodes, &shapes);
    let row = heading_bounds(&nodes, "#");
    let band = egui::Rect::from_min_max(table.min, egui::pos2(table.max.x, row.y1 as f32));
    let filled = shapes.iter().rposition(|clipped| match &clipped.shape {
        egui::Shape::Rect(shape) => {
            shape.fill == visuals.panel_fill && band.contains(shape.rect.center())
        }
        _ => false,
    });
    let filled = filled.expect("the band's fill");
    let painted = texts(&shapes, band);
    let headings = column_headings(&nodes);
    assert!(headings.len() > 20, "premise: a table full of columns");
    let groups = ["General info", "Main stats", "Playable positions"];
    let in_view = headings
        .iter()
        .filter(|(_, cell)| (cell.x0 + cell.x1) / 2.0 < f64::from(table.max.x));
    let expected = in_view.map(|(text, _)| text.as_str()).chain(groups);
    for heading in expected {
        let last = painted.iter().rfind(|text| text.text == heading);
        let last = last.unwrap_or_else(|| panic!("{heading} is not painted"));
        assert!(last.at > filled, "{heading} is hidden by the band's fill");
    }
}

// The text typed stands in its cell when the table is scrolled, and takes the
// place of that cell's own text alone: the other rows keep their Pos, and
// the row keeps its Pos while another of its cells is typed in.
#[test]
fn the_text_typed_replaces_its_own_cells_text() {
    let (mut view, mut window) = squad_selection_window("squad_bands_typed", 1224.0, 500.0);
    let visuals = window.ctx.global_style().visuals.clone();
    for heading in ["Pos", "GK"] {
        scroll(&mut window, &mut view, egui::vec2(3000.0, 3000.0));
        scroll(&mut window, &mut view, egui::vec2(-41.4, -33.3));
        press_cell(&mut window, &mut view, "P72206", heading);
        type_text(&mut window, &mut view, "7");
        let (nodes, shapes) = frame(&mut window, &mut view);
        assert!(view.squad_typing.is_some(), "premise: {heading} typed in");
        let (table, _) = table_and_view(&window, &nodes, &shapes);
        let (_, edged) = selection_paint(&shapes, &visuals);
        assert_eq!(edged.len(), 1, "one active cell");
        let row = text(&texts(&shapes, table), "P72206").rect.center().y;
        assert!((edged[0].center().y - row).abs() < 1.0, "on 72206's row");
        let typed = seen(&shapes, &visuals, edged[0]);
        let typed: Vec<&Text> = typed.iter().filter(|text| !text.text.is_empty()).collect();
        assert_eq!(typed.len(), 1, "the typed text alone in {heading}");
        assert_eq!(typed[0].text, "7");
        assert_near(typed[0].rect.min.x, edged[0].min.x + 4.0, "its left");
        let field = nodes
            .iter()
            .find(|node| node.role() == Role::TextInput && node.value() == Some("7"))
            .and_then(accesskit::Node::bounds)
            .expect("the field typed in");
        assert_near(field.x1 as f32, edged[0].max.x, "the field's right");
        assert!((typed[0].rect.center().y - row).abs() < 1.0, "its height");

        let pos = heading_bounds(&nodes, "Pos");
        let pos = egui::Rangef::new(pos.x0 as f32, pos.x1 as f32);
        for (name, shown) in [("P72206", heading != "Pos"), ("P72208", true)] {
            let row = text(&texts(&shapes, table), name).rect.center().y;
            let cell = egui::Rect::from_x_y_ranges(pos, row - 5.0..=row + 5.0);
            let codes = seen(&shapes, &visuals, cell);
            assert_eq!(
                codes.iter().any(|text| text.text == "CB"),
                shown,
                "{name}'s position while {heading} is typed in"
            );
        }
        press_release(&mut window, egui::pos2(2.0, 2.0), |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
    }
}

// The text typed in a cell half scrolled under the headings and the frozen
// columns is cut where they begin.
#[test]
fn the_text_typed_is_cut_at_the_bands() {
    let (mut view, mut window) = squad_selection_window("squad_bands_cut", 1224.0, 500.0);
    press_cell(&mut window, &mut view, "P72206", "GK");
    type_text(&mut window, &mut view, "7");
    let nodes = draw(&mut window, &mut view);
    let cell = table_cell_bounds(&nodes, "P72206", "GK");
    let edge = heading_bounds(&nodes, "Pos");
    // The digit, 4 points into the cell, brought to the corner of the two
    // bands.
    let to_corner = egui::vec2(
        (edge.x1 - (cell.x0 + 8.0)) as f32,
        (edge.y1 - (cell.y0 + cell.y1) / 2.0) as f32,
    );
    scroll(&mut window, &mut view, to_corner);
    let (_, shapes) = frame(&mut window, &mut view);
    assert!(view.squad_typing.is_some(), "premise: still typed in");
    let corner = egui::pos2(edge.x1 as f32, edge.y1 as f32);
    let around = egui::Rect::from_center_size(corner, egui::vec2(24.0, 24.0));
    let typed = texts(&shapes, around);
    let typed = text(&typed, "7");
    assert!(typed.rect.contains(corner), "premise: the digit is cut");
    assert_near(typed.clip.min.x, corner.x, "cut at the frozen columns");
    assert_near(typed.clip.min.y, corner.y, "cut at the headings");
}

// A press on a frozen cell is read where the table is scrolled to: on Pos it
// takes the row's Pos, on a name the row in the active cell's column.
#[test]
fn a_frozen_press_finds_its_row_in_a_scrolled_table() {
    let (mut view, mut window) = squad_selection_window("squad_bands_press", 1224.0, 500.0);
    pick(&mut window, &mut view, "P72205", "GK");
    let column = view.squad_cell.column;
    scroll(&mut window, &mut view, egui::vec2(-61.4, -47.3));
    press_cell(&mut window, &mut view, "P72208", "Name");
    let slot = slot_of(&view, 722, 72208);
    assert_eq!(
        (view.squad_cell.slot, view.squad_cell.column),
        (slot, column)
    );
    press_cell(&mut window, &mut view, "P72209", "Pos");
    let slot = slot_of(&view, 722, 72209);
    assert_eq!((view.squad_cell.slot, view.squad_cell.column), (slot, 0));
}

// Down on Pos scrolls the table to the row it reaches and leaves its columns
// where they were scrolled to.
#[test]
fn moving_down_pos_scrolls_the_rows_alone() {
    let (mut view, mut window) = squad_selection_window("squad_bands_reveal", 1224.0, 500.0);
    pick(&mut window, &mut view, "P72205", "Pos");
    // Farther than the frozen columns are wide.
    scroll(&mut window, &mut view, egui::vec2(-300.0, 0.0));
    let nodes = draw(&mut window, &mut view);
    let gk = heading_bounds(&nodes, "GK").x0;
    let row = label_bounds(&nodes, "P72205").y0;
    for _ in 0..12 {
        typing::press(&mut window, &mut view, egui::Key::ArrowDown);
    }
    let nodes = draw(&mut window, &mut view);
    let slot = view.squad_cell.slot;
    let id = view.session.as_ref().unwrap().slot_player(722, slot);
    let reached = format!("P{}", id.expect("a player's row"));
    let (_, shapes) = frame(&mut window, &mut view);
    let (_, inner) = table_and_view(&window, &nodes, &shapes);
    assert!(
        label_bounds(&nodes, &reached).y1 <= f64::from(inner.max.y),
        "{reached}, twelve rows down, is in view"
    );
    assert!(
        nodes
            .iter()
            .filter(|node| node.value() == Some("P72205"))
            .all(|node| node.bounds().unwrap().y0 < row - 20.0),
        "premise: the rows were scrolled"
    );
    assert_eq!(heading_bounds(&nodes, "GK").x0, gk, "GK stays");
}

// In a window wider than the table, the headings' band and the rows' lines end
// at the last column's right.
#[test]
fn a_wide_windows_band_ends_at_the_last_column() {
    let (mut view, mut window) =
        squad_selection_window("squad_bands_wide", 12000.0, DEFAULT_PANE.y);
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (table, _) = table_and_view(&window, &nodes, &shapes);
    let headings = column_headings(&nodes);
    let last = headings.last().expect("a last column").1.x1 as f32;
    assert!(last < table.max.x - 100.0, "premise: the window is wider");
    let band = fills(&shapes, table, visuals.panel_fill);
    assert_eq!(band.len(), 1, "the headings' band");
    assert_near(band[0].max.x, last, "its right");
    for line in lines(&shapes, table, palette(&visuals).faint_fill) {
        assert_near(line[0].x.max(line[1].x), last, "a line's right");
    }
}

// An upward heading's first letter stands on the same line whatever space its
// shape leaves before it, 18 points over the row's bottom.
#[test]
fn the_upward_headings_start_on_one_line() {
    let (mut view, mut window) =
        squad_selection_window("squad_bands_start", 1600.0, DEFAULT_PANE.y);
    let (nodes, shapes) = frame(&mut window, &mut view);
    let row = heading_bounds(&nodes, "#");
    let mut spaces: Vec<f32> = Vec::new();
    for clipped in &shapes {
        if let egui::Shape::Text(shape) = &clipped.shape
            && shape.angle != 0.0
        {
            spaces.push(shape.galley.mesh_bounds.min.x);
            let start = shape.visual_bounding_rect().max.y;
            assert_near(start, row.y1 as f32 - 18.0, &shape.galley.job.text);
        }
    }
    assert!(spaces.len() > 20, "premise: a row of upward headings");
    assert!(
        spaces.iter().any(|&space| space >= 0.5) && spaces.iter().any(|&space| space < 0.5),
        "premise: some letters leave a space before them: {spaces:?}"
    );
}

// The sorted column's heading is a third of the way from the panel's fill to a
// button's, under its text, and the heading beside it keeps the panel's.
#[test]
fn the_sorted_heading_is_a_third_of_the_way_to_a_buttons_fill() {
    let (mut view, mut window) =
        squad_selection_window("squad_bands_sorted", 1224.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, "GK"), &mut view);
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let fill = fill_at(&shapes, heading_bounds(&nodes, "GK")).expect("a fill");
    let (panel, button) = (visuals.panel_fill, visuals.widgets.inactive.bg_fill);
    for channel in 0..3 {
        let (from, to) = (f32::from(panel[channel]), f32::from(button[channel]));
        assert!((to - from).abs() > 9.0, "premise: the two fills differ");
        let expected = from + (to - from) / 3.0;
        assert!(
            (f32::from(fill[channel]) - expected).abs() <= 1.0,
            "{fill:?} between {panel:?} and {button:?}"
        );
    }
    let cell = heading_bounds(&nodes, "GK");
    let middle = egui::pos2(
        ((cell.x0 + cell.x1) / 2.0) as f32,
        ((cell.y0 + cell.y1) / 2.0) as f32,
    );
    let (table, _) = table_and_view(&window, &nodes, &shapes);
    let headings = texts(&shapes, table.with_max_y(cell.y1 as f32));
    assert!(
        last_fill(&shapes, fill, middle) < Some(text(&headings, "GK").at),
        "the heading's text is over its fill"
    );
    assert_eq!(
        fill_at(&shapes, heading_bounds(&nodes, "CB")),
        Some(panel),
        "CB's heading, which the table is not sorted by"
    );
}

/// Squad open on /gd/ in a window `size` large, Live AATF holding one rule
/// against 72203's name, one against his Pos and one against his Age.
fn marked(test: &str, size: egui::Vec2) -> (SaveView, Headless) {
    let (mut view, mut window) = squad_selection_window(test, size.x, size.y);
    let slot = Some(slot_of(&view, 722, 72203));
    view.live_aatf = true;
    let kinds = [
        aatf::ViolationKind::NoTier { heights: vec![] },
        aatf::ViolationKind::RegisteredNotA { rated_a: vec![] },
        aatf::ViolationKind::Age {
            age: 99,
            min: 15,
            max: 50,
        },
    ];
    let rules = kinds.map(|kind| violation(slot, aatf::Severity::Error, kind));
    let result = held_result(&view, 722, rules.into());
    live_result_held(&mut window, &mut view, result);
    (view, window)
}

/// The texts the window gains when the pointer rests at `at`: a tooltip's.
fn tip(window: &mut Headless, view: &mut SaveView, at: egui::Pos2) -> Vec<String> {
    let mut resting = |at: egui::Pos2| -> Vec<String> {
        let moved = vec![egui::Event::PointerMoved(at)];
        window.frame(moved, |ui| show(ui, view, &|| Vec::new()));
        // A few frames, for the tooltip to open and be measured.
        idle_frames(window, view, 5);
        draw(window, view)
            .iter()
            .filter_map(|node| node.value().map(str::to_owned))
            .collect()
    };
    let away = resting(egui::Pos2::ZERO);
    let mut over = resting(at);
    for text in away {
        if let Some(at) = over.iter().position(|value| *value == text) {
            over.swap_remove(at);
        }
    }
    over
}

// A frozen cell's tooltip names its own rules from one edge to the other: the
// name's over Name, the position's over Pos, none over #.
#[test]
fn the_tips_of_the_frozen_cells_end_at_their_edges() {
    let (mut view, mut window) = marked("squad_bands_tips", egui::vec2(1224.0, DEFAULT_PANE.y));
    let nodes = draw(&mut window, &mut view);
    let row = label_bounds(&nodes, "P72203");
    let y = ((row.y0 + row.y1) / 2.0) as f32;
    for (heading, rule) in [
        ("#", None),
        ("Name", Some("Tier:")),
        ("Pos", Some("Registered position")),
    ] {
        let cell = heading_bounds(&nodes, heading);
        for x in [cell.x0 as f32 + 2.0, cell.x1 as f32 - 2.0] {
            let tip = tip(&mut window, &mut view, egui::pos2(x, y));
            match rule {
                None => assert!(tip.is_empty(), "over {heading} at {x}: {tip:?}"),
                Some(rule) => assert!(
                    tip.len() == 1 && tip[0].starts_with(rule),
                    "over {heading} at {x}: {tip:?}"
                ),
            }
        }
    }
}

// A tooltip opens under the pointer, not at the left end of the row or of the
// heading that shows it: over a name, over Pos, over a cell of the scrolled
// columns and at the right end of the `Cards held` heading, which spans every
// column of cards. Under a narrow heading, so that it hides none beside it.
#[test]
fn the_tips_open_under_the_pointer() {
    let (mut view, mut window) =
        marked("squad_bands_tip_place", egui::vec2(1224.0, DEFAULT_PANE.y));
    view.squad_groups = ["general", "positions", "skills"].map(str::to_owned).into();
    view.squad_cards = CardsShown::Owned;
    let nodes = draw(&mut window, &mut view);
    let row = label_bounds(&nodes, "P72203");
    let row_y = (row.y0 + row.y1) / 2.0;
    let run = heading_bounds(&nodes, "Cards held");
    assert!(run.x1 - run.x0 > 60.0, "premise: a wide heading: {run:?}");
    for (heading, y) in [
        ("Name", row_y),
        ("Pos", row_y),
        (info_strip::AGE_LABEL, row_y),
        ("Cards held", run.y1 - 4.0),
    ] {
        let x = heading_bounds(&nodes, heading).x1 - 4.0;
        let at = egui::pos2(x as f32, y as f32);
        let shown = tip(&mut window, &mut view, at);
        assert!(!shown.is_empty(), "premise: {heading} has a tip");
        let place = tip_rect(&window).min;
        // egui stands a tooltip on whole pixels.
        let off = place - (at + egui::vec2(0.0, 12.0));
        assert!(
            off.length() < 1.0,
            "{heading}: {place:?}, the pointer at {at:?}"
        );
    }
    // One reads upwards, the other across.
    for heading in [info_strip::AGE_LABEL, "GK"] {
        let bounds = heading_bounds(&nodes, heading);
        let at = egui::pos2(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        );
        let shown = tip(&mut window, &mut view, at);
        assert!(!shown.is_empty(), "premise: {heading} has a tip");
        let top = tip_rect(&window).min.y;
        assert!(top >= bounds.y1 as f32, "{heading}: {top} in {bounds:?}");
    }
}

/// Where the one open tooltip stands.
fn tip_rect(window: &Headless) -> egui::Rect {
    window.ctx.memory(|memory| {
        let layers = memory.areas().visible_layer_ids();
        let mut tips = layers
            .iter()
            .filter(|layer| layer.order == egui::Order::Tooltip);
        let tip = tips.next().expect("a tooltip is open");
        assert!(tips.next().is_none(), "one tooltip at a time");
        memory.area_rect(tip.id).expect("the tooltip was drawn")
    })
}

// A cell half scrolled under the headings gives its tooltip where it shows,
// and none through the heading over the rest of it.
#[test]
fn a_cell_under_the_headings_gives_no_tip_through_them() {
    let (mut view, mut window) = marked("squad_bands_covered", egui::vec2(1224.0, DEFAULT_PANE.y));
    // 72203 is the third row: two and a half rows up, half of it is hidden.
    scroll(&mut window, &mut view, egui::vec2(0.0, -50.0));
    let nodes = draw(&mut window, &mut view);
    let age = heading_bounds(&nodes, info_strip::AGE_LABEL);
    let row = label_bounds(&nodes, "P72203");
    let middle = (row.y0 + row.y1) / 2.0;
    assert!(
        (middle - age.y1).abs() < 1.5,
        "premise: half of it is hidden"
    );
    let at = |y: f64| egui::pos2(((age.x0 + age.x1) / 2.0) as f32, y as f32);
    let shown = tip(&mut window, &mut view, at(age.y1 + 4.0));
    assert!(
        shown.len() == 1 && shown[0].starts_with("Age:"),
        "premise: the cell's tip where it shows: {shown:?}"
    );
    let hidden = tip(&mut window, &mut view, at(age.y1 - 4.0));
    assert_eq!(hidden, [info_strip::AGE_LABEL], "the heading's own alone");
}

// A name's mark ends 4 points before Pos. Pos's stands in the middle of its
// cell, and so does a card's, behind the box, whichever of the three glyphs it
// is: they are not equally wide.
#[test]
fn the_marks_stand_at_the_names_end_and_in_the_middle_of_pos_and_of_a_card() {
    use aatf::Severity::{Error, Suggestion, Warning};
    let (mut view, mut window) = gd_cards("squad_bands_marks", &[72203]);
    let slot = Some(slot_of(&view, 722, 72203));
    view.live_aatf = true;
    view.live_suggestions = true;
    for (severity, glyph) in [
        (Error, "\u{2716}"),
        (Warning, "\u{26a0}"),
        (Suggestion, "\u{24d8}"),
    ] {
        let kinds = [
            aatf::ViolationKind::NoTier { heights: vec![] },
            aatf::ViolationKind::RegisteredNotA { rated_a: vec![] },
            aatf::ViolationKind::SkillCardCap { count: 1, max: 0 },
        ];
        let rules = kinds.map(|kind| violation(slot, severity, kind));
        let result = held_result(&view, 722, rules.into());
        let (nodes, shapes) = live_result_held(&mut window, &mut view, result);
        let row = label_bounds(&nodes, "P72203");
        let row = row.y0 as f32..=row.y1 as f32;
        let mark_in = |x0: f64, x1: f64| -> egui::Rect {
            let cell = egui::Rect::from_x_y_ranges(x0 as f32..=x1 as f32, row.clone());
            text(&texts(&shapes, cell), glyph).rect
        };
        let name = heading_bounds(&nodes, "Name");
        let mark = mark_in(name.x0, name.x1);
        assert!(mark.width() > 5.0, "premise: a mark of some width");
        assert_near(mark.max.x, name.x1 as f32 - 4.0, "the name's mark's right");

        let pos = heading_bounds(&nodes, "Pos");
        let middle = ((pos.x0 + pos.x1) / 2.0) as f32;
        let mark = mark_in(pos.x0, pos.x1);
        assert_near(mark.center().x, middle, "Pos's mark's middle");

        let card = cell_in_row(&nodes, "P72203", "Heading", Role::CheckBox);
        let card = card.bounds().expect("the box's bounds");
        let mark = mark_in(card.x0 - 6.0, card.x1 + 6.0);
        let middle = ((card.x0 + card.x1) / 2.0) as f32;
        assert_near(mark.center().x, middle, "the card's mark's middle");
    }
}

// A cell being typed in keeps its mark, in its middle as before. On the
// Playing style column the middle is clear of where a name's mark stands, 4
// points from the end; on the narrow number columns the two nearly meet.
#[test]
fn a_cell_typed_in_keeps_its_mark_in_the_middle() {
    let (mut view, mut window) =
        squad_selection_window("squad_bands_typed_mark", 1600.0, DEFAULT_PANE.y);
    let slot = Some(slot_of(&view, 722, 72203));
    view.live_aatf = true;
    let rule = violation(
        slot,
        aatf::Severity::Error,
        aatf::ViolationKind::PlayingStyleRange,
    );
    let result = held_result(&view, 722, vec![rule]);
    live_result_held(&mut window, &mut view, result);
    pick(&mut window, &mut view, "P72203", "Playing style");
    type_text(&mut window, &mut view, "G");
    let (_, shapes) = frame(&mut window, &mut view);
    assert!(view.squad_typing.is_some(), "premise: the cell is typed in");
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    let [cell] = edged[..] else {
        panic!("one active cell: {edged:?}")
    };
    assert!(cell.width() > 30.0, "premise: a wide column: {cell:?}");
    let mark = text(&texts(&shapes, cell), "\u{2716}").rect;
    assert_near(mark.center().x, cell.center().x, "the mark's middle");
}

// The `Cards held` heading and its chips: the heading starts at the frozen
// columns' edge once the run is partly scrolled under them, each chip has the
// frame's edge around it, and its text starts 5 points into it.
#[test]
fn the_held_cards_heading_and_chips() {
    let path = gd_named("squad_bands_held");
    let mut file = EditFile::load(&path).unwrap();
    for id in gd_ids(&file) {
        let player = file.player_mut(id).unwrap();
        player.skills = pes_savefile::model::PlayerSkills::default();
        for held in ["heading", "track_back", "pinpoint_crossing"] {
            let card = SKILLS.iter().position(|skill| *skill == held);
            player.skills.skills[card.expect("a skill")] = id == 72203;
        }
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    view.squad_groups = vec!["skills".to_owned()];
    view.squad_cards = CardsShown::Owned;
    // Narrower than the frozen columns and the run together.
    let mut window = Headless::sized(400.0, 500.0);
    press_squad(&mut window, &mut view);
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (table, inner) = table_and_view(&window, &nodes, &shapes);
    let chips = fills(&shapes, table, palette(&visuals).faint_fill);
    let chip = chips.iter().min_by(|a, b| a.min.x.total_cmp(&b.min.x));
    let chip = chip.expect("the first card's chip");
    let edge = visuals.widgets.noninteractive.bg_stroke.color;
    for chip in &chips {
        let edges: Vec<egui::Stroke> = medal_outlines(&shapes, *chip)
            .iter()
            .map(|outline| outline.stroke)
            .collect();
        assert_eq!(edges, [egui::Stroke::new(1.0, edge)], "{chip:?}'s edge");
    }
    let in_chip = texts(&shapes, *chip);
    assert_eq!(in_chip.len(), 1, "one card a chip");
    let (first, chip_text) = (in_chip[0].text.clone(), in_chip[0].rect);
    let run = heading_bounds(&nodes, "Cards held");
    let frozen = heading_bounds(&nodes, "Pos").x1;
    assert_near(
        run.x0 as f32,
        frozen as f32,
        "the run's heading, unscrolled",
    );
    assert_near(run.x1 as f32, inner.max.x, "its end, where the view's is");
    assert_near(chip.min.x, frozen as f32 + 2.0, "the chip in its cell");
    assert_near(chip_text.min.x, chip.min.x + 5.0, "the text in its chip");

    scroll(&mut window, &mut view, egui::vec2(-40.0, 0.0));
    let (nodes, shapes) = frame(&mut window, &mut view);
    let moved = text(&texts(&shapes, table), &first).rect;
    assert!(moved.min.x < chip_text.min.x - 30.0, "premise: scrolled");
    let run = heading_bounds(&nodes, "Cards held");
    assert_near(run.x0 as f32, frozen as f32, "the run's heading, scrolled");
    let heading = text(&texts(&shapes, table), "Cards held").rect;
    assert_near(heading.min.x, frozen as f32 + 4.0, "its text");
}
