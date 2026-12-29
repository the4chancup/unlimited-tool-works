//! The toolbar's list of unsaved changes (SE-GUI-43): a click on the
//! `• unsaved changes` label opens the close prompt's table in a popup
//! under it, with none of the prompt's answers, and each closing path
//! closes it.

use pes_savefile::interchange::team_toml::TeamToml;
use pes_savefile::model::channel_to_show;

use super::interchange::{apply, export, picked};
use super::list::top_list_row;
use super::prompt::table_rows;
use super::*;
use crate::view::team::format_rgb;

/// The label's text.
const LABEL: &str = "\u{2022} unsaved changes";

/// The text of a row's X.
pub(super) const X: &str = "\u{d7}";

/// The nodes under the label's: egui hangs the popup's area there, so
/// these are the list's own cells (none while it is closed).
fn list_nodes(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> Vec<&accesskit::Node> {
    let by_id: HashMap<accesskit::NodeId, &accesskit::Node> =
        pairs.iter().map(|(id, node)| (*id, node)).collect();
    let (label, _) = only_pair(
        pairs,
        |node| node.role() == Role::Label && node.value() == Some(LABEL),
        &format!("the {LABEL:?} label"),
    )
    .expect("the label is drawn");
    let mut nodes = Vec::new();
    let mut stack = by_id[&label].children().to_vec();
    while let Some(id) = stack.pop() {
        let node = by_id[&id];
        stack.extend(node.children());
        nodes.push(node);
    }
    nodes
}

/// One frame of the view: the list's rows, empty while it is closed.
pub(super) fn list_rows(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(String, String, String)> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    table_rows(&list_nodes(&pairs))
}

/// A click on the label, then a frame for the popup's first sizing pass.
pub(super) fn click_label(window: &mut Headless, view: &mut SaveView) {
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let label = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(LABEL))
            .collect(),
        &format!("the {LABEL:?} label"),
    );
    click(window, label, view);
    window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
}

/// The list's item cell labeled `value` (the click target a row's item is
/// drawn as).
fn item(window: &mut Headless, view: &mut SaveView, value: &str) -> accesskit::Node {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    only(
        list_nodes(&pairs)
            .into_iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(value))
            .collect(),
        &format!("item {value:?}"),
    )
    .clone()
}

/// One frame of the open list: the label's bounds and the popup's outer
/// box, the frame's painted rect (the draft's `.chpop`: the menu's corner
/// radius, the panel's fill, the noninteractive stroke, painted inside the
/// box).
/// egui paints a shadowed frame as a `Shape::Vec` of the shadow and the
/// rect, so the shapes are walked into.
fn label_and_popup(window: &mut Headless, view: &mut SaveView) -> (accesskit::Rect, egui::Rect) {
    fn rects<'a>(shape: &'a egui::Shape, found: &mut Vec<&'a egui::epaint::RectShape>) {
        match shape {
            egui::Shape::Rect(rect) => found.push(rect),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| rects(shape, found)),
            _ => {}
        }
    }
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let label = label_bounds(&nodes, LABEL);
    let visuals = window.ctx.global_style().visuals.clone();
    let mut found = Vec::new();
    for clipped in &shapes {
        rects(&clipped.shape, &mut found);
    }
    let frames: Vec<egui::Rect> = found
        .into_iter()
        .filter(|rect| {
            rect.corner_radius == visuals.menu_corner_radius
                && rect.fill == visuals.panel_fill
                && rect.stroke == visuals.widgets.noninteractive.bg_stroke
        })
        .map(|rect| rect.rect)
        .collect();
    assert_eq!(frames.len(), 1, "one popup frame painted: {frames:?}");
    (label, frames[0])
}

/// Asserts that the value cell reading `text` among `nodes` paints its
/// swatch: a 12 × 12 rect filled `colour`, its corners the theme's radius,
/// its 1-point stroke the theme's swatch edge, 5 points left of the cell and
/// centred on its line. Returns the swatch's rect.
pub(super) fn assert_swatch_before(
    window: &Headless,
    nodes: &[&accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
    text: &str,
    colour: egui::Color32,
) -> egui::Rect {
    let cell = only(
        nodes
            .iter()
            .copied()
            .filter(|node| node.role() == Role::Label && node.value() == Some(text))
            .collect(),
        &format!("value cell {text:?}"),
    )
    .bounds()
    .unwrap_or_else(|| panic!("no value cell {text:?}"));
    let centre_y = (cell.y0 + cell.y1) / 2.0;
    let swatch = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.fill == colour
                    && (f64::from(rect.rect.center().y) - centre_y).abs() <= 1.0
                    && f64::from(rect.rect.max.x) <= cell.x0 + 0.5
                    && f64::from(rect.rect.max.x) >= cell.x0 - 8.0 =>
            {
                Some(rect)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no swatch filled {colour:?} left of {text:?} at {cell:?}"));
    assert_eq!(
        swatch.rect.size(),
        egui::vec2(12.0, 12.0),
        "the swatch is 12 x 12"
    );
    assert_eq!(
        swatch.corner_radius,
        window
            .ctx
            .global_style()
            .visuals
            .widgets
            .noninteractive
            .corner_radius
    );
    let edge = studio_core::theme::palette(&window.ctx.global_style().visuals).swatch_edge;
    assert_eq!(
        swatch.stroke,
        egui::Stroke::new(1.0, edge),
        "a 1-point dark edge"
    );
    assert!(
        (cell.x0 - f64::from(swatch.rect.max.x) - 5.0).abs() <= 0.5,
        "5 points before the cell: swatch {:?}, cell {cell:?}",
        swatch.rect
    );
    // The text is 14 points high: a swatch level with its top would be
    // centred 1 point above it.
    assert!(
        (f64::from(swatch.rect.center().y) - centre_y).abs() <= 0.25,
        "centred on the cell's line: swatch {:?}, cell {cell:?}",
        swatch.rect
    );
    swatch.rect
}

/// The 1-point horizontal segments in the separators' colour painted by a
/// scroll area inside `inside` (the popup's, the prompt's or a panel's
/// rect), each with its clip. The toolbar band's own separator, painted
/// behind them, is clipped to more than `inside` and left out.
fn separator_segments(
    window: &Headless,
    shapes: &[egui::epaint::ClippedShape],
    inside: egui::Rect,
) -> Vec<(egui::Rect, [egui::Pos2; 2])> {
    let separators = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke
        .color;
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke }
                if stroke.width == 1.0
                    && stroke.color == separators
                    && points[0].y == points[1].y
                    && inside.y_range().contains(clipped.clip_rect.top())
                    && inside.y_range().contains(clipped.clip_rect.bottom()) =>
            {
                Some((clipped.clip_rect, *points))
            }
            _ => None,
        })
        .collect()
}

/// The lines a member sees between the rows of the table in `inside`, top
/// to bottom, as (y, left, right): each `separator_segments` segment as far
/// as its clip and `inside` show it, those of one line that meet joined. A
/// line with a hole in it is two.
pub(super) fn separator_lines(
    window: &Headless,
    shapes: &[egui::epaint::ClippedShape],
    inside: egui::Rect,
) -> Vec<(f64, f64, f64)> {
    let mut seen: Vec<(f64, f64, f64)> = separator_segments(window, shapes, inside)
        .into_iter()
        .filter_map(|(clip, [a, b])| {
            let shown = clip.intersect(inside);
            let left = a.x.min(b.x).max(shown.left());
            let right = a.x.max(b.x).min(shown.right());
            (shown.y_range().contains(a.y) && left < right)
                .then(|| (f64::from(a.y), f64::from(left), f64::from(right)))
        })
        .collect();
    seen.sort_by(|a, b| a.partial_cmp(b).expect("drawn bounds"));
    let mut lines: Vec<(f64, f64, f64)> = Vec::new();
    for (y, left, right) in seen {
        match lines.last_mut() {
            Some(last) if (last.0 - y).abs() <= 0.5 && left <= last.2 + 0.5 => {
                last.2 = last.2.max(right);
            }
            _ => lines.push((y, left, right)),
        }
    }
    lines
}

/// The PES 21 fixture with player 70101's Height and Speed edited and
/// team 701's colour 1 set to the stored channels 10, 20, 30; the old
/// colour's stored channels.
pub(super) fn three_changes(test: &str) -> (SaveView, [u8; 3]) {
    let path = fixture(PesVersion::Pes21, test);
    let mut view = SaveView::new();
    view.open(&path);
    let mut edited = player_entry(&view, 70101);
    assert_eq!(edited.name, "PLACEHOLDER", "premise: the fixture name");
    assert_ne!(
        (edited.basic.height, edited.stats.speed),
        (170, 90),
        "premise: real changes"
    );
    edited.basic.height = 170;
    view.session.as_mut().unwrap().edit_player(1, edited);
    let mut edited = player_entry(&view, 70101);
    edited.stats.speed = 90;
    view.session.as_mut().unwrap().edit_player(2, edited);
    let mut team = team_entry(&view, 701);
    assert_eq!(display_name(&team.name), "/3/", "premise: the fixture team");
    let colors = team.colors.as_mut().expect("PES 21 stores team colours");
    let old = [colors[0].red, colors[0].green, colors[0].blue];
    assert_ne!(old, [10, 20, 30], "premise: a real change");
    colors[0].red = 10;
    colors[0].green = 20;
    colors[0].blue = 30;
    view.session.as_mut().unwrap().edit_team(3, team);
    (view, old)
}

// SE-GUI-43
#[test]
fn the_labels_click_lists_the_changes_without_the_prompts_answers() {
    let (mut view, old) = three_changes("changes_list_open");
    let old_speed = view
        .session
        .as_ref()
        .unwrap()
        .baseline_player(70101)
        .unwrap()
        .stats
        .speed;
    let mut window = Headless::new();
    assert!(
        list_rows(&mut window, &mut view).is_empty(),
        "premise: the list starts closed"
    );

    click_label(&mut window, &mut view);
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    let old_text = format_rgb(old);
    let new_text = "10 20 30";
    assert_eq!(
        table_rows(&nodes),
        [
            (
                "PLACEHOLDER · Height".to_owned(),
                "180".to_owned(),
                "170".to_owned()
            ),
            (
                "PLACEHOLDER · Speed".to_owned(),
                old_speed.to_string(),
                "90".to_owned()
            ),
            (
                "/3/ · Color 1".to_owned(),
                old_text.clone(),
                new_text.to_owned()
            ),
        ],
        "the prompt's three rows in its order"
    );
    assert!(
        !nodes.iter().any(|node| ["Save", "Discard", "Cancel"]
            .iter()
            .any(|answer| node.label() == Some(answer) || node.value() == Some(answer))),
        "none of the prompt's answers"
    );
    let buttons: Vec<Option<&str>> = nodes
        .iter()
        .filter(|node| node.role() == Role::Button)
        .map(|node| node.label())
        .collect();
    assert_eq!(
        buttons,
        [Some(X); 3],
        "the list's only buttons are its rows' X's (SE-GUI-74)"
    );
    // The swatches stay the shown 8-bit colours: the stored 10, 20, 30
    // as the picker's channels is 40, 81, 121.
    let [red, green, blue] = old.map(channel_to_show);
    assert_swatch_before(
        &window,
        &nodes,
        &shapes,
        &old_text,
        egui::Color32::from_rgb(red, green, blue),
    );
    assert_swatch_before(
        &window,
        &nodes,
        &shapes,
        new_text,
        egui::Color32::from_rgb(40, 81, 121),
    );
}

