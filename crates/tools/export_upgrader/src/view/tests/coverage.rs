//! Full or Midcup, the combo at each team export's row: what it starts at and says, and what
//! a pick reads, keeps and passes to the run. A read stays in flight for the window until the
//! test ticks, so a test that ticks nothing holds it.

use std::fs;
use std::path::PathBuf;

use egui::accesskit::{Node, Role};
use export_grid::{Cell, cell_places};
use pes_version::PesVersion;

use super::detail::archive_export;
use super::outcome::{colours, label_rects};
use super::{
    Window, bad_note_export, button, centre, clean_old_export, click, draw_empty, fills_over,
    game_save, grid_row, minimal_old_export, open, painted, read_to_end, read_with_a_save,
    released_run, replace_save, tick_until_done, tooltip_shows, tree, upgrade_to_end,
    written_alone,
};
use crate::cli::Coverage;
use crate::test_support::complete_old_with_a_face;

/// A window over clean exports of `/co/` named `names`, in the grid's order, with a save that
/// holds the team, their read done.
fn read_window(test: &str, names: &[&str]) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    for name in names {
        clean_old_export(&w, name);
    }
    read_with_a_save(&mut w);
    w
}

/// The combos `nodes` hold, from the top row's down.
fn combos(nodes: &[Node]) -> Vec<&Node> {
    let is_combo = |node: &&Node| node.role() == Role::ComboBox;
    let mut found: Vec<&Node> = nodes.iter().filter(is_combo).collect();
    found.sort_by(|a, b| centre(a).y.total_cmp(&centre(b).y));
    found
}

/// What each combo shows, and whether it is greyed, from the top row's down.
pub(super) fn shown(nodes: &[Node]) -> Vec<(&str, bool)> {
    let found = combos(nodes).into_iter();
    found
        .map(|combo| (combo.value().expect("its option"), combo.is_disabled()))
        .collect()
}

/// `option` picked in the combo at `index` from the top: the combo clicked, then its list's
/// item. Returns the frame after's nodes; nothing has ticked.
pub(super) fn pick(w: &mut Window, index: usize, option: &str) -> Vec<Node> {
    let nodes = draw_empty(w);
    let list = click(w, combos(&nodes)[index]);
    let is_item = |node: &&Node| node.role() == Role::Button && node.label() == Some(option);
    let item = list.iter().find(is_item).expect("the open list's item");
    click(w, item)
}

/// The texts of `name`'s cells that hold a `code` finding, its label first.
fn holders(w: &Window, name: &str, code: &str) -> Vec<String> {
    let has = |cell: &Cell| {
        cell.messages
            .iter()
            .any(|message| message.code.code == code)
    };
    cell_places(grid_row(w, name))
        .filter(|(_, cell)| has(cell))
        .map(|(_, cell)| cell.text.clone())
        .collect()
}

/// Where `name`'s label window says the export goes.
fn goes_to<'a>(w: &'a Window, name: &str) -> Option<&'a str> {
    grid_row(w, name).label.to.as_deref()
}

/// The tag's line in the log, one for each export, of the read's lines or of the run's.
fn tag_lines(w: &Window, of_the_run: bool) -> Vec<String> {
    let (read, run) = w.tool.lines.split_at(w.tool.read_len);
    let lines = if of_the_run { run } else { read }.iter();
    let texts = lines.map(|line| line.text());
    let tags = texts.filter(|text| text.contains("coverage_tag_chosen"));
    tags.map(|text| text.split_once(" (").expect("its context").1.to_owned())
        .collect()
}

/// The keys of the rows the log's read lines act for, each once, in the lines' order.
fn rows_of_the_log(w: &Window) -> Vec<&str> {
    let cells = w.tool.read_cells.iter();
    let mut keys: Vec<&str> = cells.map(|cell| cell.row.as_str()).collect();
    keys.dedup();
    keys
}

/// The tag's line of an export picked as Midcup, and of one left at its name's Full.
const FLAGGED: &str = "tag=Midcup, source=flag)";
const GUESSED: &str = "tag=Full, source=default)";

