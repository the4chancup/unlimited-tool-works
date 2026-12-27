use super::block::{press_key, shift_click, shift_click_squad_label};
use super::typing::{pick, pick_block, player, press, type_text, undo};
use super::*;

use pes_savefile::interchange::team_toml::labels::POSITIONS;
use team_widgets::cards::playing_styles;

use crate::session::cup::cup_teams;

/// Squad open on /gd/ wide enough to show every column.
fn squad(test: &str) -> (SaveView, Headless) {
    squad_selection_window(test, 12000.0, DEFAULT_PANE.y)
}

/// `id`'s registered position code's index.
fn pos(view: &SaveView, id: u32) -> u8 {
    player(view, id).positions.registered
}

/// `id`'s playing style's stored value.
fn style(view: &SaveView, id: u32) -> u8 {
    player(view, id).positions.playing_style
}

/// `code`'s index in `POSITIONS`.
fn pos_code(code: &str) -> u8 {
    POSITIONS
        .iter()
        .position(|listed| *listed == code)
        .expect("a position code") as u8
}

/// `name`'s cell under `heading` clicked twice: the list's double-click.
fn double_click_cell(window: &mut Headless, view: &mut SaveView, name: &str, heading: &str) {
    let nodes = draw(window, view);
    let cell = cell_in_row(&nodes, name, heading, Role::Label);
    let at = centre(cell);
    for _ in 0..2 {
        press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
    }
}

/// The open list's `label` row: the Button labeled `label` in the list
/// `cell` opened, its rows standing below the cell inside its column,
/// where the Show row's `None` (a playing style's first label) stays out.
fn list_row<'a>(
    nodes: &'a [accesskit::Node],
    cell: &accesskit::Node,
    label: &str,
) -> &'a accesskit::Node {
    let at = cell.bounds().expect("the cell's bounds");
    let rows: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node.label() == Some(label)
                && node.bounds().is_some_and(|b| {
                    b.y0 >= at.y1 - 1.0 && b.x0 < at.x1 + 8.0 && b.x1 > at.x0 - 8.0
                })
        })
        .collect();
    match rows.as_slice() {
        [] => panic!("no {label:?} row in the list at the cell"),
        [row] => row,
        _ => panic!(
            "{label:?} matches {} rows in the list at the cell: {:?}",
            rows.len(),
            rows.iter().map(|node| node.bounds()).collect::<Vec<_>>()
        ),
    }
}

