//! The Generate dialogs' tests (SE-GUI-19, SE-GUI-33): the two Player-menu
//! items end to end — the explicit name with its colour
//! codes, the two files split as the format has them, an existing
//! settings.toml's comments kept, a player at -1 generated, Write's folder
//! gate and an existing file that does not parse.

use pes_savefile::model::names::display_name;
use pes_savefile::schema::ingame_face::IngameFaceField;
use pes_savefile::settings_toml::{IngameFaceSettings, NameSetting, PlayerSettings};

use crate::test_support::{assert_wrote_and_kept, journal_bundle, steps_with, zip_entry};

use super::*;

/// `version`'s fixture open with `(team_id, slot)` selected.
fn open_on(version: PesVersion, test: &str, team_id: u32, slot: u8) -> (SaveView, Headless) {
    let path = fixture(version, test);
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(team_id);
    view.selected = Some(Selection::Player(team_id, slot));
    (view, Headless::new())
}

/// The selected player's id.
fn selected_id(view: &SaveView, team_id: u32, slot: u8) -> u32 {
    view.session
        .as_ref()
        .expect("an open save")
        .slot_player(team_id, slot)
        .expect("the slot is filled")
}

/// `item`'s Player-menu item clicked.
fn player_menu_item(window: &mut Headless, view: &mut SaveView, item: &str) {
    let nodes = open_menu(window, view, "Player", item);
    click(window, menu_item(&nodes, item), view);
}

/// `dir` returned by the folder pick stub and Pick clicked: the next
/// frame's nodes.
fn pick_folder(window: &mut Headless, view: &mut SaveView, dir: PathBuf) -> Vec<accesskit::Node> {
    view.pick_folder_dialog = Box::new(move || Some(dir.clone()));
    let nodes = draw(window, view);
    click(
        window,
        node_labeled(&nodes, Role::Button, "Pick\u{2026}"),
        view,
    );
    draw(window, view)
}

/// `text` typed into the folder field in place of what it holds: the next
/// frame's nodes.
fn type_folder(window: &mut Headless, view: &mut SaveView, text: &str) -> Vec<accesskit::Node> {
    let nodes = draw(window, view);
    let field = right_of_label(&nodes, "Folder", Role::TextInput)[0];
    type_number(window, view, field, text);
    draw(window, view)
}

/// The wheel turned by `lines` over the dialog's middle, where the preview is.
fn wheel_the_preview(window: &mut Headless, view: &mut SaveView, lines: egui::Vec2) {
    let at = window
        .ctx
        .memory(|memory| memory.area_rect(egui::Id::unique("save_editor_generate")))
        .expect("the dialog's area")
        .center();
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: lines,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    };
    window.frame(vec![egui::Event::PointerMoved(at), wheel], |ui| {
        show(ui, view, &|| Vec::new())
    });
    idle_frames(window, view, 30);
}

/// `dir` picked through `pick_folder`, then Write clicked.
fn pick_and_write(window: &mut Headless, view: &mut SaveView, dir: PathBuf) {
    let nodes = pick_folder(window, view, dir);
    click(window, node_labeled(&nodes, Role::Button, "Write"), view);
}