// A row's item is a click to what the row names — its player or its
// team — the list staying open, so a member can go through the changes
// one by one.
// SE-GUI-43
#[test]
fn a_rows_item_switches_to_its_player_or_team() {
    let (mut view, _) = three_changes("changes_list_switch");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let height = item(&mut window, &mut view, "PLACEHOLDER · Height");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(&height), "this player").as_deref(),
        Some("Click to switch to this player")
    );
    click(&mut window, &height, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 0)),
        "70101's row selected"
    );
    assert!(view.changes_list.is_some(), "the list stays open");
    assert_eq!(
        list_rows(&mut window, &mut view).len(),
        3,
        "and still lists the rows"
    );

    let colour = item(&mut window, &mut view, "/3/ · Color 1");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(&colour), "this team").as_deref(),
        Some("Click to switch to this team")
    );
    click(&mut window, &colour, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Team(701)),
        "the team's own row selected"
    );
    assert!(view.changes_list.is_some(), "the list stays open");

    // A `Player order` row's item selects the rostering team.
    let mut view = told_apart("changes_list_switch_order");
    let mut window = Headless::new();
    drag_row(&mut window, &mut view, "04 CB P04", "07 CB P07");
    click_label(&mut window, &mut view);
    let order = item(&mut window, &mut view, "/3/ · Player order");
    click(&mut window, &order, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Team(701)),
        "the team's own row selected"
    );
    assert!(view.changes_list.is_some(), "the list stays open");
}

/// The cursor a frame asks for with the pointer at `at`: a widget senses the
/// pointer from the frame after it moved there.
fn cursor_at(window: &mut Headless, view: &mut SaveView, at: egui::Pos2) -> egui::CursorIcon {
    let mut cursor = egui::CursorIcon::Default;
    for _ in 0..2 {
        cursor = window
            .frame(vec![egui::Event::PointerMoved(at)], |ui| {
                show(ui, view, &|| Vec::new());
                ui.ctx().output(|output| output.cursor_icon)
            })
            .0;
    }
    cursor
}

// Each kind of row the list holds, on Gameplan: its item's cursor, its
// tooltip and where its click goes. The number of an empty slot is its
// team's row, and a player on no roster has a row that switches nowhere. The
// close prompt's items take no click, so none shows the hand there.
// SE-GUI-123
#[test]
fn each_kind_of_row_goes_where_its_tooltip_says() {
    let mut view = told_apart("changes_list_every_kind");
    let path = view.session.as_ref().unwrap().path().to_path_buf();
    let mut file = EditFile::load(&path).unwrap();
    // 70123, on his team's last filled slot, taken off it.
    let last = &mut file.team_mut(701).unwrap().roster[22];
    assert_eq!(last.player_id, 70123, "premise: his slot");
    last.player_id = 0;
    file.player_mut(70123).unwrap().name = "UNROSTERED".to_owned();
    file.save(&path).unwrap();
    view.open(&path);
    view.selected = Some(Selection::Team(701));

    let session = view.session.as_mut().unwrap();
    for (key, id) in [(1, 70101), (2, 70123)] {
        edit_player(session, id, key, |player| player.basic.height = 190);
    }
    session.move_player(701, 3, 4);
    let mut team = session.file().team(701).unwrap().clone();
    assert_ne!(team.roster[1].number, 77, "premise: a real change");
    team.roster[1].number = 77;
    assert_ne!(team.roster[22].number, 88, "premise: a real change");
    team.roster[22].number = 88;
    team.tactics.presets[0].sliders.support_range ^= 1;
    session.edit_team(3, team);

    let (player, team) = (
        "Click to switch to this player",
        "Click to switch to this team",
    );
    let cases = [
        ("P01 · Height", Some((player, Selection::Player(701, 0)))),
        (
            "P02 · Shirt number",
            Some((player, Selection::Player(701, 1))),
        ),
        (
            "/3/ · Preset 1 · Support range",
            Some((team, Selection::Team(701))),
        ),
        ("/3/ · Slot 23's number", Some((team, Selection::Team(701)))),
        ("/3/ · Player order", Some((team, Selection::Team(701)))),
        ("UNROSTERED · Height", None),
    ];
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let mut listed: Vec<String> = list_rows(&mut window, &mut view)
        .into_iter()
        .map(|(item, _, _)| item)
        .collect();
    listed.sort_unstable();
    let mut expected = cases.map(|(name, _)| name);
    expected.sort_unstable();
    assert_eq!(listed, expected, "premise: a row of each kind");

    for (name, goes) in cases {
        // Another team, so every click has somewhere to go.
        view.selected = Some(Selection::Team(702));
        let at = centre(&item(&mut window, &mut view, name));
        let cursor = cursor_at(&mut window, &mut view, at);
        let tip = tooltip_containing(&mut window, &mut view, at, "Click to switch");
        press_release(&mut window, at, |ui| show(ui, &mut view, &|| Vec::new()));
        let (expected_cursor, expected_tip, expected_selection) = match goes {
            Some((tip, selection)) => (egui::CursorIcon::PointingHand, Some(tip), selection),
            // Text that can be selected, as any label.
            None => (egui::CursorIcon::Text, None, Selection::Team(702)),
        };
        assert_eq!(cursor, expected_cursor, "{name}: the cursor");
        assert_eq!(tip.as_deref(), expected_tip, "{name}: the tooltip");
        assert_eq!(view.selected, Some(expected_selection), "{name}: the click");
        assert!(view.changes_list.is_some(), "{name}: the list stays open");
    }

    crate::view::prompt::open(&mut view, crate::view::prompt::Pending::Close);
    draw(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let at = centre(only(
        super::prompt::dialog_nodes(&pairs, "Unsaved changes")
            .into_iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some("P01 · Height"))
            .collect(),
        "the prompt's item",
    ));
    assert_ne!(
        cursor_at(&mut window, &mut view, at),
        egui::CursorIcon::PointingHand,
        "the close prompt's item"
    );
}

// A row's click under a category that leaves the team out widens it to
// `All`, so the list still shows the row the click selected.
// SE-GUI-83
#[test]
fn a_rows_click_widens_a_category_leaving_the_team_out() {
    let (mut view, _) = three_changes("changes_list_category");
    view.team_category = TeamCategory::Vgl;
    let mut window = Headless::new();
    click_label(&mut window, &mut view);

    // The team change's row: `All` ticked and 701's own row selected,
    // listed by `selection::list` for the view.
    let colour = item(&mut window, &mut view, "/3/ · Color 1");
    click(&mut window, &colour, &mut view);
    assert_eq!(
        view.team_category,
        TeamCategory::All,
        "the category widened to All"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Team(701)),
        "the team's own row selected"
    );
    let file = view.session.as_ref().unwrap().file();
    assert!(
        selection::list(file, &view.team, &view.filter, view.team_category)
            .contains(&selection::ListRow::Team(701)),
        "701's row is listed"
    );
    assert_selected_row_in_clip(&mut window, &mut view);

    // A 701 player's stat row the same, with his `Selection::Player`:
    // VGL ticked again first, so the click widens it back to `All`.
    view.team_category = TeamCategory::Vgl;
    let height = item(&mut window, &mut view, "PLACEHOLDER · Height");
    click(&mut window, &height, &mut view);
    assert_eq!(
        view.team_category,
        TeamCategory::All,
        "the category widened again"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 0)),
        "70101's row selected"
    );
    assert_selected_row_in_clip(&mut window, &mut view);

    // A category that already holds the team stays: 701 is a 4cc team.
    view.team_category = TeamCategory::FourCc;
    let speed = item(&mut window, &mut view, "PLACEHOLDER · Speed");
    click(&mut window, &speed, &mut view);
    assert_eq!(
        view.team_category,
        TeamCategory::FourCc,
        "the category stays"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 0)),
        "70101's row selected"
    );
    assert_selected_row_in_clip(&mut window, &mut view);
}

// A row's click scrolls the list to the row it selects, `Nearest`: a
// change to a player of the save's last team — outside `VGL`, so the
// click widens the category to `All` — clicked with the list at its
// top, lands his row at the clip's bottom edge.
// SE-GUI-83
#[test]
fn a_rows_click_scrolls_the_list_to_its_row() {
    let path = fixture(PesVersion::Pes21, "changes_list_reveal");
    let mut view = SaveView::new();
    view.open(&path);
    view.team_category = TeamCategory::Vgl;
    // The save's last team's first rostered player, changed so the list
    // holds a row for him.
    let (last_id, slot, player_id) = {
        let file = view.session.as_ref().unwrap().file();
        let last_id = file
            .teams()
            .iter()
            .map(|team| team.id)
            .max()
            .expect("a last team");
        let (slot, roster_slot) = file
            .team(last_id)
            .unwrap()
            .roster
            .iter()
            .enumerate()
            .find(|(_, slot)| slot.player_id != 0)
            .expect("a rostered player");
        (
            last_id,
            u8::try_from(slot).expect("a roster is at most 40 slots"),
            roster_slot.player_id,
        )
    };
    assert!(
        !TeamCategory::Vgl.contains(last_id),
        "premise: the last team {last_id} is outside VGL"
    );
    let mut edited = player_entry(&view, player_id);
    edited.basic.height = if edited.basic.height == 170 { 171 } else { 170 };
    view.session.as_mut().unwrap().edit_player(1, edited);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);

    let name = display_name(&player_entry(&view, player_id).name);
    let row_item = item(&mut window, &mut view, &format!("{name} · Height"));
    click(&mut window, &row_item, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(last_id, slot)),
        "the click selected his row"
    );
    assert_eq!(
        view.team_category,
        TeamCategory::All,
        "the category widened to All"
    );
    let (bounds, clip) = assert_selected_row_in_clip(&mut window, &mut view);
    assert!(
        (bounds.y1 - f64::from(clip.bottom())).abs() <= 1.0,
        "his row at the clip's bottom edge, `Nearest` ({bounds:?} vs {clip:?})"
    );
}

// A team change's item clicked with the list at its top and the team's
// row below the clip: the click selects the team's own row, which rises
// to the list's top (`Top`) on the next frame. (The click landing the
// row at the clip's bottom edge instead would pass under `Nearest`.)
#[test]
fn a_team_rows_click_scrolls_the_list_to_its_row() {
    let (mut view, _) = three_changes("changes_list_team_reveal");
    // A colour change on 718 too: its row stands below the clip while
    // the list stands at its top.
    let mut team = team_entry(&view, 718);
    let colors = team.colors.as_mut().expect("PES 21 stores team colours");
    assert_ne!(
        [colors[0].red, colors[0].green, colors[0].blue],
        [10, 20, 30],
        "premise: a real change"
    );
    colors[0].red = 10;
    colors[0].green = 20;
    colors[0].blue = 30;
    view.session.as_mut().unwrap().edit_team(4, team);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        !nodes
            .iter()
            .any(|node| node.role() == Role::Button && node.label() == Some("718 /f/")),
        "premise: 718's row is below the clip"
    );

    let colour = item(&mut window, &mut view, "/f/ · Color 1");
    click(&mut window, &colour, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Team(718)),
        "premise: the team's own row selected"
    );
    let (bounds, clip) = assert_selected_row_in_clip(&mut window, &mut view);
    assert!(
        (bounds.y0 - f64::from(clip.top())).abs() <= 1.0,
        "718's row at the list's top, `Top` ({bounds:?} vs {clip:?})"
    );
}