// EU-GUI-06
#[test]
fn a_pick_reads_its_export_alone_and_leaves_the_other_s_row() {
    let mut w = read_window("coverage_alone", &["co Spring", "co Winter"]);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), [("Full", false), ("Full", false)]);
    assert_eq!(goes_to(&w, "co Spring"), Some("exports/co Full Spring"));
    assert_eq!(tag_lines(&w, false), [GUESSED, GUESSED]);
    let other = grid_row(&w, "co Winter").clone();
    // A second read of this export would refuse it.
    fs::remove_dir_all(w.root.join("old_exports/co Winter")).unwrap();

    let nodes = pick(&mut w, 0, "Midcup");
    assert_eq!(shown(&nodes), [("Midcup", true), ("Full", false)]);
    let checking = w.window.ctx.global_style().visuals.strong_text_color();
    let labels = label_rects(&nodes, "/co/");
    let read_again = |at: usize| fills_over(&w.window.shapes, labels[at], checking);
    assert_eq!([read_again(0), read_again(1)], [true, false]);
    assert!(button(&nodes, "Upgrade").is_disabled(), "a read runs");

    read_to_end(&mut w);
    assert_eq!(goes_to(&w, "co Spring"), Some("exports/co Midcup Spring"));
    let keys = w.tool.reads.rows().iter().map(|row| row.key.as_str());
    assert_eq!(keys.collect::<Vec<_>>(), ["co Spring", "co Winter"]);
    assert_eq!(grid_row(&w, "co Winter"), &other);
    assert_eq!(w.tool.reads.ready(), [true, true]);
    assert_eq!(rows_of_the_log(&w), ["co Spring", "co Winter"]);
    assert_eq!(w.tool.read_cells.len(), w.tool.read_len, "a cell a line");
    assert_eq!(tag_lines(&w, false), [FLAGGED, GUESSED]);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), [("Midcup", false), ("Full", false)]);
}

// EU-GUI-06
#[test]
fn an_upgrade_writes_each_export_as_its_own_command_does() {
    // The guess picked back is no pick.
    for (test, picks, coverage, tag) in [
        (
            "coverage_run",
            vec!["Midcup"],
            Some(Coverage::Midcup),
            FLAGGED,
        ),
        ("coverage_run_back", vec!["Midcup", "Full"], None, GUESSED),
    ] {
        let mut w = open(test, PesVersion::Pes21);
        // A texture of a kit the Note does not name: a Midcup export carries it, a Full one
        // leaves it out.
        let textures = w.root.join("old_exports/co Spring/Kit Textures");
        fs::create_dir_all(&textures).unwrap();
        fs::write(textures.join("u0XXXp2.dds"), b"texture").unwrap();
        clean_old_export(&w, "co Spring");
        clean_old_export(&w, "co Winter");
        read_with_a_save(&mut w);
        let save = PathBuf::from(&w.tool.save_text);
        let mut alone = written_alone(&w, "co Spring", Some(&save), coverage);
        let carried = alone.iter().any(|(path, _)| path.contains("/Kits/p2/"));
        assert_eq!(carried, coverage.is_some(), "premise: {test}");
        alone.extend(written_alone(&w, "co Winter", Some(&save), None));
        alone.sort();

        for option in picks {
            pick(&mut w, 0, option);
            read_to_end(&mut w);
        }
        let takes_it = |(_, cell): (_, &Cell)| cell.text == "K2" && cell.to.is_some();
        let shown = cell_places(grid_row(&w, "co Spring")).any(takes_it);
        assert_eq!(shown, carried, "{test}: its kit's cell");
        let nodes = draw_empty(&mut w);
        upgrade_to_end(&mut w, &nodes);
        assert_eq!(tag_lines(&w, true), [tag, GUESSED], "{test}");
        assert!(tree(&w.root.join("exports")) == alone, "{test}: the files");
    }
}

