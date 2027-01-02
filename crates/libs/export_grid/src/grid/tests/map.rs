//! The exports drawn as maps: a box's state and the cell it acts for, its pointer and its pin,
//! the lines, the dimming, the head, the scroll and the legend.

use std::sync::LazyLock;

use egui::accesskit::{Node, Role};
use egui::epaint::{CubicBezierShape, RectShape};
use egui::{Event, Shape, Stroke, Vec2};

use super::*;
use crate::cells::Open;
use crate::testing::bounds;
use crate::{ExportMap, MapBox, MapKind, MapLine, Maps, map_legend, show_maps};

mod head;
mod lines;

const CO: &str = "co Midcup Map";
const A: &str = "a Midcup Grid";
/// The row's own options, as the grid shows them, and the maps' longer ones.
const SHORT: &[&str] = &["Full", "Midcup"];
const LONG: &[&str] = &["Full export", "Midcup export"];
/// A pause after which a click is the first of its own.
const APART: f64 = 1.0;
/// A spot between the two columns of boxes, where nothing takes the pointer.
const MIDDLE: Pos2 = pos2(640.0, 300.0);
/// The pin badge's radius.
const BADGE: f32 = 7.0;

/// The cell at `index` of a row of these tests: they have one line of one group.
fn place(index: usize) -> Place {
    Place::Position {
        line: 0,
        group: 0,
        index,
    }
}

/// A cell in `state` with `outline`; its double-click opens the folder its text names.
fn cell(text: &str, state: CellState, outline: Option<Outline>) -> Position {
    Position::Cell(Box::new(Cell {
        outline,
        open: Some(folder(text)),
        ..Cell::new(text, state)
    }))
}

fn folder(name: &str) -> Open {
    Open::Folder(name.into())
}

/// The export `key` of the team `label`, with `cells`.
fn export(key: &str, label: &str, cells: Vec<Position>) -> Row {
    Row {
        key: key.to_owned(),
        label: Cell {
            to: Some(format!("exports/{key}")),
            ..Cell::new(label, CellState::FullOk)
        },
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![cells],
        }]),
        ..team_row()
    }
}

/// A box over the cells at `cells`, in the middle of its section.
fn a_box(text: &str, kind: MapKind, cells: &[usize]) -> MapBox {
    MapBox {
        text: text.to_owned(),
        note: None,
        kind,
        cells: cells.iter().map(|&index| place(index)).collect(),
        ends_section: false,
    }
}

/// `item` as the last of its section.
fn last(item: MapBox) -> MapBox {
    MapBox {
        ends_section: true,
        ..item
    }
}

fn a_line(from: usize, to: usize) -> MapLine {
    MapLine {
        from,
        to,
        information: false,
    }
}

/// /co/'s export, every cell ready: players 01 and 02, the kits GK and K1, the Note and what is
/// left out.
fn co_row() -> Row {
    let cells = ["01", "02", "GK", "K1", "Note", "1 out"];
    let ready = |text| cell(text, CellState::FullOk, None);
    export(CO, "/co/", cells.map(ready).into())
}

/// `co_row`'s map: a line of every kind, and one that is only information.
fn co_map() -> ExportMap {
    ExportMap {
        old_name: "old_exports/co Midcup Map".to_owned(),
        old: vec![
            a_box("Faces/XXX01 - Player 01", MapKind::Players, &[0]),
            last(a_box("Faces/XXX02 - Player 02", MapKind::Items, &[1])),
            a_box("Kit Configs/", MapKind::Kits, &[2, 3]),
            a_box("co Note.txt", MapKind::TeamFiles, &[4]),
            a_box("Readme.txt", MapKind::LeftOut, &[5]),
        ],
        upgraded: vec![
            a_box("Players/01 - Player 01", MapKind::Players, &[0]),
            last(a_box("Players/02 - Player 02", MapKind::Players, &[1])),
            a_box("Kits/g1", MapKind::Kits, &[2]),
            a_box("Kits/p1", MapKind::Kits, &[3]),
            a_box("colors.txt", MapKind::TeamFiles, &[4]),
            a_box("Not carried", MapKind::LeftOut, &[5]),
        ],
        lines: vec![
            a_line(0, 0),
            a_line(1, 1),
            a_line(2, 2),
            a_line(2, 3),
            MapLine {
                information: true,
                ..a_line(3, 2)
            },
            a_line(3, 4),
            a_line(4, 5),
        ],
    }
}