// SE-GUI-100
#[test]
fn pick_lists_open_on_enter_and_double_click_and_write_their_column() {
    let (mut view, mut window) = squad("squad_lists_100");

    // Enter opens the 13 positions at the active cell, and LB is written
    // to the block's three players as one undo step.
    let ids = [72202, 72201, 72203];
    let held = |view: &SaveView| ids.map(|id| pos(view, id));
    let before = held(&view);
    assert!(!before.contains(&pos_code("LB")), "premise: none is LB");
    pick_block(&mut window, &mut view, ("P72202", "Pos"), ("P72203", "Pos"));
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72203", "Pos", Role::Label);
    for code in POSITIONS {
        list_row(&nodes, cell, code);
    }
    let first = list_row(&nodes, cell, POSITIONS[0])
        .bounds()
        .expect("bounds");
    let under = first.y0 - cell.bounds().expect("bounds").y1;
    assert!((0.0..20.0).contains(&under), "{under} under 72203's cell");
    click(&mut window, list_row(&nodes, cell, "LB"), &mut view);
    assert_eq!(held(&view), [pos_code("LB"); 3], "LB picked");
    undo(&mut window, &mut view);
    assert_eq!(held(&view), before, "one undo step");

    // Playing style's Enter opens the version's styles; the pick is the
    // row's stored value, not its place.
    pick(&mut window, &mut view, "P72203", "Playing style");
    let was = style(&view, 72203);
    let (stored, label) = playing_styles(PesVersion::Pes21)
        .into_iter()
        .find(|(stored, _)| *stored != was)
        .expect("another style");
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72203", "Playing style", Role::Label);
    let row = list_row(&nodes, cell, &label);
    click(&mut window, row, &mut view);
    assert_eq!(style(&view, 72203), stored, "the style picked");

    // Any other column's Enter still moves down, and opens nothing.
    pick(&mut window, &mut view, "P72205", "Speed");
    let slot = view.squad_cell.slot;
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(view.squad_cell.slot, slot + 1, "Enter moved down");
    let nodes = draw(&mut window, &mut view);
    assert!(
        !nodes
            .iter()
            .any(|node| node.role() == Role::Button && node.label() == Some("LB")),
        "no Pos list opened on Speed"
    );

    // A plain double-click on Pos opens the same list, and Escape closes it
    // writing nothing. One on a name, or with Shift, opens none.
    let lists_lb = |window: &mut Headless, view: &mut SaveView| {
        let nodes = draw(window, view);
        nodes
            .iter()
            .any(|node| node.role() == Role::Button && node.label() == Some("LB"))
    };
    // Lets the last click age out of egui's double-click window.
    let wait = |window: &mut Headless, view: &mut SaveView| {
        for _ in 0..20 {
            draw(window, view);
        }
    };
    wait(&mut window, &mut view);
    let before = pos(&view, 72204);
    double_click_cell(&mut window, &mut view, "P72204", "Pos");
    assert!(lists_lb(&mut window, &mut view), "the double-click's list");
    press(&mut window, &mut view, egui::Key::Escape);
    assert_eq!(pos(&view, 72204), before, "Escape wrote nothing");
    wait(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    let name = label_bounds(&nodes, "P72206");
    let name = egui::pos2(name.x0 as f32 + 5.0, name.y0 as f32 + 5.0);
    for _ in 0..2 {
        press_release(&mut window, name, |ui| show(ui, &mut view, &|| Vec::new()));
    }
    assert_eq!(view.squad_cell.column, 0, "premise: Pos stays active");
    assert!(!lists_lb(&mut window, &mut view), "a name's double-click");
    wait(&mut window, &mut view);
    let cell = centre(cell_in_row(
        &draw(&mut window, &mut view),
        "P72206",
        "Pos",
        Role::Label,
    ));
    for _ in 0..2 {
        shift_click(&mut window, &mut view, cell);
    }
    assert!(!lists_lb(&mut window, &mut view), "a Shift+double-click");

    // Playing style's list opens at the cell double-clicked too.
    wait(&mut window, &mut view);
    double_click_cell(&mut window, &mut view, "P72204", "Playing style");
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72204", "Playing style", Role::Label);
    let first = list_row(&nodes, cell, &playing_styles(PesVersion::Pes21)[0].1);
    let under = first.bounds().expect("bounds").y0 - cell.bounds().expect("bounds").y1;
    assert!((0.0..20.0).contains(&under), "{under} under 72204's cell");
}

// A pick writes the active cell's column of the block alone, and typed
// text takes a position's code or a style's name in either case.
#[test]
fn a_pick_and_typed_text_write_their_column_alone() {
    let (mut view, mut window) = squad("squad_lists_block");
    let (_, gk) = crate::view::abilities::playable_index("GK");

    // Pos active over a block that also holds Playing style: LB moves
    // the position and leaves the style.
    pick(&mut window, &mut view, "P72203", "Playing style");
    let nodes = draw(&mut window, &mut view);
    shift_click_squad_label(&mut window, &mut view, &nodes, "P72203", "Pos");
    let style_before = style(&view, 72203);
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72203", "Pos", Role::Label);
    click(&mut window, list_row(&nodes, cell, "LB"), &mut view);
    assert_eq!(pos(&view, 72203), pos_code("LB"), "LB picked");
    assert_eq!(style(&view, 72203), style_before, "Playing style kept");

    // `lb` over Pos and a rating block changes Pos alone.
    pick(&mut window, &mut view, "P72205", "Pos");
    let nodes = draw(&mut window, &mut view);
    shift_click_squad_label(&mut window, &mut view, &nodes, "P72205", "GK");
    let rating = player(&view, 72205).positions.playable[gk];
    let style5 = style(&view, 72205);
    type_text(&mut window, &mut view, "lb");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(pos(&view, 72205), pos_code("LB"), "lb typed");
    assert_eq!(
        player(&view, 72205).positions.playable[gk],
        rating,
        "the rating kept"
    );
    assert_eq!(style(&view, 72205), style5, "the style kept");

    // `build up` over Playing style is taken in either case; `ZZ` over
    // Pos changes nothing.
    let build_up = playing_styles(PesVersion::Pes21)
        .into_iter()
        .find(|(_, label)| label.eq_ignore_ascii_case("build up"))
        .map(|(stored, _)| stored)
        .expect("Build Up is a style");
    pick(&mut window, &mut view, "P72205", "Playing style");
    type_text(&mut window, &mut view, "build up");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(style(&view, 72205), build_up, "build up typed");
    let pos5 = pos(&view, 72205);
    pick(&mut window, &mut view, "P72205", "Pos");
    type_text(&mut window, &mut view, "ZZ");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(pos(&view, 72205), pos5, "ZZ changed nothing");
}

// The keyboard picks the row below the marked one and hands the table
// its keys back; Escape writes nothing and leaves nothing to undo.
#[test]
fn the_keyboard_picks_below_the_marked_row_and_escape_writes_nothing() {
    let (mut view, mut window) = squad("squad_lists_keyboard");
    pick(&mut window, &mut view, "P72203", "Pos");
    let marked = pos(&view, 72203) as usize;
    let slot = view.squad_cell.slot;
    press(&mut window, &mut view, egui::Key::Enter);
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowDown,
        egui::Modifiers::NONE,
    );
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(
        pos(&view, 72203),
        ((marked + 1) % POSITIONS.len()) as u8,
        "Down then Enter picked below the marked row"
    );
    draw(&mut window, &mut view);
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowDown,
        egui::Modifiers::NONE,
    );
    assert_eq!(view.squad_cell.slot, slot + 1, "the next Down moved down");

    let (mut view, mut window) = squad("squad_lists_escape");
    pick(&mut window, &mut view, "P72203", "Pos");
    let before = pos(&view, 72203);
    press(&mut window, &mut view, egui::Key::Enter);
    press(&mut window, &mut view, egui::Key::Escape);
    assert_eq!(pos(&view, 72203), before, "Escape wrote nothing");
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "Escape left nothing to undo"
    );
}

