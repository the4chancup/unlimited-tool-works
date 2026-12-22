//! Ctrl+C and Ctrl+V on the Squad screen: the active cell's value copied,
//! and a text pasted into the selected cells.

use super::block::{gd_block, shift_click_squad_label};
use super::boxes::{captain, gd_cards, holders};
use super::typing::{pick, pick_block, pick_cells, player, press, speed, type_text, undo};
use super::*;
use crate::view::tests::clipboard::{
    assert_edit_menu_tips, assert_no_edit, click_player_row, copied_text, copy_stats_result,
    ctrl_c, ctrl_v, menu_paste, notice, open_window, stats_fixture,
};
use team_widgets::cards::playing_styles;

/// `id`'s record changed by `change`, as an edit of the open save.
fn edit(view: &mut SaveView, id: u32, change: impl FnOnce(&mut PlayerEntry)) {
    let mut entry = player_entry(view, id);
    change(&mut entry);
    view.session.as_mut().unwrap().edit_players(vec![entry]);
}

/// `name`'s cell under `heading`, drawn as a `role`, clicked left of its
/// middle, which a card's box does not reach.
fn pick_role(window: &mut Headless, view: &mut SaveView, name: &str, heading: &str, role: Role) {
    let nodes = draw(window, view);
    let at = centre(cell_in_row(&nodes, name, heading, role)) - egui::vec2(8.0, 0.0);
    press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
}

/// `name`'s Captain cell made the active one from the cell beside it: a
/// click could land on the radio.
fn pick_captain(window: &mut Headless, view: &mut SaveView, name: &str) {
    pick(window, view, name, "Height");
    press(window, view, egui::Key::ArrowLeft);
}

/// `name`'s cell under Cards held clicked, where the table has one held
/// column.
fn pick_held(window: &mut Headless, view: &mut SaveView, name: &str) {
    let nodes = draw(window, view);
    let bounds = table_cell_bounds(&nodes, name, "Cards held");
    let at = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
}

/// `text` as a success notice reads.
fn success(text: &str) -> Option<(&str, NoticeKind)> {
    Some((text, NoticeKind::Success))
}

/// The Edit menu's `entry` dead, its tooltip `tip`; the menu is closed
/// after.
fn assert_dead(window: &mut Headless, view: &mut SaveView, entry: &str, tip: &str) {
    let nodes = open_menu(window, view, "Edit", entry);
    let item = menu_item(&nodes, entry);
    assert!(item.is_disabled(), "{entry} is dead");
    assert_eq!(
        tooltip_containing(window, view, centre(item), tip).as_deref(),
        Some(tip),
        "{entry}'s tooltip"
    );
    egui::Popup::close_all(&window.ctx);
}

/// `id`'s rating as a centre back.
fn centre_back(view: &SaveView, id: u32) -> u8 {
    let (_, at) = crate::view::abilities::playable_index("CB");
    player(view, id).positions.playable[at]
}

