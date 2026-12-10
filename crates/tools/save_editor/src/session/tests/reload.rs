//! `Session::reload_and_save` (Reload and Save): the file read again with
//! the game's write, this editor's unsaved changes written onto it.

use super::*;
use crate::test_support::{journal_bundle, zip_entry};

/// The game's own write of the save at `path`: the file read again,
/// `change` applied to it through `pes_savefile` as the game leaving
/// Edit mode would, written back.
fn game_writes(path: &Path, change: impl FnOnce(&mut EditFile)) {
    let mut file = EditFile::load(path).expect("the save reads");
    change(&mut file);
    file.save(path).expect("the game writes its save");
}

/// `session`'s open file's path, saved for a `reload_and_save` call.
fn own_path(session: &Session) -> std::path::PathBuf {
    session.path().to_path_buf()
}

/// The player `id`'s entry of the save at `path`, read back.
fn saved_player(path: &Path, id: u32) -> PlayerEntry {
    EditFile::load(path)
        .expect("the written file reads")
        .player(id)
        .expect("the player is in it")
        .clone()
}

// The game changed one player's name in Edit mode, this
// editor another player's stat — the written file holds both, and the
// undo history is cleared (an undo restores whole records and would
// write the record back over the game's change).
// SE-GUI-21
#[test]
fn a_reload_and_save_keeps_both_sides_changes_and_clears_the_history() {
    let mut session = told_apart("reload_both");
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });

    let kept = session.reload_and_save(&path).expect("the reload and save");

    assert!(!kept, "the game wrote: the history is cleared");
    assert!(!session.can_undo(), "no undo past the game's write");
    assert!(!session.can_redo(), "no redo either");
    assert_eq!(saved_player(&path, 70101).name, "GAME", "the game's name");
    assert_eq!(
        saved_player(&path, 70102).stats.speed,
        session.file().player(70102).unwrap().stats.speed,
        "the editor's stat"
    );
    assert!(!session.is_dirty(), "the written model is the baseline");
}

// One field changed both in game and here: the file holds this editor's
// value.
#[test]
fn a_reload_and_save_writes_this_editors_value_of_a_shared_field() {
    let mut session = told_apart("reload_shared");
    let mut edited = session.file().player(70101).unwrap().clone();
    edited.basic.height = 190;
    session.edit_player(1, edited);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().basic.height = 200;
    });

    session.reload_and_save(&path).expect("the reload and save");

    assert_eq!(saved_player(&path, 70101).basic.height, 190, "the editor's");
}

// An earlier Save made the edit the file's; the game then changed that
// field, and a later edit elsewhere is what Reload and Save writes —
// the game's value of the earlier field stays (the changes come from the
// unsaved changes, not the undo history since the open).
#[test]
fn a_reload_and_save_keeps_the_games_value_of_an_earlier_saved_field() {
    let mut session = told_apart("reload_earlier_save");
    let mut edited = session.file().player(70101).unwrap().clone();
    edited.basic.height = 190;
    session.edit_player(1, edited);
    save_in_place(&mut session);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().basic.height = 200;
    });
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(2, edited);

    session.reload_and_save(&path).expect("the reload and save");

    let player = saved_player(&path, 70101);
    assert_eq!(player.basic.height, 200, "the game's value stays");
    assert_eq!(
        saved_player(&path, 70102).stats.speed,
        session.file().player(70102).unwrap().stats.speed,
        "the later edit lands"
    );
}

// The game wrote nothing: the file read again holds the baselines, the
// written file holds the same players and teams a plain Save of the
// model would (records compared, a write may take its own salt), and
// Undo still undoes the last edit.
#[test]
fn a_reload_and_save_with_nothing_from_the_game_keeps_the_history() {
    let mut session = told_apart("reload_clean");
    let before = session.file().player(70102).unwrap().clone();
    let mut edited = before.clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    let path = own_path(&session);

    let kept = session.reload_and_save(&path).expect("the reload and save");

    assert!(kept, "the game wrote nothing: the history is kept");
    let written = EditFile::load(&path).expect("the written file reads");
    assert_eq!(
        written.players(),
        session.file().players(),
        "the same players a plain Save writes"
    );
    assert_eq!(written.teams(), session.file().teams(), "the same teams");
    assert!(session.can_undo(), "Undo still undoes the last edit");
    assert!(session.undo());
    assert_eq!(
        session.file().player(70102).unwrap(),
        &before,
        "the edit undone"
    );
}