// SE-GUI-43
#[test]
fn a_click_outside_esc_and_the_label_again_close_the_list() {
    let (mut view, _) = three_changes("changes_list_close");
    let revision = view.session.as_ref().unwrap().revision();
    let mut window = Headless::new();

    // A click on the pane's empty bottom-right corner, outside the list.
    click_label(&mut window, &mut view);
    assert_eq!(list_rows(&mut window, &mut view).len(), 3, "premise: open");
    press_release(&mut window, egui::pos2(1200.0, 740.0), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(view.changes_list.is_none(), "a click outside closes it");
    assert!(
        list_rows(&mut window, &mut view).is_empty(),
        "and nothing draws"
    );

    click_label(&mut window, &mut view);
    assert_eq!(list_rows(&mut window, &mut view).len(), 3, "premise: open");
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(view.changes_list.is_none(), "Esc closes it");
    assert!(list_rows(&mut window, &mut view).is_empty());

    click_label(&mut window, &mut view);
    assert_eq!(list_rows(&mut window, &mut view).len(), 3, "premise: open");
    click_label(&mut window, &mut view);
    assert!(view.changes_list.is_none(), "the label again closes it");
    assert!(list_rows(&mut window, &mut view).is_empty());

    assert_eq!(
        view.session.as_ref().unwrap().revision(),
        revision,
        "no path edited the save"
    );
}

// SE-GUI-43
#[test]
fn an_edit_or_the_edit_menus_undo_closes_the_list() {
    let (mut view, _) = three_changes("changes_list_edit");
    let mut window = Headless::new();

    click_label(&mut window, &mut view);
    assert_eq!(list_rows(&mut window, &mut view).len(), 3, "premise: open");
    let mut edited = player_entry(&view, 70101);
    assert_ne!(edited.basic.age, 33, "premise: a real change");
    edited.basic.age = 33;
    view.session.as_mut().unwrap().edit_player(4, edited);
    assert!(
        list_rows(&mut window, &mut view).is_empty(),
        "another edit closes it"
    );
    assert!(view.changes_list.is_none());

    // The age edit undone, the list back at its three rows.
    assert!(view.session.as_mut().unwrap().undo(), "the age is undone");
    click_label(&mut window, &mut view);
    assert_eq!(list_rows(&mut window, &mut view).len(), 3, "premise: open");
    // The click opening the Edit menu is outside the list too, so the list
    // is closed before Undo is chosen: the rows after it are what only
    // the Undo can change.
    choose(&mut window, &mut view, "Edit", "Undo");
    assert!(
        view.changes_list.is_none(),
        "the Edit menu's Undo closes it"
    );
    assert!(list_rows(&mut window, &mut view).is_empty());

    click_label(&mut window, &mut view);
    let rows = list_rows(&mut window, &mut view);
    assert_eq!(
        rows.iter().map(|row| row.0.as_str()).collect::<Vec<_>>(),
        ["PLACEHOLDER · Height", "PLACEHOLDER · Speed"],
        "the colour undone, the list two rows long"
    );
}

// SE-GUI-43
#[test]
fn the_labels_hover_shows_the_pointing_hand_and_the_tooltip() {
    let (mut view, _) = three_changes("changes_list_hover");
    let mut window = Headless::new();
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let at = centre(
        nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(LABEL))
            .expect("the label is drawn"),
    );
    let cursor = |window: &mut Headless, view: &mut SaveView| {
        window
            .frame(vec![egui::Event::PointerMoved(at)], |ui| {
                show(ui, view, &|| Vec::new());
                ui.ctx().output(|output| output.cursor_icon)
            })
            .0
    };
    cursor(&mut window, &mut view);
    assert_eq!(
        cursor(&mut window, &mut view),
        egui::CursorIcon::PointingHand
    );
    assert_eq!(
        tooltip_containing(&mut window, &mut view, at, "Lists the changes").as_deref(),
        Some("Lists the changes since the save was opened or last saved")
    );
}

/// A PES 21 save open with the heights of team 701's 23 players edited:
/// one row each, more than the list shows at once.
fn team_wide_change(test: &str) -> SaveView {
    let path = fixture(PesVersion::Pes21, test);
    let mut view = SaveView::new();
    view.open(&path);
    let edits: Vec<PlayerEntry> = team_entry(&view, 701)
        .roster
        .iter()
        .filter(|slot| slot.player_id != 0)
        .map(|slot| {
            let mut entry = player_entry(&view, slot.player_id);
            entry.basic.height = if entry.basic.height == 170 { 171 } else { 170 };
            entry
        })
        .collect();
    assert_eq!(edits.len(), 23, "premise: 701's 23 players");
    view.session.as_mut().unwrap().edit_players(edits);
    view
}

// A team-wide edit lists more rows than fit: the table stops at 240
// points, so the popup's box is no taller than that and its frame, and
// the rows past it scroll.
// SE-GUI-43
#[test]
fn a_team_wide_edits_list_stops_at_240_points_and_scrolls() {
    let mut view = team_wide_change("changes_list_cap");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke
        .width;
    let most = 240.0 + 2.0 * (8.0 + stroke);
    assert!(
        popup.height() <= most + 0.5,
        "the box is at most {most} tall: {popup:?}"
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    let track = list_track(&nodes);
    assert!(
        (track.y1 - track.y0 - 240.0).abs() <= 0.5,
        "a scroll bar as high as the table: {track:?}"
    );
    let shown = item_cells(&nodes).len();
    assert!(shown < 23, "{shown} of the 23 rows show at once");
    // The values are heights, narrower than their columns' heads, which
    // then set the columns' widths.
    let head = |text: &str| {
        nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(text))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("the {text} head"))
    };
    let (old, new) = (head("Old value"), head("New value"));
    let gap = f64::from(window.ctx.global_style().spacing.item_spacing.x);
    assert!(
        (new.x0 - old.x1 - gap).abs() <= 0.25,
        "New value one gap right of the Old value head: {old:?}, {new:?}"
    );
}

/// A PES 21 save open with player 70101 renamed to 52 letters, a change
/// whose row is wider than the room right of the label.
fn long_name_change(test: &str) -> SaveView {
    let path = fixture(PesVersion::Pes21, test);
    let mut view = SaveView::new();
    view.open(&path);
    let mut edited = player_entry(&view, 70101);
    assert_ne!(edited.name, "W".repeat(52), "premise: a real change");
    edited.name = "W".repeat(52);
    view.session.as_mut().unwrap().edit_player(1, edited);
    view
}

/// The popup's outer box is the draft's `.chpop` width, 460 to 640
/// points with its margins and stroke counted in: three short rows hold
/// it at the 460 floor.
#[test]
fn the_list_is_460_points_wide_with_its_margins() {
    let (mut view, _) = three_changes("changes_list_width");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    assert!(
        (popup.width() - 460.0).abs() <= 0.5,
        "the outer box is 460 wide: {popup:?}"
    );
}

// A window narrower than the long row holds the box at 8
// points inside it at each side, and the row scrolls sideways inside.
// SE-GUI-43
#[test]
fn a_window_narrower_than_the_row_spans_it_and_scrolls() {
    let mut view = long_name_change("changes_list_narrow_window");
    // 720 leaves the label clickable (it ends near 719) and stays
    // narrower than the long row.
    let mut window = Headless::sized(720.0, DEFAULT_PANE.y);
    click_label(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    // The table is wider than the box: it scrolls sideways.
    assert!(
        list_nodes(&pairs).iter().any(|node| {
            node.role() == Role::ScrollBar
                && node.bounds().is_some_and(|b| b.x1 - b.x0 > b.y1 - b.y0)
        }),
        "premise: the rows overflow the box's width"
    );
    let (_, popup) = label_and_popup(&mut window, &mut view);
    assert!(
        (popup.left() - 8.0).abs() <= 0.5,
        "8 points inside the window's left edge: {popup:?}"
    );
    assert!(
        (popup.right() - (720.0 - 8.0)).abs() <= 0.5,
        "8 points inside the window's right edge: {popup:?}"
    );
}

// The list opens 3 points under the label at its left edge
// where the window has room; a row wider than the room right of the
// label makes the list as wide as that row, slid left so its right
// edge is 8 points inside the window's and its left edge is left of
// the label, and nothing scrolls sideways (the draft's
// `changesPopup`).
// SE-GUI-43
#[test]
fn the_list_opens_under_the_label_at_its_left_edge() {
    let (mut view, _) = three_changes("changes_list_place");
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    click_label(&mut window, &mut view);
    let (label, popup) = label_and_popup(&mut window, &mut view);
    assert!(
        label.x0 + 460.0 < 1600.0,
        "premise: the list fits right of the label"
    );
    assert!(
        (f64::from(popup.left()) - label.x0).abs() <= 0.5,
        "the left edges meet: popup {popup:?}, label {label:?}"
    );
    assert!(
        (f64::from(popup.top()) - (label.y1 + 3.0)).abs() <= 0.5,
        "3 points under the label: popup {popup:?}, label {label:?}"
    );

    let mut view = long_name_change("changes_list_slide");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (label, popup) = label_and_popup(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        !list_nodes(&pairs).iter().any(|node| {
            node.role() == Role::ScrollBar
                && node.bounds().is_some_and(|b| b.x1 - b.x0 > b.y1 - b.y0)
        }),
        "as wide as its table, nothing scrolls sideways"
    );
    assert!(
        popup.width() > 640.0,
        "the row past the old 640-point cap: {popup:?}"
    );
    assert!(
        f64::from(popup.left()) < label.x0,
        "its left edge left of the label: popup {popup:?}, label {label:?}"
    );
    assert!(
        (popup.right() - (DEFAULT_PANE.x - 8.0)).abs() <= 0.5,
        "slid left to 8 points inside the window's edge: popup {popup:?}, label {label:?}"
    );
    assert!(
        (f64::from(popup.top()) - (label.y1 + 3.0)).abs() <= 0.5,
        "still 3 points under the label: popup {popup:?}, label {label:?}"
    );
}

/// The PES 21 fixture with team 701's first eight players named `P01` to
/// `P08`, the player's edited flag set, without which the game shows no
/// edited name, and 171 to 178 cm tall, open on team 701's list: the
/// fixture's placeholders are identical records, which a drag would trade
/// without a trace.
fn told_apart(test: &str) -> SaveView {
    let path = fixture(PesVersion::Pes21, test);
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for n in 1..=8u8 {
        let player = file.player_mut(70100 + u32::from(n)).unwrap();
        player.name = format!("P{n:02}");
        player.edit_flags.player = true;
        player.basic.height = 170 + n;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(701);
    view
}

/// Drags the list's row labeled `from` onto the row labeled `onto`.
fn drag_row(window: &mut Headless, view: &mut SaveView, from: &str, onto: &str) {
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let (from, onto) = (centre(row(&nodes, from)), centre(row(&nodes, onto)));
    drag(window, from, onto, view);
}

/// The rows of the toolbar's list and of the close prompt, asserted the
/// same: the list opened by a click on its label and closed by another,
/// then the prompt opened as the window's close opens it, and cancelled.
fn both_lists(window: &mut Headless, view: &mut SaveView) -> Vec<(String, String, String)> {
    click_label(window, view);
    let listed = list_rows(window, view);
    click_label(window, view);
    assert!(view.changes_list.is_none(), "the list closed again");
    crate::view::prompt::open(view, crate::view::prompt::Pending::Close);
    window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let prompted = table_rows(&super::prompt::dialog_nodes(&pairs, "Unsaved changes"));
    // Esc cancels the prompt; a frame without it lets its modal layer go,
    // which holds the shortcuts dead while it stands.
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, view, &|| Vec::new()),
    );
    assert!(view.prompt.is_none(), "the prompt cancelled");
    window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    assert_eq!(
        listed, prompted,
        "the list and the prompt hold the same rows"
    );
    listed
}

/// A `Player order` row of team 701 (`/3/`), its two sides' lines.
fn order_row(old: &[&str], new: &[&str]) -> (String, String, String) {
    (
        "/3/ · Player order".to_owned(),
        old.join("\n"),
        new.join("\n"),
    )
}

/// The session lists no group of moved places.
fn no_moves(view: &SaveView) -> bool {
    let session = view.session.as_ref().expect("a save is open");
    session
        .unsaved_changes()
        .expect("the changes compare")
        .moves
        .is_empty()
}

/// The row of the drag from place 04 onto 07: P04 lands on 07, P05 to
/// P07 shift one place up.
fn drag_04_to_07() -> (String, String, String) {
    order_row(
        &["04 P04", "05 P05", "06 P06", "07 P07"],
        &["04 P05", "05 P06", "06 P07", "07 P04"],
    )
}