// SE-GUI-115
#[test]
fn a_cells_value_is_copied_alone_and_pasted_into_the_cells_that_take_it() {
    let (mut view, mut window) = squad_selection_window("squad_clip_115", 1600.0, DEFAULT_PANE.y);
    edit(&mut view, 72203, |entry| entry.stats.finishing = 88);
    pick(&mut window, &mut view, "P72203", "Finishing");
    assert_eq!(ctrl_c(&mut window, &mut view).as_deref(), Some("88"));
    assert_eq!(notice(&view), success("P72203's Finishing copied."));

    let cells = [
        ("P72205", "Finishing", false),
        ("P72207", "Speed", true),
        ("P72208", "CB", true),
    ];
    pick_cells(&mut window, &mut view, &cells);
    let values = |view: &SaveView| {
        (
            player(view, 72205).stats.finishing,
            speed(view, 72207),
            centre_back(view, 72208),
        )
    };
    let selection = |view: &SaveView| {
        let cell = &view.squad_cell;
        (
            (cell.slot, cell.column, cell.anchor.slot, cell.anchor.column),
            cells_apart(view),
            view.selected,
            view.group.clone(),
        )
    };
    let (before, selected) = (values(&view), selection(&view));
    assert!(before.0 != 88 && before.1 != 88, "premise: {before:?}");
    assert_eq!(
        (view.squad_cell.slot, selected.1.len()),
        (slot_of(&view, 722, 72208), 2),
        "premise: the rating's cell is selected too"
    );
    // The second paste changes nothing and says the same.
    for paste in ["first", "second"] {
        view.notice = None;
        ctrl_v(&mut window, &mut view, "88");
        assert_eq!(values(&view), (88, 88, before.2), "the {paste} paste");
        assert_eq!(
            notice(&view),
            success("88 pasted into 2 cells."),
            "the {paste} paste"
        );
        assert_eq!(selection(&view), selected, "the {paste} paste");
    }
    undo(&mut window, &mut view);
    assert_eq!(values(&view), before, "one Undo takes both back");
    assert_eq!(
        undo_entries(&mut window, &mut view),
        1,
        "72203's own edit alone is left to undo"
    );
}

// In a sorted table the rows are not in the roster's order, and the
// active cell is where a drag ended, not the block's first. A paste reaches
// the rows the block covers as sorted.
// SE-GUI-115
#[test]
fn a_sorted_tables_block_copies_its_active_cell_and_takes_a_paste_in_its_own_rows() {
    let (mut view, mut window) = gd_block("squad_clip_sorted");
    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, "Finishing"), &mut view);
    let nodes = draw(&mut window, &mut view);
    let names: Vec<String> = squad_rows(&nodes).into_iter().map(|row| row.1).collect();
    assert_eq!(names[..2], ["P72210", "P72202"], "premise: sorted");
    assert_eq!(slot_of(&view, 722, 72202), 0, "premise: the roster's first");
    let middle = |name, heading| centre(cell_in_row(&nodes, name, heading, Role::Label));
    let block = |window: &mut Headless, view: &mut SaveView, heading| {
        let (from, onto) = (middle("P72210", heading), middle("P72202", heading));
        drag(window, from, onto, view);
        assert_eq!(
            (view.squad_cell.slot, view.squad_cell.anchor.slot),
            (0, 9),
            "premise: a block from 72210's {heading} to 72202's"
        );
    };
    block(&mut window, &mut view, "Finishing");
    assert_eq!(ctrl_c(&mut window, &mut view).as_deref(), Some("50"));
    assert_eq!(notice(&view), success("P72202's Finishing copied."));

    block(&mut window, &mut view, "Speed");
    let between = speed(&view, 72203);
    assert_ne!(
        between, 88,
        "premise: a player between the two in the roster"
    );
    ctrl_v(&mut window, &mut view, "88");
    assert_eq!(notice(&view), success("88 pasted into 2 cells."));
    assert_eq!((speed(&view, 72210), speed(&view, 72202)), (88, 88));
    assert_eq!(speed(&view, 72203), between);
}

/// `values` as the Finishing of the players they name, each an edit.
fn set_finishing(view: &mut SaveView, values: &[(u32, u8)]) {
    for &(id, value) in values {
        edit(view, id, |entry| entry.stats.finishing = value);
    }
}