/// The entry of the open list the keyboard is on, on a fresh frame.
fn list_focus(window: &mut Headless, view: &mut SaveView) -> Option<String> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let focused = window.ctx.memory(|memory| memory.focused())?.accesskit_id();
    let (_, node) = pairs.iter().find(|(id, _)| *id == focused)?;
    node.label().map(str::to_owned)
}

/// Whether the open list's `entry` stands whole in the part of the list that
/// shows, once its scroll has ended.
fn list_shows(window: &mut Headless, view: &mut SaveView, entry: &str) -> bool {
    for _ in 0..5 {
        drain_frame(window, view);
    }
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let row = node_labeled(&nodes, Role::Button, entry).bounds();
    let row = row.expect("the entry's bounds");
    let row = egui::Rect::from_min_max(
        egui::pos2(row.x0 as f32, row.y0 as f32),
        egui::pos2(row.x1 as f32, row.y1 as f32),
    );
    // The list is painted over the table, whose cells hold the same codes.
    let painted = shapes.iter().rfind(|clipped| match &clipped.shape {
        egui::Shape::Text(text) => {
            text.galley.job.text == entry && row.contains(text.visual_bounding_rect().center())
        }
        _ => false,
    });
    painted.is_some_and(|text| {
        let shown = text.clip_rect.y_range();
        shown.min <= row.min.y + 0.5 && row.max.y <= shown.max + 0.5
    })
}

// The keyboard rests on the marked entry until an arrow moves it by one, and
// stays on the list's first and last entries when an arrow points past them.
#[test]
fn the_arrows_stay_inside_the_open_list() {
    let (mut view, mut window) = squad("squad_lists_ends");
    let second_last = POSITIONS[POSITIONS.len() - 2];
    let last = POSITIONS[POSITIONS.len() - 1];
    for (id, marked, arrow, end) in [
        (72203, POSITIONS[1], egui::Key::ArrowUp, POSITIONS[0]),
        (72206, second_last, egui::Key::ArrowDown, last),
    ] {
        let mut entry = player(&view, id).clone();
        entry.positions.registered = pos_code(marked);
        view.session.as_mut().unwrap().edit_players(vec![entry]);
        pick(&mut window, &mut view, &format!("P{id}"), "Pos");
        press(&mut window, &mut view, egui::Key::Enter);
        for _ in 0..2 {
            assert_eq!(
                list_focus(&mut window, &mut view).as_deref(),
                Some(marked),
                "at rest on the marked entry"
            );
        }
        for _ in 0..2 {
            press(&mut window, &mut view, arrow);
            assert_eq!(
                list_focus(&mut window, &mut view).as_deref(),
                Some(end),
                "{arrow:?} from {marked}, then again"
            );
        }
        press(&mut window, &mut view, egui::Key::Escape);
    }
}