// SE-GUI-19
// SE-GUI-79
#[test]
fn generated_settings_writes_the_explicit_colour_coded_name() {
    let path = fixture(PesVersion::Pes21, "generate_coded_name");
    let mut view = SaveView::new();
    view.open(&path);
    // The first rostered player whose savefile name holds a colour code:
    // the editor writes the save's strings, so `name` is always the
    // explicit string, never `name = true` (the folder-name rule).
    let (team_id, slot, raw) = {
        let file = view.session.as_ref().unwrap().file();
        file.teams()
            .iter()
            .flat_map(|team| {
                team.roster
                    .iter()
                    .enumerate()
                    .map(move |(slot, roster_slot)| (team.id, slot, roster_slot.player_id))
            })
            .find_map(|(team_id, slot, id)| {
                let name = &file.player(id)?.name;
                name.contains('\x11')
                    .then(|| (team_id, slot as u8, name.clone()))
            })
            .expect("the fixture holds a colour-coded rostered player")
    };
    view.team = TeamChoice::Team(team_id);
    view.selected = Some(Selection::Player(team_id, slot));
    let mut window = Headless::new();
    let dir = crate::test_support::scratch("generate_coded_name");
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    pick_and_write(&mut window, &mut view, dir.clone());
    let text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    assert!(
        !text.contains("name = true"),
        "the name is never name = true"
    );
    let parsed = PlayerSettings::parse(&text).expect("the file parses");
    assert_eq!(
        parsed.name,
        Some(NameSetting::Explicit(raw.clone())),
        "the explicit string with its codes"
    );
    assert_eq!(
        view.notice
            .as_ref()
            .map(|notice| (notice.text.as_str(), notice.kind)),
        Some((
            format!(
                "settings.toml for {} written into {}",
                display_name(&raw),
                dir.display()
            )
            .as_str(),
            NoticeKind::Success
        )),
        "the status-bar notice"
    );

    // The write is a `wrote` step with the file kept; the fresh folder's
    // missing settings.toml is "no file yet", not a failed read: no
    // `could not read` step for it.
    let written = dir.join("settings.toml");
    assert_wrote_and_kept(&view.recorder, &dir, &written, "outputs/0-settings.toml");
    let lines = view.recorder.step_lines();
    assert!(
        steps_with(&lines, "could not read ").is_empty(),
        "no could not read step: {lines:?}"
    );
}

// SE-GUI-33
// SE-GUI-79
#[test]
fn the_two_generate_actions_split_the_files_as_the_format_has_them() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_face_split", 701, 1);
    // The selected player's record edited to hair length 5 and iris 7
    // through the session.
    let player_id = selected_id(&view, 701, 1);
    let mut entry = player_entry(&view, player_id);
    entry
        .appearance
        .ingame_face
        .set(IngameFaceField::HairLength, 5)
        .unwrap();
    entry
        .appearance
        .ingame_face
        .set(IngameFaceField::IrisColor, 7)
        .unwrap();
    let expected_face = PlayerSettings::from_player(&entry).unwrap().ingame_face();
    view.session.as_mut().unwrap().edit_players(vec![entry]);
    let dir = crate::test_support::scratch("generate_face_split");
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    pick_and_write(&mut window, &mut view, dir.clone());
    player_menu_item(&mut window, &mut view, "Generate in-game face");
    pick_and_write(&mut window, &mut view, dir.clone());
    assert_eq!(
        view.notice
            .as_ref()
            .map(|notice| (notice.text.as_str(), notice.kind)),
        Some((
            format!(
                "ingame_face.toml for {} written into {}",
                display_name(&player_entry(&view, player_id).name),
                dir.display()
            )
            .as_str(),
            NoticeKind::Success
        )),
        "the second action's status-bar notice"
    );

    let settings_text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    PlayerSettings::parse(&settings_text).expect("settings.toml parses");
    assert!(!settings_text.contains("iris_color"), "no iris key");
    assert!(
        !settings_text.contains("[appearance.face]"),
        "no face table"
    );
    assert!(
        !settings_text.contains("[appearance.hair]"),
        "no hair table"
    );

    let face_text = std::fs::read_to_string(dir.join("ingame_face.toml")).unwrap();
    let face = IngameFaceSettings::parse(&face_text).expect("ingame_face.toml parses");
    assert_eq!(face, expected_face, "the record's face, hair and iris");
    assert!(face_text.contains("iris_color = \"blue\""));
    assert!(
        face_text.lines().any(|line| line.starts_with("length = 5")),
        "[hair] length = 5 in {face_text}"
    );
}

// An existing settings.toml keeps its comments and every key it carries
// (`update_toml` rewrites the values in place, the record's, never the
// text around them).
#[test]
fn an_existing_settings_toml_keeps_its_comments() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_keep_comments", 701, 1);
    let player_id = selected_id(&view, 701, 1);
    let dir = crate::test_support::scratch("generate_keep_comments");
    std::fs::write(dir.join("settings.toml"), "# mine\nname = \"STALE\"\n").unwrap();
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    pick_and_write(&mut window, &mut view, dir.clone());
    let text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    assert!(text.contains("# mine"), "the file's own comment stays");
    let parsed = PlayerSettings::parse(&text).expect("the file parses");
    let expected = {
        let record = player_entry(&view, player_id);
        assert_ne!(record.name, "STALE", "premise: the value must move");
        let mut settings = PlayerSettings::from_player(&record).unwrap();
        settings.set_ingame_face(IngameFaceSettings::default());
        settings
    };
    assert_eq!(parsed, expected, "the values are the record's");

    // The file Write replaced is kept as an input, the written file the
    // output.
    let written = dir.join("settings.toml");
    let bundle = assert_wrote_and_kept(&view.recorder, &dir, &written, "outputs/0-settings.toml");
    assert_eq!(
        zip_entry(&bundle, "inputs/1-settings.toml"),
        b"# mine\nname = \"STALE\"\n",
        "the replaced file's bytes are an input"
    );
}