// A paste or an undo moves the rows of a table sorted by the column it
// changes. A block that would then cover other players ends at the active
// cell, a cell selected apart staying selected; one that covers the same
// players in another order stays.
// SE-GUI-116
#[test]
fn a_block_ends_when_an_edit_or_an_undo_moves_other_players_into_it_or_its_own_out() {
    let (mut view, mut window) = gd_block("squad_clip_moved_rows");
    let (window, view) = (&mut window, &mut view);
    let finishing =
        |view: &SaveView| [72203, 72206, 72209].map(|id| player(view, id).stats.finishing);
    let corners = |view: &SaveView| {
        let cell = &view.squad_cell;
        (
            (cell.slot, cell.column),
            (cell.anchor.slot, cell.anchor.column),
        )
    };
    let slot = |view: &SaveView, id| slot_of(view, 722, id);
    set_finishing(view, &[(72206, 80), (72203, 75), (72209, 70)]);
    let nodes = draw(window, view);
    click(window, heading_node(&nodes, "Finishing"), view);

    let block = [("P72206", "Finishing"), ("P72209", "Finishing")];
    pick_block(window, view, block[0], block[1]);
    ctrl_v(window, view, "60");
    assert_eq!(notice(view), success("60 pasted into 3 cells."));
    // The three tie, so 72203 now stands over the two corners.
    let active = corners(view).0;
    assert_eq!(
        active.0,
        slot(view, 72209),
        "72209's cell stays the active one"
    );
    assert_eq!(corners(view), (active, active), "the paste ends the block");
    ctrl_v(window, view, "61");
    assert_eq!(notice(view), success("61 pasted into 1 cell."));
    assert_eq!(finishing(view), [60, 60, 61]);

    // 72209 stands over 72203: the undo puts 72206 between the two.
    let cells = [("P72201", "Age", false), ("P72209", "Finishing", true)];
    pick_cells(window, view, &cells);
    let nodes = draw(window, view);
    shift_click_squad_label(window, view, &nodes, "P72203", "Speed");
    let (active, first) = corners(view);
    assert_eq!(
        (active.0, first.0),
        (slot(view, 72203), slot(view, 72209)),
        "premise"
    );
    assert_ne!(active.1, first.1, "premise: more than one column");
    let apart = cells_apart(view);
    assert_eq!(apart.len(), 1, "premise: 72201's Age");
    undo(window, view);
    assert_eq!(finishing(view), [60, 60, 60], "premise");
    draw(window, view);
    assert_eq!(corners(view), (active, active), "the undo ends the block");
    assert_eq!(cells_apart(view), apart, "and leaves the cell apart");

    // Tied, 72205 and 72207 change places between the two corners.
    set_finishing(view, &[(72206, 50), (72203, 80), (72207, 76), (72205, 75)]);
    let block = [("P72203", "Finishing"), ("P72209", "Finishing")];
    pick_block(window, view, block[0], block[1]);
    for text in ["90", "91"] {
        ctrl_v(window, view, text);
        assert_eq!(
            notice(view),
            success(&format!("{text} pasted into 4 cells."))
        );
    }
}

// SE-GUI-115
#[test]
fn each_kind_of_cell_copies_the_text_it_shows() {
    let (mut view, mut window) = gd_cards("squad_clip_kinds", &[]);
    assert_eq!(SKILLS[0], "scissors_feint", "premise");
    let cmf = POSITIONS.iter().position(|code| *code == "CMF").unwrap();
    let (_, cb) = crate::view::abilities::playable_index("CB");
    edit(&mut view, 72203, |entry| {
        entry.stats.finishing = 88;
        entry.positions.playable[cb] = 1;
        entry.positions.stronger_foot = 1;
        entry.positions.registered = u8::try_from(cmf).unwrap();
        // PES 2021's Offensive Fullback.
        entry.positions.playing_style = 15;
        entry.skills.skills[0] = true;
    });
    let (label, check) = (Role::Label, Role::CheckBox);
    for (name, heading, role, text, column) in [
        ("P72203", "Finishing", label, "88", "Finishing"),
        ("P72203", "CB", label, "B", "Centre Back"),
        ("P72203", "Stronger foot", label, "L", "Stronger foot"),
        ("P72203", "Pos", label, "CMF", "Registered position"),
        (
            "P72203",
            "Playing style",
            label,
            "Offensive Fullback",
            "Playing style",
        ),
        ("P72203", "Scissors Feint", check, "1", "Scissors Feint"),
        ("P72204", "Scissors Feint", check, "0", "Scissors Feint"),
    ] {
        pick_role(&mut window, &mut view, name, heading, role);
        assert_eq!(
            ctrl_c(&mut window, &mut view).as_deref(),
            Some(text),
            "{name}'s {column}"
        );
        assert_eq!(
            notice(&view),
            success(&format!("{name}'s {column} copied."))
        );
    }
    for (name, text) in [("P72201", "1"), ("P72203", "0")] {
        pick_captain(&mut window, &mut view, name);
        let copied = ctrl_c(&mut window, &mut view);
        assert_eq!(copied.as_deref(), Some(text), "{name}'s Captain");
        assert_eq!(notice(&view), success(&format!("{name}'s Captain copied.")));
    }
    // A hidden group moves the columns after it.
    view.squad_groups.retain(|group| group != "general");
    for (cards, text) in [
        (CardsShown::Owned, "Scissors Feint"),
        (CardsShown::Short, "Scissors"),
    ] {
        view.squad_cards = cards;
        pick_held(&mut window, &mut view, "P72203");
        view.notice = None;
        assert_eq!(
            ctrl_c(&mut window, &mut view).as_deref(),
            Some(text),
            "the held card under {cards:?}"
        );
        assert_eq!(notice(&view), success("P72203's Cards held copied."));
    }
}