// Playing style's list is longer than what shows of it: it opens scrolled to
// the marked entry, and an arrow onto an entry out of view scrolls to that one.
#[test]
fn the_open_list_scrolls_to_the_entry_the_keyboard_is_on() {
    let (mut view, mut window) = squad("squad_lists_scroll");
    let styles = playing_styles(PesVersion::Pes21);
    let [.., (stored, marked), (_, last)] = &styles[..] else {
        panic!("two styles or more");
    };
    let mut entry = player(&view, 72203).clone();
    entry.positions.playing_style = *stored;
    view.session.as_mut().unwrap().edit_players(vec![entry]);
    pick(&mut window, &mut view, "P72203", "Playing style");
    press(&mut window, &mut view, egui::Key::Enter);
    assert!(
        list_shows(&mut window, &mut view, marked),
        "{marked}, on which the list opened"
    );
    assert!(
        !list_shows(&mut window, &mut view, last),
        "premise: {last}, the entry after it, is out of view"
    );
    press(&mut window, &mut view, egui::Key::ArrowDown);
    assert!(
        list_shows(&mut window, &mut view, last),
        "{last}, reached by Down"
    );
}

// Pressed on the frame after the list opens or once it has rested, Tab and the
// arrows across leave the keyboard on the entry it is on, whichever that is,
// and Enter then picks it.
// SE-GUI-122
#[test]
fn tab_and_the_arrows_across_stay_on_the_open_lists_entry() {
    let (mut view, mut window) = squad("squad_lists_tab");
    let last = POSITIONS[POSITIONS.len() - 1];
    for marked in [POSITIONS[0], POSITIONS[6], last] {
        let mut entry = player(&view, 72203).clone();
        entry.positions.registered = pos_code(marked);
        view.session.as_mut().unwrap().edit_players(vec![entry]);
        // Once: a second click so soon would be a double-click, which opens
        // the list too.
        pick(&mut window, &mut view, "P72203", "Pos");
        for (which, modifiers) in [
            (egui::Key::Tab, egui::Modifiers::NONE),
            (egui::Key::Tab, egui::Modifiers::SHIFT),
            (egui::Key::ArrowLeft, egui::Modifiers::NONE),
            (egui::Key::ArrowRight, egui::Modifiers::NONE),
        ] {
            for rest in [0, 2] {
                let what = format!("{which:?} with {modifiers:?} on {marked}, {rest} frames in");
                draw(&mut window, &mut view);
                press(&mut window, &mut view, egui::Key::Enter);
                for _ in 0..rest {
                    draw(&mut window, &mut view);
                }
                press_key(&mut window, &mut view, which, modifiers);
                assert_eq!(
                    list_focus(&mut window, &mut view).as_deref(),
                    Some(marked),
                    "{what}"
                );
                press(&mut window, &mut view, egui::Key::Enter);
                assert!(
                    !egui::Popup::is_any_open(&window.ctx),
                    "{what}: Enter picked from the list"
                );
                assert_eq!(pos(&view, 72203), pos_code(marked), "{what}: its entry");
            }
        }
    }
}

// The wheel takes the list's cell out of view, under the headings or under the
// frozen columns: the list stays while a part of the cell shows, then closes.
// SE-GUI-122
#[test]
fn an_open_list_closes_once_its_cell_is_out_of_view() {
    for (heading, along) in [
        ("Pos", egui::vec2(0.0, 1.0)),
        ("Playing style", egui::vec2(1.0, 0.0)),
    ] {
        let (mut view, mut window) = squad_selection_window("squad_lists_scrolled", 1224.0, 500.0);
        pick(&mut window, &mut view, "P72203", heading);
        press(&mut window, &mut view, egui::Key::Enter);
        let nodes = draw(&mut window, &mut view);
        let cell = table_cell_bounds(&nodes, "P72203", heading);
        let to_half = to_half_covered(&nodes, "P72203", heading) * along;
        let nodes = wheel_by(&mut window, &mut view, to_half);
        assert!(
            cell_shows(&nodes, "P72203", heading),
            "premise: half of {heading} shows"
        );
        assert!(
            egui::Popup::is_any_open(&window.ctx),
            "{heading}'s list with half its cell in view"
        );
        let half = egui::vec2((cell.x1 - cell.x0) as f32, (cell.y1 - cell.y0) as f32) / 2.0;
        let nodes = wheel_by(
            &mut window,
            &mut view,
            (half + egui::Vec2::splat(2.0)) * along,
        );
        assert!(
            !cell_shows(&nodes, "P72203", heading),
            "premise: nothing of {heading} shows"
        );
        assert!(
            !egui::Popup::is_any_open(&window.ctx),
            "{heading}'s list closed with its cell"
        );
        assert!(
            !view.session.as_ref().unwrap().can_undo(),
            "{heading}: nothing was written"
        );
    }
}