/// `row`'s cell at `index`.
fn cell_mut(row: &mut Row, index: usize) -> &mut Cell {
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("the row is lines")
    };
    let Position::Cell(cell) = &mut lines[0].groups[0][index] else {
        unreachable!("the position holds a cell")
    };
    cell
}

/// The maps of a few exports in a headless window, with a detail window kept from one frame to
/// the next.
struct View {
    window: Headless,
    detail: Detail,
    rows: Vec<Row>,
    maps: Vec<ExportMap>,
    checking: Checking<'static>,
    running: bool,
    /// Whether every label's menu is open.
    menu_open: bool,
    colouring: Colouring,
    /// How far the maps' left edge stands from the window's.
    left: f32,
}

impl View {
    fn new(exports: Vec<(Row, ExportMap)>) -> View {
        let window = Headless::new();
        window.ctx.all_styles_mut(|style| {
            style.scroll_animation = egui::style::ScrollAnimation::none();
            style.interaction.tooltip_delay = 0.0;
        });
        let (rows, maps) = exports.into_iter().unzip();
        View {
            window,
            detail: Detail::default(),
            rows,
            maps,
            checking: Checking::NoRow,
            running: false,
            menu_open: false,
            colouring: Colouring::Status,
            left: 0.0,
        }
    }

    /// /co/'s export alone, changed by `change`.
    fn co(change: impl FnOnce(&mut Row)) -> View {
        let mut row = co_row();
        change(&mut row);
        View::new(vec![(row, co_map())])
    }

    fn frame(&mut self, events: Vec<Event>) -> (GridResponse, Drawn) {
        let painting = Painting {
            checking: self.checking,
            running: self.running,
            colouring: self.colouring,
            ..Painting::default()
        };
        let maps = Maps {
            columns: &COLUMNS,
            rows: &self.rows,
            maps: &self.maps,
            titles: ["Old export", "Upgraded export"],
            options: LONG,
        };
        let mut sources = Sources {
            catalog: &[],
            pictures: &mut |_| None,
            label_menu: &mut |_, _| self.menu_open,
            fixes: &|_, _| None,
        };
        let detail = &mut self.detail;
        let left = self.left;
        self.window.frame_with(events, |ui| {
            let room = ui.max_rect().with_min_x(ui.max_rect().left() + left);
            ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
                show_maps(ui, "maps", &maps, painting, detail, &mut sources)
            })
            .inner
        })
    }

    fn idle(&mut self) -> Drawn {
        self.frame(Vec::new()).1
    }

    /// The pointer moved to `pos`; the frame after it, which knows what is under it.
    fn hover(&mut self, pos: Pos2) -> Drawn {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.idle()
    }

    /// A click at `pos`, the first of its own, and what the frames after it drew.
    fn click(&mut self, pos: Pos2) -> (GridResponse, Drawn) {
        self.window.time += APART;
        self.idle();
        self.frame(press(pos));
        let (response, _) = self.frame(release(pos));
        self.idle();
        (response, self.idle())
    }

    /// What the second click of a double-click at `pos` returned, and what was drawn after it.
    fn double_click(&mut self, pos: Pos2) -> (GridResponse, Drawn) {
        self.click(pos);
        self.frame(press(pos));
        let (response, _) = self.frame(release(pos));
        self.idle();
        (response, self.idle())
    }

    /// A log line's click for the cell at `place` in the row keyed `row`, and what is drawn once
    /// the view has scrolled to it.
    fn go_to(&mut self, row: &str, place: Place) -> Drawn {
        let row = row.to_owned();
        self.detail.go_to(CellKey { row, place });
        // egui sets out on the scroll in the frame after the one that asks for it.
        for _ in 0..3 {
            self.idle();
            self.window.time += APART;
        }
        self.idle()
    }

    /// The wheel turned down by `steps`, each small enough for egui to scroll it at once.
    fn scroll(&mut self, steps: usize) -> Drawn {
        let step = wheel(MIDDLE, vec2(0.0, -7.0));
        self.frame(vec![step; steps].concat());
        self.idle()
    }
}

/// The title of the detail window on `/co/`'s cell `text`, if it is open.
fn shows(drawn: &Drawn, text: &str) -> bool {
    !drawn.all(&format!("/co/ {text}")).is_empty()
}

/// The pinned badges' centres.
fn badges(drawn: &Drawn) -> Vec<Pos2> {
    let circle = |shape: &Shape| match shape {
        Shape::Circle(circle) if circle.radius == BADGE => Some(circle.center),
        _ => None,
    };
    drawn.shapes.iter().filter_map(circle).collect()
}