// A move (two players' records traded) with a game change on a third
// player: the move is replayed on the file read again and the game's
// change lands too.
#[test]
fn a_reload_and_save_replays_the_move_and_keeps_the_games_change() {
    let mut session = told_apart("reload_move");
    session.move_player(701, 0, 1);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70103).unwrap().name = "GAME".to_owned();
    });

    session.reload_and_save(&path).expect("the reload and save");

    assert_eq!(saved_player(&path, 70101).name, "P02", "the move's record");
    assert_eq!(saved_player(&path, 70102).name, "P01", "the move's record");
    assert_eq!(saved_player(&path, 70103).name, "GAME", "the game's change");
}

// Save as while the game runs: the opened file's bytes are unchanged,
// the new path holds both sides' changes, and the session's file is the
// new path.
// SE-GUI-26
#[test]
fn a_reload_and_save_to_a_new_path_leaves_the_opened_file_alone() {
    let mut session = told_apart("reload_save_as");
    let opened = own_path(&session);
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    let target = opened.with_file_name("copy_EDIT00000000");
    game_writes(&opened, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });
    // The bytes the game's write left: Reload and Save to the new path
    // must leave them alone.
    let opened_bytes = std::fs::read(&opened).unwrap();

    session
        .reload_and_save(&target)
        .expect("the reload and save");

    assert_eq!(
        std::fs::read(&opened).unwrap(),
        opened_bytes,
        "the opened file is unchanged"
    );
    assert_eq!(saved_player(&target, 70101).name, "GAME");
    assert_eq!(
        saved_player(&target, 70102).stats.speed,
        session.file().player(70102).unwrap().stats.speed,
        "the editor's stat"
    );
    assert_eq!(
        session.path(),
        target.as_path(),
        "the new path is the file's"
    );
}

// The file cannot be read again: an error naming it, nothing written,
// the model and its undo history as they were.
#[test]
fn a_reload_and_save_of_an_unreadable_file_changes_nothing() {
    let mut session = told_apart("reload_unreadable");
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    let path = own_path(&session);
    std::fs::remove_file(&path).unwrap();
    let before = session.file().player(70102).unwrap().clone();

    let error = session.reload_and_save(&path).expect_err("the read fails");

    assert!(
        format!("{error:#}").contains(&path.display().to_string()),
        "the error names the file: {error:#}"
    );
    assert_eq!(
        session.file().player(70102).unwrap(),
        &before,
        "the model is unchanged"
    );
    assert!(session.can_undo(), "the undo history is unchanged");
    assert!(session.is_dirty(), "still dirty");
    assert!(!path.exists(), "nothing was written");
}

// The file read again is a journal input like the open's, and a step
// with no op says the file was read again for Reload and Save — a
// bundle taken after the write holds the bytes the game wrote and why
// the write after it differs.
#[test]
fn a_reload_and_save_records_the_read_again_and_keeps_its_bytes() {
    let dir = crate::test_support::scratch("reload_journal");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let recorder = Recorder::default();
    let mut session = Session::open(&path, recorder.clone()).unwrap();
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });
    let read_bytes = std::fs::read(&path).unwrap();

    session.reload_and_save(&path).expect("the reload and save");

    let lines = recorder.step_lines();
    assert!(
        lines.contains(&format!(
            "read {} again for Reload and Save (PES 2021, {} bytes)",
            path.display(),
            read_bytes.len()
        )),
        "the read-again step: {lines:?}"
    );
    let bundle = journal_bundle(&recorder, &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/1-EDIT00000000"),
        read_bytes,
        "the kept input is the file as read again"
    );
}
