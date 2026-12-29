//! `Session::reload_and_save`: the file read again with what something
//! else wrote into it, this editor's unsaved changes written onto it.

use super::*;
use crate::test_support::{game_writes, journal_bundle, zip_entry};

/// `session`'s open file's path, saved for a `reload_and_save` call.
fn own_path(session: &Session) -> std::path::PathBuf {
    session.path().to_path_buf()
}

/// The names of the files `session`'s repro bundle keeps as inputs.
fn kept_inputs(session: &Session) -> Vec<String> {
    let folder = session.path().parent().expect("the save is in a folder");
    let bundle = journal_bundle(session.recorder(), folder);
    zip::ZipArchive::new(std::fs::File::open(bundle).unwrap())
        .unwrap()
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .filter(|name| name.starts_with("inputs/"))
        .collect()
}

/// The player `id`'s entry of the save at `path`, read back.
fn saved_player(path: &Path, id: u32) -> PlayerEntry {
    EditFile::load(path)
        .expect("the written file reads")
        .player(id)
        .expect("the player is in it")
        .clone()
}

/// The unsaved changes after a `reload_and_save` hold no player, team or
/// move row: the write made the merged model the baseline. The rows skip
/// an id with no baseline, so `compute_dirty`, which does not, is asked
/// too: baselines left empty would drop the next edit from the rows.
fn assert_no_unsaved_changes(session: &Session) {
    assert!(!session.compute_dirty(), "every entry has its baseline");
    let changes = session.unsaved_changes().expect("the unsaved changes read");
    assert!(
        changes.players.is_empty(),
        "player rows: {:?}",
        changes.players
    );
    assert!(changes.teams.is_empty(), "team rows: {:?}", changes.teams);
    assert!(changes.moves.is_empty(), "move rows: {:?}", changes.moves);
}

// The game changed one player's name in Edit mode, this
// editor another player's stat — the written file holds both, and the
// undo history is cleared, redo stack included (an undo restores whole
// records and would write the record back over the game's change, and a
// redo its whole record the same way).
// SE-GUI-21
#[test]
fn a_reload_and_save_keeps_both_sides_changes_and_clears_the_history() {
    let mut session = told_apart("reload_both");
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    let speed = edited.stats.speed;
    session.edit_player(1, edited);
    let mut edited = session.file().player(70103).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(2, edited);
    // One edit undone leaves a redo: the call must clear both stacks.
    assert!(session.undo(), "premise: one edit undone");
    assert!(session.can_redo(), "premise: the redo stack holds it");
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });

    session.reload_and_save(&path).expect("the reload and save");

    assert!(!session.can_undo(), "no undo past the game's write");
    assert!(!session.can_redo(), "no redo either");
    assert_eq!(saved_player(&path, 70101).name, "GAME", "the game's name");
    assert_eq!(
        saved_player(&path, 70102).stats.speed,
        speed,
        "the editor's stat"
    );
    assert!(!session.is_dirty(), "the written model is the baseline");
    assert_no_unsaved_changes(&session);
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
    let speed = edited.stats.speed;
    session.edit_player(2, edited);

    session.reload_and_save(&path).expect("the reload and save");

    let player = saved_player(&path, 70101);
    assert_eq!(player.basic.height, 200, "the game's value stays");
    assert_eq!(
        saved_player(&path, 70102).stats.speed,
        speed,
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
    let written_speed = edited.stats.speed;
    session.edit_player(1, edited);
    let path = own_path(&session);
    let players = session.file().players().to_vec();
    let teams = session.file().teams().to_vec();

    session.reload_and_save(&path).expect("the reload and save");

    let written = EditFile::load(&path).expect("the written file reads");
    assert_eq!(
        written.players(),
        players.as_slice(),
        "the same players a plain Save writes"
    );
    assert_eq!(written.teams(), teams.as_slice(), "the same teams");
    assert!(session.can_undo(), "Undo still undoes the last edit");
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    assert!(session.undo());
    assert_eq!(
        session.file().player(70102).unwrap().stats.speed,
        written_speed,
        "one Undo returns to the written value"
    );
    assert!(session.undo());
    assert_eq!(
        session.file().player(70102).unwrap(),
        &before,
        "a second Undo returns to before"
    );
}