// SE-GUI-73
#[test]
fn a_dragged_player_is_one_player_order_row() {
    let mut view = told_apart("changes_list_move");
    let mut window = Headless::new();

    // The drag from 04 onto 07: one row, and no player has one.
    drag_row(&mut window, &mut view, "04 CB P04", "07 CB P07");
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        &row_labels(&nodes)[3..7],
        ["04 CB P05 ●", "05 CB P06 ●", "06 CB P07 ●", "07 CB P04 ●"],
        "premise: the drag moved P04 onto 07"
    );
    assert_eq!(both_lists(&mut window, &mut view), [drag_04_to_07()]);

    // The moved player's Height edited: that row and his one Height row,
    // its old value his own.
    let mut edited = player_entry(&view, 70107);
    assert_eq!(edited.basic.height, 174, "premise: P04's height moved");
    let file_height = view
        .session
        .as_ref()
        .unwrap()
        .baseline_player(70107)
        .unwrap()
        .basic
        .height;
    assert_ne!(file_height, 174, "premise: the file's 07 is another height");
    edited.basic.height = 190;
    view.session.as_mut().unwrap().edit_player(1, edited);
    let height_row = (
        "P04 · Height".to_owned(),
        "174".to_owned(),
        "190".to_owned(),
    );
    assert_eq!(
        both_lists(&mut window, &mut view),
        [height_row.clone(), drag_04_to_07()]
    );

    // The Height undone, then the move: the list holds the order row, then
    // nothing, and the label is gone with the last change.
    choose(&mut window, &mut view, "Edit", "Undo");
    assert_eq!(both_lists(&mut window, &mut view), [drag_04_to_07()]);
    choose(&mut window, &mut view, "Edit", "Undo");
    assert!(!view.is_dirty(), "the move undone, nothing is unsaved");
    // A clean save shows no list to read: the session's own answer, which
    // the list's rows are made from, holds no moved group either.
    assert!(no_moves(&view), "the move undone: no moved group is left");

    // P02's Height edited, then P02 dragged onto 03, then the drag undone:
    // his Height row stays his, under his name, against the file's Height
    // on his own id.
    let mut edited = player_entry(&view, 70102);
    assert_ne!(edited.basic.height, 190, "premise: a real change");
    assert_ne!(
        player_entry(&view, 70103).basic.height,
        190,
        "premise: the record the drag puts on 02 is another height"
    );
    edited.basic.height = 190;
    view.session.as_mut().unwrap().edit_player(2, edited);
    drag_row(&mut window, &mut view, "02 CB P02 ●", "03 CB P03");
    let height_row = (
        "P02 · Height".to_owned(),
        "172".to_owned(),
        "190".to_owned(),
    );
    assert_eq!(
        both_lists(&mut window, &mut view),
        [
            height_row.clone(),
            order_row(&["02 P02", "03 P03"], &["02 P03", "03 P02"])
        ],
        "his one Height row beside the order row"
    );
    choose(&mut window, &mut view, "Edit", "Undo");
    assert_eq!(
        both_lists(&mut window, &mut view),
        [height_row],
        "the drag undone: the Height row alone"
    );
    // The Height undone too, so the clauses below start from the file.
    choose(&mut window, &mut view, "Edit", "Undo");
    assert!(!view.is_dirty(), "both undone, nothing is unsaved");
    assert!(no_moves(&view), "both undone: no moved group is left");

    // The drag from 04 onto 07 again (the Height edit cleared the redo
    // stack) and a second, separate pair swapped: two rows.
    drag_row(&mut window, &mut view, "04 CB P04", "07 CB P07");
    drag_row(&mut window, &mut view, "02 CB P02", "01 CB P01");
    assert_eq!(
        both_lists(&mut window, &mut view),
        [
            order_row(&["01 P01", "02 P02"], &["01 P02", "02 P01"]),
            drag_04_to_07()
        ]
    );

    // Saved: nothing is unsaved; P04 dragged back onto 04 is a row against
    // the written order.
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(!view.is_dirty(), "the save is written");
    drag_row(&mut window, &mut view, "07 CB P04", "04 CB P05");
    assert_eq!(
        both_lists(&mut window, &mut view),
        [order_row(
            &["04 P05", "05 P06", "06 P07", "07 P04"],
            &["04 P04", "05 P05", "06 P06", "07 P07"],
        )]
    );
}

// Three players dragged round, then the team imported in the window from the
// file exported before the drag: the move's row is gone, and an edit of one
// of the three is his one row. Undo takes back the edit, then the import,
// which brings the row back. The same file with another height for one of
// the three ends the move too, and leaves that height as the one row.
// SE-GUI-73
#[test]
fn an_import_from_before_a_drag_ends_its_player_order_row() {
    let mut view = told_apart("changes_list_import");
    let mut window = Headless::sized(DEFAULT_PANE.x, 1400.0);
    let exported = export(&view, 701);
    drag_row(&mut window, &mut view, "01 CB P01", "03 CB P03");
    let moved = order_row(
        &["01 P01", "02 P02", "03 P03"],
        &["01 P02", "02 P03", "03 P01"],
    );
    assert_eq!(
        both_lists(&mut window, &mut view),
        std::slice::from_ref(&moved),
        "premise: the drag moved three"
    );

    picked(&mut window, &mut view, "3.toml", exported.as_bytes());
    apply(&mut window, &mut view);
    assert!(!view.is_dirty(), "every player holds his own values again");
    assert!(no_moves(&view), "the import ended the move");

    let mut edited = player_entry(&view, 70101);
    edited.basic.height = 190;
    view.session.as_mut().unwrap().edit_player(1, edited);
    assert_eq!(
        both_lists(&mut window, &mut view),
        [(
            "P01 · Height".to_owned(),
            "171".to_owned(),
            "190".to_owned()
        )]
    );

    choose(&mut window, &mut view, "Edit", "Undo");
    choose(&mut window, &mut view, "Edit", "Undo");
    assert_eq!(both_lists(&mut window, &mut view), [moved]);

    assert_eq!(
        exported.matches("height = 172").count(),
        1,
        "premise: P02's"
    );
    let taller = exported.replace("height = 172", "height = 192");
    picked(&mut window, &mut view, "3 tall.toml", taller.as_bytes());
    apply(&mut window, &mut view);
    assert_eq!(
        both_lists(&mut window, &mut view),
        [(
            "P02 · Height".to_owned(),
            "172".to_owned(),
            "192".to_owned()
        )]
    );
}

// Two players alike on slots 01 and 02, as the placeholders of a team that
// is being filled are: 01's dragged onto 03, then back up onto 02. The slots
// hold what they did, so the list has no `Player order` row: it is empty, or
// lists the new Height that both were given before the drags.
// SE-GUI-73
#[test]
fn players_alike_dragged_back_leave_no_player_order_row() {
    // With nothing changed the toolbar has no label to open the list from.
    let listed = |window: &mut Headless, view: &mut SaveView| {
        if view.is_dirty() {
            both_lists(window, view)
        } else {
            Vec::new()
        }
    };
    for (test, new_height) in [("unedited", None), ("edited", Some(190))] {
        let mut view = told_apart(&format!("changes_list_alike_{test}"));
        let mut window = Headless::sized(DEFAULT_PANE.x, 1400.0);
        let session = view.session.as_mut().unwrap();
        let first = session.file().player(70101).unwrap().clone();
        let mut second = session.file().player(70102).unwrap().clone();
        second.name = first.name.clone();
        second.basic.height = first.basic.height;
        session.edit_players(vec![second.clone()]);
        ctrl_s(&mut window, &mut view);
        assert!(!view.is_dirty(), "{test}, premise: the save is written");
        let mut rows = Vec::new();
        let mut mark = "";
        if let Some(height) = new_height {
            let raised = [first, second].map(|mut player| {
                player.basic.height = height;
                player
            });
            view.session.as_mut().unwrap().edit_players(raised.to_vec());
            let row = ("P01 · Height", "171", "190");
            rows = vec![(row.0.to_owned(), row.1.to_owned(), row.2.to_owned()); 2];
            mark = " ●";
        }
        assert_eq!(
            listed(&mut window, &mut view),
            rows,
            "{test}, premise: before the drags"
        );

        let moved = format!("01 CB P01{mark}");
        drag_row(&mut window, &mut view, &moved, "03 CB P03");
        assert!(!no_moves(&view), "{test}, premise: the drag moved three");
        drag_row(&mut window, &mut view, "03 CB P01 ●", "02 CB P03 ●");
        assert_eq!(
            listed(&mut window, &mut view),
            rows,
            "{test}: the slots hold what they did"
        );
    }
}

/// The name of the player the selection's slot holds (`slot_player` on
/// it), `""` when no player row is selected.
fn selected_player_name(view: &SaveView) -> String {
    selected_player(view)
        .map(|(_, _, id)| player_entry(view, id).name)
        .unwrap_or_default()
}

// The selection names a slot: left where it was it would land on another
// player, so an undo, a redo and the move row's X each carry it with the
// record it showed.
// SE-GUI-08
#[test]
fn an_undone_or_redone_move_keeps_the_moved_player_selected() {
    let mut view = told_apart("changes_list_move_selected");
    let mut window = Headless::new();
    drag_row(&mut window, &mut view, "04 CB P04", "07 CB P07");
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 6)),
        "premise: the drop selected P04's new slot"
    );
    assert_eq!(selected_player_name(&view), "P04");

    choose(&mut window, &mut view, "Edit", "Undo");
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 3)),
        "the undo kept the selection on P04"
    );
    assert_eq!(selected_player_name(&view), "P04");

    choose(&mut window, &mut view, "Edit", "Redo");
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 6)),
        "the redo kept the selection on P04"
    );
    assert_eq!(selected_player_name(&view), "P04");

    click_label(&mut window, &mut view);
    click_x(&mut window, &mut view, "/3/ · Player order");
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 3)),
        "the row's X kept the selection on P04"
    );
    assert_eq!(selected_player_name(&view), "P04");
}

// A block of the Squad table's cells stays selected through the undo of a
// move between two of its players, so the position typed next still goes to
// all four. The move leaves the first and the last in place: only the two
// rows between them trade.
#[test]
fn an_undone_move_inside_the_squad_tables_block_keeps_the_block() {
    let mut view = told_apart("changes_list_squad_block");
    let mut window = Headless::new();
    drag_row(&mut window, &mut view, "02 CB P02", "03 CB P03");
    let nodes = draw(&mut window, &mut view);
    click(&mut window, row(&nodes, "01 CB P01"), &mut view);
    press_segment(&mut window, &mut view, "Squad");
    draw(&mut window, &mut view);
    for _ in 0..3 {
        window.frame(
            vec![
                egui::Event::ModifiersChanged(egui::Modifiers::SHIFT),
                key(egui::Key::ArrowDown, egui::Modifiers::SHIFT, true),
            ],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
    }
    window.frame(
        vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        player_entry(&view, 70102).name,
        "P03",
        "premise: the drag traded the two inside"
    );

    ctrl_z(&mut window, &mut view);
    assert_eq!(player_entry(&view, 70102).name, "P02", "the move undone");
    let positions = |view: &SaveView| -> Vec<&str> {
        (70101..=70105)
            .map(|id| player_entry(view, id).positions.registered)
            .map(|position| POSITIONS[usize::from(position)])
            .collect()
    };
    assert_eq!(positions(&view), ["CB"; 5], "premise: all of them CB");
    for typed in ["C", "F"] {
        window.frame(vec![egui::Event::Text(typed.to_owned())], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
    }
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        positions(&view),
        ["CF", "CF", "CF", "CF", "CB"],
        "the four players of the block, and nobody else"
    );
}

// An undo past a save works through the same map: `save_to` clears the
// origins, and the undo's trade is applied to the empty map.
#[test]
fn an_undo_past_a_save_keeps_the_moved_player_selected() {
    let mut view = told_apart("changes_list_save_undo_selected");
    let mut window = Headless::new();
    drag_row(&mut window, &mut view, "04 CB P04", "07 CB P07");
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(!view.is_dirty(), "premise: the save is written");
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 6)),
        "premise: P04's slot still selected"
    );

    choose(&mut window, &mut view, "Edit", "Undo");
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 3)),
        "the undo kept the selection on P04"
    );
    assert_eq!(selected_player_name(&view), "P04");
}