// EU-GUI-06
#[test]
fn an_archive_s_pick_reaches_its_read_and_its_run() {
    let mut w = open("coverage_archive", PesVersion::Pes21);
    archive_export(&w, "co Spring");
    read_with_a_save(&mut w);
    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    let to = goes_to(&w, "co Spring.zip");
    assert_eq!(to, Some("exports/co Midcup Spring"));
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    assert_eq!(tag_lines(&w, true), [FLAGGED]);
}

// EU-GUI-06
#[test]
fn picks_made_while_a_read_runs_are_read_after_it() {
    let names = ["co Autumn", "co Spring", "co Winter Additions"];
    let mut w = read_window("coverage_queued", &names);
    // The first pick's read runs, and the two picks that wait for it are made from the bottom up.
    pick(&mut w, 0, "Midcup");
    pick(&mut w, 2, "Full");
    let nodes = pick(&mut w, 1, "Midcup");
    let picked = ["Midcup", "Midcup", "Full"];
    assert_eq!(shown(&nodes), picked.map(|choice| (choice, true)));

    read_to_end(&mut w);
    let to = names.map(|name| goes_to(&w, name).expect("read"));
    let expected = [
        "exports/co Midcup Autumn",
        "exports/co Midcup Spring",
        "exports/co Full Winter Additions",
    ];
    assert_eq!(to, expected);
    let tags = [FLAGGED, FLAGGED, "tag=Full, source=flag)"];
    assert_eq!(tag_lines(&w, false), tags);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), picked.map(|choice| (choice, false)));
}

// EU-GUI-06
#[test]
fn a_read_of_every_export_keeps_the_picks() {
    let another_folder: fn(&mut Window) = |w| {
        w.settings.lock().unwrap().common.exports_folder_path = PathBuf::from("cup exports");
    };
    let another_save: fn(&mut Window) = |w| {
        let save = game_save(&w.root.join("Other"), PesVersion::Pes21, None);
        replace_save(w, &save.display().to_string());
    };
    for (test, change, folder) in [
        ("coverage_folder_changed", another_folder, "cup exports"),
        ("coverage_save_changed", another_save, "exports"),
    ] {
        let mut w = read_window(test, &["co Autumn", "co Spring", "co Winter"]);
        // One pick's read runs and the other's waits when the change comes.
        pick(&mut w, 0, "Midcup");
        pick(&mut w, 1, "Midcup");
        change(&mut w);
        let nodes = draw_empty(&mut w);
        let greyed = [("Midcup", true), ("Midcup", true), ("Full", true)];
        assert_eq!(shown(&nodes), greyed, "{test}: every row is read again");

        read_to_end(&mut w);
        for (name, output) in [
            ("co Autumn", "co Midcup Autumn"),
            ("co Spring", "co Midcup Spring"),
            ("co Winter", "co Full Winter"),
        ] {
            let to = format!("{folder}/{output}");
            assert_eq!(goes_to(&w, name), Some(to.as_str()), "{test}");
        }
        let nodes = draw_empty(&mut w);
        let after = [("Midcup", false), ("Midcup", false), ("Full", false)];
        assert_eq!(shown(&nodes), after, "{test}");
    }
}