// Pos is frozen: a scroll sideways, however fast, leaves its cell in view and its list open.
// SE-GUI-122
#[test]
fn a_scroll_sideways_leaves_poss_list_open() {
    let (mut view, mut window) = squad_selection_window("squad_lists_sideways", 1224.0, 500.0);
    pick(&mut window, &mut view, "P72203", "Pos");
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let first = heading_bounds(&nodes, "Playing style").x0;
    for along in [2000.0, -2000.0] {
        let nodes = wheel_by(&mut window, &mut view, egui::vec2(along, 0.0));
        let scrolled = !has_heading(&nodes, "Playing style")
            || heading_bounds(&nodes, "Playing style").x0 != first;
        assert_eq!(scrolled, along > 0.0, "premise: {along} scrolls the table");
        assert!(cell_shows(&nodes, "P72203", "Pos"), "premise: Pos stays");
        assert!(
            egui::Popup::is_any_open(&window.ctx),
            "Pos's list after a scroll of {along}"
        );
    }
}

// Enter on a cell scrolled out of view opens its list, which stays open while
// the table scrolls back to the cell.
#[test]
fn a_list_opened_on_a_cell_out_of_view_stays_while_the_table_scrolls_to_it() {
    for (heading, away, entry) in [
        ("Pos", egui::vec2(0.0, 2000.0), "LB"),
        ("Playing style", egui::vec2(2000.0, 0.0), "Goal Poacher"),
    ] {
        let (mut view, mut window) = squad_selection_window("squad_lists_away", 1224.0, 500.0);
        pick(&mut window, &mut view, "P72203", heading);
        let nodes = wheel_by(&mut window, &mut view, away);
        assert!(
            !cell_shows(&nodes, "P72203", heading),
            "premise: {heading} is scrolled away"
        );
        press(&mut window, &mut view, egui::Key::Enter);
        for frame in 0..4 {
            assert!(
                egui::Popup::is_any_open(&window.ctx),
                "{heading}'s list, {frame} frames after Enter"
            );
            draw(&mut window, &mut view);
        }
        let nodes = draw(&mut window, &mut view);
        assert!(
            cell_shows(&nodes, "P72203", heading),
            "{heading} is back in view"
        );
        node_labeled(&nodes, Role::Button, entry);
    }
}