// A step that trades nothing leaves the selection where it was — and
// the list where it was, though the selected row is out of the clip.
#[test]
fn an_undone_edit_keeps_the_selection() {
    let mut view = told_apart("changes_list_edit_selected");
    // A pane shorter than the team's 24 rows, so the list can scroll
    // P02's row out of the clip.
    let mut window = Headless::sized(DEFAULT_PANE.x, 400.0);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, row(&nodes, "02 CB P02"), &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 1)),
        "premise: P02's row selected"
    );
    let mut edited = player_entry(&view, 70102);
    assert_ne!(edited.basic.height, 190, "premise: a real change");
    edited.basic.height = 190;
    view.session.as_mut().unwrap().edit_player(1, edited);

    // Wheel down until P02's row is out of the clip.
    wheel_row_out_of_clip(&mut window, &mut view, |node| {
        node.label().is_some_and(|l| l.starts_with("02 CB P02"))
    });
    let nodes = draw(&mut window, &mut view);
    let top_row = top_list_row(&nodes);

    choose(&mut window, &mut view, "Edit", "Undo");
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 1)),
        "the edit's undo left the selection on P02"
    );
    assert_eq!(selected_player_name(&view), "P02");
    let nodes = draw(&mut window, &mut view);
    assert!(
        !nodes
            .iter()
            .any(|node| node.label().is_some_and(|l| l.starts_with("02 CB P02"))),
        "P02's row stays out of the clip"
    );
    assert_eq!(
        top_list_row(&nodes),
        top_row,
        "the undo left the list's top row where it was"
    );
}

// The order row's new side names the players now on the places, as they
// are now: a moved player renamed after the move shows his new name there,
// while the old side keeps the file's. (A new side read from the record he
// came from would still say `P04`.)
// SE-GUI-73
#[test]
fn a_player_order_rows_new_side_names_the_players_as_they_are_now() {
    let mut view = told_apart("changes_list_move_rename");
    let mut window = Headless::new();
    drag_row(&mut window, &mut view, "04 CB P04", "07 CB P07");
    let mut renamed = player_entry(&view, 70107);
    assert_eq!(renamed.name, "P04", "premise: P04 stands on 07");
    renamed.name = "RENAMED".to_owned();
    view.session.as_mut().unwrap().edit_player(1, renamed);
    assert_eq!(
        both_lists(&mut window, &mut view),
        [
            (
                "RENAMED · Name".to_owned(),
                "P04".to_owned(),
                "RENAMED".to_owned()
            ),
            order_row(
                &["04 P04", "05 P05", "06 P06", "07 P07"],
                &["04 P05", "05 P06", "06 P07", "07 RENAMED"]
            ),
        ]
    );
}

// The order row is as high as its four places, its Item on the first
// line; the Height row beside it keeps one line.
// SE-GUI-73
#[test]
fn a_player_order_row_is_as_high_as_its_places() {
    let mut view = told_apart("changes_list_move_height");
    view.session.as_mut().unwrap().move_player(701, 3, 6);
    let mut edited = player_entry(&view, 70107);
    edited.basic.height = 190;
    view.session.as_mut().unwrap().edit_player(1, edited);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    let bounds = |value: &str| {
        nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(value))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no cell {value:?}"))
    };
    let (_, old, new) = drag_04_to_07();
    // A value's line; the Item's proportional font runs a point taller.
    let one_line = bounds("174");
    let line = one_line.y1 - one_line.y0;
    for cell in [bounds("P04 · Height"), bounds("190")] {
        assert!(
            cell.y1 - cell.y0 < 1.5 * line,
            "the Height row's cells are one line: {cell:?}, {one_line:?}"
        );
    }
    let item = bounds("/3/ · Player order");
    assert!(
        item.y1 - item.y0 < 1.5 * line,
        "the order row's Item is one line: {item:?}"
    );
    for value in [old.as_str(), new.as_str()] {
        let cell = bounds(value);
        assert!(
            (cell.y1 - cell.y0 - 4.0 * line).abs() < 1.0,
            "four lines high: {cell:?}, a line {line}"
        );
        assert!(
            (cell.y0 - item.y0).abs() < 1.0,
            "the Item on the values' first line: {cell:?}, {item:?}"
        );
    }
}

// A `Player order` row's places read side by side as columns: each
// line starts at its cell's left edge, a short name's line not centred
// under a long one's.
// SE-GUI-73
#[test]
fn a_player_order_rows_lines_share_their_left_edge() {
    // Two of the moved players' file names differ in length, so each
    // side's lines do: the fixture's placeholders are all one length.
    let path = fixture(PesVersion::Pes21, "changes_list_order_left");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(70104).unwrap().name = "P04".to_owned();
    file.player_mut(70105).unwrap().name = "A LONGER PLAYER NAME".to_owned();
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.session.as_mut().unwrap().move_player(701, 3, 4);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);

    let (_, _, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let cell = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.job.text == "04 P04\n05 A LONGER PLAYER NAME" =>
            {
                Some(shape)
            }
            _ => None,
        })
        .expect("the order row's old cell is painted");
    let lefts: Vec<f32> = cell
        .galley
        .rows
        .iter()
        .map(|row| cell.pos.x + row.rect().min.x)
        .collect();
    assert_eq!(lefts.len(), 2, "the two moved places' lines");
    assert!(
        (lefts[0] - lefts[1]).abs() <= 0.5,
        "the two lines start at the same x: {lefts:?}"
    );
}

/// `told_apart` with P04 dragged from 04 onto 07, his Height then edited
/// to 190, and team 701's preset 1 Support range edited to 9: the list's
/// Height, `Player order` and Support range rows, which it returns with
/// the file's Support range.
fn three_kinds(test: &str) -> (SaveView, [(String, String, String); 3], u8) {
    let mut view = told_apart(test);
    let session = view.session.as_mut().unwrap();
    session.move_player(701, 3, 6);
    let mut edited = session.file().player(70107).unwrap().clone();
    assert_eq!(
        (edited.name.as_str(), edited.basic.height),
        ("P04", 174),
        "premise: P04 on 07"
    );
    edited.basic.height = 190;
    session.edit_player(1, edited);
    let mut team = session.file().team(701).unwrap().clone();
    let slider = team.tactics.presets[0].sliders.support_range;
    assert_ne!(slider, 9, "premise: a real change");
    team.tactics.presets[0].sliders.support_range = 9;
    session.edit_team(2, team);
    let rows = [
        (
            "P04 · Height".to_owned(),
            "174".to_owned(),
            "190".to_owned(),
        ),
        drag_04_to_07(),
        (
            "/3/ · Preset 1 · Support range".to_owned(),
            slider.to_string(),
            "9".to_owned(),
        ),
    ];
    (view, rows, slider)
}

/// The open list's X on the row whose Item cell reads `item`, on its line.
pub(super) fn x_of<'a>(nodes: &[&'a accesskit::Node], item: &str) -> &'a accesskit::Node {
    let row = only(
        nodes
            .iter()
            .copied()
            .filter(|node| node.role() == Role::Label && node.value() == Some(item))
            .collect(),
        &format!("row {item:?}"),
    )
    .bounds()
    .unwrap_or_else(|| panic!("no row {item:?}"));
    only(
        nodes
            .iter()
            .copied()
            .filter(|node| {
                node.role() == Role::Button
                    && node.label() == Some(X)
                    && node
                        .bounds()
                        .is_some_and(|bounds| (bounds.y0 - row.y0).abs() < 2.0)
            })
            .collect(),
        &format!("X on the line of {item:?}"),
    )
}

/// A click on the X of the open list's row `item`.
fn click_x(window: &mut Headless, view: &mut SaveView, item: &str) {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let x = x_of(&list_nodes(&pairs), item).clone();
    click(window, &x, view);
}

/// The Edit menu's Undo (which closes the list, a click outside it), then
/// the list opened again: its rows.
fn undo_and_reopen(window: &mut Headless, view: &mut SaveView) -> Vec<(String, String, String)> {
    choose(window, view, "Edit", "Undo");
    assert!(view.changes_list.is_none(), "the Undo closed the list");
    click_label(window, view);
    list_rows(window, view)
}

/// Wheels sideways over the open list at `at` until the x `read` reports
/// stops moving: the table has scrolled to its end.
fn scroll_table_to_end(
    window: &mut Headless,
    view: &mut SaveView,
    at: egui::Pos2,
    mut read: impl FnMut(&mut Headless, &mut SaveView) -> f64,
) {
    let mut last = read(window, view);
    for notch in 0.. {
        assert!(notch < 20, "the table never reached its end");
        window.frame(
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(-400.0, 0.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| show(ui, view, &|| Vec::new()),
        );
        idle_frames(window, view, 31);
        let now = read(window, view);
        if (now - last).abs() < 0.5 {
            break;
        }
        last = now;
    }
}

// SE-GUI-74
#[test]
fn a_rows_x_puts_that_change_back_alone() {
    let (mut view, three, slider) = three_kinds("changes_list_x");
    let [height_row, order, support_row] = three.clone();
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    assert_eq!(list_rows(&mut window, &mut view), three, "premise");

    // The Height's X: the file's Height, the list open without the row,
    // and one Undo sets the edited Height back.
    click_x(&mut window, &mut view, "P04 · Height");
    assert_eq!(
        player_entry(&view, 70107).basic.height,
        174,
        "P04's file Height"
    );
    assert_eq!(
        list_rows(&mut window, &mut view),
        [order.clone(), support_row.clone()],
        "the list stays open without the row"
    );
    assert_eq!(undo_and_reopen(&mut window, &mut view), three);
    assert_eq!(player_entry(&view, 70107).basic.height, 190, "one Undo");

    // The same for the Support range.
    let support = |view: &SaveView| {
        team_entry(view, 701).tactics.presets[0]
            .sliders
            .support_range
    };
    click_x(&mut window, &mut view, "/3/ · Preset 1 · Support range");
    assert_eq!(support(&view), slider, "the file's Support range");
    assert_eq!(
        list_rows(&mut window, &mut view),
        [height_row.clone(), order.clone()],
        "the list stays open without the row"
    );
    assert_eq!(undo_and_reopen(&mut window, &mut view), three);
    assert_eq!(support(&view), 9, "one Undo");

    // The `Player order` X: every player of the group back on his place
    // in the file, P04's Height edit, made after the move, still his.
    click_x(&mut window, &mut view, "/3/ · Player order");
    let names: Vec<String> = (70104..=70107)
        .map(|id| player_entry(&view, id).name)
        .collect();
    assert_eq!(names, ["P04", "P05", "P06", "P07"], "back on their places");
    assert_eq!(player_entry(&view, 70104).basic.height, 190, "his edit");
    assert_eq!(
        list_rows(&mut window, &mut view),
        [height_row.clone(), support_row.clone()],
        "his Height row, now on 04, and the Support range"
    );

    // The close prompt's table ends each row in an X too.
    crate::view::prompt::open(&mut view, crate::view::prompt::Pending::Close);
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let dialog = super::prompt::dialog_nodes(&pairs, "Unsaved changes");
    assert_eq!(
        table_rows(&dialog),
        [height_row.clone(), support_row.clone()],
        "premise: the prompt's rows"
    );
    for item in ["P04 · Height", "/3/ · Preset 1 · Support range"] {
        x_of(&dialog, item);
    }
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(view.prompt.is_none(), "the prompt cancelled");
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // The last row's X: the list closes and the save is clean.
    if view.changes_list.is_none() {
        click_label(&mut window, &mut view);
    }
    click_x(&mut window, &mut view, "/3/ · Preset 1 · Support range");
    assert_eq!(
        list_rows(&mut window, &mut view).len(),
        1,
        "premise: one row left"
    );
    click_x(&mut window, &mut view, "P04 · Height");
    assert!(view.changes_list.is_none(), "the list closes");
    assert!(!view.is_dirty(), "the save is clean");
}

// The X of an instruction's row and of its Target row. From or to an
// instruction that takes no player of ours, the target's byte means something
// else under the other one (a 0 would be player 01), so the two go back
// together and neither has a row. Between two that take one, each goes back
// alone. Another instruction changed since stays as it is.
// SE-GUI-74
#[test]
fn an_instruction_that_takes_no_player_goes_back_with_its_target() {
    use Instruction::{CounterTarget, Defensive, Off, TightMarking};
    let stored = |instruction| {
        pes_savefile::schema::instruction::encode(PesVersion::Pes21, instruction)
            .expect("PES 21 stores it")
    };
    let instruction_row = "/3/ · Preset 2 · Defence 1";
    let target_row = "/3/ · Preset 2 · Defence 1 · Target";
    let other_row = "/3/ · Preset 2 · Defence 2";
    let cases = [
        ("unassigned", (Off, 0), (Defensive, u8::MAX), true),
        ("picked", (Off, 0), (CounterTarget, 5), true),
        ("dropped", (CounterTarget, 5), (Off, u8::MAX), true),
        ("copied", (Defensive, 5), (Off, 0), true),
        ("opponent", (TightMarking, 3), (Defensive, 5), true),
        ("both", (CounterTarget, 5), (Defensive, 6), false),
    ];
    for ((case, opened, held, together), clicked) in cases
        .into_iter()
        .flat_map(|case| [instruction_row, target_row].map(|clicked| (case, clicked)))
    {
        let of_target = clicked == target_row;
        let test = format!("target_x_{case}_{of_target}");
        let mut view = open_with_defence_1(&test, opened, held);
        let mut team = team_entry(&view, 701);
        let second = &mut team.tactics.presets[1]
            .defence_instructions
            .as_mut()
            .expect("PES 21 stores instructions")[1];
        second.instruction = stored(Instruction::Gegenpress);
        view.session.as_mut().unwrap().edit_team(2, team);
        let mut window = Headless::new();
        click_label(&mut window, &mut view);
        let items = |rows: Vec<(String, String, String)>| -> Vec<String> {
            rows.into_iter().map(|(item, ..)| item).collect()
        };
        assert_eq!(
            items(list_rows(&mut window, &mut view)),
            [instruction_row, target_row, other_row],
            "{test}, premise"
        );

        click_x(&mut window, &mut view, clicked);

        let entry = team_entry(&view, 701).tactics.presets[1]
            .defence_instructions
            .expect("PES 21 stores instructions")[0];
        let of = |put_back| if put_back { opened } else { held };
        assert_eq!(
            (entry.instruction, entry.player),
            (
                stored(of(together || !of_target).0),
                of(together || of_target).1
            ),
            "{test}: what the file has"
        );
        let left = match (together, of_target) {
            (true, _) => vec![other_row],
            (false, true) => vec![instruction_row, other_row],
            (false, false) => vec![target_row, other_row],
        };
        assert_eq!(
            items(list_rows(&mut window, &mut view)),
            left,
            "{test}: the rows left"
        );
        choose(&mut window, &mut view, "Edit", "Undo");
        let undone = team_entry(&view, 701).tactics.presets[1]
            .defence_instructions
            .expect("PES 21 stores instructions")[0];
        assert_eq!(
            (undone.instruction, undone.player),
            (stored(held.0), held.1),
            "{test}: one Undo"
        );
    }
}

// The X reads as a button: hovered, it paints the frameless button's
// hover fill behind it (the draft's `button.frame0:hover`); with the
// pointer elsewhere it paints nothing.
// SE-GUI-74
#[test]
fn a_rows_x_lights_on_hover() {
    let path = fixture(PesVersion::Pes21, "changes_list_x_hover");
    let mut view = SaveView::new();
    view.open(&path);
    let mut edited = player_entry(&view, 70101);
    assert_ne!(edited.basic.height, 170, "premise: a real change");
    edited.basic.height = 170;
    view.session.as_mut().unwrap().edit_player(1, edited);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    let x = x_of(&nodes, "PLACEHOLDER · Height").clone();
    let at = centre(&x);
    let hover_fill = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .hovered
        .weak_bg_fill;
    let filled_behind = |shapes: &[egui::epaint::ClippedShape]| {
        shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => shape.rect.contains(at) && shape.fill == hover_fill,
            _ => false,
        })
    };

    // The pointer on the X: the hover fill behind it.
    let (_, _, shapes) = window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(filled_behind(&shapes), "the X's hover fill at {at:?}");
    // Off it (on the row's own cells): no fill behind it.
    let (_, _, shapes) = window.frame(
        vec![egui::Event::PointerMoved(egui::pos2(at.x - 60.0, at.y))],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(
        !filled_behind(&shapes),
        "no hover fill with the pointer off the X"
    );
}