// A move (two players' records traded) with a game change on a third
// player and on a moved one, and an edit on a moved player here: the
// move is replayed on the file read again — the game's height lands on
// the id that receives the changed player's record — the editor's stat
// and the game's name land too.
#[test]
fn a_reload_and_save_replays_the_move_and_keeps_the_games_change() {
    let mut session = told_apart("reload_move");
    session.move_player(701, 0, 1);
    // After the move 70101 holds 70102's record (P02): the edit is a
    // stat of that record's player.
    let mut edited = session.file().player(70101).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    let speed = edited.stats.speed;
    session.edit_player(1, edited);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70102).unwrap().basic.height = 200;
        file.player_mut(70103).unwrap().name = "GAME".to_owned();
    });

    session.reload_and_save(&path).expect("the reload and save");

    assert_eq!(saved_player(&path, 70101).name, "P02", "the move's record");
    assert_eq!(
        saved_player(&path, 70101).basic.height,
        200,
        "the game's height, on the id that receives 70102's record"
    );
    assert_eq!(
        saved_player(&path, 70101).stats.speed,
        speed,
        "the editor's stat"
    );
    assert_eq!(saved_player(&path, 70102).name, "P01", "the move's record");
    assert_eq!(saved_player(&path, 70103).name, "GAME", "the game's change");
    assert_no_unsaved_changes(&session);
}

// Two players moved, their team imported back, then a compile gives both a
// new look: each keeps his own, since the trade is no longer one.
#[test]
fn a_reload_and_save_after_an_import_put_a_move_back_trades_nothing() {
    let mut session = told_apart("reload_move_then_import");
    let exported = session.export_team(701).unwrap();
    session.move_player(701, 0, 1);
    import_onto_701(&mut session, &exported);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().appearance.boots_id = 41;
        file.player_mut(70102).unwrap().appearance.boots_id = 42;
    });

    session.reload_and_save(&path).expect("the reload and save");

    for (id, name, boots) in [(70101, "P01", 41), (70102, "P02", 42)] {
        let player = saved_player(&path, id);
        assert_eq!(player.name, name, "{id}'s name");
        assert_eq!(player.appearance.boots_id, boots, "{id}'s new look");
    }
}

// The same with three players moved round and one of them edited, before the
// team was exported or after the import: his edit does not bring the trade
// back, so each keeps the boots the compile gave him.
#[test]
fn a_reload_and_save_after_an_import_ended_a_move_keeps_each_players_boots() {
    for edited_before in [true, false] {
        let mut session = told_apart(&format!("reload_import_edit_{edited_before}"));
        if edited_before {
            raise(&mut session, 70101);
        }
        let exported = session.export_team(701).unwrap();
        session.move_player(701, 0, 2);
        import_onto_701(&mut session, &exported);
        if !edited_before {
            raise(&mut session, 70101);
        }
        let path = own_path(&session);
        let looks = [(70101, "P01", 41), (70102, "P02", 42), (70103, "P03", 43)];
        game_writes(&path, |file| {
            for (id, _, boots) in looks {
                file.player_mut(id).unwrap().appearance.boots_id = boots;
            }
        });

        session.reload_and_save(&path).expect("the reload and save");

        for (id, name, boots) in looks {
            let player = saved_player(&path, id);
            assert_eq!(player.name, name, "{id}'s name");
            assert_eq!(player.appearance.boots_id, boots, "{id}'s boots");
        }
        assert_eq!(saved_player(&path, 70101).basic.height, 190, "the edit");
        assert_no_unsaved_changes(&session);
    }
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
    let speed = edited.stats.speed;
    session.edit_player(1, edited);
    let target = opened.with_file_name("copy_EDIT00000000");
    // The file written is the file read again: the target holds a copy of
    // the opened save, and the game writes it while the question waits.
    std::fs::copy(&opened, &target).unwrap();
    game_writes(&target, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });
    // The bytes the opened file holds: Reload and Save to the new path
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
        speed,
        "the editor's stat"
    );
    assert_eq!(
        session.path(),
        target.as_path(),
        "the new path is the file's"
    );
}