/// `version`'s fixture with every value the Squad table shows of 701's
/// first two players set apart, 70101's to the greater.
fn all_values_apart(version: PesVersion, test: &str) -> PathBuf {
    let path = fixture(version, test);
    let mut file = EditFile::from_bytes(&fixture_save(version)).unwrap();
    let stored = schema_for(version).player_field_set();
    let nations = crate::nations::nations(version);
    let styles = playing_styles(version);
    for (slot, high) in [(0, true), (1, false)] {
        let pair = |greater: u8, lesser: u8| if high { greater } else { lesser };
        let place = &mut file.team_mut(701).unwrap().roster[slot];
        place.number = pair(45, 7).into();
        let id = place.player_id;
        assert_eq!(id, 70101 + slot as u32, "premise: the slot's player");
        let entry = file.player_mut(id).unwrap();
        entry.basic.age = pair(40, 20);
        entry.basic.height = pair(200, 160);
        entry.basic.weight = pair(99, 60);
        let nation = if high {
            nations.last()
        } else {
            nations.first()
        };
        entry.basic.nationality = nation.unwrap().0;
        for small in &crate::view::abilities::SMALL_STATS {
            (small.set)(&mut entry.stats, pair(small.max, small.min) - small.shift);
        }
        for ability in 0..ABILITY_STATS.len() {
            entry.stats.set_ability(ability, pair(88, 44));
        }
        entry.positions.stronger_foot = pair(1, 0);
        entry.positions.stronger_hand = entry.positions.stronger_hand.map(|_| pair(1, 0));
        entry.positions.registered = pair(12, 0);
        let style = if high { styles.last() } else { styles.first() };
        entry.positions.playing_style = style.unwrap().0;
        entry.positions.playable = [pair(2, 0); 13];
        for (index, held) in entry.skills.skills.iter_mut().enumerate() {
            *held = high && stored.contains(&PlayerField::Skill(index as u8));
        }
        for (index, held) in entry.skills.com_styles.iter_mut().enumerate() {
            *held = high && stored.contains(&PlayerField::ComStyle(index as u8));
        }
    }
    file.save(&path).unwrap();
    path
}

/// Puts the active cell on 701's roster `slot` and `column`, counted as
/// the selection counts them, with no click: a table's every column is
/// many clicks.
fn put_cell(view: &mut SaveView, slot: u8, column: usize) {
    view.selected = Some(Selection::Player(701, slot));
    let cell = &mut view.squad_cell;
    (cell.slot, cell.column) = (slot, column);
    (cell.anchor.slot, cell.anchor.column) = (slot, column);
}