/// The PES 21 fixture with teams 702, 704, 706 and 708 each imported the
/// whole Team TOML of another team, one whose every player differs on his
/// name and every ability stat: thousands of unsaved changes.
fn four_team_imports(test: &str) -> SaveView {
    let path = fixture(PesVersion::Pes21, test);
    let mut view = SaveView::new();
    view.open(&path);
    // The fixture's teams are identical placeholder records, so the
    // imported documents are built from a mutated copy instead (the
    // `import_team` under test is the same either way).
    let mut source = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for player in source.players_mut() {
        for ability in 0..25 {
            player.stats.set_ability(ability, 1);
        }
        player.name = format!("IMPORTED {:02}", player.id % 100);
        player.basic.height = 140 + (player.id % 60) as u8;
    }
    let players: Vec<&PlayerEntry> = source.players().iter().collect();
    for (source_id, target) in [(701, 702), (703, 704), (705, 706), (707, 708)] {
        let team = source.team(source_id).expect("the fixture team").clone();
        let mut document = TeamToml::from_team(PesVersion::Pes21, &team, &players).unwrap();
        document.team.id = Some(target);
        view.session
            .as_mut()
            .unwrap()
            .import_team(&document)
            .unwrap();
    }
    view
}

/// A vertical wheel event of `delta` points at `at`.
fn wheel(at: egui::Pos2, delta: f64) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(at),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, delta as f32),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

/// The `Item` header cell's top, which sits at the table's content top
/// and so falls exactly by the scroll offset.
fn head_top(nodes: &[&accesskit::Node]) -> f64 {
    only(
        nodes
            .iter()
            .copied()
            .filter(|node| node.role() == Role::Label && node.value() == Some("Item"))
            .collect(),
        "the Item header",
    )
    .bounds()
    .expect("the Item header is drawn")
    .y0
}

/// The track of the open list's scroll bar, as high as the box shows rows.
fn list_track(nodes: &[&accesskit::Node]) -> accesskit::Rect {
    nodes
        .iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .filter_map(|node| node.bounds())
        .find(|bounds| bounds.y1 - bounds.y0 > bounds.x1 - bounds.x0)
        .expect("the list's scroll bar is drawn")
}

/// Runs frames until `read` returns the same value twice (the scroll has
/// settled), returning it. Bounded: a scroll that never settles fails.
fn until_settled(
    window: &mut Headless,
    view: &mut SaveView,
    mut read: impl FnMut(&mut Headless, &mut SaveView) -> f64,
) -> f64 {
    let mut last = read(window, view);
    for _ in 0..120 {
        window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let now = read(window, view);
        if (now - last).abs() < 0.5 {
            return now;
        }
        last = now;
    }
    panic!("the scroll never settled");
}

/// The open list wheeled by `delta` points over its rows, once the scroll
/// has settled.
fn wheel_settled(window: &mut Headless, view: &mut SaveView, popup: egui::Rect, delta: f64) {
    let at = egui::pos2(popup.left() + 60.0, popup.top() + 120.0);
    window.frame(wheel(at, delta), |ui| show(ui, view, &|| Vec::new()));
    until_settled(window, view, |window, view| {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        head_top(&list_nodes(&pairs))
    });
}

/// The row Item cells among `nodes`, top to bottom.
fn item_cells(nodes: &[&accesskit::Node]) -> Vec<accesskit::Rect> {
    let mut cells: Vec<accesskit::Rect> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label && node.value().is_some_and(|value| value.contains(" · "))
        })
        .filter_map(|node| node.bounds())
        .collect();
    cells.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    cells
}

// The four-team case's open list lays out only the rows the 240-point
// box shows and paints only their lines, not the thousands the imports
// made, at the list's top, in its middle and at its end.
#[test]
fn the_list_lays_out_only_the_rows_in_view() {
    let mut view = four_team_imports("changes_list_viewport");
    let rows = crate::view::prompt::rows(view.session.as_ref().unwrap())
        .unwrap()
        .len();
    assert!(
        rows > 500,
        "premise: the case is thousands of rows ({rows})"
    );
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    // A row's pitch is its 18-point height plus the 4-point row gap.
    let middle = -(rows as f64) * 22.0 / 2.0;
    let mut last_top = f64::MAX;
    for (place, delta) in [("top", 0.0), ("middle", middle), ("end", -1_000_000.0)] {
        wheel_settled(&mut window, &mut view, popup, delta);
        let (_, pairs, shapes) =
            window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let nodes = list_nodes(&pairs);
        let top = head_top(&nodes);
        assert!(
            last_top - top > 1000.0,
            "premise: wheeled on to the {place}: {last_top} to {top}"
        );
        last_top = top;
        // The box shows ten whole rows, and at most a part of one more at
        // each edge.
        let items = item_cells(&nodes).len();
        assert!(
            (10..=12).contains(&items),
            "{items} Item cells drawn of {rows} rows at the {place}"
        );
        // Each row's line and the header's, painted in two pieces: the
        // table's and the one under the X's column.
        let segments = separator_segments(&window, &shapes, popup).len();
        assert!(
            segments <= 2 * (items + 1),
            "{segments} line segments for {items} rows at the {place}"
        );
    }
}

// Every row and every line with any part in the box is drawn, and no row
// wholly out of it, wherever the scroll stops: the list is wheeled a point a
// frame past its header and first row, so rows and lines leave at the top and
// enter at the bottom.
// SE-GUI-43
#[test]
fn every_row_and_line_partly_in_the_box_is_drawn() {
    let mut view = team_wide_change("changes_list_edges");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    let at = egui::pos2(popup.left() + 60.0, popup.top() + 120.0);
    let mut first_top = None;
    let mut scrolled = 0.0;
    // A line showing at the top once its own row has left the box.
    let mut lone_lines = 0;
    for _ in 0..60 {
        let (_, pairs, shapes) =
            window.frame_ids(wheel(at, -1.0), |ui| show(ui, &mut view, &|| Vec::new()));
        let nodes = list_nodes(&pairs);
        let track = list_track(&nodes);
        let items = item_cells(&nodes);
        let lines = separator_lines(&window, &shapes, popup);
        // The header's text is 15 points high in its 18-point row.
        let table_top = head_top(&nodes) - 1.5;
        scrolled = *first_top.get_or_insert(table_top) - table_top;
        // A row's 18 points stand 1.5 over and under its text, and the
        // 4-point gap under them is drawn with it.
        for cell in &items {
            assert!(
                cell.y1 + 1.5 + 4.0 >= track.y0 && cell.y0 - 1.5 <= track.y1,
                "the row at {cell:?} is out of {track:?}, scrolled {scrolled}"
            );
        }
        for row in 0..23 {
            let top = table_top + 22.0 * f64::from(row + 1);
            let bottom = top + 18.0;
            if bottom > track.y0 && top < track.y1 {
                assert!(
                    items
                        .iter()
                        .any(|cell| ((cell.y0 + cell.y1) / 2.0 - (top + 9.0)).abs() <= 0.5),
                    "row {row} at {top} to {bottom} in {track:?}, scrolled {scrolled}: {items:?}"
                );
            }
            // The last row has no line under it.
            let line = bottom + 2.0;
            if row < 22 && line > track.y0 && line < track.y1 {
                assert!(
                    lines.iter().any(|(y, _, _)| (y - line).abs() <= 0.5),
                    "the line at {line} under row {row} in {track:?}, scrolled {scrolled}: \
                     {lines:?}"
                );
                lone_lines += usize::from(bottom <= track.y0);
            }
        }
    }
    assert!(
        lone_lines > 0,
        "premise: a line outlasted its row, {scrolled} points down"
    );
}