// The file read again cannot be read: an error naming it — the
// destination, not the file the session has open — nothing written, the
// model and its undo history as they were.
#[test]
fn a_reload_and_save_of_an_unreadable_file_changes_nothing() {
    let mut session = told_apart("reload_unreadable");
    let opened = own_path(&session);
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    // The file read again is a destination of another name, and it is
    // missing: the open file stays.
    let missing = opened.with_file_name("missing_save");
    assert!(!missing.exists(), "premise: the destination is missing");
    let before = session.file().player(70102).unwrap().clone();

    let error = session
        .reload_and_save(&missing)
        .expect_err("the read fails");

    let message = format!("{error:#}");
    assert!(
        message.contains(&missing.display().to_string()),
        "the error names the destination: {message}"
    );
    assert!(
        !message.contains(&opened.display().to_string()),
        "the error does not name the open file: {message}"
    );
    assert_eq!(
        session.file().player(70102).unwrap(),
        &before,
        "the model is unchanged"
    );
    assert!(session.can_undo(), "the undo history is unchanged");
    assert!(session.is_dirty(), "still dirty");
    assert!(opened.exists(), "the open file is kept");
    assert!(!missing.exists(), "nothing was written");
}

// The file read again is a journal input like the open's, and a step
// says the file was read again — a bundle taken
// after the write holds the bytes the game wrote, which replay opens
// before the merge's rows, a changed team's among them. The session was
// opened from a copy of another name, so the kept input and the step line
// name the file read again, not the one open.
#[test]
fn a_reload_and_save_records_the_read_again_and_keeps_its_bytes() {
    let dir = crate::test_support::scratch("reload_journal");
    let opened = dir.join("opened_copy");
    std::fs::write(&opened, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let recorder = Recorder::default();
    let mut session = Session::open(&opened, recorder.clone()).unwrap();
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    let mut edited = session.file().team(701).unwrap().clone();
    let short_before = std::mem::replace(&mut edited.short_name, "XYZ".to_owned());
    assert_ne!(short_before, "XYZ", "premise: the edit changes the team");
    session.edit_team(2, edited);
    // The file read again: `EDIT00000000` in a folder of its own, the
    // game's write in it so its bytes differ from the opened copy's.
    let target_dir = dir.join("game");
    std::fs::create_dir_all(&target_dir).unwrap();
    let target = target_dir.join("EDIT00000000");
    std::fs::write(&target, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    game_writes(&target, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });
    let read_bytes = std::fs::read(&target).unwrap();

    session
        .reload_and_save(&target)
        .expect("the reload and save");

    let lines = recorder.step_lines();
    let read_again = format!(
        "read {} again before saving (PES 2021, {} bytes)",
        target.display(),
        read_bytes.len()
    );
    let merge = lines
        .iter()
        .position(|line| *line == read_again)
        .map(|at| &lines[at + 1..])
        .unwrap_or_else(|| panic!("the read-again step names the file read again: {lines:?}"));
    let team_rows: Vec<&String> = merge
        .iter()
        .filter(|line| line.starts_with("team "))
        .collect();
    assert_eq!(
        team_rows,
        [&format!("team 701: ShortName {short_before} → XYZ")],
        "the merge's one team change"
    );
    let bundle = journal_bundle(&recorder, &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/1-EDIT00000000"),
        read_bytes,
        "the kept input is the destination's bytes under its own name"
    );
}

// A write that fails after the merge leaves the failed write in the
// journal and no row of the merge, which the session never took.
#[test]
fn a_reload_and_save_that_cannot_write_records_no_merge() {
    let dir = crate::test_support::scratch("reload_write_fails");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let recorder = Recorder::default();
    let mut session = Session::open(&path, recorder.clone()).unwrap();
    let mut edited = session.file().player(70102).unwrap().clone();
    edited.stats.speed = edited.stats.speed.wrapping_add(1);
    session.edit_player(1, edited);
    game_writes(&path, |file| {
        file.player_mut(70101).unwrap().name = "GAME".to_owned();
    });
    // The write first copies the old file to its `.bak`, which the game's
    // write above left too: a folder of that name fails it on every platform.
    let backup = dir.join("EDIT00000000.bak");
    std::fs::remove_file(&backup).unwrap();
    std::fs::create_dir(&backup).unwrap();
    let before = recorder.step_lines();

    let error = session
        .reload_and_save(&path)
        .expect_err("the write is refused");

    assert!(
        format!("{error:#}").contains("cannot write the save"),
        "premise: the merge went through and the write failed: {error:#}"
    );
    let lines = recorder.step_lines();
    let after = &lines[before.len()..];
    assert!(
        matches!(after, [line] if line.starts_with(&format!("could not write {}", path.display()))),
        "the failed write alone: {after:?}"
    );
    assert_eq!(
        kept_inputs(&session),
        ["inputs/0-EDIT00000000"],
        "the file as opened alone"
    );
    assert!(
        session.is_dirty() && session.can_undo(),
        "nothing was taken"
    );
    assert_ne!(session.file().player(70101).unwrap().name, "GAME");
    assert!(
        session.changed_outside(&path),
        "the next Save reads the file again too"
    );

    // The second try, with nothing in its way.
    let speed = session.file().player(70102).unwrap().stats.speed;
    std::fs::remove_dir(&backup).unwrap();
    session.reload_and_save(&path).expect("the second try");
    let written = EditFile::load(&path).unwrap();
    assert_eq!(written.player(70101).unwrap().name, "GAME");
    assert_eq!(written.player(70102).unwrap().stats.speed, speed);
}

// This editor renamed a team; in game its short name changed, and
// nothing else — the written file holds this editor's team name and the
// game's short name, and the history is cleared on the team's change
// alone.
#[test]
fn a_reload_and_save_keeps_a_team_edit_and_the_games_team_change() {
    let mut session = told_apart("reload_team");
    let mut edited = session.file().team(701).unwrap().clone();
    edited.name = "EDITOR FC".to_owned();
    session.edit_team(1, edited);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.team_mut(701).unwrap().short_name = "G".to_owned();
    });

    session.reload_and_save(&path).expect("the reload and save");

    let written = EditFile::load(&path).expect("the written file reads");
    let team = written.team(701).expect("team 701 is in it");
    assert_eq!(team.name, "EDITOR FC", "this editor's team name");
    assert_eq!(team.short_name, "G", "the game's short name");
    assert!(
        !session.can_undo(),
        "no undo past the game's change of a team"
    );
    assert_no_unsaved_changes(&session);
}

