//! The running-game question under the File menu (SE-GUI-21's window
//! rule): Save and Save as ask it first only when they write the game's
//! own save while its PES runs — a write to any other file goes through —
//! and its Reload and Save reads and writes that save.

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

// A save opened from a plain path is no file the game writes back: Save
// with the save's own PES running writes at once and asks nothing.
// SE-GUI-26
#[test]
fn a_save_of_a_plain_path_writes_at_once_while_the_game_runs() {
    let path = fixture(PesVersion::Pes21, "save_plain_running");
    let before = std::fs::read(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut edited = player_entry(&view, 70101);
    edited.basic.height = 170;
    view.session.as_mut().unwrap().edit_player(1, edited);

    assert!(save(&mut view, &pes21_running), "the write went through");
    assert!(view.edit_mode_question.is_none(), "no question asked");
    assert_ne!(std::fs::read(&path).unwrap(), before, "the file wrote");
    assert!(!view.session.as_ref().unwrap().is_dirty(), "the save wrote");
}

// Save as from the game's own save to a plain path writes that path: the
// question is asked only of the game's save, so it writes at once, the
// game's save itself untouched.
// SE-GUI-26
#[test]
fn a_save_as_to_a_plain_path_writes_at_once_while_the_game_runs() {
    let path = crate::test_support::game_save(PesVersion::Pes21, "save_as_to_plain");
    let game_bytes = std::fs::read(&path).unwrap();
    let target = crate::test_support::scratch("save_as_to_plain_out").join("plain_EDIT00000000");
    let mut view = edited_view(&path, &target);
    let mut window = Headless::new();

    press_save_as(&mut window, &mut view);

    assert!(
        view.edit_mode_question.is_none(),
        "no question asked of a plain path"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        game_bytes,
        "the game's save is unchanged"
    );
    assert!(
        !bak_of(&path).exists(),
        "the game's save kept no .bak: it was never written"
    );
    let reopened =
        Session::open(&target, Recorder::default()).expect("the Save as target was written");
    assert_eq!(reopened.file().player(70101).unwrap().basic.height, 170);
}

// Save as from a plain copy onto the game's own save asks the question;
// its Reload and Save reads the game's save again — the game's own write
// kept beside the member's edit — and writes it, the copy's bytes
// unchanged and the notice naming the game's save.
// SE-GUI-21, SE-GUI-26
#[test]
fn a_save_as_onto_the_games_save_asks_and_reads_it_again() {
    // The copy's name is no `EDIT00000000`, so the notice naming the
    // game's save tells the two files apart.
    let copy = crate::test_support::scratch("save_as_onto_game_copy").join("cup_final_save");
    std::fs::write(&copy, fixture_save(PesVersion::Pes21)).unwrap();
    let game = crate::test_support::game_save(PesVersion::Pes21, "save_as_onto_game_save");
    let copy_bytes = std::fs::read(&copy).unwrap();
    let game_bytes = std::fs::read(&game).unwrap();
    let mut view = edited_view(&copy, &game);
    let mut window = Headless::new();

    press_save_as(&mut window, &mut view);
    assert!(
        view.edit_mode_question.is_some(),
        "premise: the question waits on the game's save"
    );
    assert_eq!(
        std::fs::read(&game).unwrap(),
        game_bytes,
        "nothing written while the question waits"
    );
    // The game changes a player in its save while the question waits.
    game_writes(&game, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });
    answer_reload_and_save(&mut window, &mut view);

    let reopened = Session::open(&game, Recorder::default())
        .expect("the question's Reload and Save wrote the game's save");
    let player = reopened.file().player(70101).unwrap();
    assert_eq!(player.name, "GAME", "the game's change kept");
    assert_eq!(player.basic.height, 170, "the member's edit kept");
    assert_eq!(
        std::fs::read(&copy).unwrap(),
        copy_bytes,
        "the opened copy is unchanged"
    );
    assert_eq!(
        view.notice.as_ref().map(|notice| notice.text.as_str()),
        Some(
            "EDIT00000000 read again and saved with your changes \
             (the replaced file is kept once as EDIT00000000.bak)"
        ),
        "the notice names the game's save"
    );
    assert_eq!(view.save_path(), Some(game.as_path()));
    assert_eq!(
        view.recents.first().map(|recent| recent.path.as_path()),
        Some(game.as_path()),
        "the recent files open with the file written, not the copy opened"
    );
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
    let path = crate::test_support::game_save(PesVersion::Pes21, "reload_and_save_members");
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

// The game wrote its save since the editor opened it (Edit mode left once):
// while it runs, Save still asks first, since Edit mode may be open again.
// SE-GUI-21, SE-GUI-117
#[test]
fn a_save_onto_a_file_the_running_game_changed_still_asks() {
    let path = crate::test_support::game_save(PesVersion::Pes21, "save_changed_running");
    let mut view = SaveView::new();
    view.open(&path);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });
    assert!(
        view.session.as_ref().unwrap().changed_outside(&path),
        "premise: the editor finds the file changed"
    );
    let before = std::fs::read(&path).unwrap();

    assert!(!save(&mut view, &pes21_running), "nothing is written yet");

    assert!(view.edit_mode_question.is_some(), "the question waits");
    assert!(
        std::fs::read(&path).unwrap() == before,
        "the file is as it was"
    );
}