/// Where a badge on the box at `rect` has its centre.
fn badge_on(rect: Rect) -> Pos2 {
    rect.right_top() + vec2(-2.0, 2.0)
}

/// The rectangles painted with no fill in a stroke of `width` and `colour`.
fn strokes(drawn: &Drawn, width: f32, colour: Color32) -> Vec<Rect> {
    let stroke = |shape: &Shape| match shape {
        Shape::Rect(RectShape {
            rect, fill, stroke, ..
        }) if fill.a() == 0 && stroke.width == width && stroke.color == colour => Some(*rect),
        _ => None,
    };
    drawn.shapes.iter().filter_map(stroke).collect()
}

/// The boxes a log line's click outlined.
fn outlined(drawn: &Drawn) -> Vec<Rect> {
    strokes(drawn, 2.0, dark().selection.stroke.color)
}

/// The square of the box at `rect`.
fn square(rect: Rect) -> Rect {
    let at = pos2(rect.left() + 10.0, rect.center().y - 7.0);
    Rect::from_min_size(at, Vec2::splat(14.0))
}

/// A cell's state and its ring.
type Shown = (CellState, Option<Outline>);

const ERROR: Shown = (CellState::FullOk, Some(Outline::Error));
const WARNING: Shown = (CellState::FullOk, Some(Outline::Warning));
const FAILED: Shown = (CellState::DoneWithErrors, None);
const BLOCKED: Shown = (CellState::Blocked, None);
const UNREAD: Shown = (CellState::Unchecked, None);
const READING: Shown = (CellState::Checking, None);
const READY: Shown = (CellState::FullOk, None);
const LISTED: Shown = (CellState::PartialOk, None);
const WARNED: Shown = (CellState::DoneWithWarnings, None);
const DONE: Shown = (CellState::Done, None);

// Each state stands second after the one it comes before, so neither the first cell always nor
// two neighbours swapped would do.
#[test]
fn a_box_shows_the_first_state_that_counts_and_acts_for_the_first_cell_in_it() {
    let visuals = dark();
    for (cells, checking, acts_for, state) in [
        ([BLOCKED, ERROR], false, 1, ERROR),
        ([BLOCKED, FAILED], false, 1, FAILED),
        ([UNREAD, BLOCKED], false, 1, BLOCKED),
        ([READING, UNREAD], false, 1, UNREAD),
        ([WARNING, READING], false, 1, READING),
        ([READY, WARNING], false, 1, WARNING),
        ([WARNED, READY], false, 1, READY),
        ([DONE, WARNED], false, 1, WARNED),
        ([BLOCKED, READY], false, 0, BLOCKED),
        ([DONE, DONE], false, 0, DONE),
        ([READY, LISTED], false, 0, READY),
        ([LISTED, READY], false, 0, LISTED),
        // While the row is being checked only a run's outcomes show.
        ([READY, ERROR], true, 0, READING),
        ([DONE, READY], true, 1, READING),
        ([READY, FAILED], true, 1, FAILED),
    ] {
        let case = format!("{cells:?}, checking {checking}");
        let texts = ["GK", "K1"];
        let positions = cells.iter().zip(texts);
        let positions = positions.map(|(&(state, ring), text)| cell(text, state, ring));
        let map = ExportMap {
            old: vec![a_box("Kit Configs/", MapKind::Kits, &[0, 1])],
            upgraded: Vec::new(),
            lines: Vec::new(),
            ..co_map()
        };
        let mut view = View::new(vec![(export(CO, "/co/", positions.collect()), map)]);
        view.checking = all_or_none(checking);
        let drawn = view.idle();
        let rect = drawn.one("Kit Configs/");
        let expected = look(state.0, state.1, &visuals);
        let fill = Some(expected.fill).filter(|fill| fill.a() > 0);
        assert_eq!(drawn.fill_at(square(rect)), fill, "{case}: the square");
        for (ring, colour) in [
            (Outline::Error, visuals.error_fg_color),
            (Outline::Warning, visuals.warn_fg_color),
        ] {
            let ringed = strokes(&drawn, 3.0, colour).contains(&square(rect));
            assert_eq!(ringed, state.1 == Some(ring), "{case}: the {ring:?} ring");
        }
        let (_, drawn) = view.click(rect.center());
        let open: Vec<_> = texts.iter().map(|text| shows(&drawn, text)).collect();
        assert_eq!(open, [acts_for == 0, acts_for == 1], "{case}: its window");
    }
}