// A player rostered on two teams (70101 on 701's and, once rostered
// there, on 702's) traded on the later one: the move's records are
// written from the origins, every one, so both places' records land
// right and the third player's game change lands too.
#[test]
fn a_reload_and_save_trades_a_player_on_two_rosters() {
    let (mut session, other) = a_player_on_two_rosters("reload_two_rosters");
    session.move_player(702, 0, 1);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70103).unwrap().name = "GAME".to_owned();
    });

    session.reload_and_save(&path).expect("the reload and save");

    assert_eq!(
        saved_player(&path, 70101).name,
        "NINE",
        "70101 holds the slot-1 player's record"
    );
    assert_eq!(
        saved_player(&path, other).name,
        "P01",
        "the slot-1 player holds 70101's record"
    );
    assert_eq!(saved_player(&path, 70103).name, "GAME", "the game's change");
}

// A shirt number belongs to the player his slot holds here: when the
// game swaps two roster slots and renumbers the moved player, the number
// lands on the slot that holds its player in the file read again, this
// editor's value winning, and the other player keeps the game's number.
// A second number of the team, on a slot the game left alone, is written
// too.
#[test]
fn a_reload_and_save_writes_a_number_onto_its_player_after_a_transfer() {
    let mut session = told_apart("reload_number_transfer");
    let path = own_path(&session);
    let team = session.file().team(701).unwrap().clone();
    let player = team.roster[2].player_id;
    let other = team.roster[3].player_id;
    let other_number = team.roster[3].number;
    assert_ne!(player, 0, "premise: slot 2 is filled");
    assert_ne!(other, player, "premise: slot 3 holds another player");
    assert_ne!(
        team.roster[2].number, other_number,
        "premise: the two numbers differ"
    );
    assert_ne!(team.roster[4].player_id, 0, "premise: slot 4 is filled");
    let mut edited = team.clone();
    // Unlike both numbers, so each slot's assertion below tells them apart.
    edited.roster[2].number = team.roster[2].number.max(other_number) + 1;
    let number = edited.roster[2].number;
    edited.roster[4].number = number + 1;
    let second = edited.roster[4].number;
    assert_ne!(
        team.roster[4].number, second,
        "premise: the edit changes it"
    );
    session.edit_team(1, edited);
    game_writes(&path, |file| {
        let roster = &mut file.team_mut(701).unwrap().roster;
        roster.swap(2, 3);
        // The game renumbers him too: the field changed on both sides.
        roster[3].number = second + 1;
    });

    session.reload_and_save(&path).expect("the reload and save");

    let written = EditFile::load(&path).expect("the written file reads");
    let team = written.team(701).expect("team 701 is in it");
    assert_eq!(team.roster[2].player_id, other, "the swapped player");
    assert_eq!(team.roster[2].number, other_number, "the game's number");
    assert_eq!(team.roster[3].player_id, player, "the number's player");
    assert_eq!(team.roster[3].number, number, "the editor's number");
    assert_eq!(team.roster[4].number, second, "the team's second number");
}