// The captain's column alone takes no text, and Cards held is not drawn
// under All.
// SE-GUI-115
#[test]
fn what_a_cell_copies_it_takes_back() {
    for (version, test) in [
        (PesVersion::Pes17, "squad_clip_columns_17"),
        (PesVersion::Pes21, "squad_clip_columns_21"),
    ] {
        let (_, mut view) = open_window(&all_values_apart(version, test));
        view.selected = Some(Selection::Player(701, 0));
        let mut wide = Headless::sized(12000.0, DEFAULT_PANE.y);
        press_squad(&mut wide, &mut view);
        // The `#` and Name headings stand over no cell of the selection's.
        let columns = column_headings(&draw(&mut wide, &mut view)).len() - 2;
        // Small, for speed: the keys read cells that are out of view too.
        let mut window = Headless::sized(600.0, 300.0);
        let mut captains = 0;
        for column in 0..columns {
            put_cell(&mut view, 0, column);
            let text = ctrl_c(&mut window, &mut view)
                .unwrap_or_else(|| panic!("{version:?}: column {column} copies nothing"));
            let named = notice(&view).expect("the copy's notice").0.to_owned();
            if named.ends_with("'s Captain copied.") {
                captains += 1;
                continue;
            }
            put_cell(&mut view, 1, column);
            assert_ne!(
                ctrl_c(&mut window, &mut view).as_ref(),
                Some(&text),
                "premise: {version:?}: {named} the two differ"
            );
            ctrl_v(&mut window, &mut view, &text);
            assert_eq!(
                ctrl_c(&mut window, &mut view).as_ref(),
                Some(&text),
                "{version:?}: {named} pasted onto the other player"
            );
        }
        assert_eq!(captains, 1, "{version:?}: the captain's column was met");
        put_cell(&mut view, 0, columns);
        assert_eq!(
            ctrl_c(&mut window, &mut view),
            None,
            "{version:?}: the table has no more columns"
        );
        let (from, onto) = (player_entry(&view, 70101), player_entry(&view, 70102));
        assert_eq!(onto.basic, from.basic, "{version:?}");
        assert_eq!(onto.stats, from.stats, "{version:?}");
        assert_eq!(onto.positions, from.positions, "{version:?}");
        assert_eq!(onto.skills, from.skills, "{version:?}");
        let roster = team_entry(&view, 701).roster;
        assert_eq!(roster[1].number, roster[0].number, "{version:?}");
    }
}

// A cell copied in a spreadsheet comes with a line end.
// SE-GUI-115
#[test]
fn the_spaces_and_line_ends_around_the_text_are_neither_written_nor_named() {
    let (mut view, mut window) = gd_block("squad_clip_line_end");
    pick(&mut window, &mut view, "P72204", "Finishing");
    assert_eq!(player(&view, 72204).stats.finishing, 10, "premise");
    ctrl_v(&mut window, &mut view, " 88 \r\n");
    assert_eq!(player(&view, 72204).stats.finishing, 88);
    assert_eq!(notice(&view), success("88 pasted into 1 cell."));
}

