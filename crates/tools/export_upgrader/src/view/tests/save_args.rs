//! The save the exports are read with: the teams it lacks, named at their rows and at the red
//! Save field, Browse beside the field and on such a row, a path typed in the field, and Upgrade
//! without the save with the dialog it asks in. A read stays in flight for the window until the
//! test ticks, so a test that ticks nothing holds it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::accesskit::{Node, Role};
use export_grid::RowBody;
use pes_savefile::EditFile;
use pes_version::PesVersion;

use super::coverage::pick;
use super::{
    Window, assert_upgrade_tip, button, centre, clean_old_export, click, click_cell, draw,
    draw_empty, fixture_export, focus_save, game_save, grid_row, key_down, labeled,
    minimal_old_export, open, painted, plain_key, pointer_button, press, read_to_end, released_run,
    replace_save, save_field, scripted_run, strokes_over, tick, tick_until_done, toggled,
    tooltip_shows, tree, upgrade_to_end, wait_until, wear, written_alone,
};
use crate::cli::Coverage;
use crate::gui_run::start_watch;
use crate::test_support::complete_old_with_a_face;

const BROWSE: &str = "Browse…";
const LOOSE: &str = "Upgrade without the save";
const UNTICK: &str = "Untick Upgrade without the save to use a save";
const UNDERSTOOD: &str = "I understand the players' looks will be lost";

/// The PES 21 fixture save with one of its teams renamed `/trg/`, outside Documents: the save a
/// member picks for an export of `/trg/`, which the fixture itself does not hold.
pub(super) fn save_with_trg(w: &Window) -> PathBuf {
    let path = game_save(&w.root.join("Picked"), PesVersion::Pes21, None);
    let mut file = EditFile::from_bytes(&fs::read(&path).unwrap()).unwrap();
    file.team_mut(822).unwrap().name = "/trg/".to_owned();
    fs::write(&path, file.to_bytes(&[7; 320]).unwrap()).unwrap();
    path
}

/// The window's first look at its exports, read to the end.
fn first_read(w: &mut Window) {
    draw_empty(w);
    read_to_end(w);
}

/// A window over one export of `/trg/`, read with the save found, which does not hold it.
fn trg_window(test: &str) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    first_read(&mut w);
    assert_eq!(missing_message(&w, "trg Spring").as_deref(), Some(NO_TRG));
    w
}

const NO_TRG: &str = "The save holds no team named /trg/";

/// The message `name`'s row shows with a Browse button after it, if it shows one.
fn missing_message(w: &Window, name: &str) -> Option<String> {
    let RowBody::Messages(messages) = &grid_row(w, name).body else {
        return None;
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    let labels: Vec<_> = message.buttons.iter().map(|button| button.label).collect();
    (labels == [BROWSE]).then(|| message.text.clone())
}

/// The Browse buttons, from the top down: the arguments row's, then each message's.
fn browses(nodes: &[Node]) -> Vec<&Node> {
    let is_browse = |node: &&Node| node.role() == Role::Button && node.label() == Some(BROWSE);
    let mut found: Vec<&Node> = nodes.iter().filter(is_browse).collect();
    found.sort_by(|a, b| centre(a).y.total_cmp(&centre(b).y));
    found
}

/// The checkbox labelled `label`, when it is drawn.
fn checkbox<'a>(nodes: &'a [Node], label: &str) -> Option<&'a Node> {
    let is_it = |node: &&Node| node.role() == Role::CheckBox && node.label() == Some(label);
    nodes.iter().find(is_it)
}

/// Upgrade without the save, the arguments row's switch.
fn switch(nodes: &[Node]) -> &Node {
    checkbox(nodes, LOOSE).expect("the switch")
}

/// The switch clicked; the frame after's nodes.
fn click_switch(w: &mut Window) -> Vec<Node> {
    let nodes = draw_empty(w);
    click(w, switch(&nodes))
}

/// Whether the Save field's text is red, with the pointer and the keyboard elsewhere. Asserts
/// that its border is red with it, but for a greyed field, which has none.
fn field_is_red(w: &mut Window) -> bool {
    w.window.ctx.memory_mut(|memory| {
        if let Some(focused) = memory.focused() {
            memory.surrender_focus(focused);
        }
    });
    draw(w, vec![egui::Event::PointerGone]);
    let nodes = draw_empty(w);
    let red = w.window.ctx.global_style().visuals.error_fg_color;
    let field = save_field(&nodes);
    let strokes = strokes_over(&w.window.shapes, field.bounds().expect("drawn"));
    let border = strokes.iter().any(|stroke| stroke.color == red);
    let text = text_is_red(w);
    assert_eq!(border, text && !field.is_disabled(), "the border");
    text
}

