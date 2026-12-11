//! The running-game question under the File menu (SE-GUI-21's window
//! rule): Save as asks it first while the save's own PES runs, and its
//! Reload and Save writes the picked target; a written Reload and Save
//! resolves the selection's members again.

use super::super::player::answer_stat_dialog;
use super::*;
use crate::test_support::game_writes;

/// The save's own PES, PES 2021, running.
fn pes21_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes21,
        exe: None,
    }]
}

/// The running-game question's Reload and Save pressed.
fn answer_reload_and_save(window: &mut Headless, view: &mut SaveView) {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &pes21_running));
    let reload = centre(modal_button(
        &pairs,
        "PES 2021 is running",
        "Reload and Save",
    ));
    press_release(window, reload, |ui| show(ui, view, &pes21_running));
}

/// File > Save as pressed while PES 2021 runs.
fn press_save_as(window: &mut Headless, view: &mut SaveView) {
    let nodes = open_menu(window, view, "File", "Save as\u{2026}");
    let save_as = centre(menu_item(&nodes, "Save as\u{2026}"));
    press_release(window, save_as, |ui| show(ui, view, &pes21_running));
}

// Save as with the save's own PES running asks the
// running-game question first; its Reload and Save writes to the Save as
// target, an older file there kept as its `.bak`, with the write's notice.
// SE-GUI-21, SE-GUI-26
#[test]
fn save_as_with_the_game_running_asks_then_writes_the_target() {
    let path = fixture(PesVersion::Pes21, "save_as_running");
    let original = std::fs::read(&path).unwrap();
    let target = path.parent().unwrap().join("target_EDIT00000000");
    std::fs::write(&target, b"an older copy").unwrap();
    let mut view = edited_view(&path, &target);
    let mut window = Headless::new();

    press_save_as(&mut window, &mut view);
    assert_eq!(
        std::fs::read(&target).unwrap(),
        b"an older copy",
        "nothing written while the question waits"
    );
    answer_reload_and_save(&mut window, &mut view);

    let reopened = Session::open(&target, Recorder::default())
        .expect("the question's Reload and Save wrote the target");
    assert_eq!(reopened.file().player(70101).unwrap().basic.height, 170);
    // The file read again is the opened one; the file written, and the
    // `.bak` kept beside it, the target's.
    let opened = path.file_name().unwrap().to_string_lossy().into_owned();
    let expected = format!(
        "{opened} read again and saved as target_EDIT00000000 with your changes \
         (the replaced file is kept once as target_EDIT00000000.bak)"
    );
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
    assert_eq!(
        view.recents.first().map(|recent| recent.path.as_path()),
        Some(target.as_path()),
        "the recent files open with the file written, not the file read again"
    );
}

// Save as under the opened file's own name, in another folder, is a Save
// as still: the notice names the file written after "saved as".
// SE-GUI-21, SE-GUI-26
#[test]
fn save_as_under_the_same_name_in_another_folder_reads_saved_as() {
    let path = fixture(PesVersion::Pes21, "save_as_running_same_name");
    let target = path.parent().unwrap().join("copies").join("EDIT00000000");
    std::fs::create_dir(target.parent().unwrap()).unwrap();
    let mut view = edited_view(&path, &target);
    let mut window = Headless::new();

    press_save_as(&mut window, &mut view);
    answer_reload_and_save(&mut window, &mut view);

    assert_eq!(
        view.notice.as_ref().map(|notice| notice.text.as_str()),
        Some("EDIT00000000 read again and saved as EDIT00000000 with your changes"),
    );
    assert_eq!(view.save_path(), Some(target.as_path()));
}

// The game traded two players while its question waited, as the member
// leaves Edit mode with it up: team 701's first slot's player A for team
// 702's first slot's player B, each taking the other's slot as the game's
// Edit mode makes a trade. Reload and Save reads the file when it is
// pressed, so the game's roster reaches the session, and the selection's
// members, a group of 701's second slot (player C, untouched) and its
// first, are resolved again against it: the next edit through them
// reaches the players the slots now hold, not the one who left.
// SE-GUI-21
#[test]
fn a_reload_and_save_resolves_the_members_against_the_games_roster() {
    let path = fixture(PesVersion::Pes21, "reload_and_save_members");
    let mut view = SaveView::new();
    view.open(&path);
    let session = view.session.as_ref().unwrap();
    let a = session
        .slot_player(701, 0)
        .expect("premise: 701's first slot is rostered");
    let c = session
        .slot_player(701, 1)
        .expect("premise: 701's second slot is rostered");
    let b = session.file().team(702).unwrap().roster[0].player_id;
    assert!(
        b != 0 && b != a && b != c,
        "premise: 702's first slot holds a third player"
    );
    view.selected = Some(Selection::Player(701, 1));
    view.group = vec![(701, 1), (701, 0)];
    assert!(
        group_on(view.selected, &view.group),
        "premise: the group is on"
    );
    let mut window = Headless::new();
    // A frame resolves the members for the selection before the game writes.
    window.frame(Vec::new(), |ui| show(ui, &mut view, &pes21_running));

    // Save asks the question.
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &pes21_running)
    });
    assert!(
        view.edit_mode_question.is_some(),
        "premise: the question waits"
    );
    // The game's trade, while the question waits: the two roster slots
    // exchange their players.
    game_writes(&path, |file| {
        let a_id = file.team(701).unwrap().roster[0].player_id;
        let b_id = file.team(702).unwrap().roster[0].player_id;
        file.team_mut(701).unwrap().roster[0].player_id = b_id;
        file.team_mut(702).unwrap().roster[0].player_id = a_id;
    });
    // Its Reload and Save writes the file read again, the trade included.
    answer_reload_and_save(&mut window, &mut view);
    // The answered question's modal layer holds the shortcuts until one
    // more frame has drawn without it.
    window.frame(Vec::new(), |ui| show(ui, &mut view, &pes21_running));
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(701, 0),
        Some(b),
        "premise: the merge carried the game's roster move"
    );
    let a_before = player_entry(&view, a);
    let b_before = player_entry(&view, b);
    let c_before = player_entry(&view, c);
    assert_ne!(a_before, b_before, "premise: two different players");

    // Ctrl+B's Bump dialog writes through the selection's members; its
    // line names the member it opened on, whichever player that is.
    window.frame(vec![key(egui::Key::B, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &pes21_running)
    });
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &pes21_running));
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
        "the bump reached the player the traded slot now holds"
    );
    assert_ne!(
        player_entry(&view, c),
        c_before,
        "the bump reached the group's untouched member"
    );
    assert_eq!(
        player_entry(&view, a),
        a_before,
        "the player who left the slot is untouched"
    );
}