#[test]
fn a_cell_the_row_no_longer_has_is_passed_over_and_a_box_with_none_takes_no_pointer() {
    let visuals = dark();
    let mut view = View::co(|row| {
        let RowBody::Lines(lines) = &mut row.body else {
            unreachable!("the row is lines")
        };
        // GK and the Note are gone; K1, the second kit, stays.
        lines[0].groups[0][2] = Position::Empty;
        lines[0].groups[0][4] = Position::Empty;
    });
    let drawn = view.idle();
    let (kits, note) = (drawn.one("Kit Configs/"), drawn.one("co Note.txt"));
    let ready = palette(&visuals).grid_full_ok;
    assert_eq!(drawn.fill_at(square(kits)), Some(ready));
    assert_eq!(drawn.fill_at(square(note)), Some(visuals.extreme_bg_color));
    let (_, drawn) = view.click(kits.center());
    assert!(shows(&drawn, "K1"), "premise: K1 is pinned");
    let (response, drawn) = view.double_click(note.center());
    assert_eq!(response, GridResponse::default());
    assert!(!shows(&drawn, "K1"), "a click on it is one on empty space");
    // The dimming `Kit Configs/` left behind ends first.
    view.window.time += APART;
    let drawn = view.idle();
    let painted = drawn.fill_at(drawn.one("Players/01 - Player 01"));
    assert_eq!(painted, Some(palette(&visuals).faint_fill), "nothing dims");
}

// The second kit is the wrong one, so `Kit Configs/` acts for it and not for its first cell.
#[test]
fn a_box_s_pointer_is_the_cell_s_it_acts_for() {
    let mut view = View::co(|row| cell_mut(row, 3).outline = Some(Outline::Error));
    let at = view.idle().one("Kit Configs/").center();
    view.hover(at);
    view.window.time += 0.2;
    view.idle();
    let drawn = view.idle();
    assert!(shows(&drawn, "K1") && !shows(&drawn, "GK"), "a hover");
    assert!(badges(&drawn).is_empty(), "a hover pins nothing");

    let (_, drawn) = view.click(at);
    assert!(shows(&drawn, "K1") && !badges(&drawn).is_empty(), "a click");
    let (_, drawn) = view.click(at);
    assert!(!shows(&drawn, "K1") && badges(&drawn).is_empty(), "another");

    let other = view.idle().one("Faces/XXX01 - Player 01").center();
    // Clicked first: empty space, which leaves nothing pinned, the box itself, or another.
    for first in [MIDDLE, at, other] {
        let before = badges(&view.click(first).1);
        assert_eq!(before.is_empty(), first == MIDDLE, "premise: the pin");
        let (response, drawn) = view.double_click(at);
        assert_eq!(response.open, Some(folder("K1")), "{first:?}");
        assert_eq!(badges(&drawn), before, "{first:?}: the pin as it was");
        view.click(MIDDLE);
    }
}

#[test]
fn the_pin_and_the_outline_stand_on_every_box_that_acts_for_the_cell() {
    let mut view = View::co(|row| cell_mut(row, 3).outline = Some(Outline::Error));
    let drawn = view.idle();
    let boxes =
        |texts: &[&str]| -> Vec<Rect> { texts.iter().map(|text| drawn.one(text)).collect() };
    // `Kit Configs/` acts for K1 alone: it holds GK too, which `Kits/g1` acts for.
    for (index, stands_on) in [
        (3, boxes(&["Kit Configs/", "Kits/p1"])),
        (2, boxes(&["Kits/g1"])),
        (
            0,
            boxes(&["Faces/XXX01 - Player 01", "Players/01 - Player 01"]),
        ),
    ] {
        view.detail.go_to(CellKey {
            row: CO.to_owned(),
            place: place(index),
        });
        let drawn = view.idle();
        let centres: Vec<_> = stands_on.iter().map(|&rect| badge_on(rect)).collect();
        assert_eq!(badges(&drawn), centres, "cell {index}'s pin");
        assert_eq!(outlined(&drawn), stands_on, "cell {index}'s outline");
    }
}

// `Kits/g1` holds a second, wrong cell here, so neither box that holds GK acts for it.
#[test]
fn a_cell_no_box_acts_for_has_its_pin_on_every_box_that_holds_it() {
    let mut view = View::co(|row| cell_mut(row, 3).outline = Some(Outline::Error));
    view.maps[0].upgraded[2].cells = vec![place(2), place(3)];
    view.detail.go_to(CellKey {
        row: CO.to_owned(),
        place: place(2),
    });
    let drawn = view.idle();
    let holders = ["Kit Configs/", "Kits/g1"].map(|text| drawn.one(text));
    assert_eq!(badges(&drawn), holders.map(badge_on));
    assert_eq!(outlined(&drawn), holders);
}