// A settings.toml already in the folder that does not parse is shown as
// the error, and Write stays disabled.
#[test]
fn an_unparsable_existing_settings_toml_is_the_error() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_bad_toml", 701, 1);
    let dir = crate::test_support::scratch("generate_bad_toml");
    std::fs::write(dir.join("settings.toml"), "name = [\n").unwrap();
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    let nodes = pick_folder(&mut window, &mut view, dir);
    assert!(
        nodes.iter().any(|node| {
            node.value()
                .is_some_and(|value| value.contains("TOML parse error"))
        }),
        "the file's parse error is shown"
    );
    assert!(
        node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "Write stays disabled"
    );
}

// The malformed file's `could not read` step is recorded once per folder
// picked — not once per frame or per preview rebuild, and again for the
// next folder the member picks — its bytes kept as an input.
#[test]
fn a_malformed_settings_toml_records_could_not_read_once_per_folder() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_failure_once", 701, 1);
    let dir = crate::test_support::scratch("generate_failure_once");
    std::fs::write(dir.join("settings.toml"), "name = [\n").unwrap();
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    pick_folder(&mut window, &mut view, dir.clone());
    // Frames where nothing changes read nothing again; an edit rebuilds
    // the preview on the same folder, where the failure still stands.
    for _ in 0..3 {
        draw(&mut window, &mut view);
    }
    let player_id = selected_id(&view, 701, 1);
    let mut entry = player_entry(&view, player_id);
    entry.basic.height = entry.basic.height.wrapping_add(1);
    view.session.as_mut().unwrap().edit_player(1, entry);
    draw(&mut window, &mut view);

    // A second folder's malformed file: its own step and kept bytes.
    let dir_b = crate::test_support::scratch("generate_failure_once_b");
    std::fs::write(dir_b.join("settings.toml"), "name = {\n").unwrap();
    pick_folder(&mut window, &mut view, dir_b.clone());

    let lines = view.recorder.step_lines();
    let could_not_read = steps_with(&lines, "could not read ");
    assert_eq!(
        could_not_read.len(),
        2,
        "each folder records once: {lines:?}"
    );
    let bundle = journal_bundle(&view.recorder, &dir);
    for (index, folder, bytes) in [
        (1_usize, &dir, &b"name = [\n"[..]),
        (2, &dir_b, &b"name = {\n"[..]),
    ] {
        let step = format!(
            "could not read {}: ",
            folder.join("settings.toml").display()
        );
        let line = could_not_read[index - 1];
        assert!(
            line.starts_with(&step) && line.len() > step.len(),
            "the step names the file and its error: {line}"
        );
        assert_eq!(
            zip_entry(&bundle, &format!("inputs/{index}-settings.toml")),
            bytes,
            "{index}: the unreadable file's bytes are kept"
        );
    }
}

// The file fixed outside and its folder picked again: the pick reads the
// folder anew, so the preview shows the fixed file and Write is enabled.
#[test]
fn picking_the_same_folder_again_reads_its_fixed_file() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_repick", 701, 1);
    let dir = crate::test_support::scratch("generate_repick");
    std::fs::write(dir.join("settings.toml"), "name = [\n").unwrap();
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    let nodes = pick_folder(&mut window, &mut view, dir.clone());
    assert!(
        node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "premise: the broken file disables Write"
    );

    std::fs::write(dir.join("settings.toml"), "# fixed\nname = \"STALE\"\n").unwrap();
    let nodes = pick_folder(&mut window, &mut view, dir);
    assert!(
        nodes.iter().any(|node| node
            .value()
            .is_some_and(|value| value.contains("# fixed\n"))),
        "the preview shows the fixed file"
    );
    assert!(
        !node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "Write is enabled"
    );
}