// The same number edit, but the game took its player off the team: the
// merge refuses naming the player and the team, writes nothing and leaves
// the session dirty.
#[test]
fn a_reload_and_save_refuses_a_number_whose_player_left_the_team() {
    let mut session = told_apart("reload_number_missing");
    let path = own_path(&session);
    let team = session.file().team(701).unwrap().clone();
    let player = team.roster[2].player_id;
    let outsider = session
        .file()
        .players()
        .iter()
        .map(|player| player.id)
        .find(|id| !team.roster.iter().any(|slot| slot.player_id == *id))
        .expect("a player team 701 does not hold");
    let mut edited = team.clone();
    edited.roster[2].number = edited.roster[2].number.wrapping_add(1);
    let number = edited.roster[2].number;
    session.edit_team(1, edited);
    game_writes(&path, |file| {
        file.team_mut(701).unwrap().roster[2].player_id = outsider;
    });
    let game_bytes = std::fs::read(&path).unwrap();

    let error = session
        .reload_and_save(&path)
        .expect_err("the merge refuses");

    let message = format!("{error:#}");
    let file = path.file_name().unwrap().to_string_lossy();
    assert!(
        message.contains(&format!("player {player}'s shirt number"))
            && message.contains(&format!("team 701 in {file} does not hold him")),
        "the error names the player, the team and the file: {message}"
    );
    assert!(
        message.contains("undo the number change") && message.contains("put him on that team"),
        "the error names both ways on: {message}"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        game_bytes,
        "the file holds what the game wrote"
    );
    assert_eq!(
        kept_inputs(&session),
        ["inputs/0-EDIT00000000"],
        "the bundle keeps the file as opened alone"
    );
    assert!(session.is_dirty(), "the session is still dirty");
    assert_eq!(
        session.file().team(701).unwrap().roster[2].number,
        number,
        "the session keeps the number"
    );
    assert!(session.undo(), "the number's edit is still undoable");
    assert_eq!(
        session.file().team(701).unwrap().roster[2].number,
        team.roster[2].number,
        "Undo restores the old number"
    );
}

// A number on a slot empty here has no player to follow: it is written by
// slot, not onto the first empty slot of the file read again.
#[test]
fn a_reload_and_save_writes_an_empty_slots_number_by_slot() {
    let mut session = told_apart("reload_number_empty");
    let path = own_path(&session);
    let team = session.file().team(701).unwrap().clone();
    let empty: Vec<usize> = team
        .roster
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.player_id == 0)
        .map(|(index, _)| index)
        .collect();
    assert!(empty.len() >= 2, "premise: two empty slots: {empty:?}");
    let (first, last) = (empty[0], empty[empty.len() - 1]);
    let mut edited = team.clone();
    edited.roster[last].number = team.roster[first].number.max(team.roster[last].number) + 1;
    let number = edited.roster[last].number;
    session.edit_team(1, edited);

    session.reload_and_save(&path).expect("the reload and save");

    let written = EditFile::load(&path).expect("the written file reads");
    let written = written.team(701).expect("team 701 is in it");
    assert_eq!(written.roster[last].number, number, "the numbered slot");
    assert_eq!(
        written.roster[first].number, team.roster[first].number,
        "the first empty slot keeps its number"
    );
}