// EU-GUI-06, EU-GUI-07
#[test]
fn a_combo_starts_at_the_name_s_guess_and_its_tooltip_says_why() {
    let what = "Full is everything the team has. Midcup only adds to what is installed.";
    let held =
        |tag| format!("The old name already says {tag}. To change it, rename the old export.");
    let cases = [
        (
            "co Day 8 Additions",
            ("Midcup", false),
            format!("{what}\nThe old name says \"Additions\", so it starts as Midcup."),
        ),
        ("co Full Winter", ("Full", true), held("Full")),
        ("co Midcup Spring", ("Midcup", true), held("Midcup")),
        (
            "co Spring",
            ("Full", false),
            format!("{what}\nThe old name does not say Midcup or Additions, so it starts as Full."),
        ),
    ];
    let mut w = open("coverage_names", PesVersion::Pes21);
    for (name, ..) in &cases {
        clean_old_export(&w, name);
    }
    // A stopped read, a referee export and a refused read.
    let others = ["readme only", "refs 2026", "trg Spring"];
    fs::create_dir_all(w.root.join("old_exports/readme only")).unwrap();
    let referees = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&referees).unwrap();
    complete_old_with_a_face(&referees);
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let nodes = draw_empty(&mut w);
    let expected: Vec<_> = cases.iter().map(|(_, shown, _)| *shown).collect();
    assert_eq!(shown(&nodes), expected, "the team exports' rows alone");
    for name in others {
        assert_eq!(grid_row(&w, name).choice, None, "{name}");
    }
    for (combo, (name, _, tooltip)) in combos(&nodes).into_iter().zip(&cases) {
        let says = tooltip_shows(&mut w, centre(combo), |text| text == tooltip);
        assert!(says, "{name}: {tooltip}");
    }

    pick(&mut w, 0, "Full");
    read_to_end(&mut w);
    let to = goes_to(&w, "co Day 8 Additions");
    assert_eq!(to, Some("exports/co Full Day 8 Additions"));
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let tags = tag_lines(&w, true);
    assert_eq!(tags[0], "tag=Full, source=flag)", "{tags:?}");
}

// EU-GUI-06
#[test]
fn a_pick_after_a_run_takes_the_run_s_outcomes_off_every_row() {
    let mut w = read_window("coverage_outcomes", &["co Spring", "co Winter"]);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let (done, read, ..) = colours(&w);
    let both_are = |w: &Window, nodes: &[Node], colour| {
        let labels = label_rects(nodes, "/co/");
        assert_eq!(labels.len(), 2);
        labels
            .iter()
            .all(|label| fills_over(&w.window.shapes, *label, colour))
    };
    let nodes = pick(&mut w, 0, "Midcup");
    assert_eq!(shown(&nodes), [("Midcup", true), ("Full", false)]);
    assert!(both_are(&w, &nodes, done), "the outcomes show meanwhile");
    assert!(w.tool.run_line.is_some(), "premise: and the run's line");

    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(both_are(&w, &nodes, read), "the rows are as read");
    assert_eq!(w.tool.run_line, None);
}

// EU-GUI-06
#[test]
fn a_run_greys_every_combo() {
    let mut w = read_window("coverage_running", &["co Spring", "co Winter"]);
    let release_run = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), [("Full", true); 2]);
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), [("Full", false); 2]);
}

// EU-GUI-06
#[test]
fn a_pick_s_read_says_whether_its_export_is_ready() {
    let mut w = open("coverage_ready", PesVersion::Pes21);
    bad_note_export(&w);
    clean_old_export(&w, "co Winter");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(w.tool.reads.ready(), [false, true], "premise");
    // The window under test does not watch the folder: only the pick reads the mended Note.
    let note = w.root.join("old_exports/co BadNote/co Note.txt");
    fs::write(note, "Team: /co/\r\n").unwrap();
    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    assert_eq!(w.tool.reads.ready(), [true, true]);
}

// EU-GUI-21
#[test]
fn an_export_whose_output_would_be_refused_is_red_before_the_run() {
    let mut w = open("coverage_no_logo", PesVersion::Pes21);
    for name in ["co Spring", "co Winter"] {
        clean_old_export(&w, name);
        fs::remove_dir_all(w.root.join("old_exports").join(name).join("Logo")).unwrap();
    }
    // `co Winter` has a `Logo` folder with no logo in it.
    let logo = w.root.join("old_exports/co Winter/Logo");
    fs::create_dir(&logo).unwrap();
    fs::write(logo.join("readme.txt"), b"x").unwrap();
    read_with_a_save(&mut w);
    assert_eq!(holders(&w, "co Spring", "logo_missing"), ["/co/"]);
    assert_eq!(holders(&w, "co Winter", "logo_missing"), ["Logo"]);
    assert_eq!(w.tool.reads.ready(), [false, false]);
    let nodes = draw_empty(&mut w);
    assert!(button(&nodes, "Upgrade").is_disabled());
    assert!(painted(&w).iter().any(|text| text == "2 with errors"));

    // A Midcup export keeps the installed logo.
    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    assert!(holders(&w, "co Spring", "logo_missing").is_empty());
    assert_eq!(w.tool.reads.ready(), [true, false]);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    assert!(w.root.join("exports/co Midcup Spring").is_dir());
}