// A player whose appearance id is the game's -1 is generated like any
// other: his record is his look.
#[test]
fn a_player_at_minus_one_is_generated() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_minus_one", 701, 1);
    let player_id = selected_id(&view, 701, 1);
    let mut entry = player_entry(&view, player_id);
    entry.appearance_id = Some(u32::MAX);
    view.session.as_mut().unwrap().edit_players(vec![entry]);
    let dir = crate::test_support::scratch("generate_minus_one");
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    pick_and_write(&mut window, &mut view, dir.clone());
    let text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    let parsed = PlayerSettings::parse(&text).expect("the file parses");
    let expected = {
        let record = player_entry(&view, player_id);
        assert_eq!(record.appearance_id, Some(u32::MAX), "premise: at -1");
        let mut settings = PlayerSettings::from_player(&record).unwrap();
        settings.set_ingame_face(IngameFaceSettings::default());
        settings
    };
    assert_eq!(parsed, expected, "the values are the record's");
}

// A value the record holds past its key's widest range refuses only the
// file holding the key: the PES 16 fixture save's player 73105 stores 183
// in `goal_celebration_2` (a real cup save's value), and the same player
// edited to a valid celebration and a lip size of 15 (inside the field's 4
// bits, past -7 to 7). Each case writes the other file first, then shows
// its own file's refusal.
// SE-GUI-33
#[test]
fn a_refused_value_blocks_only_its_own_file() {
    let mut view = SaveView::new();
    view.open(&fixture(PesVersion::Pes16, "generate_refused"));
    let (team_id, slot) = {
        let file = view.session.as_ref().unwrap().file();
        file.teams()
            .iter()
            .find_map(|team| {
                let slot = team.roster.iter().position(|r| r.player_id == 73105)?;
                Some((team.id, slot as u8))
            })
            .expect("player 73105 is rostered")
    };
    view.team = TeamChoice::Team(team_id);
    view.selected = Some(Selection::Player(team_id, slot));
    let mut window = Headless::new();
    for (lip_15, written_item, written_file, refused_item, refusal) in [
        (
            false,
            "Generate in-game face",
            "ingame_face.toml",
            "Generate settings.toml",
            "appearance.motion.goal_celebration_2: 183 is outside 0 to 162",
        ),
        (
            true,
            "Generate settings.toml",
            "settings.toml",
            "Generate in-game face",
            // Stored 15, the file's 8.
            "face.lip_size: 8 is outside -7 to 7",
        ),
    ] {
        if lip_15 {
            let mut entry = player_entry(&view, 73105);
            entry.motion.goal_celebration_2 = 0;
            entry
                .appearance
                .ingame_face
                .set(IngameFaceField::LipSize, 15)
                .unwrap();
            view.session.as_mut().unwrap().edit_players(vec![entry]);
        }
        let dir = crate::test_support::scratch(&format!("generate_refused_{lip_15}"));
        player_menu_item(&mut window, &mut view, written_item);
        pick_and_write(&mut window, &mut view, dir.clone());
        // The file written is the record's, the other file's refused key
        // left to that file.
        let text = std::fs::read_to_string(dir.join(written_file))
            .unwrap_or_else(|error| panic!("{written_item} writes its file: {error}"));
        let (mut expected, refused) =
            PlayerSettings::from_player_skipping(&player_entry(&view, 73105)).unwrap();
        assert_eq!(refused.len(), 1, "premise: one refused value");
        if lip_15 {
            expected.set_ingame_face(IngameFaceSettings::default());
            assert_eq!(PlayerSettings::parse(&text).unwrap(), expected, "{text}");
        } else {
            assert_eq!(
                IngameFaceSettings::parse(&text).unwrap(),
                expected.ingame_face(),
                "{text}"
            );
        }
        player_menu_item(&mut window, &mut view, refused_item);
        let nodes = pick_folder(&mut window, &mut view, dir);
        assert!(
            nodes
                .iter()
                .any(|node| node.value().is_some_and(|value| value == refusal)),
            "{refused_item} shows the refusal {refusal:?}"
        );
        assert!(
            node_labeled(&nodes, Role::Button, "Write").is_disabled(),
            "{refused_item}: Write stays disabled"
        );
        // Closed as a member closes it, so the next arm opens on a clear view.
        click(
            &mut window,
            node_labeled(&nodes, Role::Button, "Cancel"),
            &mut view,
        );
        assert!(view.generate.is_none(), "Cancel closes the dialog");
    }
}