// The file read again lacks the players whose records were moved here, as
// when another save was copied over it: the refusal names the player whose
// record the lowest of the moved ids holds, so a second try names him again.
// Every team's roster is moved round: among so many ids, no other order
// starts with the lowest by luck.
#[test]
fn a_reload_and_save_names_the_first_moved_player_the_file_lacks() {
    let mut session = open(PesVersion::Pes21, "reload_lacks_moved");
    let rosters: Vec<(u32, usize)> = session
        .file()
        .teams()
        .iter()
        .filter_map(|team| {
            let last = team.roster.iter().rposition(|slot| slot.player_id != 0)?;
            Some((team.id, last))
        })
        .collect();
    for (team_id, last) in rosters {
        session.move_player(team_id, 0, u8::try_from(last).unwrap());
    }
    let moved = session.origins.len();
    assert!(moved > 1000, "premise: {moved} moved ids");
    let (_, holder) = session.origins.iter().min().unwrap();
    let missing = format!("the file read again has no player {holder}");
    let path = own_path(&session);
    game_writes(&path, |file| {
        for player in file.players_mut() {
            player.id += 1_000_000;
        }
    });

    let error = session
        .reload_and_save(&path)
        .expect_err("the merge refuses");

    assert_eq!(format!("{error:#}"), missing);
}

// A roster slot this editor filled and numbered in one team edit: the
// player row lands first, so the number finds him on the slot the team
// holds him in.
#[test]
fn a_reload_and_save_numbers_a_player_placed_and_numbered_here() {
    let mut session = told_apart("reload_place_number");
    let mut team = session.file().team(702).unwrap().clone();
    assert_ne!(
        team.roster[0].player_id, 70101,
        "premise: the edit places him"
    );
    team.roster[0].player_id = 70101;
    team.roster[0].number = team.roster[0].number.wrapping_add(1);
    let number = team.roster[0].number;
    session.edit_team(1, team);
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70103).unwrap().name = "GAME".to_owned();
    });

    session.reload_and_save(&path).expect("the reload and save");

    let written = EditFile::load(&path).expect("the written file reads");
    let team = written.team(702).expect("team 702 is in it");
    assert_eq!(team.roster[0].player_id, 70101, "the placed player");
    assert_eq!(team.roster[0].number, number, "this editor's number");
    assert_eq!(
        written.player(70103).unwrap().name,
        "GAME",
        "the game's change"
    );
}

// A trade no single roster holds whole: the merge reads the moved
// records from the origins, so the player the unsaved changes' group
// leaves out still gets his record.
#[test]
fn a_reload_and_save_replays_a_trade_no_roster_holds_whole() {
    let (mut session, other, _) = trade_spanning_two_rosters("reload_spanning");
    let expected: Vec<(u32, String)> = [70101, 70102, other]
        .map(|id| (id, session.file().player(id).unwrap().name.clone()))
        .to_vec();
    let moves = session.unsaved_changes().unwrap().moves;
    assert_eq!(moves.len(), 1, "premise: one group: {moves:?}");
    assert!(
        moves[0].1.iter().all(|place| place.id != other),
        "premise: the group leaves out the 702 player"
    );
    let path = own_path(&session);
    game_writes(&path, |file| {
        file.player_mut(70103).unwrap().name = "GAME".to_owned();
    });

    session.reload_and_save(&path).expect("the reload and save");

    let written = EditFile::load(&path).expect("the written file reads");
    for (id, name) in expected {
        assert_eq!(written.player(id).unwrap().name, name, "{id}'s record");
    }
    assert_eq!(
        written.player(70103).unwrap().name,
        "GAME",
        "the game's change"
    );
}