/// Whether the last frame painted the Save field's text red, whoever holds the
/// keyboard.
fn text_is_red(w: &Window) -> bool {
    let red = w.window.ctx.global_style().visuals.error_fg_color;
    w.window.shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Text(shape) if shape.galley.text() == w.tool.save_field => {
            shape.galley.job.sections[0].format.color == red
        }
        _ => false,
    })
}

/// Asserts that the pointer resting on `node` shows `tip`.
fn assert_tip(w: &mut Window, node: &Node, tip: &str) {
    assert!(tooltip_shows(w, centre(node), |text| text == tip), "{tip}");
}

/// The folders the tool's picker is asked to start in, one per time it opens.
type Starts = Arc<Mutex<Vec<Option<PathBuf>>>>;

/// Gives the tool a picker that answers `answer` each time.
fn answer_picker(w: &mut Window, answer: Option<&Path>) -> Starts {
    let starts = Starts::default();
    let record = Arc::clone(&starts);
    let answer = answer.map(Path::to_path_buf);
    w.tool.pick_save = Box::new(move |start| {
        let start = start.map(Path::to_path_buf);
        record.lock().unwrap().push(start);
        answer.clone()
    });
    starts
}

// EU-GUI-04
#[test]
fn teams_the_save_lacks_are_named_at_their_rows_and_at_the_red_field() {
    let mut w = open("save_args_missing", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    // Its Note names its team, so the rows' order is not the teams' alphabetical one.
    minimal_old_export(&w, "cup Spring", "/wuwa/");
    minimal_old_export(&w, "trg Spring", "/trg/");
    minimal_old_export(&w, "trg Winter", "/trg/");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let held = EditFile::load(&save).unwrap();
    let holds = |team: &str| held.teams().iter().any(|entry| entry.name.contains(team));
    assert!(
        holds("/co/") && !holds("/wuwa/") && !holds("/trg/"),
        "premise"
    );
    first_read(&mut w);

    for (name, team) in [
        ("cup Spring", "/wuwa/"),
        ("trg Spring", "/trg/"),
        ("trg Winter", "/trg/"),
    ] {
        let message = missing_message(&w, name);
        let expected = format!("The save holds no team named {team}");
        assert_eq!(message, Some(expected), "{name}");
    }
    let nodes = draw_empty(&mut w);
    assert_eq!(browses(&nodes).len(), 4, "the field's and the three rows'");
    assert!(field_is_red(&mut w));
    let tip = "It holds no team named /wuwa/, /trg/";
    assert_tip(&mut w, save_field(&nodes), tip);

    let mut w = open("save_args_none_missing", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    first_read(&mut w);
    assert!(!field_is_red(&mut w), "the save holds the one team");

    // A save that does not load lacks no team by its name.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    read_to_end(&mut w);
    let RowBody::Messages(messages) = &grid_row(&w, "co Spring").body else {
        panic!("the row says that the save does not load")
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    let refusal = "cannot read the savefile C:/saves/NOPE00000000";
    assert!(message.text.starts_with(refusal), "{}", message.text);
    assert!(message.buttons.is_empty());
    assert!(!field_is_red(&mut w), "a save that does not load");
}

// The Note changed on disk: only the pick reads it, since the window under test does not watch
// the folder.
// EU-GUI-04
#[test]
fn a_pick_s_read_says_whether_the_save_lacks_its_team() {
    let mut w = open("save_args_missing_pick", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    first_read(&mut w);
    assert!(!field_is_red(&mut w), "premise");
    let note = w.root.join("old_exports/co Spring/co Note.txt");
    fs::write(note, "Team: /trg/\r\n").unwrap();
    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    assert_eq!(missing_message(&w, "co Spring").as_deref(), Some(NO_TRG));
    assert!(field_is_red(&mut w));
}

/// Selects `version` in the sidebar, and draws the frame that sees it.
fn select_version(w: &mut Window, version: PesVersion) {
    w.settings.lock().unwrap().common.pes_version = version;
    draw_empty(w);
}

// EU-GUI-04
#[test]
fn browse_starts_in_the_found_save_s_folder_and_its_pick_is_an_edit() {
    for (test, index) in [("save_args_browse", 0), ("save_args_browse_row", 1)] {
        let mut w = open(test, PesVersion::Pes21);
        minimal_old_export(&w, "trg Spring", "/trg/");
        // A save without `/trg/`, typed in the field that discovery left empty.
        let typed = game_save(&w.root.join("Typed"), PesVersion::Pes21, None);
        draw_empty(&mut w);
        replace_save(&mut w, &typed.display().to_string());
        read_to_end(&mut w);
        assert!(field_is_red(&mut w), "{test}: premise");

        let starts = answer_picker(&mut w, None);
        let nodes = draw_empty(&mut w);
        click(&mut w, browses(&nodes)[index]);
        let found = game_save(&w.documents, PesVersion::Pes21, None);
        let nodes = draw_empty(&mut w);
        click(&mut w, browses(&nodes)[index]);
        let folder = found.parent().map(Path::to_path_buf);
        assert_eq!(*starts.lock().unwrap(), [None, folder], "{test}");

        let picked = save_with_trg(&w);
        answer_picker(&mut w, Some(&picked));
        let nodes = draw_empty(&mut w);
        click(&mut w, browses(&nodes)[index]);
        assert!(field_is_red(&mut w), "{test}: red until read again");
        assert_eq!(missing_message(&w, "trg Spring").as_deref(), Some(NO_TRG));
        read_to_end(&mut w);
        let alone = written_alone(&w, "trg Spring", Some(&picked), None);
        let picked = picked.display().to_string();
        assert_eq!(w.tool.save_text, picked, "{test}");
        assert_eq!(w.tool.reads.ready(), [true], "{test}: read with it");
        assert!(!field_is_red(&mut w), "{test}");
        // The save found in Documents lacks `/trg/`: a run that took it writes nothing.
        let nodes = draw_empty(&mut w);
        upgrade_to_end(&mut w, &nodes);
        let written = tree(&w.root.join("exports"));
        assert!(
            written == alone,
            "{test}: upgraded with it: {:?}",
            w.tool.lines
        );

        game_save(&w.documents, PesVersion::Pes20, None);
        select_version(&mut w, PesVersion::Pes20);
        assert_eq!(w.tool.save_text, picked, "{test}: the pick stays");
    }
}

// The save is found, not typed: only the pick can count as the edit.
// EU-GUI-04
#[test]
fn a_pick_over_the_found_save_stays_and_a_cancelled_picker_changes_nothing() {
    for (test, picks) in [("save_args_picked", true), ("save_args_cancelled", false)] {
        let mut w = trg_window(test);
        let found = w.tool.save_text.clone();
        let other = game_save(&w.documents, PesVersion::Pes20, None);
        let picked = save_with_trg(&w);
        answer_picker(&mut w, picks.then_some(picked.as_path()));
        let nodes = draw_empty(&mut w);
        let nodes = click(&mut w, browses(&nodes)[0]);
        let picked = picked.display().to_string();
        let after = if picks { &picked } else { &found };
        assert_eq!(save_field(&nodes).value(), Some(after.as_str()), "{test}");
        assert_eq!(w.tool.reads.is_running(), picks, "{test}: read again");

        select_version(&mut w, PesVersion::Pes20);
        let other = other.display().to_string();
        let after = if picks { picked } else { other };
        assert_eq!(w.tool.save_text, after, "{test}: another version");
        read_to_end(&mut w);
    }
}

// EU-GUI-04
#[test]
fn the_field_s_own_save_picked_again_is_read_again() {
    let mut w = trg_window("save_args_written_over");
    let found = PathBuf::from(&w.tool.save_text);
    fs::copy(save_with_trg(&w), &found).unwrap();
    answer_picker(&mut w, Some(&found));
    let nodes = draw_empty(&mut w);
    click(&mut w, browses(&nodes)[1]);
    read_to_end(&mut w);
    assert_eq!(PathBuf::from(&w.tool.save_text), found, "the same path");
    assert_eq!(w.tool.reads.ready(), [true], "read with what it now holds");
    assert!(!field_is_red(&mut w));

    game_save(&w.documents, PesVersion::Pes20, None);
    select_version(&mut w, PesVersion::Pes20);
    assert_eq!(PathBuf::from(&w.tool.save_text), found, "the pick stays");
}

// EU-GUI-04
#[test]
fn a_save_picked_again_while_a_read_goes_is_read_after_it() {
    let mut w = trg_window("save_args_written_over_twice");
    let found = PathBuf::from(&w.tool.save_text);
    answer_picker(&mut w, Some(&found));
    let nodes = draw_empty(&mut w);
    click(&mut w, browses(&nodes)[1]);
    wait_until("the first pick's read did not end", || {
        w.tool.reads.ended_unpolled()
    });
    fs::copy(save_with_trg(&w), &found).unwrap();
    let nodes = draw_empty(&mut w);
    click(&mut w, browses(&nodes)[0]);
    read_to_end(&mut w);
    assert_eq!(w.tool.reads.ready(), [true], "read with what it now holds");
}

// EU-GUI-04
#[test]
fn the_switch_reads_the_exports_again_without_the_save_and_back() {
    let mut w = trg_window("save_args_switch");
    let text = w.tool.save_text.clone();
    let nodes = draw_empty(&mut w);
    let tip = "Each boots or gloves folder goes to the player at its ID's position in the \
               team's old block of 25 IDs, and no player's looks are read";
    assert_tip(&mut w, switch(&nodes), tip);

    let nodes = click_switch(&mut w);
    assert!(toggled(switch(&nodes)));
    assert!(w.tool.reads.is_running(), "ticked: read again");
    assert_eq!(missing_message(&w, "trg Spring").as_deref(), Some(NO_TRG));
    assert!(!field_is_red(&mut w), "though its row still says so");
    read_to_end(&mut w);
    assert!(matches!(grid_row(&w, "trg Spring").body, RowBody::Lines(_)));
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled());
    assert!(!field_is_red(&mut w));
    let field = save_field(&nodes);
    assert_eq!(field.value(), Some(text.as_str()), "the text is kept");
    for greyed in [field, browses(&nodes)[0]] {
        assert!(greyed.is_disabled());
        assert_tip(&mut w, greyed, UNTICK);
    }
    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    assert_eq!(w.tool.reads.ready(), [true], "a pick's read takes no save");

    let nodes = click_switch(&mut w);
    assert!(!save_field(&nodes).is_disabled() && !browses(&nodes)[0].is_disabled());
    assert!(w.tool.reads.is_running(), "unticked: read again");
    read_to_end(&mut w);
    assert_eq!(missing_message(&w, "trg Spring").as_deref(), Some(NO_TRG));
    assert!(field_is_red(&mut w));
}

// EU-GUI-04
#[test]
fn without_the_save_another_version_s_save_reads_nothing_again() {
    let mut w = open("save_args_switch_version", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    first_read(&mut w);
    assert_upgrade_tip(&mut w, "Fill in the Save field first");
    click_switch(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled(), "no save needed");

    let found = game_save(&w.documents, PesVersion::Pes20, None);
    select_version(&mut w, PesVersion::Pes20);
    assert_eq!(w.tool.save_text, found.display().to_string(), "premise");
    assert!(!w.tool.reads.is_running());
}

/// `text` typed into the Save field, which holds the keyboard, a letter a frame. Asserts that no
/// letter starts a read.
fn type_letters(w: &mut Window, text: &str) {
    for letter in text.chars() {
        draw(w, vec![egui::Event::Text(letter.to_string())]);
        draw_empty(w);
        assert!(!w.tool.reads.is_running(), "{letter:?} started a read");
    }
}

/// What Upgrade's tooltip says while a path is being typed.
const PRESS_ENTER: &str = "Press Enter in the Save field first";

// EU-GUI-25
#[test]
fn a_typed_path_is_read_once_enter_is_pressed_or_the_field_is_left() {
    fn click_on(w: &mut Window, label: &str) {
        let nodes = draw_empty(w);
        click(w, labeled(&nodes, label));
    }
    type Leave = fn(&mut Window);
    let leaves: [(&str, Leave); 5] = [
        ("save_args_typed_enter", |w| {
            draw(w, vec![plain_key(egui::Key::Enter)]);
        }),
        ("save_args_typed_click", |w| click_on(w, "into")),
        ("save_args_typed_upgrade", |w| click_on(w, "Upgrade")),
        ("save_args_typed_undrawn", |w| {
            for _ in 0..3 {
                w.window.frame(Vec::new(), |ui| {
                    ui.label("another tool");
                });
                tick(w);
                assert!(!w.tool.reads.is_running(), "read while not drawn");
            }
            draw_empty(w);
        }),
        ("save_args_typed_other_window", |w| {
            w.window.focused = false;
            draw_empty(w);
            assert!(w.window.repaint_delay.is_zero(), "the frame that reads it");
        }),
    ];
    for (test, leave) in leaves {
        let mut w = open(test, PesVersion::Pes21);
        clean_old_export(&w, "co Spring");
        minimal_old_export(&w, "trg Spring", "/trg/");
        let found = game_save(&w.documents, PesVersion::Pes21, None);
        first_read(&mut w);
        assert_eq!(w.tool.reads.ready(), [true, false], "premise");
        // The path typed is the found one's with two characters more.
        let typed = format!("{}12", found.display());
        fs::copy(save_with_trg(&w), &typed).unwrap();

        focus_save(&mut w);
        draw(&mut w, vec![plain_key(egui::Key::End)]);
        type_letters(&mut w, "12");
        let nodes = draw_empty(&mut w);
        assert_eq!(save_field(&nodes).value(), Some(typed.as_str()), "{test}");
        assert_upgrade_tip(&mut w, PRESS_ENTER);
        assert!(!w.tool.reads.is_running(), "{test}: read at rest");

        leave(&mut w);
        draw_empty(&mut w);
        assert!(w.tool.run.is_none(), "{test}: a run with the old path");
        assert!(w.tool.reads.is_running(), "{test}: not read");
        read_to_end(&mut w);
        assert_eq!(w.tool.reads.ready(), [true, true], "{test}: read with it");
        draw_empty(&mut w);
        assert!(!w.tool.reads.is_running(), "{test}: one read");
    }
}

// The rows are still those of the save read last, which says nothing of the one now named.
// EU-GUI-25
#[test]
fn the_field_s_tooltip_says_what_a_save_lacks_only_over_the_path_that_was_read() {
    let mut w = trg_window("save_args_typed_tip");
    let assert_tip_starts = |w: &mut Window, tip: &str| {
        // egui shows no tooltip where the pointer has clicked until it has moved.
        draw(w, vec![egui::Event::PointerGone]);
        let nodes = draw_empty(w);
        let at = centre(save_field(&nodes));
        assert!(tooltip_shows(w, at, |text| text.starts_with(tip)), "{tip}");
    };
    let lacks = "It holds no team named /trg/";
    let usual = "The save the teams were made in";
    assert_tip_starts(&mut w, lacks);

    fs::copy(&w.tool.save_text, format!("{}1", w.tool.save_text)).unwrap();
    focus_save(&mut w);
    draw(&mut w, vec![plain_key(egui::Key::End)]);
    type_letters(&mut w, "1");
    assert_tip_starts(&mut w, usual);
    assert!(text_is_red(&w), "red until another save is read");
    draw(&mut w, vec![plain_key(egui::Key::Backspace)]);
    assert_tip_starts(&mut w, lacks);
    type_letters(&mut w, "1");
    assert!(!w.tool.reads.is_running(), "premise: still typed");
    draw(&mut w, vec![plain_key(egui::Key::Enter)]);
    draw_empty(&mut w);
    // With no tick, the read runs for the window all along.
    assert!(w.tool.reads.is_running(), "premise");
    assert_tip_starts(&mut w, usual);
    read_to_end(&mut w);
    assert_tip_starts(&mut w, lacks);
}

// EU-GUI-25
#[test]
fn a_path_typed_and_put_back_holds_nothing_back_and_reads_nothing() {
    let mut w = open("save_args_put_back", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    first_read(&mut w);
    focus_save(&mut w);
    type_letters(&mut w, "1");
    assert_upgrade_tip(&mut w, PRESS_ENTER);
    draw(&mut w, vec![plain_key(egui::Key::Backspace)]);
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled(), "as it was");
    draw(&mut w, vec![plain_key(egui::Key::Enter)]);
    draw_empty(&mut w);
    assert!(!w.tool.reads.is_running(), "nothing to read again");
}

// EU-GUI-25
#[test]
fn a_typed_path_holds_upgrade_back_after_the_empty_field_and_not_under_the_switch() {
    let mut w = open("save_args_typed_reasons", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    first_read(&mut w);
    // The found path deleted without Enter: the field is empty, and it differs from the path in
    // use.
    let fill = "Fill in the Save field first";
    focus_save(&mut w);
    draw(
        &mut w,
        vec![
            key_down(egui::Key::A, egui::Modifiers::COMMAND),
            plain_key(egui::Key::Backspace),
        ],
    );
    assert!(w.tool.save_text != w.tool.save_field, "premise");
    assert_upgrade_tip(&mut w, fill);
    type_letters(&mut w, "x");
    assert_upgrade_tip(&mut w, PRESS_ENTER);
    draw(&mut w, vec![plain_key(egui::Key::Backspace)]);
    assert_upgrade_tip(&mut w, fill);
    type_letters(&mut w, "x");

    click_switch(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled(), "no save needed");
}

/// The dialog's button labelled `label`: it stands above the toolbar's of the same label.
fn dialog_button<'a>(nodes: &'a [Node], label: &str) -> &'a Node {
    let is_it = |node: &&Node| node.role() == Role::Button && node.label() == Some(label);
    let found = nodes.iter().filter(is_it);
    found
        .min_by(|a, b| centre(a).y.total_cmp(&centre(b).y))
        .expect("the dialog's button")
}

/// The toolbar's Upgrade clicked with the switch ticked. Returns the frame after's nodes, the
/// dialog open over no run.
fn open_dialog(w: &mut Window) -> Vec<Node> {
    let nodes = draw_empty(w);
    click(w, button(&nodes, "Upgrade"));
    let nodes = draw_empty(w);
    assert!(checkbox(&nodes, UNDERSTOOD).is_some(), "the dialog is open");
    assert!(w.tool.run.is_none(), "and no run started behind it");
    nodes
}

/// The dialog's box clicked; the frame after's nodes.
fn click_understood(w: &mut Window) -> Vec<Node> {
    let nodes = draw_empty(w);
    click(w, checkbox(&nodes, UNDERSTOOD).expect("the dialog's box"))
}

/// The dialog's box ticked, then its Upgrade clicked; the frame after's nodes.
fn confirm(w: &mut Window) -> Vec<Node> {
    let nodes = click_understood(w);
    click(w, dialog_button(&nodes, "Upgrade"))
}

// EU-GUI-05
#[test]
fn upgrade_without_the_save_asks_every_time_and_starts_nothing_until_answered() {
    let mut w = open("save_args_dialog", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    first_read(&mut w);
    click_switch(&mut w);
    read_to_end(&mut w);

    for answer in ["Cancel", "Esc", "outside"] {
        let nodes = open_dialog(&mut w);
        let ticked = toggled(checkbox(&nodes, UNDERSTOOD).unwrap());
        assert!(!ticked, "{answer}: its box starts unticked");
        let upgrade = dialog_button(&nodes, "Upgrade");
        assert!(upgrade.is_disabled(), "{answer}: greyed until then");
        click(&mut w, upgrade);
        assert!(w.tool.run.is_none(), "{answer}: a greyed Upgrade");
        let nodes = click_understood(&mut w);
        assert!(!dialog_button(&nodes, "Upgrade").is_disabled(), "{answer}");
        match answer {
            "Cancel" => {
                click(&mut w, dialog_button(&nodes, "Cancel"));
            }
            "Esc" => {
                draw(&mut w, vec![plain_key(egui::Key::Escape)]);
            }
            _ => {
                let corner = egui::pos2(5.0, 5.0);
                draw(&mut w, press(corner));
                let up = pointer_button(corner, egui::PointerButton::Primary, false);
                draw(&mut w, vec![up]);
            }
        }
        let nodes = draw_empty(&mut w);
        assert!(checkbox(&nodes, UNDERSTOOD).is_none(), "{answer}: closed");
        assert!(toggled(switch(&nodes)), "{answer}: the switch as it was");
        assert!(w.tool.run.is_none(), "{answer}");
    }
    assert!(!w.root.join("exports").exists(), "nothing written");

    open_dialog(&mut w);
    confirm(&mut w);
    assert!(w.tool.run.is_some(), "answered with Upgrade");
    tick_until_done(&mut w);
    // The export is one to upgrade again once its folder has gone.
    fs::remove_dir_all(w.root.join("exports")).unwrap();
    assert!(w.tool.run_line.is_some(), "premise: the run's line");
    let nodes = open_dialog(&mut w);
    assert_eq!(w.tool.run_line, None, "gone at the click, with no new run");
    let ticked = toggled(checkbox(&nodes, UNDERSTOOD).unwrap());
    assert!(!ticked, "asked again from the start");
    click(&mut w, dialog_button(&nodes, "Cancel"));

    click_switch(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let nodes = draw_empty(&mut w);
    let asked = checkbox(&nodes, UNDERSTOOD).is_some();
    assert!(!asked, "with the save, Upgrade asks nothing");
}

// EU-GUI-24
#[test]
fn without_the_save_a_click_over_what_is_written_opens_no_dialog() {
    let mut w = open("save_args_second_click", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    clean_old_export(&w, "co Winter");
    first_read(&mut w);
    click_switch(&mut w);
    read_to_end(&mut w);
    open_dialog(&mut w);
    confirm(&mut w);
    tick_until_done(&mut w);
    for name in ["co Full Spring", "co Full Winter"] {
        assert!(w.root.join("exports").join(name).is_dir(), "premise");
    }

    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Upgrade"));
    let nodes = draw_empty(&mut w);
    assert!(checkbox(&nodes, UNDERSTOOD).is_none(), "the dialog opened");
    assert!(w.tool.run.is_none(), "a second run");
    assert!(button(&nodes, "Upgrade").is_disabled(), "none is ready");
}

// EU-GUI-24
#[test]
fn a_folder_made_behind_the_dialog_keeps_its_export_out_of_the_run() {
    let mut w = open("save_args_dialog_looks", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    first_read(&mut w);
    click_switch(&mut w);
    read_to_end(&mut w);
    open_dialog(&mut w);
    fs::create_dir_all(w.root.join("exports/co Full Spring")).unwrap();
    let nodes = confirm(&mut w);
    assert!(w.tool.run.is_none(), "a run over a folder that exists");
    assert!(checkbox(&nodes, UNDERSTOOD).is_none(), "the dialog closes");
    assert!(button(&nodes, "Upgrade").is_disabled(), "none is ready");
}

// EU-GUI-05
#[test]
fn the_dialog_s_width_and_words_are_the_draft_s() {
    let mut w = open("save_args_dialog_words", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    first_read(&mut w);
    click_switch(&mut w);
    read_to_end(&mut w);
    let nodes = open_dialog(&mut w);
    let lives = "The save is where the players' looks live: skin color, build, strip style, the \
                 in-game faces. The old exports hold none of it.";
    let lost = "Without the save none is carried, and a compile of the result gives those \
                players the default look. To keep them, cancel, untick Upgrade without the save, \
                and pick the save the teams were made in.";
    let bounds = |text: &str| labeled(&nodes, text).bounds().expect("drawn");
    let gap = bounds(lost).y0 - bounds(lives).y1;
    assert!((gap - 8.0).abs() <= 0.5, "8 points apart, not {gap}");
    let id = egui::Id::unique("export_upgrader_loose_question");
    let area = w.window.ctx.memory(|memory| memory.area_rect(id));
    let width = area.expect("the dialog's area").width();
    // As wide as its longest wrapped line, which ends less than a word short of 640.
    assert!((600.0..=640.5).contains(&width), "{width}");
    let right = |label: &str| centre(dialog_button(&nodes, label)).x;
    assert!(right("Upgrade") < right("Cancel"), "Cancel ends the row");
}

// EU-GUI-05
#[test]
fn the_dialog_s_upgrade_writes_what_upgrade_loose_does() {
    let mut w = open("save_args_run", PesVersion::Pes21);
    // The one boots ID is the first of its block, so without the save it is player 01's.
    let boots = w.root.join("old_exports/co Spring/Boots/k0101");
    fs::create_dir_all(&boots).unwrap();
    fs::write(boots.join("boots.fmdl"), b"boots").unwrap();
    clean_old_export(&w, "co Spring");
    clean_old_export(&w, "co Winter");
    let referees = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&referees).unwrap();
    complete_old_with_a_face(&referees);
    game_save(&w.documents, PesVersion::Pes21, None);
    let mut alone = written_alone(&w, "co Spring", None, None);
    let given = "Players/01/boots.fmdl";
    let by_id = alone.iter().any(|(path, _)| path.ends_with(given));
    assert!(by_id, "premise: {alone:?}");
    alone.extend(written_alone(&w, "co Winter", None, Some(Coverage::Midcup)));
    alone.extend(written_alone(&w, "refs 2026", None, None));
    alone.sort();

    first_read(&mut w);
    pick(&mut w, 1, "Midcup");
    read_to_end(&mut w);
    click_switch(&mut w);
    read_to_end(&mut w);
    let ready = w.tool.reads.ready();
    assert_eq!(ready, [true; 3], "read as the run upgrades them");
    open_dialog(&mut w);
    let nodes = confirm(&mut w);
    assert!(w.tool.run.is_some(), "the dialog's Upgrade starts the run");
    assert!(checkbox(&nodes, UNDERSTOOD).is_none(), "and closes it");
    tick_until_done(&mut w);
    let written = tree(&w.root.join("exports"));
    assert!(written == alone, "the files: {:?}", w.tool.lines);
}

// EU-GUI-08
#[test]
fn cancel_stops_a_run_without_the_save_and_asks_nothing() {
    let mut w = open("save_args_cancel", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    first_read(&mut w);
    click_switch(&mut w);
    read_to_end(&mut w);
    let (release_run, cancel) = scripted_run(&mut w, &["co Spring"], Vec::new(), Vec::new());
    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Cancel"));
    assert!(cancel.is_cancelled());
    let nodes = draw_empty(&mut w);
    assert!(checkbox(&nodes, UNDERSTOOD).is_none(), "no dialog");
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
}

/// Draws, with a tick too when `ticks`, until `done` answers true of the frame's nodes, bounded:
/// a test fails, it never hangs. `never` says what did not happen.
fn draw_until(w: &mut Window, ticks: bool, never: &str, done: impl Fn(&[Node]) -> bool) {
    wait_until(never, || {
        let ended = done(&draw_empty(w));
        if ticks && !ended {
            tick(w);
        }
        ended
    });
}

// EU-GUI-05
#[test]
fn an_export_copied_in_behind_the_dialog_greys_its_upgrade_until_read() {
    let mut w = open("save_args_dialog_watch", PesVersion::Pes21);
    w.tool.make_watch = start_watch;
    clean_old_export(&w, "co Spring");
    first_read(&mut w);
    click_switch(&mut w);
    read_to_end(&mut w);
    open_dialog(&mut w);
    let nodes = click_understood(&mut w);
    let greyed = |nodes: &[Node]| dialog_button(nodes, "Upgrade").is_disabled();
    assert!(!greyed(&nodes), "premise");

    clean_old_export(&w, "co Winter");
    // With no tick, the read the change starts never ends for the window.
    draw_until(&mut w, false, "the change greyed nothing", greyed);
    let reason = "Waiting for the old exports to be read";
    for box_is in ["ticked", "unticked"] {
        let nodes = draw_empty(&mut w);
        let ticked = toggled(checkbox(&nodes, UNDERSTOOD).unwrap());
        assert_eq!(ticked, box_is == "ticked", "premise");
        assert!(greyed(&nodes), "{box_is}");
        assert_tip(&mut w, dialog_button(&nodes, "Upgrade"), reason);
        click_understood(&mut w);
    }

    draw_until(&mut w, true, "Upgrade did not come back", |nodes| {
        !greyed(nodes)
    });
    let nodes = draw_empty(&mut w);
    assert!(checkbox(&nodes, UNDERSTOOD).is_some(), "still the dialog's");
    assert_eq!(w.tool.reads.ready(), [true, true], "the new export's too");
}

// EU-GUI-04
#[test]
fn a_run_greys_the_save_s_field_both_browses_and_the_switch() {
    let mut w = trg_window("save_args_running");
    let greyed = |nodes: &[Node]| {
        let mut controls = browses(nodes);
        assert_eq!(controls.len(), 2, "the field's and the row's");
        controls.extend([save_field(nodes), switch(nodes)]);
        controls
            .into_iter()
            .map(Node::is_disabled)
            .collect::<Vec<_>>()
    };
    assert_eq!(greyed(&draw_empty(&mut w)), [false; 4], "premise");
    let release_run = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(greyed(&nodes), [true; 4]);
    assert!(field_is_red(&mut w), "greyed, its team still missing");
    click(&mut w, switch(&nodes));
    assert!(!w.tool.loose, "a greyed switch takes no click");
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    assert_eq!(greyed(&draw_empty(&mut w)), [false; 4]);
}

// EU-GUI-05
#[test]
fn a_boots_window_says_whether_the_save_or_the_id_gives_them() {
    let by_save = "The save has player 05 alone wear them:";
    let by_id = "Without the save, the folder's ID gives them to player 05:";
    let moved = "they move into his folder.";
    let linked = "the folder stays shared, a link in his folder.";
    for (test, loose, clash, who, place) in [
        ("save_args_worn_moved", false, false, by_save, moved),
        ("save_args_worn_linked", false, true, by_save, linked),
        ("save_args_loose_moved", true, false, by_id, moved),
        ("save_args_loose_linked", true, true, by_id, linked),
    ] {
        let mut w = open(test, PesVersion::Pes21);
        let mut files: Vec<(&str, &[u8])> = vec![("Boots/k0105/boots.fmdl", b"boots")];
        if clash {
            // Another file where his folder would take the boots': they stay shared.
            files.push(("Faces/XXX05 - A/boots.fmdl", b"face"));
        }
        fixture_export(&w, "co Spring", &files);
        let save = game_save(&w.documents, PesVersion::Pes21, None);
        // Without the save, what it says of the folder counts for nothing.
        let wearer = if loose { 71406 } else { 71405 };
        wear(&save, &[(wearer, 105, 0)]);
        first_read(&mut w);
        if loose {
            click_switch(&mut w);
            read_to_end(&mut w);
        }
        click_cell(&mut w, "0105");
        let sentence = format!("{who} {place}");
        let texts = painted(&w);
        assert!(texts.contains(&sentence), "{test}: {texts:?}");
    }
}