// The preview is not a selectable text: hovering it leaves the usual
// cursor, never the text cursor.
#[test]
fn the_preview_is_not_selectable() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_preview_select", 701, 1);
    let dir = crate::test_support::scratch("generate_preview_select");
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    pick_folder(&mut window, &mut view, dir);

    // The preview's label: the dialog's longest text.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let preview = super::prompt::dialog_nodes(&pairs, "Generate settings.toml")
        .into_iter()
        .filter(|node| node.role() == Role::Label)
        .filter_map(|node| node.value().map(|value| (value.len(), node)))
        .max_by_key(|(len, _)| *len)
        .map(|(_, node)| node)
        .expect("the preview's label");
    // The start of the label's first line: its centre sits below the
    // scroll area's fold, and the longest line ends past its right edge.
    let bounds = preview.bounds().expect("the label's bounds");
    let at = egui::pos2((bounds.x0 + 5.0) as f32, (bounds.y0 + 5.0) as f32);
    let cursor = window
        .frame(vec![egui::Event::PointerMoved(at)], |ui| {
            show(ui, &mut view, &|| Vec::new());
            ui.ctx().output(|output| output.cursor_icon)
        })
        .0;
    assert_ne!(
        cursor,
        egui::CursorIcon::Text,
        "the preview's hover is not a text cursor"
    );
}

// A line of the file longer than the preview is wide stays whole, the
// preview scrolling sideways in a dialog no wider for it. An error in the
// preview's place wraps instead, so that it is read without scrolling.
#[test]
fn the_preview_keeps_each_line_whole_and_an_error_wraps() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_long_line", 701, 1);
    let dir = crate::test_support::scratch("generate_long_line");
    let path = dir.join("settings.toml").display().to_string();
    let long = "a comment that runs on ".repeat(10);
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    for (file, starts_with, whole) in [
        (format!("# {long}\nname = \"STALE\"\n"), "# a comment", true),
        (format!("name = \"{long}\n"), path.as_str(), false),
    ] {
        std::fs::write(dir.join("settings.toml"), file).unwrap();
        pick_folder(&mut window, &mut view, dir.clone());
        let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let galley = &text_shape(&shapes, starts_with).galley;
        let text = galley.text();
        assert!(
            text.contains(&long),
            "premise: the long line is shown: {text}"
        );
        let lines = text.split('\n').count();
        if whole {
            assert_eq!(galley.rows.len(), lines, "a row for each line: {text}");
            assert!(galley.size().x > 600.0, "wider than the preview's 600");
        } else {
            assert!(galley.rows.len() > lines, "the error wraps: {text}");
            assert!(galley.size().x <= 600.0, "within the preview's 600");
        }
        let dialog = window
            .ctx
            .memory(|memory| memory.area_rect(egui::Id::unique("save_editor_generate")))
            .expect("the dialog's area");
        // The preview's 600 points, the frame's margins and stroke.
        assert!(
            dialog.width() <= 600.0 + 2.0 * 13.0,
            "the dialog is no wider than its preview: {dialog:?}"
        );
        if whole {
            let left = |window: &mut Headless, view: &mut SaveView| {
                let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
                text_shape(&shapes, starts_with).pos.x
            };
            let start = left(&mut window, &mut view);
            wheel_the_preview(&mut window, &mut view, egui::vec2(-3.0, 0.0));
            let scrolled = left(&mut window, &mut view);
            assert!(scrolled < start, "scrolled sideways: {start} to {scrolled}");
        }
    }
}

// The scroll bar of a file taller than the preview stands beside its lines, so
// that the longest one, scrolled to its end, is read whole.
#[test]
fn the_previews_scroll_bar_covers_no_line() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_bar", 701, 1);
    let dir = crate::test_support::scratch("generate_bar");
    let title = "Generate in-game face";
    player_menu_item(&mut window, &mut view, title);
    pick_folder(&mut window, &mut view, dir);
    wheel_the_preview(&mut window, &mut view, egui::vec2(-100.0, 0.0));
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let dialog = super::prompt::dialog_nodes(&pairs, title);
    let preview = dialog
        .iter()
        .filter(|node| node.role() == Role::Label)
        .max_by_key(|node| node.value().map_or(0, str::len))
        .and_then(|node| node.bounds())
        .expect("the preview's label");
    let bar = dialog
        .iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .filter_map(|node| node.bounds())
        .find(|bar| bar.height() > bar.width())
        .expect("premise: the preview scrolls up and down");
    assert!(
        preview.x1 < bar.x0,
        "the longest line ends before the bar: {preview:?}, {bar:?}"
    );
    assert!(
        preview.x1 > bar.x0 - 20.0,
        "premise: scrolled to its end: {preview:?}, {bar:?}"
    );
}