// The list's size is its whole table's, not the rows' in view: a wide last
// row holds the box as wide at the top, where it is not drawn, as at the
// end, and the scroll bar's handle keeps its length.
// SE-GUI-43
#[test]
fn the_lists_width_and_scroll_length_are_the_same_at_its_top_and_end() {
    let mut view = team_wide_change("changes_list_extent");
    let rows = crate::view::prompt::rows(view.session.as_ref().unwrap()).unwrap();
    let crate::session::PutBack::Player { id, .. } = &rows.last().expect("23 rows").put_back else {
        panic!("premise: the last row is a player's")
    };
    let mut edited = player_entry(&view, *id);
    let long = "W".repeat(52);
    edited.name = long.clone();
    view.session.as_mut().unwrap().edit_player(2, edited);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    // The box, the handle's length, and the long name's cell and the X of
    // its row where they are drawn.
    let read = |window: &mut Headless, view: &mut SaveView| {
        let (_, popup) = label_and_popup(window, view);
        let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let nodes = list_nodes(&pairs);
        let track = list_track(&nodes);
        let handle = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => Some(rect.rect),
                _ => None,
            })
            .find(|rect| {
                f64::from(rect.left()) >= track.x0 - 0.5
                    && f64::from(rect.right()) <= track.x1 + 0.5
                    && f64::from(rect.height()) < track.y1 - track.y0 - 1.0
            })
            .expect("the scroll bar's handle");
        let cell = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(long.as_str()))
            .and_then(|node| node.bounds());
        let x = cell.map(|_| x_of(&nodes, &format!("{long} · Name")).bounds().unwrap());
        (popup, handle.height(), cell.zip(x))
    };
    let (top_box, top_handle, wide_row) = read(&mut window, &mut view);
    assert!(
        wide_row.is_none(),
        "premise: the wide row is out of view at the top"
    );
    assert!(
        top_box.width() > 640.0 && top_box.width() < window.screen.x - 17.0,
        "premise: the wide row sets the box's width, the window does not: {top_box:?}"
    );
    // The header and 24 rows, 18 points high each and 4 apart, the box
    // showing 240 of them: the handle is that share of its 240-point track.
    let share = 240.0 / (18.0 + 24.0 * 22.0);
    assert!(
        (top_handle - 240.0 * share).abs() <= 0.5,
        "the handle's length says how much of the whole table shows: {top_handle}"
    );
    wheel_settled(&mut window, &mut view, top_box, -1_000_000.0);
    let (end_box, end_handle, wide_row) = read(&mut window, &mut view);
    let (cell, x) = wide_row.expect("the wide row is drawn at the end");
    let gap = f64::from(window.ctx.global_style().spacing.item_spacing.x);
    assert!(
        (x.x0 - cell.x1 - gap).abs() <= 0.5,
        "the X's column one gap right of the widest value: {x:?}, {cell:?}"
    );
    assert!(
        (top_box.width() - end_box.width()).abs() <= 0.5,
        "the box as wide at the top as at the end: {top_box:?}, {end_box:?}"
    );
    assert!(
        (top_handle - end_handle).abs() <= 0.5,
        "the handle as long at the top as at the end: {top_handle}, {end_handle}"
    );
}

// The rows drawn are those the frame's own scroll shows, so a fast wheel
// scroll leaves no strip of the box bare on any frame.
#[test]
fn a_fast_scroll_keeps_the_box_covered() {
    let mut view = four_team_imports("changes_list_fast_scroll");
    let rows = crate::view::prompt::rows(view.session.as_ref().unwrap()).unwrap();
    assert!(
        rows.len() > 500,
        "premise: the case is thousands of rows ({})",
        rows.len()
    );
    let last = rows.last().expect("the case has rows");
    let last_row = format!("{} · {}", last.cells.item, last.cells.term.label);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    // The wheel lands inside the box, over the list.
    let at = egui::pos2(popup.left() + 60.0, popup.top() + 120.0);
    let mut first_top = None;
    let mut last_top = f64::MAX;
    let mut settled = false;
    for frame in 0..120 {
        // A flick's notches, one a frame, then the frames the smoothed
        // delta coasts through until the scroll settles.
        let events = if (1..=8).contains(&frame) {
            wheel(at, -400.0)
        } else {
            Vec::new()
        };
        let (_, pairs, _) = window.frame_ids(events, |ui| show(ui, &mut view, &|| Vec::new()));
        let nodes = list_nodes(&pairs);
        // The span the box clips to: the vertical scroll bar's track is
        // the area's inner rect; the horizontal bar's top cuts it short
        // when the table scrolls sideways.
        let bars: Vec<accesskit::Rect> = nodes
            .iter()
            .filter(|node| node.role() == Role::ScrollBar)
            .filter_map(|node| node.bounds())
            .collect();
        let vertical = bars
            .iter()
            .filter(|bounds| bounds.y1 - bounds.y0 > bounds.x1 - bounds.x0)
            .max_by(|a, b| {
                (a.y1 - a.y0)
                    .partial_cmp(&(b.y1 - b.y0))
                    .expect("ordered bounds")
            })
            .expect("the list's scroll bar is drawn");
        let top = vertical.y0;
        let bottom = bars
            .iter()
            .filter(|bounds| bounds.x1 - bounds.x0 > bounds.y1 - bounds.y0)
            .map(|bounds| bounds.y0)
            .fold(vertical.y1, f64::min);
        // The drawn entries, top to bottom: each row's Item cell, and
        // the header's while it still shows in the box.
        let mut cells: Vec<(accesskit::Rect, &str)> = nodes
            .iter()
            .filter(|node| node.role() == Role::Label)
            .filter_map(|node| Some((node.bounds()?, node.value()?)))
            .filter(|(_, value)| value.contains(" · "))
            .collect();
        if let Some(head) = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some("Item"))
            .and_then(|node| node.bounds())
            .filter(|bounds| bounds.y1 > top)
        {
            cells.push((head, "Item"));
        }
        cells.sort_by(|a, b| a.0.y0.partial_cmp(&b.0.y0).expect("ordered bounds"));
        // Eleven rows fit the box (`the_list_lays_out_only_the_rows_in_view`):
        // fewer drawn is a thinned range, whose own pitch would hide it.
        assert!(
            cells.len() >= 10,
            "frame {frame}: {} entries drawn",
            cells.len()
        );
        // A cell sits centred in its row's slot, so two drawn rows
        // stand the row gap plus their centring margins apart — the
        // pitch less a cell's height — and the box's edges take the
        // same room.
        let pitch = cells
            .windows(2)
            .map(|pair| pair[1].0.y0 - pair[0].0.y0)
            .fold(f64::MAX, f64::min);
        let room = pitch
            - cells
                .iter()
                .map(|(bounds, _)| bounds.y1 - bounds.y0)
                .fold(f64::MAX, f64::min)
            + 0.5;
        let hole = cells.first().expect("two cells").0.y0 - top;
        assert!(
            hole <= room,
            "frame {frame}: a {hole:.1}-point hole at the box's top ({top:.1}): {cells:?}"
        );
        for pair in cells.windows(2) {
            let hole = pair[1].0.y0 - pair[0].0.y1;
            assert!(
                hole <= room,
                "frame {frame}: a {hole:.1}-point hole between {:?} and {:?}",
                pair[0].1,
                pair[1].1
            );
        }
        let (lowest, name) = cells.last().expect("two cells");
        let hole = bottom - lowest.y1;
        assert!(
            hole <= room || *name == last_row.as_str(),
            "frame {frame}: a {hole:.1}-point hole at the box's bottom ({bottom:.1}): {lowest:?}"
        );
        let now = head_top(&nodes);
        let first = *first_top.get_or_insert(now);
        if frame > 8 && (now - last_top).abs() < 0.5 {
            // The flick moved the list: the checks ran on scrolled frames,
            // not on the opening offset alone.
            assert!(
                first - now > 100.0,
                "the list did not scroll: {first:.1} to {now:.1}"
            );
            settled = true;
            break;
        }
        last_top = now;
    }
    assert!(settled, "the scroll never settled");
}

// Scrolled to the end, the last row and its X are laid out like the
// rest, and the X still puts that row's change back.
// SE-GUI-74
#[test]
fn scrolled_to_the_end_the_last_rows_x_puts_its_change_back() {
    let mut view = four_team_imports("changes_list_last_x");
    let item_texts = |view: &SaveView| {
        crate::view::prompt::rows(view.session.as_ref().unwrap())
            .unwrap()
            .iter()
            .map(|row| format!("{} · {}", row.cells.item, row.cells.term.label))
            .collect::<Vec<String>>()
    };
    let before = item_texts(&view);
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    wheel_settled(&mut window, &mut view, popup, -1_000_000.0);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    let last = before.last().expect("the case has rows");
    // The last row is drawn, and its X on its line.
    let x = x_of(&nodes, last).clone();
    click(&mut window, &x, &mut view);
    let after = item_texts(&view);
    assert_eq!(
        after,
        before[..before.len() - 1],
        "the last row's change put back"
    );
}

// A row's X that has the keyboard keeps it as the list scrolls, although only
// the rows in view are laid out: Enter puts back that row's change, not the
// change of the row now drawn as many places down.
#[test]
fn an_x_with_the_keyboard_puts_its_own_change_back_after_a_scroll() {
    let mut view = told_apart("changes_list_x_focus");
    for id in 70101..=70108 {
        let mut edited = player_entry(&view, id);
        edited.basic.height = 190;
        edited.basic.weight += 1;
        view.session.as_mut().unwrap().edit_player(1, edited);
    }
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let x = x_of(&list_nodes(&pairs), "P05 · Height").bounds();
    let (x, _) = only_pair(
        &pairs,
        |node| node.role() == Role::Button && node.bounds() == x,
        "P05's Height's X",
    )
    .expect("P05's Height's X");
    action_focus(&mut window, &mut view, x);

    wheel_settled(&mut window, &mut view, popup, -100.0);
    let drawn: Vec<String> = list_rows(&mut window, &mut view)
        .into_iter()
        .map(|(item, _, _)| item)
        .collect();
    assert!(
        !drawn.contains(&"P01 · Height".to_owned()) && drawn.contains(&"P05 · Height".to_owned()),
        "premise: the first rows are scrolled out, P05's is in view: {drawn:?}"
    );
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let heights: Vec<u8> = (70101..=70108)
        .map(|id| player_entry(&view, id).basic.height)
        .collect();
    assert_eq!(
        heights,
        [190, 190, 190, 190, 175, 190, 190, 190],
        "P05's Height alone put back"
    );
}

// SE-GUI-74
#[test]
fn every_x_stays_at_the_lists_right_edge_while_a_wide_row_scrolls() {
    let mut view = long_name_change("changes_list_x_wide");
    let mut edited = player_entry(&view, 70101);
    edited.basic.height = 170;
    view.session.as_mut().unwrap().edit_player(2, edited);
    // A window narrower than the long row: it scrolls sideways.
    let mut window = Headless::sized(720.0, DEFAULT_PANE.y);
    click_label(&mut window, &mut view);
    let long = "W".repeat(52);
    let items = [format!("{long} · Name"), format!("{long} · Height")];
    // The X's, and the long value's cell, as the frame draws them.
    let read = |window: &mut Headless, view: &mut SaveView| {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let nodes = list_nodes(&pairs);
        let xs: Vec<accesskit::Rect> = items
            .iter()
            .map(|item| x_of(&nodes, item).bounds().expect("an X's bounds"))
            .collect();
        let cell = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(long.as_str()))
            .and_then(|node| node.bounds())
            .expect("the long name's cell");
        (xs, cell)
    };
    let (before, cell) = read(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    assert!(
        cell.x1 > before[0].x0,
        "premise: the row runs under the X's column: {cell:?}, {:?}",
        before[0]
    );
    // The table's own lines stop where its sideways scroll clips them, short
    // of the X's column: nothing is missing between the two.
    let whole_lines = |window: &mut Headless, view: &mut SaveView| {
        let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        for (clip, [a, b]) in separator_segments(window, &shapes, popup) {
            let left = a.x.min(b.x).max(clip.left());
            assert!(
                left >= popup.left(),
                "no line painted left of the box: from {left}, the list {popup:?}"
            );
        }
        let lines = separator_lines(window, &shapes, popup);
        assert_eq!(
            lines.len(),
            2,
            "one whole line under the head and one between the rows: {lines:?}"
        );
        for (_, left, right) in lines {
            assert!(
                left <= f64::from(popup.left()) + 9.5 && (right - before[0].x1).abs() <= 0.5,
                "the line runs from the box's left to its X's right end: {left} to {right}"
            );
        }
    };
    whole_lines(&mut window, &mut view);

    // Wheeled sideways over the table until it moves no further.
    // Over the row's start, inside the list: the long value itself begins
    // past the list's right edge.
    let at = egui::pos2(popup.left() + 60.0, (cell.y0 + cell.y1) as f32 / 2.0);
    scroll_table_to_end(&mut window, &mut view, at, |window, view| {
        read(window, view).1.x0
    });
    let (after, cell) = read(&mut window, &mut view);
    assert!(
        cell.x1 <= after[0].x0,
        "premise: scrolled to its end, the long value ends left of the X's: {cell:?}"
    );
    whole_lines(&mut window, &mut view);
    for (x_before, x_after) in before.iter().zip(&after) {
        assert!(
            (x_before.x0 - x_after.x0).abs() < 0.5 && (x_before.y0 - x_after.y0).abs() < 0.5,
            "the X stands where it stood: {x_before:?}, {x_after:?}"
        );
        assert!(
            f64::from(popup.right()) - x_after.x1 <= 10.0,
            "at the list's right edge: {x_after:?}, the list {popup:?}"
        );
    }
}

