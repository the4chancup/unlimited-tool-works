//! The running-game question under the File menu (SE-GUI-21's window
//! rule): Save as asks it first while the save's own PES runs, and its
//! Reload and Save writes the picked target.

use super::super::player::answer_stat_dialog;
use super::*;
use crate::test_support::game_writes;

// Save as with the save's own PES running asks the
// running-game question first; its Reload and Save writes to the Save as
// target, with the write's notice.
// SE-GUI-21, SE-GUI-26
#[test]
fn save_as_with_the_game_running_asks_then_writes_the_target() {
    let path = fixture(PesVersion::Pes21, "save_as_running");
    let original = std::fs::read(&path).unwrap();
    let target = path.parent().unwrap().join("target_EDIT00000000");
    let running_own = || {
        vec![RunningPes {
            version: PesVersion::Pes21,
            exe: None,
        }]
    };
    let mut view = edited_view(&path, &target);
    let mut window = Headless::new();

    let nodes = open_menu(&mut window, &mut view, "File", "Save as\u{2026}");
    let save_as = centre(menu_item(&nodes, "Save as\u{2026}"));
    press_release(&mut window, save_as, |ui| show(ui, &mut view, &running_own));
    assert!(!target.exists(), "nothing written while the question waits");
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    let reload = centre(modal_button(
        &pairs,
        "PES 2021 is running",
        "Reload and Save",
    ));
    press_release(&mut window, reload, |ui| show(ui, &mut view, &running_own));

    let reopened = Session::open(&target, Recorder::default())
        .expect("the question's Reload and Save wrote the target");
    assert_eq!(reopened.file().player(70101).unwrap().basic.height, 170);
    // The file read again is the opened one; the file written the target.
    let opened = path.file_name().unwrap().to_string_lossy().into_owned();
    let expected =
        format!("{opened} read again and saved as target_EDIT00000000 with your changes");
    assert_eq!(
        view.notice
            .as_ref()
            .map(|notice| (notice.text.as_str(), notice.kind)),
        Some((expected.as_str(), NoticeKind::Success)),
        "the write's notice"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "the opened file is unchanged"
    );
    assert_eq!(view.save_path(), Some(target.as_path()));
}

// The game traded two players while the save was open: team 701's first
// slot's player A for team 702's first slot's player B, each taking the
// other's slot as the game's Edit mode makes a trade. Reload and Save
// brings the game's roster into the session, and the selection's members
// are resolved again against it: the next edit through them reaches the
// player the slot now holds, not the one who left it.
// SE-GUI-21
#[test]
fn a_reload_and_save_resolves_the_members_against_the_games_roster() {
    let path = fixture(PesVersion::Pes21, "reload_and_save_members");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(701, 0));
    let a = view
        .session
        .as_ref()
        .unwrap()
        .slot_player(701, 0)
        .expect("premise: 701's first slot is rostered");
    let b = view
        .session
        .as_ref()
        .unwrap()
        .file()
        .team(702)
        .unwrap()
        .roster[0]
        .player_id;
    assert!(
        b != 0 && b != a,
        "premise: 702's first slot holds another player"
    );
    let running_own = || {
        vec![RunningPes {
            version: PesVersion::Pes21,
            exe: None,
        }]
    };
    let mut window = Headless::new();
    // A frame resolves the members for the selection before the game writes.
    window.frame(Vec::new(), |ui| show(ui, &mut view, &running_own));

    // The game's trade: the two roster slots exchange their players.
    game_writes(&path, |file| {
        let a_id = file.team(701).unwrap().roster[0].player_id;
        let b_id = file.team(702).unwrap().roster[0].player_id;
        file.team_mut(701).unwrap().roster[0].player_id = b_id;
        file.team_mut(702).unwrap().roster[0].player_id = a_id;
    });

    // Save asks the question; its Reload and Save writes the file read
    // again, the trade included.
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &running_own)
    });
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    let reload = centre(modal_button(
        &pairs,
        "PES 2021 is running",
        "Reload and Save",
    ));
    press_release(&mut window, reload, |ui| show(ui, &mut view, &running_own));
    // The answered question's modal layer holds the shortcuts until one
    // more frame has drawn without it.
    window.frame(Vec::new(), |ui| show(ui, &mut view, &running_own));
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(701, 0),
        Some(b),
        "premise: the merge carried the game's roster move"
    );
    let a_before = player_entry(&view, a);
    let b_before = player_entry(&view, b);
    assert_ne!(a_before, b_before, "premise: two different players");

    // Ctrl+B's Bump dialog writes through the selection's members; its
    // line names the member it opened on, whichever player that is.
    window.frame(vec![key(egui::Key::B, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &running_own)
    });
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    let line = pairs
        .iter()
        .find_map(|(_, node)| {
            node.value()
                .filter(|value| value.starts_with("Add to all of"))
                .map(str::to_owned)
        })
        .expect("the Bump dialog's line");
    answer_stat_dialog(&mut window, &mut view, &line, "5");

    assert_ne!(
        player_entry(&view, b),
        b_before,
        "the bump reached the player the slot now holds"
    );
    assert_eq!(
        player_entry(&view, a),
        a_before,
        "the player who left the slot is untouched"
    );
}