// Another file's preview starts at its first line, however far the last one
// was scrolled: another folder's, the player's other file and another
// player's. Drawn again, a preview keeps its place.
#[test]
fn another_files_preview_starts_at_its_first_line() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_opens_at_top", 701, 1);
    let first = crate::test_support::scratch("generate_opens_at_top_first");
    let other = crate::test_support::scratch("generate_opens_at_top_other");
    // The preview's top under the folder row's: its label is the longest.
    let place = |nodes: &[accesskit::Node]| {
        let top = |node: &accesskit::Node| node.bounds().expect("drawn bounds").y0;
        let preview = nodes
            .iter()
            .filter(|node| node.role() == Role::Label)
            .max_by_key(|node| node.value().map_or(0, str::len))
            .expect("the preview's label");
        let folder = nodes
            .iter()
            .find(|node| node.value() == Some("Folder"))
            .expect("the folder row");
        top(preview) - top(folder)
    };
    let scroll = |window: &mut Headless, view: &mut SaveView, top: f64| {
        wheel_the_preview(window, view, egui::vec2(0.0, -3.0));
        let scrolled = place(&draw(window, view));
        assert!(scrolled < top, "premise: {scrolled} is up from {top}");
    };
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    let top = place(&pick_folder(&mut window, &mut view, first));
    scroll(&mut window, &mut view, top);
    let nodes = pick_folder(&mut window, &mut view, other.clone());
    assert_eq!(place(&nodes), top, "another folder's file");
    for slot in [1, 2] {
        scroll(&mut window, &mut view, top);
        let nodes = draw(&mut window, &mut view);
        click(
            &mut window,
            node_labeled(&nodes, Role::Button, "Cancel"),
            &mut view,
        );
        view.selected = Some(Selection::Player(701, slot));
        player_menu_item(&mut window, &mut view, "Generate in-game face");
        let nodes = pick_folder(&mut window, &mut view, other.clone());
        assert_eq!(place(&nodes), top, "the in-game face of slot {slot}");
    }
}

// A write that fails keeps the dialog open with its reason and no notice.
// The reason goes with the folder it was about: at another folder typed,
// and at a pick, the same folder's too, which reads the folder again.
// SE-GUI-33
#[test]
fn a_failed_writes_reason_goes_when_the_folder_is_chosen_again() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_write_fails", 701, 1);
    let dir = crate::test_support::scratch("generate_write_fails");
    let other = crate::test_support::scratch("generate_write_fails_other");
    let file = dir.join("settings.toml");
    let failed = format!("{}: ", file.display());
    let reason = |nodes: &[accesskit::Node]| {
        nodes.iter().any(|node| {
            node.role() == Role::Label
                && node.value().is_some_and(|value| value.starts_with(&failed))
        })
    };
    // The folder is there at the pick and at the write, a folder of the
    // file's name only at the write.
    let fail = |window: &mut Headless, view: &mut SaveView| {
        let nodes = pick_folder(window, view, dir.clone());
        std::fs::create_dir(&file).unwrap();
        click(window, node_labeled(&nodes, Role::Button, "Write"), view);
        std::fs::remove_dir(&file).unwrap();
        assert!(view.generate.is_some(), "the dialog stays open");
        assert!(view.notice.is_none(), "no notice");
        assert!(reason(&draw(window, view)), "the reason is drawn");
    };
    player_menu_item(&mut window, &mut view, "Generate settings.toml");

    fail(&mut window, &mut view);
    let nodes = type_folder(&mut window, &mut view, &other.display().to_string());
    assert!(!reason(&nodes), "gone at another folder typed");

    fail(&mut window, &mut view);
    let nodes = pick_folder(&mut window, &mut view, other);
    assert!(!reason(&nodes), "gone at another folder picked");

    fail(&mut window, &mut view);
    let nodes = pick_folder(&mut window, &mut view, dir.clone());
    assert!(!reason(&nodes), "gone at the same folder picked again");
}