/// One team's export of a single player, `slot`, with a box on each side.
fn one_player(key: &str, label: &str, slot: &str) -> (Row, ExportMap) {
    let cells = vec![cell(slot, CellState::FullOk, None)];
    let map = ExportMap {
        old_name: format!("old_exports/{key}"),
        old: vec![a_box(
            &format!("Faces/XXX{slot} - Player {slot}"),
            MapKind::Players,
            &[0],
        )],
        upgraded: vec![a_box(
            &format!("Players/{slot} - Player {slot}"),
            MapKind::Players,
            &[0],
        )],
        lines: vec![a_line(0, 0)],
    };
    (export(key, label, cells), map)
}

/// The length of the first of `dashes`, one line's, and of the gap after it. A dash that
/// passes a point of the curve is painted in two pieces that meet there.
fn first_dash(dashes: &[[Pos2; 2]]) -> [f32; 2] {
    let [start, mut end] = dashes[0];
    for &[from, to] in &dashes[1..] {
        if from != end {
            return [start.distance(end).round(), end.distance(from).round()];
        }
        end = to;
    }
    panic!("one dash alone")
}

/// The bottom of the title row over an unscrolled view, where the first export starts.
fn title_bottom(drawn: &Drawn) -> f32 {
    drawn.one("/co/").top()
}

// The cell's old box is the last of a side too tall for the view and its upgraded box the first
// of the other, then the other way round.
#[test]
fn a_go_to_brings_the_cell_s_old_box_into_view_under_the_title_row() {
    let slots: Vec<String> = (1..=23).map(|slot| format!("{slot:02}")).collect();
    let boxes = |folder: &str| -> Vec<MapBox> {
        let named = |(index, slot): (usize, &String)| {
            last(a_box(
                &format!("{folder}/{slot}"),
                MapKind::Players,
                &[index],
            ))
        };
        slots.iter().enumerate().map(named).collect()
    };
    let mut upgraded = boxes("Players");
    upgraded.reverse();
    let map = ExportMap {
        old: boxes("Faces"),
        upgraded,
        lines: Vec::new(),
        ..co_map()
    };
    let cells = slots.iter().map(|slot| cell(slot, CellState::FullOk, None));
    let mut view = View::new(vec![(export(CO, "/co/", cells.collect()), map)]);
    let title = title_bottom(&view.idle());
    let room = Rect::from_min_max(pos2(0.0, title), view.window.screen.to_pos2());
    let premise = view.idle();
    assert!(premise.all("Faces/23").is_empty(), "premise: out of view");

    let down = view.go_to(CO, place(22));
    let last_box = down.one("Faces/23");
    assert!(room.contains_rect(last_box), "{last_box:?} in {room:?}");
    assert!(down.all("Players/23").is_empty(), "its upgraded box is not");
    let up = view.go_to(CO, place(0)).one("Faces/01");
    assert!(
        room.contains_rect(up),
        "{up:?} under the title row, {room:?}"
    );
    view.go_to(CO, place(22));
    // The pinned label's window, on the right, is titled as the label reads.
    let head = view.go_to(CO, Place::Label).all("/co/")[0];
    assert_eq!(head.left(), 8.0, "premise: the label");
    assert!(room.contains_rect(head), "{head:?} under the title row");
}

// Each export's one cell stands at the same place in its row.
#[test]
fn a_go_to_and_a_pin_reach_the_boxes_of_their_own_export_alone() {
    let named = |slot| one_player(&format!("a {slot}"), "/a/", slot);
    let mut view = View::new(["01", "02", "03"].map(named).into());
    // Room for one export's boxes: with the next one's in view, these are over its top.
    view.window.screen.y = 110.0;
    let first = view.idle();
    let labels = first.all("/a/").into_iter();
    let title_bottom = labels
        .map(|label| label.top())
        .fold(f32::INFINITY, f32::min);
    let room = Rect::from_min_max(pos2(0.0, title_bottom), view.window.screen.to_pos2());
    let second = "Faces/XXX02 - Player 02";
    assert!(first.all(second).is_empty(), "premise: out of view");
    let at = view.go_to("a 02", place(0)).one(second);
    assert!(room.contains_rect(at), "{at:?} in {room:?}");

    view.window.screen.y = 600.0;
    let boxes = |drawn: &Drawn, slot: &str| {
        ["Faces/XXX", "Players/"]
            .map(|folder| drawn.one(&format!("{folder}{slot} - Player {slot}")))
    };
    // The first frame on the taller screen still has the scroll of the last one.
    view.idle();
    let drawn = view.idle();
    assert_eq!(badges(&drawn), boxes(&drawn, "02").map(badge_on));
    assert_eq!(outlined(&drawn), boxes(&drawn, "02"));

    // Left of the window that stands over the upgraded boxes' right end.
    let upgraded = boxes(&drawn, "03")[1];
    let (_, drawn) = view.click(upgraded.left_center() + vec2(20.0, 0.0));
    assert_eq!(badges(&drawn), boxes(&drawn, "03").map(badge_on));
    assert_eq!(outlined(&drawn), boxes(&drawn, "02"), "as it was");
}