// A list narrower than the 460 floor holds its box at 460 anyway, and
// every X ends at the box's inner right edge rather than beside the
// table.
// SE-GUI-74
#[test]
fn a_narrow_lists_xs_end_at_the_boxs_inner_right_edge() {
    let (mut view, _) = three_changes("changes_list_x_edge");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    let xs: Vec<accesskit::Rect> = nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some(X))
        .filter_map(|node| node.bounds())
        .collect();
    assert_eq!(xs.len(), 3, "premise: one X per row");
    // The column's own labels (the `Undo` head) stand at its left, so
    // the table's right edge is measured over the labels left of it.
    let column_left = xs.iter().map(|x| x.x0).fold(f64::MAX, f64::min);
    let table_right = nodes
        .iter()
        .filter(|node| node.role() == Role::Label)
        .filter_map(|node| node.bounds())
        .filter(|bounds| bounds.x0 < column_left - 1.0)
        .map(|bounds| bounds.x1)
        .fold(f64::MIN, f64::max);
    let spacing = f64::from(window.ctx.global_style().spacing.item_spacing.x);
    for x in &xs {
        assert!(
            x.x0 - table_right > spacing + 1.0,
            "premise: the table is narrower than the room left of the X \
             column, so the floor sets the column: {x:?}, table to {table_right}"
        );
    }
    let (_, popup) = label_and_popup(&mut window, &mut view);
    assert!(
        (popup.width() - 460.0).abs() <= 0.5,
        "premise: the box is at the 460 floor: {popup:?}"
    );
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke
        .width;
    let inner_right = f64::from(popup.right()) - 8.0 - f64::from(stroke);
    for x in &xs {
        assert!(
            (x.x1 - inner_right).abs() <= 0.5,
            "the X ends at the box's inner right edge: {x:?}, {popup:?}"
        );
    }
}

// The head tells the X's apart from an error mark: `Undo` in the strong
// text colour on the header row's line, as the table's other heads draw,
// every X in the error red centred under it, where it still stands when
// a wide row has scrolled the table sideways under it.
// SE-GUI-74
#[test]
fn every_x_is_red_under_the_undo_head() {
    let (mut view, _) = three_changes("changes_list_x_head");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    // Strong as the table's other heads are, on their line, right of
    // `New value`.
    let head = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("Undo"))
        .and_then(|node| node.bounds())
        .expect("the Undo head is drawn");
    let new_value = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("New value"))
        .and_then(|node| node.bounds())
        .expect("the New value head");
    assert!(
        ((head.y0 + head.y1) / 2.0 - (new_value.y0 + new_value.y1) / 2.0).abs() <= 0.5,
        "the head on the header row's line: {head:?} vs {new_value:?}"
    );
    assert!(
        head.x0 > new_value.x1,
        "the head right of `New value`: {head:?} vs {new_value:?}"
    );
    let visuals = window.ctx.global_style().visuals.clone();
    assert!(visuals.dark_mode, "premise: the dark theme");
    let strong = visuals.strong_text_color();
    for value in ["Item", "Old value", "New value"] {
        let cell = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(value))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("the {value} head"));
        assert_eq!(
            painted_text_color(&shapes, value, cell),
            strong,
            "the {value} head in the strong text colour"
        );
    }
    assert_eq!(
        painted_text_color(&shapes, "Undo", head),
        strong,
        "the Undo head in the strong text colour"
    );
    let head_centre = (head.x0 + head.x1) / 2.0;
    for item in [
        "PLACEHOLDER · Height",
        "PLACEHOLDER · Speed",
        "/3/ · Color 1",
    ] {
        let x = x_of(&nodes, item).bounds().expect("an X's bounds");
        assert_eq!(
            painted_text_color(&shapes, X, x),
            visuals.error_fg_color,
            "{item}'s X in the error red"
        );
        assert!(
            ((x.x0 + x.x1) / 2.0 - head_centre).abs() <= 0.5,
            "{item}'s X centred under the head: {x:?}, the head {head:?}"
        );
    }

    // On a table wide enough to scroll sideways: the head and the X's
    // stand where they stood at the scroll's end (the column is outside
    // the sideways scroll area).
    let mut view = long_name_change("changes_list_x_head_wide");
    let mut edited = player_entry(&view, 70101);
    edited.basic.height = 170;
    view.session.as_mut().unwrap().edit_player(2, edited);
    // A window narrower than the long row: it scrolls sideways.
    let mut window = Headless::sized(720.0, DEFAULT_PANE.y);
    click_label(&mut window, &mut view);
    let long = "W".repeat(52);
    let items = [format!("{long} · Name"), format!("{long} · Height")];
    let read = |window: &mut Headless, view: &mut SaveView| {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let nodes = list_nodes(&pairs);
        let head = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some("Undo"))
            .and_then(|node| node.bounds())
            .expect("the Undo head is drawn");
        let xs: Vec<accesskit::Rect> = items
            .iter()
            .map(|item| x_of(&nodes, item).bounds().expect("an X's bounds"))
            .collect();
        let cell = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(long.as_str()))
            .and_then(|node| node.bounds())
            .expect("the long name's cell");
        (head, xs, cell)
    };
    let (head, before, cell) = read(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    let at = egui::pos2(popup.left() + 60.0, (cell.y0 + cell.y1) as f32 / 2.0);
    scroll_table_to_end(&mut window, &mut view, at, |window, view| {
        read(window, view).2.x0
    });
    let (head_after, after, cell) = read(&mut window, &mut view);
    assert!(
        cell.x1 <= head_after.x0,
        "premise: scrolled to its end, the long value ends left of the column: {cell:?}"
    );
    assert!(
        (head_after.x0 - head.x0).abs() < 0.5 && (head_after.y0 - head.y0).abs() < 0.5,
        "the head stands where it stood: {head:?}, {head_after:?}"
    );
    for (x_before, x_after) in before.iter().zip(&after) {
        assert!(
            (x_before.x0 - x_after.x0).abs() < 0.5 && (x_before.y0 - x_after.y0).abs() < 0.5,
            "the X stands where it stood: {x_before:?}, {x_after:?}"
        );
    }

    // The close prompt's table draws the same head and X's.
    crate::view::prompt::open(&mut view, crate::view::prompt::Pending::Close);
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let dialog = super::prompt::dialog_nodes(&pairs, "Unsaved changes");
    assert!(
        dialog
            .iter()
            .any(|node| node.role() == Role::Label && node.value() == Some("Undo")),
        "the Undo head in the close prompt"
    );
    for item in [format!("{long} · Name"), format!("{long} · Height")] {
        x_of(&dialog, &item);
    }
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(view.prompt.is_none(), "the prompt cancelled");
}

// A thin line in the separators' stroke parts each row from the next,
// header and first row included, across the table's width — in the
// popup carried on under the X column — so a tall row's values stay
// with its item. The close prompt's table, the same `changes_table`,
// draws them too.
// SE-GUI-43
#[test]
fn a_line_parts_each_row_from_the_next() {
    let (mut view, _) = three_changes("changes_list_lines");
    let mut window = Headless::new();
    click_label(&mut window, &mut view);
    let (_, popup) = label_and_popup(&mut window, &mut view);
    // The header's `Item` cell then each row's, as the lines' bounds.
    let row_cells = |nodes: &[&accesskit::Node]| {
        [
            "Item",
            "PLACEHOLDER · Height",
            "PLACEHOLDER · Speed",
            "/3/ · Color 1",
        ]
        .iter()
        .map(|value| {
            nodes
                .iter()
                .find(|node| node.role() == Role::Label && node.value() == Some(*value))
                .and_then(|node| node.bounds())
                .unwrap_or_else(|| panic!("no cell {value:?}"))
        })
        .collect::<Vec<accesskit::Rect>>()
    };
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = list_nodes(&pairs);
    let cells = row_cells(&nodes);
    let lines = separator_lines(&window, &shapes, popup);
    assert_eq!(
        lines.len(),
        3,
        "a line under the head and between each two rows: {lines:?}"
    );
    // The header row is 18 points high and its line runs 2 under it, so
    // the heads, 15 points high, are centred 11 above the line.
    for value in ["Item", "Old value", "New value"] {
        let head = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(value))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("the {value} head"));
        assert!(
            (lines[0].0 - (head.y0 + head.y1) / 2.0 - 11.0).abs() <= 0.25,
            "the {value} head centred in the header row: {head:?}, its line at {}",
            lines[0].0
        );
    }
    let inner_right = f64::from(popup.right())
        - 8.0
        - f64::from(
            window
                .ctx
                .global_style()
                .visuals
                .widgets
                .noninteractive
                .bg_stroke
                .width,
        );
    for (index, (y, x0, x1)) in lines.iter().enumerate() {
        let centre = (cells[index].y1 + cells[index + 1].y0) / 2.0;
        assert!(
            (y - centre).abs() <= 1.5,
            "line {index} centred between the rows: {y} vs {centre}"
        );
        assert!(
            (x0 - cells[0].x0).abs() <= 0.5,
            "line {index} starts at the table's left edge: {x0} vs {:?}",
            cells[0].x0
        );
        assert!(
            (x1 - inner_right).abs() <= 0.5,
            "line {index} runs the whole row under the X column: {x1} vs {inner_right}"
        );
    }

    // The close prompt's table draws them too, under its own X column.
    crate::view::prompt::open(&mut view, crate::view::prompt::Pending::Close);
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let rect = super::prompt::prompt_rect(&mut window);
    let dialog = super::prompt::dialog_nodes(&pairs, "Unsaved changes");
    let cells = row_cells(&dialog);
    let lines = separator_lines(&window, &shapes, rect);
    assert_eq!(lines.len(), 3, "the prompt's lines: {lines:?}");
    let column_right = dialog
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some(X))
        .filter_map(|node| node.bounds())
        .map(|bounds| bounds.x1)
        .fold(f64::MIN, f64::max);
    assert!(
        column_right > cells[0].x1,
        "premise: the prompt's X column is drawn"
    );
    for (index, (y, x0, x1)) in lines.iter().enumerate() {
        let centre = (cells[index].y1 + cells[index + 1].y0) / 2.0;
        assert!(
            (y - centre).abs() <= 1.5,
            "line {index} centred between the rows: {y} vs {centre}"
        );
        assert!(
            (x0 - cells[0].x0).abs() <= 0.5,
            "line {index} starts at the table's left edge: {x0} vs {:?}",
            cells[0].x0
        );
        assert!(
            (x1 - column_right).abs() <= 0.5,
            "line {index} runs the whole row under the X column: {x1} vs {column_right}"
        );
    }
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(view.prompt.is_none(), "the prompt cancelled");
}