// Write while it is off says why on hover, and says nothing where the
// text's own error stands in the text's place.
// SE-GUI-33
#[test]
fn writes_hover_says_which_folder_it_waits_for() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_write_tip", 701, 1);
    let dir = crate::test_support::scratch("generate_write_tip");
    std::fs::write(dir.join("settings.toml"), "name = [\n").unwrap();
    let tips = ["Choose a folder first", "This folder does not exist"];
    let hover = |window: &mut Headless, view: &mut SaveView| {
        let nodes = draw(window, view);
        let write = node_labeled(&nodes, Role::Button, "Write");
        assert!(write.is_disabled(), "premise: Write is off");
        tips.map(|tip| tooltip_containing(window, view, centre(write), tip).is_some())
    };
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    assert_eq!(hover(&mut window, &mut view), [true, false], "no folder");

    let missing = dir.join("missing").display().to_string();
    type_folder(&mut window, &mut view, &missing);
    assert_eq!(
        hover(&mut window, &mut view),
        [false, true],
        "a missing one"
    );

    pick_folder(&mut window, &mut view, dir);
    assert_eq!(
        hover(&mut window, &mut view),
        [false, false],
        "a file that does not parse"
    );
}

// Write waits for a real folder: empty or a path that is not a directory
// it stays disabled; a picked directory enables it.
#[test]
fn write_is_disabled_until_the_folder_is_a_directory() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_write_gate", 701, 1);
    let dir = crate::test_support::scratch("generate_write_gate");
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    let nodes = draw(&mut window, &mut view);
    assert!(
        node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "no folder yet"
    );
    // A typed path that is not a directory stays disabled.
    let field = right_of_label(&nodes, "Folder", Role::TextInput)
        .first()
        .copied()
        .expect("the folder field");
    click(&mut window, field, &mut view);
    type_text(
        &mut window,
        &mut view,
        &dir.join("missing").display().to_string(),
    );
    let nodes = draw(&mut window, &mut view);
    assert!(
        node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "a missing folder is still disabled"
    );
    // A picked directory enables it.
    view.pick_folder_dialog = Box::new(move || Some(dir.clone()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Pick\u{2026}"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    assert!(
        !node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "an existing folder enables Write"
    );
}

// Each dialog is headed by its menu item's action and names, under the
// folder, the one of the two files that Write puts down.
#[test]
fn each_dialog_is_headed_by_its_action() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_headings", 701, 1);
    for (item, heading, file) in [
        (
            "Generate settings.toml",
            "Generate settings.toml",
            "settings.toml",
        ),
        (
            "Generate in-game face",
            "Generate in-game face",
            "ingame_face.toml",
        ),
    ] {
        player_menu_item(&mut window, &mut view, item);
        let nodes = draw(&mut window, &mut view);
        assert!(label_value(&nodes, heading), "the heading {heading:?}");
        assert!(
            label_bounds(&nodes, file).y0 >= label_bounds(&nodes, "Folder").y1,
            "{file} under the folder"
        );
        click(
            &mut window,
            node_labeled(&nodes, Role::Button, "Cancel"),
            &mut view,
        );
        assert!(view.generate.is_none(), "Cancel closes the dialog");
    }
}

// A settings.toml there that cannot be read (here a folder of that name) is
// shown as the error, Write disabled: only a missing file stands for "no
// file yet", so the template never replaces a file the dialog could not read.
#[test]
fn an_unreadable_existing_settings_toml_is_the_error() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_unreadable", 701, 1);
    let dir = crate::test_support::scratch("generate_unreadable");
    std::fs::create_dir(dir.join("settings.toml")).unwrap();
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    let nodes = pick_folder(&mut window, &mut view, dir.clone());
    let shown = dir.join("settings.toml").display().to_string();
    assert!(
        nodes
            .iter()
            .any(|node| node.value().is_some_and(|value| value.starts_with(&shown))),
        "the read error names the file"
    );
    assert!(
        node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "Write stays disabled"
    );

    // The read failure is one `could not read` step; nothing is kept for
    // a file the read never reached.
    let lines = view.recorder.step_lines();
    let could_not_read = steps_with(&lines, "could not read ");
    assert_eq!(
        could_not_read.len(),
        1,
        "one could not read step: {lines:?}"
    );
    let step = format!("could not read {shown}: ");
    assert!(
        could_not_read[0].starts_with(&step) && could_not_read[0].len() > step.len(),
        "the step names the file and its error: {}",
        could_not_read[0]
    );
    let bundle = journal_bundle(&view.recorder, &dir);
    let doc: toml::Table =
        toml::from_str(&String::from_utf8(zip_entry(&bundle, "journal.toml")).unwrap()).unwrap();
    let inputs = doc["input"]
        .as_array()
        .expect("the save's own input is kept");
    assert!(
        inputs
            .iter()
            .all(|input| input["path"].as_str() != Some(shown.as_str())),
        "the unreadable file keeps nothing: {inputs:?}"
    );
}