#[test]
fn a_check_of_one_export_leaves_the_others_boxes_as_they_were() {
    static A_ROW: LazyLock<BTreeSet<String>> = LazyLock::new(|| BTreeSet::from([A.to_owned()]));
    let mut view = View::new(vec![(co_row(), co_map()), one_player(A, "/a/", "05")]);
    view.checking = Checking::Rows(&A_ROW);
    let drawn = view.idle();
    for (text, state) in [
        ("Kit Configs/", CellState::FullOk),
        ("Faces/XXX05 - Player 05", CellState::Checking),
    ] {
        let fill = look(state, None, &dark()).fill;
        assert_eq!(drawn.fill_at(square(drawn.one(text))), Some(fill), "{text}");
    }
}

#[test]
fn the_title_row_takes_the_click_over_a_box_scrolled_under_it_and_empty_space_unpins() {
    let mut exports = vec![(co_row(), co_map())];
    for slot in 1..=12 {
        exports.push(one_player(
            &format!("a {slot}"),
            "/a/",
            &format!("{slot:02} a"),
        ));
    }
    let mut view = View::new(exports);
    let first = view.idle();
    let titles = ["Old export", "Upgraded export"].map(|text| first.one(text));
    let boxes = ["Faces/XXX01 - Player 01", "Players/01 - Player 01"].map(|text| first.one(text));
    assert_eq!(
        titles.map(|rect| rect.left()),
        boxes.map(|rect| rect.left())
    );
    let player = boxes[0];
    let (_, drawn) = view.click(player.center());
    assert_eq!(badges(&drawn).len(), 2, "premise: pinned");
    let drawn = view.scroll(7);
    assert!(badges(&drawn).is_empty(), "covered with their boxes");
    let under = drawn.one("Faces/XXX01 - Player 01");
    let at = under.center();
    assert!(
        at.y > 0.0 && at.y < title_bottom(&first),
        "premise: under the title row, {at:?}"
    );
    assert_eq!(
        ["Old export", "Upgraded export"].map(|text| drawn.one(text)),
        titles
    );
    let (_, drawn) = view.click(at);
    assert!(
        shows(&drawn, "01"),
        "neither the box nor the empty space took it"
    );
    let (_, drawn) = view.click(MIDDLE);
    assert!(!shows(&drawn, "01"), "a click on empty space unpins");
}

// In the app's window the maps stand right of the sidebar.
#[test]
fn the_titles_stand_over_their_columns_in_a_pane_away_from_the_window_s_edge() {
    let mut view = View::co(|_| {});
    view.left = 56.0;
    let drawn = view.idle();
    for (title, under) in [
        ("Old export", "Faces/XXX01 - Player 01"),
        ("Upgraded export", "Players/01 - Player 01"),
    ] {
        assert_eq!(drawn.one(title).left(), drawn.one(under).left(), "{title}");
    }
    assert_eq!(drawn.one("Old export").left(), 64.0, "premise: moved");
}

#[test]
fn exports_taller_than_the_room_overflow_it_and_those_out_of_view_are_not_drawn() {
    // An export of one box is the head's 26, 6 under it, the box's 22, 3 under it and the 20
    // under an export.
    let exports = |count: usize| {
        let named = |slot| one_player(&format!("a {slot}"), "/a/", &format!("{slot:02}"));
        (1..=count).map(named).collect()
    };
    let mut view = View::new(exports(40));
    // The eighth export starts at 26.7 + 7 x 77 = 565.7 and its boxes at 597.7.
    view.window.screen.y = 590.0;
    let (response, drawn) = view.frame(Vec::new());
    assert!(response.overflows);
    assert_eq!(drawn.all("/a/").len(), 8, "the heads");
    assert!(drawn.all("Faces/XXX08 - Player 08").is_empty(), "its box");
    let lines = |shape: &&Shape| matches!(shape, Shape::CubicBezier(_));
    assert_eq!(drawn.shapes.iter().filter(lines).count(), 7, "the lines");
    // 63 points: the first export, 57 tall, is behind the title row, and the second below it.
    let drawn = view.scroll(9);
    assert!(!drawn.all("Faces/XXX02 - Player 02").is_empty(), "premise");
    assert!(drawn.all("Faces/XXX01 - Player 01").is_empty(), "hidden");

    let mut view = View::new(exports(2));
    view.window.screen.y = title_bottom(&View::co(|_| {}).idle()) + 2.0 * 77.0;
    assert!(
        !view.frame(Vec::new()).0.overflows,
        "exactly the room they take"
    );
    view.window.screen.y -= 1.0;
    assert!(view.frame(Vec::new()).0.overflows, "a point too many");
}