// EU-GUI-21
#[test]
fn a_finding_of_the_output_stands_on_the_cell_it_is_about() {
    let mut w = open("coverage_output_cells", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    let export = w.root.join("old_exports/co Spring");
    // A file no player folder may hold, and one texture for two kits: it goes to `Kits/all/`.
    let face = export.join("Faces/XXX05 - A/alt");
    fs::create_dir_all(&face).unwrap();
    fs::write(face.join("face.xml"), b"<config/>").unwrap();
    let configs = export.join("Kit Configs");
    let config = |kit: &str| configs.join(format!("XXX_DEF_{kit}_realUni.bin"));
    fs::copy(config("1st"), config("GK1st")).unwrap();
    fs::create_dir(export.join("Kit Textures")).unwrap();
    for kit in ["p1", "g1"] {
        let texture = format!("Kit Textures/u0XXX{kit}_back.dds");
        fs::write(export.join(texture), b"back").unwrap();
    }
    // Other notes in the Note, which make the output's `notes.txt`.
    let note = export.join("co Note.txt");
    let text = fs::read_to_string(&note).unwrap() + "\r\nOther Notes:\r\n- the captain is 7\r\n";
    fs::write(note, text).unwrap();
    read_with_a_save(&mut w);
    assert_eq!(holders(&w, "co Spring", "notes_found"), ["Note"]);
    assert_eq!(holders(&w, "co Spring", "file_type_disallowed"), ["05"]);
    assert_eq!(
        holders(&w, "co Spring", "kit_textures_inherited"),
        ["GK", "K1"]
    );
}

// EU-GUI-21
#[test]
fn a_value_left_out_of_a_player_s_settings_stands_on_his_face_cell() {
    let mut w = open("coverage_value_refused", PesVersion::Pes16);
    // `/jp/`'s player 05 in the PES 16 fixture save has a goal celebration that no key can hold.
    let face = w.root.join("old_exports/jp Spring/Faces/XXX05 - A");
    fs::create_dir_all(&face).unwrap();
    fs::write(face.join("oral_face_neck_win32.model"), b"model").unwrap();
    complete_old_with_a_face(&w.root.join("old_exports/jp Spring"));
    game_save(&w.documents, PesVersion::Pes16, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(holders(&w, "jp Spring", "settings_value_refused"), ["05"]);
}

// EU-GUI-06
#[test]
fn an_export_left_unread_keeps_its_pick_until_a_save_is_given() {
    let mut w = open("coverage_unread", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(goes_to(&w, "co Spring"), None, "premise: no save, not read");
    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), [("Midcup", false)]);

    let save = game_save(&w.root.join("Other"), PesVersion::Pes21, None);
    replace_save(&mut w, &save.display().to_string());
    read_to_end(&mut w);
    assert_eq!(goes_to(&w, "co Spring"), Some("exports/co Midcup Spring"));
}

// An export picked for, deleted and copied back is listed in a grid that may have emptied.
// EU-GUI-06
#[test]
fn a_row_listed_and_not_read_yet_shows_its_export_s_pick() {
    let mut w = open("coverage_listed", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    clean_old_export(&w, "co Winter");
    // A referee export has no combo here either.
    fs::create_dir_all(w.root.join("old_exports/refs 2026")).unwrap();
    w.tool
        .picks
        .insert("co Winter".to_owned(), Coverage::Midcup);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), [("Full", true), ("Midcup", true)]);
    read_to_end(&mut w);
}