// SE-GUI-115
#[test]
fn a_text_no_cell_takes_changes_nothing_and_says_nothing() {
    let (mut view, mut window) = gd_block("squad_clip_refused");
    pick(&mut window, &mut view, "P72204", "Finishing");
    press_segment(&mut window, &mut view, "Stats");
    let stats = ctrl_c(&mut window, &mut view).expect("the player's stats");
    assert!(stats.contains("# copied: stats"), "premise: a stats copy");
    press_squad(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert_eq!(ctrl_c(&mut window, &mut view).as_deref(), Some("10"));
    let before = player_entry(&view, 72204);
    for text in [stats.as_str(), "120", "", "\r\n"] {
        ctrl_v(&mut window, &mut view, text);
        assert_eq!(player_entry(&view, 72204), before, "{text:?}");
        assert_no_edit(&view, text);
        assert_eq!(
            notice(&view),
            success("P72204's Finishing copied."),
            "{text:?} leaves the earlier notice"
        );
    }
}

// SE-GUI-115
#[test]
fn with_no_cell_selected_both_keys_and_both_entries_are_dead() {
    let (mut view, mut window) = gd_block("squad_clip_cleared");
    pick(&mut window, &mut view, "P72204", "Finishing");
    let at = empty_below(&mut window, &mut view);
    press_release(&mut window, at, |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(ctrl_c(&mut window, &mut view), None);
    ctrl_v(&mut window, &mut view, "88");
    assert_no_edit(&view, "nothing is selected");
    assert_eq!(notice(&view), None);
    for entry in ["Copy", "Paste"] {
        assert_dead(&mut window, &mut view, entry, "No cell is selected");
    }
    // An arrow brings the active cell back, and the keys with it.
    press(&mut window, &mut view, egui::Key::ArrowDown);
    assert_eq!(ctrl_c(&mut window, &mut view).as_deref(), Some("10"));
}

// A card is copied as its box's 1, which gives it to another player. The
// Cards held cells and the captain's take no text.
// SE-GUI-115
#[test]
fn a_card_pastes_as_its_box_and_a_held_card_or_the_captain_takes_none() {
    let (mut view, mut window) = gd_cards("squad_clip_cards", &[72203]);
    let check = Role::CheckBox;
    pick_role(&mut window, &mut view, "P72203", "Heading", check);
    let copied = ctrl_c(&mut window, &mut view).expect("the card's text");
    pick_role(&mut window, &mut view, "P72204", "Heading", check);
    ctrl_v(&mut window, &mut view, &copied);
    assert_eq!(holders(&view), [72203, 72204]);
    assert_eq!(notice(&view), success("1 pasted into 1 cell."));

    pick_captain(&mut window, &mut view, "P72203");
    view.notice = None;
    ctrl_v(&mut window, &mut view, "1");
    assert_eq!(captain(&view), 72201, "the captain stays");
    view.squad_cards = CardsShown::Short;
    for name in ["P72203", "P72205"] {
        pick_held(&mut window, &mut view, name);
        for text in ["Scissors", "1", "0"] {
            ctrl_v(&mut window, &mut view, text);
        }
    }
    assert_eq!(holders(&view), [72203, 72204]);
    assert_eq!(notice(&view), None);
    assert_eq!(undo_entries(&mut window, &mut view), 1, "the card's paste");

    // 72205's place is empty: it copies nothing.
    pick_held(&mut window, &mut view, "P72205");
    assert_eq!(ctrl_c(&mut window, &mut view), None);
    assert_eq!(notice(&view), None);
    assert_dead(&mut window, &mut view, "Copy", "The active cell is empty");
    let nodes = open_menu(&mut window, &mut view, "Edit", "Paste");
    let paste = menu_item(&nodes, "Paste");
    assert!(!paste.is_disabled(), "Copy alone is dead");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(paste), "Pastes ").as_deref(),
        Some("Pastes into the selected cell")
    );
}

// SE-GUI-115
#[test]
fn the_edit_menu_copies_and_pastes_cells_as_the_keys_do() {
    let (mut view, mut window) = gd_block("squad_clip_menu");
    pick(&mut window, &mut view, "P72210", "Finishing");
    assert_edit_menu_tips(
        &mut window,
        &mut view,
        "Copies P72210's Finishing",
        "Pastes into the selected cell",
    );
    choose(&mut window, &mut view, "Edit", "Copy");
    let copied = copied_text(&window).expect("the menu's Copy wrote the clipboard");
    assert_eq!(copied, "99");
    assert_eq!(notice(&view), success("P72210's Finishing copied."));

    let cells = [("P72204", "Finishing", false), ("P72207", "Speed", true)];
    pick_cells(&mut window, &mut view, &cells);
    assert_ne!(speed(&view, 72207), 99, "premise");
    assert_edit_menu_tips(
        &mut window,
        &mut view,
        "Copies P72207's Speed",
        "Pastes into the selected cells",
    );
    menu_paste(&mut window, &mut view);
    assert_no_edit(&view, "asking for the text");
    ctrl_v(&mut window, &mut view, &copied);
    assert_eq!(player(&view, 72204).stats.finishing, 99);
    assert_eq!(speed(&view, 72207), 99);
    assert_eq!(notice(&view), success("99 pasted into 2 cells."));
}