// 1280 less 8 at each side is 1264, and 38% of it 480.32.
#[test]
fn the_boxes_stand_in_two_columns_a_section_s_end_leaving_more_room() {
    let visuals = dark();
    let colours = palette(&visuals);
    let mut view = View::new(vec![(co_row(), co_map()), one_player(A, "/a/", "03")]);
    view.colouring = Colouring::Sizes;
    let drawn = view.idle();
    let titles = ["Old export", "Upgraded export"].map(|text| drawn.one(text).top());
    assert_eq!(titles, [8.0; 2], "2 and 6 under the view's top");
    let head = drawn.one("/co/");
    assert_eq!((head.left(), head.size()), (8.0, vec2(52.0, 26.0)));
    let fill = drawn.fill_at(head);
    assert_eq!(fill, Some(colours.grid_full_ok), "no Sizes colouring");
    let map = co_map();
    for (boxes, left, right) in [(&map.old, 8.0, 488.32), (&map.upgraded, 791.68, 1272.0)] {
        let mut top = head.bottom() + 6.0;
        for item in boxes {
            let rect = drawn.one(&item.text);
            for (edge, expected) in [
                (rect.left(), left),
                (rect.right(), right),
                (rect.top(), top),
                (rect.height(), 22.0),
            ] {
                assert!((edge - expected).abs() < 0.01, "{}: {rect:?}", item.text);
            }
            top += if item.ends_section { 37.0 } else { 25.0 };
            let kind = match item.kind {
                MapKind::Players => colours.map_players,
                MapKind::Items => colours.map_items,
                MapKind::Kits => colours.map_kits,
                MapKind::TeamFiles => colours.map_team_files,
                MapKind::LeftOut => colours.map_left_out,
            };
            let stripe = Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(4.0, 20.0));
            let painted = drawn.shapes.iter().any(|shape| {
                matches!(shape, Shape::Rect(shape)
                    if shape.fill == kind && shape.rect.min == stripe.min
                        && (shape.rect.size() - stripe.size()).length() < 0.01)
            });
            assert!(painted, "{}'s stripe", item.text);
            assert_eq!(drawn.fill_at(square(rect)), Some(colours.grid_full_ok));
            let edge = visuals.widgets.noninteractive.bg_stroke;
            let whole = strokes(&drawn, edge.width, edge.color).contains(&rect);
            assert_eq!(whole, item.kind != MapKind::LeftOut, "{}'s edge", item.text);
            let dashes = lines(&drawn, edge);
            let dashed = dashes
                .iter()
                .any(|dash| dash.iter().all(|&at| rect.contains(at)));
            assert_eq!(dashed, item.kind == MapKind::LeftOut, "{}", item.text);
        }
    }
    let lowest = drawn.one("Not carried").bottom();
    assert_eq!(
        drawn.one("/a/").top(),
        lowest + 23.0,
        "the room under an export"
    );

    let kits = drawn.one("Kit Configs/");
    let edge = visuals.selection.stroke.color;
    let drawn = view.hover(kits.center());
    assert_eq!(
        strokes(&drawn, 1.0, edge),
        [kits],
        "the edge under the pointer"
    );

    // The old side the taller one.
    view.maps[0].upgraded.truncate(1);
    view.maps[0].lines.clear();
    let drawn = view.hover(MIDDLE);
    let lowest = drawn.one("Readme.txt").bottom();
    assert_eq!(drawn.one("/a/").top(), lowest + 23.0);
}

/// Where the run of a text that starts with `start` is painted, and the text it reads.
fn run(drawn: &Drawn, start: &str) -> Option<(Rect, String)> {
    drawn.shapes.iter().find_map(|shape| match shape {
        Shape::Text(run) if run.galley.text().starts_with(start) => {
            let shown = run.galley.rows.iter().map(|row| row.text()).collect();
            Some((run.galley.rect.translate(run.pos.to_vec2()), shown))
        }
        _ => None,
    })
}