// A settings.toml that read cleanly at the preview but fails to read at
// Write — replaced by a folder of its name, a failure that is not "not
// found" — records one `could not read` step: Write keeps the file it
// replaces as an input, and a file it cannot read is a failure, never a
// silent gap.
#[test]
fn a_settings_toml_unreadable_at_write_records_could_not_read() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_write_unreadable", 701, 1);
    let dir = crate::test_support::scratch("generate_write_unreadable");
    std::fs::write(dir.join("settings.toml"), "# mine\nname = \"STALE\"\n").unwrap();
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    let nodes = pick_folder(&mut window, &mut view, dir.clone());
    assert!(
        !node_labeled(&nodes, Role::Button, "Write").is_disabled(),
        "premise: the file read cleanly at the preview"
    );
    std::fs::remove_file(dir.join("settings.toml")).unwrap();
    std::fs::create_dir(dir.join("settings.toml")).unwrap();
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Write"),
        &mut view,
    );

    let lines = view.recorder.step_lines();
    let could_not_read = steps_with(&lines, "could not read ");
    assert_eq!(
        could_not_read.len(),
        1,
        "one could not read step: {lines:?}"
    );
    let step = format!("could not read {}: ", dir.join("settings.toml").display());
    assert!(
        could_not_read[0].starts_with(&step) && could_not_read[0].len() > step.len(),
        "the step names the file and its error: {}",
        could_not_read[0]
    );
}

// The preview is built when the folder text or the save changes, never on
// a frame where neither did: a settings.toml rewritten on disk behind the
// open dialog shows only once the save is edited, and Write puts down the
// text the dialog previewed.
#[test]
fn the_preview_is_built_when_the_folder_or_the_save_changes() {
    let (mut view, mut window) = open_on(PesVersion::Pes21, "generate_preview_kept", 701, 1);
    let dir = crate::test_support::scratch("generate_preview_kept");
    let existing = |comment: &str| format!("# {comment}\nname = \"STALE\"\n");
    std::fs::write(dir.join("settings.toml"), existing("first")).unwrap();
    view.pick_folder_dialog = {
        let dir = dir.clone();
        Box::new(move || Some(dir.clone()))
    };
    player_menu_item(&mut window, &mut view, "Generate settings.toml");
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Pick\u{2026}"),
        &mut view,
    );
    let shows = |nodes: &[accesskit::Node], comment: &str| {
        nodes.iter().any(|node| {
            node.value()
                .is_some_and(|value| value.contains(&format!("# {comment}\n")))
        })
    };
    assert!(shows(&draw(&mut window, &mut view), "first"), "premise");

    std::fs::write(dir.join("settings.toml"), existing("second")).unwrap();
    let nodes = draw(&mut window, &mut view);
    assert!(
        shows(&nodes, "first") && !shows(&nodes, "second"),
        "a frame where nothing changed reads no file"
    );

    // An edit to the save rebuilds it from the folder's file as it is now.
    let other = selected_id(&view, 701, 2);
    let mut entry = player_entry(&view, other);
    entry.basic.height = if entry.basic.height == 170 { 171 } else { 170 };
    view.session.as_mut().unwrap().edit_player(1, entry);
    assert!(shows(&draw(&mut window, &mut view), "second"), "rebuilt");

    std::fs::write(dir.join("settings.toml"), existing("third")).unwrap();
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Write"),
        &mut view,
    );
    assert!(view.generate.is_none(), "the write closed the dialog");
    let written = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    assert!(
        written.starts_with("# second\n"),
        "Write put down the previewed text: {written:?}"
    );
}