// Picking the value the active cell already marks still writes the
// group's other rows, and a PES 16 style stores the version's value.
#[test]
fn the_marked_pick_writes_the_group_and_a_pes16_style_keeps_its_value() {
    let (mut view, mut window) = squad("squad_lists_marked");
    {
        let session = view.session.as_mut().unwrap();
        let mut between = session.file().player(72201).unwrap().clone();
        between.positions.registered = pos_code("GK");
        let mut gk = session.file().player(72202).unwrap().clone();
        gk.positions.registered = pos_code("GK");
        let mut cb = session.file().player(72203).unwrap().clone();
        cb.positions.registered = pos_code("CB");
        let mut gk10 = session.file().player(72210).unwrap().clone();
        gk10.positions.registered = pos_code("GK");
        session.edit_players(vec![between, gk, cb, gk10]);
    }
    // Premises: the stored positions, and 72203 (CB) the active cell so
    // its list marks CB; 72202 and 72210 (GK) the cells apart.
    assert_eq!(pos(&view, 72202), pos_code("GK"));
    assert_eq!(pos(&view, 72210), pos_code("GK"));
    assert_eq!(pos(&view, 72203), pos_code("CB"));
    pick(&mut window, &mut view, "P72202", "Pos");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Name", true);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Name", true);
    assert_eq!(view.squad_cell.slot, 2, "premise: 72203's cell is active");
    assert_eq!(
        view.squad_cell.apart.len(),
        2,
        "premise: two cells are apart"
    );
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72203", "Pos", Role::Label);
    let marked = list_row(&nodes, cell, "CB");
    assert_eq!(
        marked.toggled(),
        Some(accesskit::Toggled::True),
        "premise: CB is the marked row"
    );
    click(&mut window, marked, &mut view);
    assert_eq!(pos(&view, 72203), pos_code("CB"), "the active row wrote");
    assert_eq!(pos(&view, 72202), pos_code("CB"), "the group row wrote");
    assert_eq!(pos(&view, 72210), pos_code("CB"), "the second GK wrote");
    assert_eq!(pos(&view, 72201), pos_code("GK"), "the row between kept");
    undo(&mut window, &mut view);
    assert_eq!(pos(&view, 72202), pos_code("GK"), "one undo step");
    assert_eq!(pos(&view, 72210), pos_code("GK"), "the second GK restored");
    assert_eq!(pos(&view, 72203), pos_code("CB"), "the active row kept");
    assert_eq!(pos(&view, 72201), pos_code("GK"), "the row between kept");

    let path = fixture(PesVersion::Pes16, "squad_lists_pes16");
    let mut view = SaveView::new();
    view.open(&path);
    let team = cup_teams(view.session.as_ref().unwrap().file())
        .next()
        .expect("a cup team")
        .id;
    let slot = view
        .session
        .as_ref()
        .unwrap()
        .file()
        .team(team)
        .unwrap()
        .roster
        .iter()
        .position(|place| place.player_id != 0)
        .expect("a rostered player") as u8;
    let id = view
        .session
        .as_ref()
        .unwrap()
        .slot_player(team, slot)
        .expect("the slot's player");
    let name = "PES16TEST".to_owned();
    {
        let session = view.session.as_mut().unwrap();
        let mut entry = session.file().player(id).unwrap().clone();
        entry.name = name.clone();
        session.edit_players(vec![entry]);
    }
    view.selected = Some(Selection::Player(team, slot));
    view.team = TeamChoice::Team(team);
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let stored = playing_styles(PesVersion::Pes16)
        .into_iter()
        .find(|(_, label)| label.eq_ignore_ascii_case("offensive goalkeeper"))
        .map(|(stored, _)| stored)
        .expect("Offensive Goalkeeper is a PES 16 style");
    assert_eq!(stored, 17, "premise: PES 16's list has a hole at 16");
    pick(&mut window, &mut view, &name, "Playing style");
    assert_eq!(view.squad_cell.slot, slot, "premise: the cell is his row");
    type_text(&mut window, &mut view, "offensive goalkeeper");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(style(&view, id), stored, "the PES 16 style stored 17");
}

// A press in the table body that goes to the row selection closes the
// open pick list: a drag's release is no click, and a list left open
// and empty would hold the keyboard for good.
#[test]
fn a_drag_away_from_an_open_list_closes_it() {
    let (mut view, mut window) = squad("squad_lists_drag_close");
    pick(&mut window, &mut view, "P72203", "Pos");
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72203", "Pos", Role::Label);
    list_row(&nodes, cell, "GK");

    // A drag elsewhere in the table, released: no click ever lands.
    let from = centre(cell_in_row(&nodes, "P72206", "Age", Role::Label));
    let onto = centre(cell_in_row(&nodes, "P72208", "Age", Role::Label));
    drag(&mut window, from, onto, &mut view);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72203", "Pos", Role::Label);
    let at = cell.bounds().expect("the cell's bounds");
    assert!(
        !nodes.iter().any(|node| {
            node.role() == Role::Button
                && node.label() == Some("GK")
                && node.bounds().is_some_and(|b| {
                    b.y0 >= at.y1 - 1.0 && b.x0 < at.x1 + 8.0 && b.x1 > at.x0 - 8.0
                })
        }),
        "the list closed"
    );
    type_text(&mut window, &mut view, "5");
    assert!(view.squad_typing.is_some(), "the typing reached the table");
}

// A press on the empty space below the rows closes Pos's open list:
// the press moves 20 points before the release, so no click lands, and
// nothing stays edged.
#[test]
fn a_press_below_the_rows_closes_the_open_list() {
    let (mut view, mut window) =
        squad_selection_window("squad_lists_empty_close", 1600.0, DEFAULT_PANE.y + 200.0);
    pick(&mut window, &mut view, "P72203", "Pos");
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72203", "Pos", Role::Label);
    list_row(&nodes, cell, "LB");
    let at = empty_below(&mut window, &mut view);

    window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let moved = at + egui::vec2(20.0, 0.0);
    window.frame(vec![egui::Event::PointerMoved(moved)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(pointer_at(moved, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        !nodes
            .iter()
            .any(|node| node.role() == Role::Button && node.label() == Some("LB")),
        "the list closed"
    );
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert!(edged.is_empty(), "nothing is edged");
}