#[test]
fn a_box_s_note_gives_way_to_its_text_and_each_is_cut_with_an_ellipsis() {
    let mut view = View::co(|_| {});
    let note = "face, boots, gloves";
    // (the text's length, whether it is cut, the note as it reads)
    for (length, text_cut, whole_note) in [
        (10, false, Some(true)),
        (50, false, Some(false)),
        (60, false, None),
        (90, true, None),
    ] {
        let text = "P".repeat(length);
        let item = &mut view.maps[0].upgraded[0];
        (item.text, item.note) = (text.clone(), Some(note.to_owned()));
        let drawn = view.idle();
        // Its node reads the text whole.
        let rect = drawn.one(&text);
        let room = rect.shrink2(vec2(6.0, 0.0));
        let (painted, shown) = run(&drawn, "P").expect("the text is painted");
        assert_eq!(painted.left(), rect.left() + 30.0, "{length}");
        let off_middle = |text: Rect| (text.center().y - rect.center().y).abs();
        assert!(off_middle(painted) < 0.01, "{length}: {painted:?}");
        assert!(painted.right() <= room.right(), "{length}: {painted:?}");
        assert_eq!(shown.ends_with('…'), text_cut, "{length}: {shown}");
        let side = run(&drawn, "face");
        let read = side.as_ref().map(|(_, shown)| shown == note);
        assert_eq!(read, whole_note, "{length}: {side:?}");
        if let Some((side, shown)) = side {
            assert!(
                (side.right() - room.right()).abs() < 0.01,
                "{length}: {side:?}"
            );
            assert!(side.left() >= painted.right() + 6.0, "{length}: {side:?}");
            assert!(off_middle(side) < 0.01, "{length}: {side:?}");
            assert_eq!(shown.ends_with('…'), whole_note == Some(false));
            let colour = text_shape(&drawn, note).galley.job.sections[0].format.color;
            assert_eq!(colour, dark().weak_text_color(), "the note is weak");
        }
    }
}

#[test]
fn the_legend_names_the_lines_on_one_row_each_after_a_sample_of_its_own() {
    let mut window = Headless::new();
    let drawn = window.frame(Vec::new(), |ui| map_legend(ui, "legend"));
    let visuals = dark();
    let colours = palette(&visuals);
    // The first sample stands at the bar's margin of 8, each other one 16 after a name.
    let mut sample_left = 8.0;
    let row = drawn.one("players").center().y;
    let under = lines(&drawn, visuals.widgets.noninteractive.bg_stroke);
    let [[left, right]] = under[..] else {
        panic!("one line under the bar, not {under:?}")
    };
    assert_eq!((left.x, right.x), (0.0, 1280.0), "the whole width");
    assert!(left.y > drawn.one("players").bottom());
    for (name, colour, dash) in [
        ("players", colours.map_players, None),
        ("boots and gloves", colours.map_items, None),
        ("kits", colours.map_kits, None),
        ("team files", colours.map_team_files, None),
        ("not carried", colours.map_left_out, Some([5.0, 4.0])),
        ("information read", colours.map_team_files, Some([6.0, 5.0])),
    ] {
        let text = drawn.one(name);
        assert_eq!(text.center().y, row, "{name} on the row");
        let sample = pos2(text.left() - 4.0 - 22.0, row);
        assert!((sample.x - sample_left).abs() < 0.5, "{name}: {sample:?}");
        let solid = drawn.shapes.iter().any(|shape| {
            matches!(shape, Shape::CubicBezier(curve)
                if curve.points[0].distance(sample) < 1.0
                    && curve.stroke == Stroke::new(2.0, colour).into())
        });
        assert_eq!(solid, dash.is_none(), "{name}'s sample");
        let dashes = lines(&drawn, Stroke::new(2.0, colour));
        let first = dashes
            .iter()
            .position(|ends| ends[0].distance(sample) < 1.0);
        let measured = first.map(|first| first_dash(&dashes[first..]));
        assert_eq!(measured, dash, "{name}'s dash");
        sample_left = text.right() + 16.0;
    }

    let over_a_name = vec![Event::PointerMoved(drawn.one("kits").center())];
    window.frame(over_a_name, |ui| map_legend(ui, "legend"));
    let drawn = window.frame(Vec::new(), |ui| map_legend(ui, "legend"));
    assert_eq!(drawn.cursor, egui::CursorIcon::Default, "no text cursor");
}