#[test]
fn while_text_is_typed_over_a_cell_both_keys_are_the_fields() {
    let (mut view, mut window) = gd_block("squad_clip_typing");
    // An age takes 4, 5 and 45 alike.
    pick(&mut window, &mut view, "P72204", info_strip::AGE_LABEL);
    let age = player(&view, 72204).basic.age;
    assert!(![4, 5, 45].contains(&age), "premise: {age}");
    type_text(&mut window, &mut view, "4");
    // The field copies its selected text, and nothing in it is selected.
    assert_eq!(ctrl_c(&mut window, &mut view), None);
    ctrl_v(&mut window, &mut view, "5");
    assert_no_edit(&view, "the field took the text");
    assert_eq!(notice(&view), None);
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(player(&view, 72204).basic.age, 45);
}

#[test]
fn off_squad_the_keys_copy_and_paste_a_players_stats_again() {
    let path = stats_fixture("squad_clip_off");
    let (mut window, mut view) = open_window(&path);
    view.team = TeamChoice::Team(701);
    let expected = copy_stats_result(&path, 70101, 70102);
    click_player_row(&mut window, &mut view, 701, 0);
    press_squad(&mut window, &mut view);
    draw(&mut window, &mut view);
    let cell = ctrl_c(&mut window, &mut view).expect("the active cell's text");
    assert!(POSITIONS.contains(&cell.as_str()), "on Squad: {cell}");

    press_segment(&mut window, &mut view, "Stats");
    let stats = ctrl_c(&mut window, &mut view).expect("the player's stats");
    assert!(stats.contains("# copied: stats"), "off Squad: {stats}");
    click_player_row(&mut window, &mut view, 701, 1);
    ctrl_v(&mut window, &mut view, &stats);
    assert_eq!(player_entry(&view, 70102), expected);
}

// The shirt number is the roster place's, so a place whose player the
// save lacks still takes one, and copies nothing.
#[test]
fn a_row_whose_player_the_save_lacks_copies_nothing() {
    let path = gd_named("squad_clip_dangling");
    let mut file = EditFile::load(&path).unwrap();
    file.team_mut(722).unwrap().roster[4].player_id = 99999;
    assert!(file.player(99999).is_none(), "premise: no such player");
    file.save(&path).unwrap();
    let (mut window, mut view) = open_window(&path);
    view.selected = Some(Selection::Player(722, 3));
    press_squad(&mut window, &mut view);
    for (key, heading) in [
        (egui::Key::ArrowDown, "Pos"),
        (egui::Key::ArrowRight, "Shirt number"),
    ] {
        press(&mut window, &mut view, key);
        assert_eq!(view.squad_cell.slot, 4, "premise: the row with no player");
        assert_eq!(ctrl_c(&mut window, &mut view), None, "{heading}");
        assert_eq!(notice(&view), None, "{heading}");
    }
    let number = |view: &SaveView| team_entry(view, 722).roster[4].number;
    assert_ne!(number(&view), 45, "premise");
    ctrl_v(&mut window, &mut view, "45");
    assert_eq!(number(&view), 45);
    assert_eq!(notice(&view), success("45 pasted into 1 cell."));
}

// The keys are read before the table's draw brings a cell back inside a
// table that lost its row or its column.
#[test]
fn a_cell_the_table_no_longer_has_is_no_cell() {
    let (mut view, mut window) = gd_block("squad_clip_outside");
    pick(&mut window, &mut view, "P72204", "Finishing");
    type Lose = fn(&mut SaveView);
    let cases: [(&str, Lose); 3] = [
        ("row", |view| view.squad_cell.slot = 39),
        ("column", |view| view.squad_cell.column = 999),
        ("team", |view| view.squad_cell.team = None),
    ];
    for (lost, lose) in cases {
        lose(&mut view);
        assert_eq!(ctrl_c(&mut window, &mut view), None, "{lost}");
        lose(&mut view);
        ctrl_v(&mut window, &mut view, "88");
        assert_no_edit(&view, lost);
    }
    assert_eq!(notice(&view), None);
}
