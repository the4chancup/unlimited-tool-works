mod journal;
mod reload;

use pes_savefile::model::ingame_face::IngameFace;
use pes_savefile::ops::apply::apply_player;
use pes_savefile::schema::fields::{PlayerField, PlayerText, TeamField};
use pes_savefile::schema::ingame_face::IngameFaceField;

use super::import_sections::{Sections, keep_sections};
use super::*;

/// Writes `version`'s fixture save under the test's scratch folder and
/// opens it as a `Session`.
fn open(version: PesVersion, test: &str) -> Session {
    let dir = crate::test_support::scratch(test);
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(version)).unwrap();
    Session::open(&path, Recorder::default()).unwrap()
}

/// Saves `session` over the file it was opened from, no game running.
fn save_in_place(session: &mut Session) {
    let path = session.path().to_path_buf();
    session.save_to(&path, &[], false).unwrap();
}

/// `entry` without what a roster slot owns (`id`, `appearance_id`,
/// `appearance.base_copy_id`, and the in-game face run apart from the
/// exported fields, which `a_move_carries_only_the_exported_face_fields`
/// checks on its own): the record a move carries.
fn record(entry: &PlayerEntry) -> PlayerEntry {
    let mut record = entry.clone();
    record.id = 0;
    record.appearance_id = None;
    record.appearance.base_copy_id = 0;
    record.appearance.ingame_face = IngameFace::default();
    record
}

// A player-list drop moves the players' records between the ids, every
// `id`, `appearance_id` and `base_copy_id` staying with its slot; the
// roster (and so the shirt numbers) is never written, and the whole
// move is one undo entry.
#[test]
fn a_move_trades_the_records_between_the_ids_one_undo_entry() {
    let mut session = open(PesVersion::Pes21, "move");
    // The fixture's placeholders are identical records: distinguish the
    // three the move rotates, so the trades are not vacuous; a save makes
    // them the baseline, so `is_dirty` measures the move alone.
    session.file.player_mut(70101).unwrap().name = "FIRST".to_owned();
    session.file.player_mut(70102).unwrap().stats.speed = 71;
    session.file.player_mut(70103).unwrap().appearance.boots_id = 13;
    save_in_place(&mut session);
    let before: Vec<PlayerEntry> = [70101, 70102, 70103]
        .iter()
        .map(|id| session.file().player(*id).unwrap().clone())
        .collect();
    let roster_before = session.file().team(701).unwrap().roster.clone();
    assert_ne!(
        record(&before[0]),
        record(&before[1]),
        "premise: the records differ"
    );
    assert_ne!(
        record(&before[1]),
        record(&before[2]),
        "premise: the records differ"
    );

    session.move_player(701, 2, 0);

    // Slot 0's id is still 70101 and holds the record 70103 had; 70102
    // holds 70101's, 70103 70102's.
    let after: Vec<PlayerEntry> = [70101, 70102, 70103]
        .iter()
        .map(|id| session.file().player(*id).unwrap().clone())
        .collect();
    for (moved, held) in after.iter().zip([2usize, 0, 1]) {
        assert_eq!(
            record(moved),
            record(&before[held]),
            "the record player {} had",
            before[held].id
        );
    }
    for (moved, id) in after.iter().zip([70101u32, 70102, 70103]) {
        assert_eq!(moved.id, id, "the id stays with the slot");
        assert_eq!(moved.appearance_id, Some(id), "the appearance id too");
    }
    assert_eq!(
        after[0].appearance.base_copy_id, before[0].appearance.base_copy_id,
        "the base copy stays with the slot"
    );
    assert_eq!(
        after[1].appearance.base_copy_id, before[1].appearance.base_copy_id,
        "the base copy stays with the slot"
    );
    assert_eq!(
        after[2].appearance.base_copy_id, before[2].appearance.base_copy_id,
        "the base copy stays with the slot"
    );
    assert_eq!(
        session.file().team(701).unwrap().roster,
        roster_before,
        "the roster's ids and shirt numbers are unchanged"
    );
    assert!(session.is_dirty());
    assert!(session.player_dirty(701, 0), "the moved players are marked");

    // One undo restores all three entries exactly; one redo reapplies.
    assert!(session.undo());
    for (id, entry) in [70101u32, 70102, 70103].iter().zip(&before) {
        assert_eq!(session.file().player(*id).unwrap(), entry);
    }
    assert!(!session.can_undo(), "the whole move is one undo entry");
    assert!(session.redo());
    for (id, entry) in [70101u32, 70102, 70103].iter().zip(&after) {
        assert_eq!(session.file().player(*id).unwrap(), entry);
    }
}

// A move to itself, onto an empty slot, from an empty slot or past the
// roster, and a team the save lacks: nothing changes, no undo entry.
#[test]
fn a_move_that_names_no_two_filled_slots_does_nothing() {
    let mut session = open(PesVersion::Pes21, "move_noop");
    let empty = session
        .file()
        .team(701)
        .unwrap()
        .roster
        .iter()
        .position(|slot| slot.player_id == 0)
        .map(|i| u8::try_from(i).unwrap())
        .expect("the roster has an empty slot");

    session.move_player(701, 0, 0);
    session.move_player(701, 0, empty);
    session.move_player(701, empty, 0);
    session.move_player(701, 0, 250);
    session.move_player(99999, 0, 1);

    assert!(!session.is_dirty());
    assert!(!session.can_undo());
}

// The drop outline's rule is `move_player`'s: a release onto another
// filled slot writes; onto the dragged slot itself, an empty slot at
// either end, a slot past the roster or a team the save lacks writes
// nothing.
#[test]
fn moves_player_names_only_a_drop_that_writes() {
    let mut session = open(PesVersion::Pes21, "moves_player");
    // Slot 1 emptied (70102's record stays in the pool, unrostered).
    session.file.team_mut(701).unwrap().roster[1].player_id = 0;
    let len = u8::try_from(session.file().team(701).unwrap().roster.len())
        .expect("the roster has at most 40 slots");

    assert!(session.moves_player(701, 0, 2), "two filled slots");
    assert!(!session.moves_player(701, 0, 0), "the dragged slot itself");
    assert!(!session.moves_player(701, 0, 1), "an empty slot onto");
    assert!(!session.moves_player(701, 1, 0), "an empty slot dragged");
    assert!(!session.moves_player(701, 0, len), "a slot past the roster");
    assert!(!session.moves_player(99999, 0, 1), "a team the save lacks");
}

// The roster slot's player id, the selection's and `apply_tier`'s one
// lookup: a filled slot's id, `None` for an empty slot, a slot past the
// roster and a team the save lacks.
#[test]
fn slot_player_is_the_slots_filled_id_or_none() {
    let session = open(PesVersion::Pes21, "slot_player");
    assert_eq!(session.slot_player(701, 0), Some(70101));
    let empty = session
        .file()
        .team(701)
        .unwrap()
        .roster
        .iter()
        .position(|slot| slot.player_id == 0)
        .map(|index| u8::try_from(index).unwrap())
        .expect("the roster has an empty slot");
    assert_eq!(session.slot_player(701, empty), None, "an empty slot");
    let past = u8::try_from(session.file().team(701).unwrap().roster.len())
        .expect("the roster has at most 40 slots");
    assert_eq!(
        session.slot_player(701, past),
        None,
        "a slot past the roster"
    );
    assert_eq!(session.slot_player(99999, 0), None, "a team the save lacks");
}

// An empty slot between the dragged and the target is skipped over — the records
// rotate over the filled slots.
#[test]
fn a_move_skips_over_an_empty_slot() {
    let mut session = open(PesVersion::Pes21, "move_empty");
    // Distinguish the records (the fixture's placeholders are identical),
    // then empty out slot 1 (70102's record stays in the pool, unrostered).
    session.file.player_mut(70101).unwrap().name = "FIRST".to_owned();
    session.file.player_mut(70103).unwrap().name = "THIRD".to_owned();
    session.file.team_mut(701).unwrap().roster[1].player_id = 0;
    let before: Vec<PlayerEntry> = [70101, 70102, 70103]
        .iter()
        .map(|id| session.file().player(*id).unwrap().clone())
        .collect();
    assert_ne!(
        record(&before[0]),
        record(&before[2]),
        "premise: the records differ"
    );

    session.move_player(701, 0, 2);

    // Slot 0 (70101) holds 70103's record, slot 2 (70103) 70101's; the
    // skipped slot stays empty and 70102's record is untouched.
    assert_eq!(
        record(session.file().player(70101).unwrap()),
        record(&before[2])
    );
    assert_eq!(
        record(session.file().player(70103).unwrap()),
        record(&before[0])
    );
    assert_eq!(
        record(session.file().player(70102).unwrap()),
        record(&before[1])
    );
    assert_eq!(session.file().team(701).unwrap().roster[1].player_id, 0);
    assert_eq!(session.file().team(701).unwrap().roster[0].player_id, 70101);
    assert_eq!(session.file().team(701).unwrap().roster[2].player_id, 70103);
}

/// Writes `value` into `field` of `id`'s in-game face run.
fn set_face(session: &mut Session, id: u32, field: IngameFaceField, value: u8) {
    session
        .file
        .player_mut(id)
        .unwrap()
        .appearance
        .ingame_face
        .set(field, value)
        .unwrap();
}

/// `field` of `id`'s in-game face run.
fn get_face(session: &Session, id: u32, field: IngameFaceField) -> u8 {
    session
        .file()
        .player(id)
        .unwrap()
        .appearance
        .ingame_face
        .get(field)
        .unwrap()
}

// The team row's dot covers the team's own entry —
// a player's edit does not set it, and an edit undone back to the
// saved state clears it.
#[test]
fn team_dirty_covers_the_teams_own_fields_alone() {
    let mut session = open(PesVersion::Pes17, "team_dirty");
    assert!(!session.team_dirty(701), "a fresh save is clean");

    // A short-name edit marks the team; one undo clears it again.
    let mut edited = session.file().team(701).unwrap().clone();
    edited.short_name = "XYZ".to_owned();
    session.edit_team(0, edited);
    assert!(session.team_dirty(701), "the short-name edit marks it");
    assert!(session.undo());
    assert!(!session.team_dirty(701), "undone back clears it");

    // A roster slot's shirt number stays the player's dot: the team's
    // is not set.
    let mut numbered = session.file().team(701).unwrap().clone();
    numbered.roster[0].number += 1;
    session.edit_team(0, numbered);
    assert!(!session.team_dirty(701), "a shirt number is not the team's");
    assert!(session.player_dirty(701, 0), "it is the player's");
    assert!(session.undo());

    // A player's edit does not mark his team.
    let mut player = session.file().player(70101).unwrap().clone();
    player.name = "RENAMED".to_owned();
    session.edit_player(0, player);
    assert!(session.player_dirty(701, 0), "the edit is the player's");
    assert!(!session.team_dirty(701), "the team's stays clear");
}

// A player-list move carries the fields `player_export` carries — the
// player-gloves, skin and iris fields inside the face run — and leaves
// the rest of the run (the face structure and the hair) with the slot.
#[test]
fn a_move_carries_only_the_exported_face_fields() {
    face_fields_move(PesVersion::Pes21, "move_face21");
}

// The same on a version whose appearance block is a separate record
// joined by id (PES 15/16, `appearance_id` `None`): it stays joined.
#[test]
fn a_move_carries_only_the_exported_face_fields_on_a_split_record() {
    face_fields_move(PesVersion::Pes16, "move_face16");
}

/// `marks`' (field, value on 70101, value on 70102) as the move leaves
/// them in `session` (a `face_fields_move` assert, on the open session
/// and again on the reopened save): the exported fields hold the
/// source's value, the rest the slot's own.
fn assert_face_move(session: &Session, marks: &[(IngameFaceField, u8, u8)]) {
    use IngameFaceField as F;
    for &(field, a, b) in marks {
        let carried = matches!(
            field,
            F::PlayerGloves | F::PlayerGlovesColor | F::SkinColor | F::IrisColor
        );
        // Slot 01 took 70102's record, slot 02 70101's: a carried field
        // holds the source's value, a kept one the slot's own.
        let (on_01, on_02) = if carried { (b, a) } else { (a, b) };
        assert_eq!(get_face(session, 70101, field), on_01, "{field:?}");
        assert_eq!(get_face(session, 70102, field), on_02, "{field:?}");
    }
}

/// The face-field half of `a_move_trades_the_records_between_the_ids` on
/// `version`: 70102's record moved onto slot 01 trades the exported
/// fields (gloves, skin, iris) and keeps each slot's own face and hair,
/// in memory and as the file written by Save holds it.
fn face_fields_move(version: PesVersion, test: &str) {
    use IngameFaceField as F;
    let mut session = open(version, test);
    // The fixture's runs are identical: mark each of the seven fields the
    // split decides, four carried by `player_export` and three that stay
    // (a hair field among them).
    let marks: [(F, u8, u8); 7] = [
        (F::Jawline, 5, 2),
        (F::NoseType, 7, 3),
        (F::HairStyle, 2, 5),
        (F::PlayerGloves, 1, 0),
        (F::PlayerGlovesColor, 5, 2),
        (F::SkinColor, 6, 2),
        (F::IrisColor, 9, 4),
    ];
    for &(field, a, b) in &marks {
        set_face(&mut session, 70101, field, a);
        set_face(&mut session, 70102, field, b);
    }
    for &(field, a, b) in &marks {
        assert_eq!(get_face(&session, 70101, field), a, "premise");
        assert_eq!(get_face(&session, 70102, field), b, "premise");
    }

    session.move_player(701, 1, 0);
    assert_face_move(&session, &marks);

    // Saved and reopened: the moved fields and the slots' faces are what
    // the file holds (SE-GUI-08's THEN after Save).
    save_in_place(&mut session);
    let reopened = Session::open(session.path(), Recorder::default()).unwrap();
    assert_face_move(&reopened, &marks);
}

// One undo entry per gesture: a second drag is its own entry, not a
// merge into the first's.
#[test]
fn two_moves_are_two_undo_steps() {
    let mut session = open(PesVersion::Pes21, "two_moves");
    session.file.player_mut(70101).unwrap().name = "FIRST".to_owned();
    session.file.player_mut(70102).unwrap().name = "SECOND".to_owned();
    session.file.player_mut(70103).unwrap().name = "THIRD".to_owned();

    session.move_player(701, 1, 0);
    session.move_player(701, 2, 1);
    assert_eq!(session.file().player(70101).unwrap().name, "SECOND");
    assert_eq!(session.file().player(70102).unwrap().name, "THIRD");
    assert_eq!(session.file().player(70103).unwrap().name, "FIRST");

    // One undo reverts only the second move; the next undoes the first.
    assert!(session.undo());
    assert_eq!(session.file().player(70101).unwrap().name, "SECOND");
    assert_eq!(session.file().player(70102).unwrap().name, "FIRST");
    assert_eq!(session.file().player(70103).unwrap().name, "THIRD");
    assert!(session.undo());
    assert_eq!(session.file().player(70101).unwrap().name, "FIRST");
    assert_eq!(session.file().player(70102).unwrap().name, "SECOND");
    assert_eq!(session.file().player(70103).unwrap().name, "THIRD");
    assert!(!session.can_undo());
}

/// `version`'s fixture with team 701's first eight players told apart
/// (slot `i` holds 70101 + `i`, named `P01` to `P08`, 171 to 178 cm tall,
/// the player's edited flag set, without which the game shows no edited
/// name), saved so the file holds them: the fixture's placeholders are
/// identical records, which a move would trade without a trace.
fn told_apart(test: &str) -> Session {
    let mut session = open(PesVersion::Pes21, test);
    for n in 1..=8u8 {
        let id = 70100 + u32::from(n);
        assert_eq!(
            session.file().team(701).unwrap().roster[usize::from(n - 1)].player_id,
            id,
            "premise: slot {} holds {id}",
            n - 1
        );
        let player = session.file.player_mut(id).unwrap();
        player.name = format!("P{n:02}");
        player.edit_flags.player = true;
        player.basic.height = 170 + n;
    }
    save_in_place(&mut session);
    session
}

/// The Team TOML `text` imported onto team 701 (`import_document`).
fn import_onto_701(session: &mut Session, text: &str) {
    import_document(session, &TeamToml::parse(text).unwrap());
}

/// `document` imported onto team 701 as the window's Apply does: onto copies
/// of the team and its players, written as one undoable edit.
fn import_document(session: &mut Session, document: &TeamToml) {
    let mut team = session.file().team(701).unwrap().clone();
    let mut players: Vec<PlayerEntry> = team
        .roster
        .iter()
        .filter(|slot| slot.player_id != 0)
        .filter_map(|slot| session.file().player(slot.player_id))
        .cloned()
        .collect();
    document
        .apply(session.version(), &mut team, &mut players)
        .unwrap();
    session.import_entries(players, vec![team]);
}

/// Team 701's Team TOML with the players on `places` (1-based) alone.
fn exported_places(session: &Session, places: &[u8]) -> TeamToml {
    let mut document = TeamToml::parse(&session.export_team(701).unwrap()).unwrap();
    document.players.retain(|place, _| places.contains(place));
    assert_eq!(document.players.len(), places.len(), "premise: the places");
    document
}

/// A `MovedPlace` of `slot`, its `id` and the `origin` whose record it holds.
fn place(slot: u8, id: u32, origin: u32) -> MovedPlace {
    MovedPlace { slot, id, origin }
}

/// The group `move_player(701, 3, 6)` makes of `told_apart`'s players:
/// place 04's record lands on 07, those of 05 to 07 shift one up.
fn drag_04_to_07() -> (u32, Vec<MovedPlace>) {
    (
        701,
        vec![
            place(3, 70104, 70105),
            place(4, 70105, 70106),
            place(5, 70106, 70107),
            place(6, 70107, 70104),
        ],
    )
}

/// One of `UnsavedChanges::moves`: a team and the places of one of its groups.
type Group = (u32, Vec<MovedPlace>);

/// A move that trades two of `told_apart`'s players and one that moves three
/// round: the slot `move_player` drags slot 0 onto, and the group it makes.
/// The second is there because a trade of two is the same in both directions.
fn moves_of_two_and_three() -> [(u8, Vec<Group>); 2] {
    [
        (
            1,
            vec![(701, vec![place(0, 70101, 70102), place(1, 70102, 70101)])],
        ),
        (
            2,
            vec![(
                701,
                vec![
                    place(0, 70101, 70102),
                    place(1, 70102, 70103),
                    place(2, 70103, 70101),
                ],
            )],
        ),
    ]
}

/// `told_apart` with team 701 exported, slot 0's player dragged onto slot
/// `to`, and the export imported.
fn moved_then_imported(test: &str, to: u8) -> Session {
    let mut session = told_apart(test);
    let exported = session.export_team(701).unwrap();
    session.move_player(701, 0, to);
    import_onto_701(&mut session, &exported);
    session
}

/// The player `id`'s height set to 190, as a widget's edit.
fn raise(session: &mut Session, id: u32) {
    let mut edited = session.file().player(id).unwrap().clone();
    assert_ne!(edited.basic.height, 190, "premise: a real change");
    edited.basic.height = 190;
    session.edit_player(1, edited);
}

/// The unsaved changes hold `players`' rows, the groups `moves` and no
/// team's row.
fn assert_unsaved(
    session: &Session,
    players: &[(u32, Vec<PlayerDiff>)],
    moves: &[Group],
    when: &str,
) {
    let changes = session.unsaved_changes().unwrap();
    assert_eq!(changes.players, players, "{when}: the players' rows");
    assert!(
        changes.teams.is_empty(),
        "{when}: team rows {:?}",
        changes.teams
    );
    assert_eq!(changes.moves, moves, "{when}: the groups");
}

// A drag is one group of the places it shifted, and no player lists a
// diff: each is compared with the record he came from.
#[test]
fn a_move_is_one_group_and_no_players_diffs() {
    let mut session = told_apart("move_group");
    session.move_player(701, 3, 6);
    let changes = session.unsaved_changes().unwrap();
    assert_eq!(
        changes
            .players
            .iter()
            .map(|(id, _)| *id)
            .collect::<Vec<_>>(),
        Vec::<u32>::new(),
        "no player lists a diff"
    );
    assert!(changes.teams.is_empty(), "the roster is not written");
    assert_eq!(changes.moves, [drag_04_to_07()]);
}

// Two players of equal records traded: nothing is written, so there is no
// undo step and no group.
#[test]
fn a_move_of_equal_records_leaves_no_group() {
    let mut session = open(PesVersion::Pes21, "move_equal_records");
    let held = |id| record(session.file().player(id).unwrap());
    assert_eq!(held(70101), held(70102), "premise: equal records");

    session.move_player(701, 0, 1);

    assert_unsaved(&session, &[], &[], "moved");
    assert!(!session.is_dirty(), "nothing to save");
    assert!(!session.can_undo(), "no undo step");
}

// An edit after the move lists that edit alone, its old value the
// origin's; undoing the edit and the move empties the list, a redo
// brings the group back.
#[test]
fn a_moved_players_edit_is_his_one_diff_through_undo_and_redo() {
    let mut session = told_apart("move_edit_undo");
    session.move_player(701, 3, 6);
    // The dragged player, the file's 70104, now holds 70107.
    let origin_height = session.baseline_player(70104).unwrap().basic.height;
    assert_ne!(
        origin_height,
        session.baseline_player(70107).unwrap().basic.height,
        "premise: the file's heights on the two ids differ"
    );
    let mut edited = session.file().player(70107).unwrap().clone();
    assert_eq!(edited.basic.height, origin_height, "premise: he moved");
    edited.basic.height = 190;
    session.edit_player(1, edited);

    let changes = session.unsaved_changes().unwrap();
    assert_eq!(
        changes.players,
        [(
            70107,
            vec![PlayerDiff::Field {
                field: PlayerField::Height,
                old: u32::from(origin_height),
                new: 190,
            }]
        )],
        "his one Height diff, the old value his own"
    );
    assert_eq!(changes.moves, [drag_04_to_07()]);

    assert!(session.undo(), "the edit undone");
    assert!(session.undo(), "the move undone");
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert!(changes.moves.is_empty(), "no group");

    assert!(session.redo(), "the move redone");
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert_eq!(changes.moves, [drag_04_to_07()], "the group back");
}

// An edit made before the move stays his through it: the moved player
// lists that edit alone, and so does he once the move is undone.
#[test]
fn an_edit_before_the_move_stays_the_moved_players() {
    let mut session = told_apart("move_after_edit");
    let mut edited = session.file().player(70104).unwrap().clone();
    edited.basic.height = 190;
    session.edit_player(1, edited);
    session.move_player(701, 3, 6);
    let height = |old: u32| {
        vec![PlayerDiff::Field {
            field: PlayerField::Height,
            old,
            new: 190,
        }]
    };

    let changes = session.unsaved_changes().unwrap();
    assert_eq!(changes.players, [(70107, height(174))], "on his new id");
    assert_eq!(changes.moves, [drag_04_to_07()]);

    assert!(session.undo(), "the move undone");
    let changes = session.unsaved_changes().unwrap();
    assert_eq!(changes.players, [(70104, height(174))], "back on his own");
    assert!(changes.moves.is_empty(), "no group");
}

// Two separate swaps are two groups; a drag overlapping an earlier one
// gives the groups the records' cycles make.
#[test]
fn separate_swaps_are_separate_groups() {
    let mut session = told_apart("move_two_groups");
    session.move_player(701, 0, 1);
    session.move_player(701, 3, 6);
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert_eq!(
        changes.moves,
        [
            (701, vec![place(0, 70101, 70102), place(1, 70102, 70101)]),
            drag_04_to_07(),
        ]
    );

    // Places 04 to 07 hold P05, P06, P07, P04; place 02's P02 dragged onto
    // 05 leaves places 02 to 07 holding P03, P05, P06, P02, P07, P04: two
    // cycles, 02, 03, 05 (P03, P05, P02) and 04, 06, 07 (P06, P07, P04).
    let mut session = told_apart("move_overlapping");
    session.move_player(701, 3, 6);
    session.move_player(701, 1, 4);
    let names: Vec<String> = (70102..=70107)
        .map(|id| session.file().player(id).unwrap().name.clone())
        .collect();
    assert_eq!(names, ["P03", "P05", "P06", "P02", "P07", "P04"], "premise");
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert_eq!(
        changes.moves,
        [
            (
                701,
                vec![
                    place(1, 70102, 70103),
                    place(2, 70103, 70105),
                    place(4, 70105, 70102)
                ]
            ),
            (
                701,
                vec![
                    place(3, 70104, 70106),
                    place(5, 70106, 70107),
                    place(6, 70107, 70104)
                ]
            ),
        ]
    );
}

// 701's group comes before 702's, as the teams stand in the save, although
// the walk over 701's places meets 702's trade first: 70101, on both rosters,
// traded on 702, stands on 701's place 1, before the swap of places 3 and 4.
#[test]
fn a_shared_players_trade_stays_after_the_earlier_teams_groups() {
    let (mut session, other) = a_player_on_two_rosters("move_groups_order");
    session.move_player(701, 2, 3);
    session.move_player(702, 0, 1);

    assert_eq!(
        session.unsaved_changes().unwrap().moves,
        [
            (701, vec![place(2, 70103, 70104), place(3, 70104, 70103)]),
            (702, vec![place(0, 70101, other), place(1, other, 70101)]),
        ]
    );
}

// Players moved, then their team imported from the file exported before the
// move: each holds his own record again, so nothing is unsaved. The import
// undone brings the trade back, the move undone ends it.
#[test]
fn a_move_that_an_import_puts_back_leaves_nothing_unsaved() {
    for (to, group) in moves_of_two_and_three() {
        let mut session = moved_then_imported(&format!("move_then_import_{to}"), to);

        assert!(!session.is_dirty(), "the file's records are back");
        assert_unsaved(&session, &[], &[], "imported");

        assert!(session.undo());
        assert_unsaved(&session, &[], &group, "the import undone");
        assert!(session.undo());
        assert!(!session.is_dirty(), "everything is taken back");
        assert_unsaved(&session, &[], &[], "the move undone");
    }
}

// The import ended the move, so an edit made after it is its player's one
// row. The trade ends and comes back with the import's own undo entry.
#[test]
fn an_edit_after_an_import_that_ended_a_move_is_one_row() {
    for (to, group) in moves_of_two_and_three() {
        let mut session = moved_then_imported(&format!("import_then_edit_{to}"), to);
        raise(&mut session, 70101);
        let row = [(70101, vec![height_diff(171, 190)])];
        assert_unsaved(&session, &row, &[], "edited");

        assert!(session.undo());
        assert_unsaved(&session, &[], &[], "the edit undone");
        assert!(session.undo());
        assert_unsaved(&session, &[], &group, "the import undone");
        assert!(session.redo());
        assert!(!session.is_dirty(), "the file's records are back again");
        assert_unsaved(&session, &[], &[], "the import redone");

        assert!(session.undo());
        assert!(session.undo());
        assert!(!session.is_dirty(), "everything is taken back");
        assert_unsaved(&session, &[], &[], "the move undone");
    }
}

// An edit made before the export is in the file imported: each player holds
// his own values again, the edited one an unsaved one, his one row. With all
// of them edited alike, the players differ from the file as opened in as many
// fields as from each other.
#[test]
fn an_edit_exported_before_the_move_is_one_row_after_the_import() {
    for (to, group) in moves_of_two_and_three() {
        for edited in [1, 3u8] {
            let mut session = told_apart(&format!("edit_then_import_{to}_{edited}"));
            let rows: Vec<(u32, Vec<PlayerDiff>)> = (1..=edited)
                .map(|n| {
                    let id = 70100 + u32::from(n);
                    raise(&mut session, id);
                    (id, vec![height_diff(170 + u32::from(n), 190)])
                })
                .collect();
            let exported = session.export_team(701).unwrap();
            session.move_player(701, 0, to);
            assert_eq!(
                session.unsaved_changes().unwrap().moves,
                group,
                "premise: moved"
            );

            import_onto_701(&mut session, &exported);

            assert_unsaved(&session, &rows, &[], &format!("{edited} edited"));
        }
    }
}

// The file imported gives one player a value of its own: the move ends all
// the same, and that value is the one row.
#[test]
fn an_import_that_changes_a_value_ends_the_move_all_the_same() {
    for (to, _) in moves_of_two_and_three() {
        let mut session = told_apart(&format!("import_with_a_change_{to}"));
        let mut document = TeamToml::parse(&session.export_team(701).unwrap()).unwrap();
        document.players.get_mut(&1).unwrap().height = Some(190);
        session.move_player(701, 0, to);

        import_document(&mut session, &document);

        let row = [(70101, vec![height_diff(171, 190)])];
        assert_unsaved(&session, &row, &[], "imported");
    }
}

// A move made after the import is a trade of its own, with nothing of the
// one the import ended.
#[test]
fn a_move_after_an_import_that_ended_one_is_its_own_group() {
    for (to, _) in moves_of_two_and_three() {
        let mut session = moved_then_imported(&format!("import_then_move_{to}"), to);
        session.move_player(701, 0, 1);
        let [(_, pair), _] = moves_of_two_and_three();
        assert_unsaved(&session, &[], &pair, "moved again");
    }
}

// The save after the import wrote P01, P02 and so on back on their own ids.
// The import undone gives each id what the move gave it: on the move of
// three, P02 on 70101, P03 on 70102 and P01 on 70103. Each is the written
// file's record of another id and nothing else, so the rows are the move's
// group alone. The move undone puts the written records back.
#[test]
fn an_import_undone_after_a_save_is_the_move_against_the_written_file() {
    for (to, group) in moves_of_two_and_three() {
        let mut session = moved_then_imported(&format!("import_save_undo_{to}"), to);
        save_in_place(&mut session);

        assert!(session.undo());
        assert_unsaved(&session, &[], &group, "the import undone");
        assert!(session.undo());
        assert!(!session.is_dirty(), "the written records are back");
        assert_unsaved(&session, &[], &[], "the move undone");
    }
}

// Two players alike on slots 0 and 1: slot 0's dragged onto 2, then back up
// onto 1. Every slot holds what the file has there, though the two have
// traded places, so no move is left, and a later edit is the one row. An
// undo of the second drag leaves the first one's group, and a redo ends it
// again.
#[test]
fn a_move_that_leaves_players_alike_where_the_file_has_them_is_over() {
    let mut session = two_alike("move_players_alike");
    let [_, (_, group)] = moves_of_two_and_three();

    session.move_player(701, 0, 2);
    assert_unsaved(&session, &[], &group, "premise: moved");
    session.move_player(701, 2, 1);
    assert!(!session.is_dirty(), "every slot holds the file's record");
    raise(&mut session, 70104);
    let row = [(70104, vec![height_diff(174, 190)])];
    assert_unsaved(&session, &row, &[], "moved back, another edited");

    assert!(session.undo());
    assert!(session.undo());
    assert_unsaved(&session, &[], &group, "the second drag undone");
    assert!(session.redo());
    assert!(session.redo());
    assert_unsaved(&session, &row, &[], "both redone");
}

/// `told_apart` with the players on slots 0 and 1 of team 701 alike.
fn two_alike(test: &str) -> Session {
    let mut session = told_apart(test);
    let first = session.file().player(70101).unwrap().clone();
    let second = session.file.player_mut(70102).unwrap();
    second.name = first.name;
    second.basic.height = first.basic.height;
    save_in_place(&mut session);
    session
}

// The two players alike, edited before the drags: both in the same way, as
// Select all similar players edits them, or one slot in a field that stays
// with it. No slot of theirs is as the file has it any more, and still
// nobody can tell which of the two stands where, so no move is left. Another
// move of the team stands.
#[test]
fn players_edited_alike_before_the_drags_leave_no_move() {
    type Edit = fn(&mut Session);
    let edits: [(&str, Edit); 2] = [
        ("both", |session| {
            let raised = [70101, 70102].map(|id| {
                let mut player = session.file().player(id).unwrap().clone();
                player.basic.height = 190;
                player
            });
            session.edit_players(raised.to_vec());
        }),
        ("the_slot", |session| {
            let mut player = session.file().player(70101).unwrap().clone();
            player.appearance.base_copy_id += 1;
            session.edit_player(1, player);
        }),
    ];
    let [_, (_, group)] = moves_of_two_and_three();
    let other = (701, vec![place(5, 70106, 70107), place(6, 70107, 70106)]);
    for (name, edit) in edits {
        let mut session = two_alike(&format!("edited_alike_{name}"));
        session.move_player(701, 5, 6);
        edit(&mut session);
        let edited = session.unsaved_changes().unwrap().players;
        assert!(!edited.is_empty(), "{name}, premise: a real change");

        session.move_player(701, 0, 2);
        let moves = [group.clone(), vec![other.clone()]].concat();
        let changes = session.unsaved_changes().unwrap();
        assert_eq!(changes.moves, moves, "{name}, premise: moved");
        session.move_player(701, 2, 1);
        assert_unsaved(&session, &edited, std::slice::from_ref(&other), name);
    }
}

// Two players alike in the file, one of them edited since: he can be told
// from the other, so a trade of the two stands, his edit on the new slot.
#[test]
fn one_of_two_players_alike_keeps_his_move_once_edited() {
    let mut session = two_alike("one_of_two_alike_edited");
    raise(&mut session, 70101);
    let [(to, group), _] = moves_of_two_and_three();

    session.move_player(701, 0, to);

    let row = [(70102, vec![height_diff(171, 190)])];
    assert_unsaved(&session, &row, &group, "traded");
}

// An edit made between the move and the import: the first player given his
// own record back, by a paste or by a file that names him alone, or a value
// that is neither's. The import gives each player what the file has for
// him, so the move is over whatever the edit was.
#[test]
fn an_edit_between_the_move_and_the_import_does_not_keep_the_move() {
    type Edit = fn(&mut Session, &TeamToml);
    let edits: [(&str, Edit); 3] = [
        ("pasted", |session, _| {
            let own = session.baseline_player(70101).unwrap().clone();
            session.edit_players(vec![own]);
        }),
        ("imported_alone", import_document),
        ("raised", |session, _| raise(session, 70101)),
    ];
    let [(to, group), _] = moves_of_two_and_three();
    for (name, edit) in edits {
        let mut session = told_apart(&format!("edit_between_{name}"));
        let exported = session.export_team(701).unwrap();
        let first_alone = exported_places(&session, &[1]);
        session.move_player(701, 0, to);
        edit(&mut session, &first_alone);
        assert_eq!(
            session.unsaved_changes().unwrap().moves,
            group,
            "{name}, premise: the move stands"
        );

        import_onto_701(&mut session, &exported);

        assert!(!session.is_dirty(), "{name}: the file's records are back");
        assert_unsaved(&session, &[], &[], name);
    }
}

/// The rows of a player of the file named `P<old>` who holds `P<new>`'s
/// record: `told_apart`'s players differ in height and name.
fn record_diffs(old: u8, new: u8) -> Vec<PlayerDiff> {
    vec![
        height_diff(u32::from(170 + old), u32::from(170 + new)),
        PlayerDiff::Text {
            text: PlayerText::Name,
            old: format!("P{old:02}"),
            new: format!("P{new:02}"),
        },
    ]
}

// A file that names one player of a traded pair gives him his own values and
// leaves the other with the record he took: as many fields differ with the
// trade kept as with it taken back, so it stands, and the first player's
// values are listed against the record the trade gave him.
#[test]
fn a_file_that_names_one_of_a_pair_leaves_the_move() {
    let mut session = told_apart("import_one_of_two");
    let [(to, group), _] = moves_of_two_and_three();
    let documents = [1, 2].map(|named| (named, exported_places(&session, &[named])));
    session.move_player(701, 0, to);
    for (named, document) in documents {
        import_document(&mut session, &document);

        let row = [(70100 + u32::from(named), record_diffs(3 - named, named))];
        assert_unsaved(&session, &row, &group, &format!("P{named:02} named"));
        assert!(session.undo(), "the import undone for the next");
    }
}

// A file that names two players of a trade of three gives back more fields
// than it leaves, whichever the two are: the trade ends, and the third
// player's rows are the record he still holds against his own.
#[test]
fn a_file_that_names_two_of_three_ends_the_move() {
    let mut session = told_apart("import_two_of_three");
    let [_, (to, _)] = moves_of_two_and_three();
    let documents = [([2, 3], 1), ([1, 3], 2), ([1, 2], 3)]
        .map(|(named, left)| (left, exported_places(&session, &named)));
    session.move_player(701, 0, to);
    for (left, document) in documents {
        import_document(&mut session, &document);

        // Each id took the next one's record, the last the first's.
        let row = [(70100 + u32::from(left), record_diffs(left, left % 3 + 1))];
        assert_unsaved(&session, &row, &[], &format!("P{left:02} left out"));
        assert!(session.undo(), "the import undone for the next");
    }
}

// Two separate pairs moved, and a file with the players of one: that pair's
// trade ends and the other's stands.
#[test]
fn an_import_ends_only_the_move_it_puts_back() {
    let mut session = told_apart("import_one_of_two_moves");
    let first = (701, vec![place(0, 70101, 70102), place(1, 70102, 70101)]);
    let second = (701, vec![place(3, 70104, 70105), place(4, 70105, 70104)]);
    let documents = [([1, 2], second), ([4, 5], first)]
        .map(|(named, left)| (exported_places(&session, &named), left));
    session.move_player(701, 0, 1);
    session.move_player(701, 3, 4);
    for (document, left) in documents {
        import_document(&mut session, &document);

        assert_unsaved(&session, &[], &[left], "imported");
        assert!(session.undo(), "the import undone for the next");
    }
}

// Two separate pairs moved, and a file with the players of both: the one
// import ends the two trades.
#[test]
fn an_import_ends_every_move_it_puts_back() {
    let mut session = told_apart("import_two_moves");
    let exported = session.export_team(701).unwrap();
    session.move_player(701, 0, 1);
    session.move_player(701, 3, 4);
    assert_eq!(
        session.unsaved_changes().unwrap().moves.len(),
        2,
        "premise: two groups"
    );

    import_onto_701(&mut session, &exported);

    assert_unsaved(&session, &[], &[], "imported");
}

// A player on two rosters traded with one of the other team's: an import of
// the first team cannot name that one, who keeps the record he took, so the
// trade stands as it does for a file that leaves him out.
#[test]
fn an_import_leaves_a_move_with_a_player_of_another_team() {
    let (mut session, other) = a_player_on_two_rosters("import_two_rosters");
    let exported = session.export_team(701).unwrap();
    session.move_player(702, 0, 1);

    import_onto_701(&mut session, &exported);

    let changes = session.unsaved_changes().unwrap();
    assert_eq!(
        changes.moves,
        [(702, vec![place(0, 70101, other), place(1, other, 70101)])]
    );
    let rows: Vec<u32> = changes.players.iter().map(|(id, _)| *id).collect();
    assert_eq!(rows, [70101]);
    // His values are his own again, listed against the other's record.
    assert_rows_tell_the_save(&session);
}

/// The unsaved changes, written onto the file as opened or last saved, are
/// the save as it stands: each moved place given the record its group names,
/// then every row's new value, its old one what the player held.
fn assert_rows_tell_the_save(session: &Session) {
    let changes = session.unsaved_changes().unwrap();
    let mut players = session.baseline_players.clone();
    for place in changes.moves.iter().flat_map(|(_, places)| places) {
        let record = moved_record(
            &session.baseline_players[&place.origin],
            &session.baseline_players[&place.id],
        );
        players.insert(place.id, record);
    }
    for (id, diffs) in &changes.players {
        let player = players.get_mut(id).unwrap();
        for diff in diffs {
            apply_player(player, diff).unwrap();
        }
    }
    for player in session.file().players() {
        assert_eq!(player, &players[&player.id], "{}'s rows", player.id);
    }
}

// The Stats section alone onto a move of three: each player gets his own
// height and abilities back and keeps the name he took. With the height
// alone apart, as many fields are given back as the names leave traded, so
// the move stands. With two abilities more apart it ends. Either way the
// rows say what the players hold.
#[test]
fn a_stats_import_onto_moved_players_lists_what_they_hold() {
    for abilities_apart in [false, true] {
        let mut session = told_apart(&format!("import_stats_{abilities_apart}"));
        if abilities_apart {
            for n in 1..=3u8 {
                let player = session.file.player_mut(70100 + u32::from(n)).unwrap();
                player.stats.speed = 60 + n;
                player.basic.weight = 70 + n;
            }
            save_in_place(&mut session);
        }
        let mut document = TeamToml::parse(&session.export_team(701).unwrap()).unwrap();
        keep_sections(
            &mut document,
            Sections {
                stats: true,
                aesthetics: false,
                gameplan: false,
            },
        );
        session.move_player(701, 0, 2);

        import_document(&mut session, &document);

        for n in 1..=3u8 {
            let player = session.file().player(70100 + u32::from(n)).unwrap();
            assert_eq!(player.basic.height, 170 + n, "premise: his own height");
            let taken = format!("P{:02}", n % 3 + 1);
            assert_eq!(player.name, taken, "premise: the name he took");
        }
        let [_, (_, group)] = moves_of_two_and_three();
        let left = if abilities_apart { vec![] } else { group };
        assert_eq!(session.unsaved_changes().unwrap().moves, left);
        assert_rows_tell_the_save(&session);
    }
}

// One player of a trade of three holds his own record again, the other two
// do not: the trade stands whole, his record an edit on the one he took.
#[test]
fn a_trade_stands_while_one_of_its_players_holds_anothers_record() {
    let mut session = told_apart("move_one_back");
    session.move_player(701, 0, 2);
    let own = session.baseline_player(70101).unwrap().clone();
    session.edit_player(1, own);

    let changes = session.unsaved_changes().unwrap();

    assert_eq!(
        changes.moves,
        [(
            701,
            vec![
                place(0, 70101, 70102),
                place(1, 70102, 70103),
                place(2, 70103, 70101)
            ]
        )]
    );
    let rows: Vec<u32> = changes.players.iter().map(|(id, _)| *id).collect();
    assert_eq!(rows, [70101], "his record against P02's");
}

// A save makes the moved order the file's: no group, and a later move is
// measured against the written order, the undone first move included.
#[test]
fn a_save_makes_the_moved_order_the_files() {
    let mut session = told_apart("move_saved");
    session.move_player(701, 3, 6);
    save_in_place(&mut session);
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert!(changes.moves.is_empty(), "no group");

    // Dragged back from 07 to 04: against the written order a move of
    // its own, not the first one undone.
    session.move_player(701, 6, 3);
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert_eq!(
        changes.moves,
        [(
            701,
            vec![
                place(3, 70104, 70107),
                place(4, 70105, 70104),
                place(5, 70106, 70105),
                place(6, 70107, 70106)
            ]
        )]
    );

    // Both moves undone: the order before the save, which the file no
    // longer holds, is a move against it.
    assert!(session.undo());
    assert!(session.undo());
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert_eq!(
        changes.moves,
        [(
            701,
            vec![
                place(3, 70104, 70107),
                place(4, 70105, 70104),
                place(5, 70106, 70105),
                place(6, 70107, 70106)
            ]
        )],
        "the undone move against the written order"
    );
}

/// `PlayerDiff::Field`'s Height row from `old` to `new`.
fn height_diff(old: u32, new: u32) -> PlayerDiff {
    PlayerDiff::Field {
        field: PlayerField::Height,
        old,
        new,
    }
}

/// The player `id`'s height in the open save.
fn height(session: &Session, id: u32) -> u8 {
    session.file().player(id).unwrap().basic.height
}

// A player's row put back writes the file's value into that field alone,
// his other edit kept, as one undo step.
#[test]
fn a_players_row_put_back_is_one_undo_step() {
    let mut session = told_apart("put_back_player");
    let mut edited = session.file().player(70101).unwrap().clone();
    assert_ne!(edited.basic.height, 190, "premise: a real change");
    edited.basic.height = 190;
    session.edit_player(1, edited);
    let mut edited = session.file().player(70101).unwrap().clone();
    let speed = edited.stats.speed;
    edited.stats.speed = speed ^ 1;
    session.edit_player(2, edited);
    let speed_diff = PlayerDiff::Field {
        field: PlayerField::Speed,
        old: u32::from(speed),
        new: u32::from(speed ^ 1),
    };
    let both = [(70101, vec![height_diff(171, 190), speed_diff.clone()])];
    assert_eq!(session.unsaved_changes().unwrap().players, both, "premise");

    session
        .put_back(&PutBack::Player {
            id: 70101,
            diff: height_diff(171, 190),
        })
        .unwrap();
    assert_eq!(height(&session, 70101), 171, "the file's height");
    assert_eq!(
        session.unsaved_changes().unwrap().players,
        [(70101, vec![speed_diff])],
        "the Speed row is still there"
    );

    assert!(session.undo());
    assert_eq!(height(&session, 70101), 190, "one Undo brings it back");
    assert_eq!(session.unsaved_changes().unwrap().players, both);
}

// A team's row put back, each kind in turn (a tactics field, a colour's
// three channels, a roster slot's shirt number): its fields get the file's
// values, the other rows stay, and one Undo brings it back.
#[test]
fn a_teams_row_put_back_is_one_undo_step() {
    let mut session = told_apart("put_back_team");
    let file_team = session.file().team(701).unwrap().clone();
    let mut team = file_team.clone();
    team.manager_id = team.manager_id.map(|id| id + 1);
    team.tactics.presets[0].sliders.support_range ^= 1;
    team.colors.as_mut().expect("PES 21 stores colours")[0] =
        pes_savefile::model::team::TeamColor {
            red: 10,
            green: 20,
            blue: 30,
        };
    team.roster[0].number += 1;
    session.edit_team(1, team.clone());
    let edited = session.unsaved_changes().unwrap().teams;
    let [(701, all)] = edited.as_slice() else {
        panic!("premise: team 701's rows: {edited:?}")
    };
    let is_manager = |diff: &TeamDiff| {
        matches!(
            diff,
            TeamDiff::Field {
                field: TeamField::ManagerId,
                ..
            }
        )
    };
    let cases = [
        (
            "support range",
            (|diff: &TeamDiff| matches!(diff, TeamDiff::Tactics { .. })) as fn(&TeamDiff) -> bool,
            (|team: &TeamEntry| u32::from(team.tactics.presets[0].sliders.support_range))
                as fn(&TeamEntry) -> u32,
        ),
        (
            "colour 1",
            |diff| {
                matches!(
                    diff,
                    TeamDiff::Field {
                        field: TeamField::Color1Red
                            | TeamField::Color1Green
                            | TeamField::Color1Blue,
                        ..
                    }
                )
            },
            |team| {
                let colour = team.colors.unwrap()[0];
                u32::from_be_bytes([0, colour.red, colour.green, colour.blue])
            },
        ),
        (
            "shirt number",
            |diff| matches!(diff, TeamDiff::Roster { .. }),
            |team| u32::from(team.roster[0].number),
        ),
    ];
    for (row, is_row, value) in cases {
        let diffs: Vec<TeamDiff> = all.iter().filter(|diff| is_row(diff)).cloned().collect();
        assert!(!diffs.is_empty(), "{row}: premise, its diffs");
        assert_ne!(value(&file_team), value(&team), "{row}: premise");

        session.put_back(&PutBack::Team { id: 701, diffs }).unwrap();
        let current = session.file().team(701).unwrap();
        assert_eq!(value(current), value(&file_team), "{row}: the file's value");
        let left = session.unsaved_changes().unwrap().teams;
        let [(701, left)] = left.as_slice() else {
            panic!("{row}: the team's other rows are still there: {left:?}")
        };
        assert!(!left.iter().any(is_row), "{row}: its row is gone");
        assert!(left.iter().any(is_manager), "{row}: the other rows stay");

        assert!(session.undo(), "{row}");
        assert_eq!(
            value(session.file().team(701).unwrap()),
            value(&team),
            "{row}: one Undo brings it back"
        );
        assert_eq!(&session.unsaved_changes().unwrap().teams, &edited, "{row}");
    }
}

// Two rows put back one after the other are two undo steps: each put-back
// is sealed, so the second never joins the first's entry.
#[test]
fn two_rows_put_back_are_two_undo_steps() {
    let mut session = told_apart("put_back_twice");
    for (key, id) in [(1, 70101), (2, 70102)] {
        let mut edited = session.file().player(id).unwrap().clone();
        edited.basic.height = 190;
        session.edit_player(key, edited);
    }
    for (id, old) in [(70101, 171), (70102, 172)] {
        session
            .put_back(&PutBack::Player {
                id,
                diff: height_diff(old, 190),
            })
            .unwrap();
    }
    assert_eq!(
        (height(&session, 70101), height(&session, 70102)),
        (171, 172)
    );

    assert!(session.undo());
    assert_eq!(
        (height(&session, 70101), height(&session, 70102)),
        (171, 190),
        "one Undo takes back the second put-back alone"
    );
}

// A moved player's row put back writes the value of the record he came
// from, not the file's on his new id.
#[test]
fn a_moved_players_row_put_back_takes_his_origins_value() {
    let mut session = told_apart("put_back_moved");
    session.move_player(701, 3, 6);
    let mut edited = session.file().player(70107).unwrap().clone();
    edited.basic.height = 190;
    session.edit_player(1, edited);
    assert_ne!(
        session.baseline_player(70107).unwrap().basic.height,
        174,
        "premise: the file's 07 is another height than P04's"
    );

    session
        .put_back(&PutBack::Player {
            id: 70107,
            diff: height_diff(174, 190),
        })
        .unwrap();
    assert_eq!(height(&session, 70107), 174, "P04's height in the file");
    let changes = session.unsaved_changes().unwrap();
    assert!(changes.players.is_empty(), "no diffs");
    assert_eq!(changes.moves, [drag_04_to_07()], "the move stays");
}

// A `Player order` row put back: every player of the group on his place
// in the file, an edit made on one of them after the move still his; one
// Undo brings the move back.
#[test]
fn a_player_order_row_put_back_keeps_each_players_edits() {
    let mut session = told_apart("put_back_order");
    session.move_player(701, 3, 6);
    let mut edited = session.file().player(70107).unwrap().clone();
    assert_eq!(edited.name, "P04", "premise: P04 on 07");
    edited.basic.height = 190;
    session.edit_player(1, edited);
    let (_, group) = drag_04_to_07();

    session.put_back(&PutBack::Order(group)).unwrap();
    let names: Vec<String> = (70104..=70107)
        .map(|id| session.file().player(id).unwrap().name.clone())
        .collect();
    assert_eq!(names, ["P04", "P05", "P06", "P07"], "back on their places");
    assert_eq!(height(&session, 70104), 190, "P04's edit is still his");
    let changes = session.unsaved_changes().unwrap();
    assert_eq!(changes.players, [(70104, vec![height_diff(174, 190)])]);
    assert!(changes.moves.is_empty(), "no group");

    assert!(session.undo());
    assert_eq!(session.file().player(70107).unwrap().name, "P04");
    assert_eq!(height(&session, 70107), 190);
    let changes = session.unsaved_changes().unwrap();
    assert_eq!(changes.players, [(70107, vec![height_diff(174, 190)])]);
    assert_eq!(
        changes.moves,
        [drag_04_to_07()],
        "one Undo brings the move back"
    );
}

// A player rostered on two teams traded on the later one: the group the
// unsaved changes list holds both places — under the team whose roster
// holds the whole trade — and putting it back writes each record to its
// own place.
#[test]
fn a_trade_on_two_rosters_groups_both_places_and_puts_them_back() {
    let (mut session, other) = a_player_on_two_rosters("put_back_two_rosters");
    session.move_player(702, 0, 1);

    let changes = session.unsaved_changes().unwrap();
    assert_eq!(
        changes.moves,
        [(702, vec![place(0, 70101, other), place(1, other, 70101)])],
        "the group holds both places, under the team holding them all"
    );

    let (_, group) = changes.moves.into_iter().next().unwrap();
    session.put_back(&PutBack::Order(group)).unwrap();
    assert_eq!(
        session.file().player(70101).unwrap().name,
        "P01",
        "70101's record is back on his place"
    );
    assert_eq!(
        session.file().player(other).unwrap().name,
        "NINE",
        "the slot-1 player's record is back on his"
    );
}

/// `told_apart` with team 702's slot 0 rostered to 70101, who is on 701's
/// too, and its slot-1 player renamed `NINE`, saved: the session and that
/// player's id.
fn a_player_on_two_rosters(test: &str) -> (Session, u32) {
    let mut session = told_apart(test);
    let mut team = session.file().team(702).unwrap().clone();
    team.roster[0].player_id = 70101;
    session.edit_team(1, team);
    let other = session.file().team(702).unwrap().roster[1].player_id;
    assert_ne!(other, 70101, "premise: slot 1 holds another player");
    let mut edited = session.file().player(other).unwrap().clone();
    edited.name = "NINE".to_owned();
    session.edit_player(2, edited);
    save_in_place(&mut session);
    (session, other)
}

/// `a_player_on_two_rosters`, then the two moves that make a trade no
/// single roster holds whole: 701's slots 0 and 1, then 702's. Returns
/// the session, the 702 slot-1 player's id, and the three players' ids
/// with their names before the moves.
fn trade_spanning_two_rosters(test: &str) -> (Session, u32, Vec<(u32, String)>) {
    let (mut session, other) = a_player_on_two_rosters(test);
    let names: Vec<(u32, String)> = [70101, 70102, other]
        .map(|id| (id, session.file().player(id).unwrap().name.clone()))
        .to_vec();
    assert!(
        names[0].1 != names[1].1 && names[1].1 != names[2].1 && names[0].1 != names[2].1,
        "premise: the three records are told apart: {names:?}"
    );
    session.move_player(701, 0, 1);
    session.move_player(702, 0, 1);
    (session, other, names)
}

// A trade no single roster holds whole — 70101, on 701's and 702's
// rosters, traded on each — is grouped under 701 with 701's places alone,
// and its Put back takes back the whole trade, 702's player included.
#[test]
fn a_trade_spanning_two_rosters_is_put_back_whole() {
    let (mut session, other, names) = trade_spanning_two_rosters("put_back_spanning");

    let changes = session.unsaved_changes().unwrap();
    assert_eq!(
        changes.moves,
        [(701, vec![place(0, 70101, other), place(1, 70102, 70101)])],
        "no roster holds the whole trade: 701's places alone"
    );

    let (_, group) = changes.moves.into_iter().next().unwrap();
    session.put_back(&PutBack::Order(group)).unwrap();
    for (id, name) in &names {
        assert_eq!(
            &session.file().player(*id).unwrap().name,
            name,
            "{id}'s own record is back on him"
        );
    }
    assert!(
        session.unsaved_changes().unwrap().moves.is_empty(),
        "nothing left moved"
    );
}

#[test]
fn refuse_while_running_refuses_only_a_write_to_the_games_own_save() {
    let game = |version| RunningPes { version, exe: None };
    let own =
        Path::new("KONAMI/eFootball PES 2021 SEASON UPDATE/444444444444444444/save/EDIT00000000");
    let plain = Path::new("scratch/EDIT00000000");
    assert!(refuse_while_running(&[], PesVersion::Pes21, own, false).is_ok());
    // Another version's game never writes this save.
    assert!(
        refuse_while_running(&[game(PesVersion::Pes15)], PesVersion::Pes21, own, false).is_ok()
    );
    // A write to any other file needs no check, the version's game running or not.
    assert!(
        refuse_while_running(&[game(PesVersion::Pes21)], PesVersion::Pes21, plain, false).is_ok()
    );
    let running = [game(PesVersion::Pes15), game(PesVersion::Pes21)];
    let error = refuse_while_running(&running, PesVersion::Pes21, own, false).unwrap_err();
    assert!(error.to_string().contains("PES 2021"), "{error}");
    assert!(error.to_string().contains("--edit-mode-closed"), "{error}");
    // The member's word that Edit mode is closed lets the write through.
    assert!(refuse_while_running(&running, PesVersion::Pes21, own, true).is_ok());
}

#[test]
fn a_players_dot_covers_his_entry_and_his_roster_number() {
    let dir = crate::test_support::scratch("dirty");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let mut session = Session::open(&path, Recorder::default()).unwrap();
    assert!(!session.is_dirty());
    assert!(!session.player_dirty(701, 0));

    // A player edit marks him.
    let mut edited = session.file().player(70101).unwrap().clone();
    edited.basic.height = edited.basic.height.wrapping_add(1);
    session.edit_player(1, edited);
    assert!(session.player_dirty(701, 0));
    assert!(session.is_dirty());

    // Undo clears his mark; editing his roster number marks him too.
    assert!(session.undo());
    assert!(!session.player_dirty(701, 0));
    let mut team = session.file().team(701).unwrap().clone();
    team.roster[0].number = team.roster[0].number.wrapping_add(1);
    session.edit_team(1, team);
    assert!(session.player_dirty(701, 0));

    // A roster number elsewhere marks nobody here.
    assert!(!session.player_dirty(701, 1));

    // Save makes the current model the baseline: clean again.
    save_in_place(&mut session);
    assert!(!session.is_dirty());
    assert!(!session.player_dirty(701, 0));
}

#[test]
fn the_dirty_flag_and_the_redo_stack_track_edits_undos_redos_and_save() {
    let dir = crate::test_support::scratch("dirty_flag");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let mut session = Session::open(&path, Recorder::default()).unwrap();
    assert!(!session.can_redo(), "nothing to redo on an open save");

    let mut edited = session.file().player(70101).unwrap().clone();
    edited.basic.height = edited.basic.height.wrapping_add(1);
    session.edit_player(1, edited);
    assert!(session.is_dirty(), "an edit marks the save");
    assert!(!session.can_redo(), "a new edit clears redo");

    assert!(session.undo());
    assert!(
        !session.is_dirty(),
        "undoing back to the baseline clears it"
    );
    assert!(session.can_redo(), "the undone edit is redoable");

    assert!(session.redo());
    assert!(session.is_dirty(), "redo marks it again");
    save_in_place(&mut session);
    assert!(!session.is_dirty(), "a save clears it");
}

// The mutators keep `dirty` beside `revision`: an import that changes a
// player marks the save too. Only the command line imports through
// `import_team`: the window writes an import as an edit of its own.
#[test]
fn an_import_marks_the_save_dirty() {
    let dir = crate::test_support::scratch("import_dirty");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let mut session = Session::open(&path, Recorder::default()).unwrap();
    assert!(!session.is_dirty());

    use pes_savefile::interchange::team_toml::{PlayerSection, TeamSection};
    let mut document = TeamToml {
        team: TeamSection {
            id: Some(701),
            ..Default::default()
        },
        ..Default::default()
    };
    document.players.insert(
        3,
        PlayerSection {
            name: Some("NEWNAME".to_string()),
            ..Default::default()
        },
    );
    session.import_team(&document).unwrap();
    assert!(session.is_dirty(), "the import changed a player");
}

// The Cards used badge's cache key: the revision moves on every change
// to the open file (an edit pushed, an undo, a redo) and not on a
// frame's seal.
#[test]
fn the_revision_moves_on_each_change_and_stays_put_on_a_frame() {
    let dir = crate::test_support::scratch("revision");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let mut session = Session::open(&path, Recorder::default()).unwrap();
    let opened = session.revision();

    // The per-frame seal is not a change.
    session.seal();
    assert_eq!(session.revision(), opened, "a frame's seal moves nothing");

    let mut edited = session.file().player(70101).unwrap().clone();
    edited.basic.height = edited.basic.height.wrapping_add(1);
    session.edit_player(1, edited);
    let after_edit = session.revision();
    assert_ne!(after_edit, opened, "an edit takes the next tick");
    assert!(session.undo());
    let after_undo = session.revision();
    assert_ne!(after_undo, after_edit, "an undo takes the next tick");
    assert!(session.redo());
    assert_ne!(session.revision(), after_undo, "a redo takes the next tick");
}

// `edit_players` is the batch write the team operations go through: the
// changed entries land as one sealed undo entry (an equal entry, and an
// id the save lacks, are skipped), and the gesture after it — under the
// same batch key or a widget's — is its own entry.
#[test]
fn a_batch_edit_is_one_sealed_entry_of_the_changed_players() {
    let mut session = open(PesVersion::Pes21, "edit_players");
    let mut a = session.file().player(70101).unwrap().clone();
    a.basic.height = a.basic.height.wrapping_add(1);
    let unchanged = session.file().player(70102).unwrap().clone();
    let mut missing = session.file().player(70103).unwrap().clone();
    missing.id = 99999;
    let before = a.basic.height - 1;

    session.edit_players(vec![a.clone(), unchanged, missing]);

    assert_eq!(
        session.file().player(70101).unwrap().basic.height,
        before + 1
    );
    // One undo entry restores the one change; nothing else was pushed.
    assert!(session.undo());
    assert_eq!(session.file().player(70101).unwrap().basic.height, before);
    assert!(!session.can_undo(), "the batch was one entry");
    assert!(session.redo());

    // A widget's edit under another key is a new entry, not a merge into
    // the batch's.
    let mut b = session.file().player(70102).unwrap().clone();
    b.basic.height = b.basic.height.wrapping_add(1);
    let b_before = b.basic.height - 1;
    session.edit_player(1, b);
    assert!(session.undo());
    assert_eq!(session.file().player(70102).unwrap().basic.height, b_before);
    assert!(session.can_undo(), "the batch's entry is still there");

    // Back-to-back batches are their own entries: the first's seal keeps
    // the second from merging into it.
    let mut c = session.file().player(70101).unwrap().clone();
    c.basic.height = before + 2;
    session.edit_players(vec![c.clone()]);
    c.basic.height = before + 3;
    session.edit_players(vec![c]);
    assert_eq!(
        session.file().player(70101).unwrap().basic.height,
        before + 3
    );
    assert!(session.undo());
    assert_eq!(
        session.file().player(70101).unwrap().basic.height,
        before + 2,
        "the second batch is its own entry"
    );
    session.undo();
    assert_eq!(
        session.file().player(70101).unwrap().basic.height,
        before + 1
    );
    session.undo();
    assert_eq!(session.file().player(70101).unwrap().basic.height, before);
    assert!(!session.can_undo(), "each push was its own entry");
}

// ST-REP-04
#[test]
fn the_repro_state_is_the_open_save_as_it_would_be_written_now() {
    let dir = crate::test_support::scratch("repro_state");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let mut tool = crate::Tool::new();
    tool.view.open(&path);
    let session = tool.view.session.as_mut().expect("the save opened");
    let mut player = session.file().player(70101).unwrap().clone();
    assert_ne!(
        player.stats.speed, 80,
        "premise: the fixture lacks the value"
    );
    player.stats.speed = 80;
    session.edit_player(0, player);
    assert!(session.is_dirty(), "premise: the edit changed the save");

    let files = studio_core::StudioTool::repro_state(&tool);
    let [(name, bytes)] = files.as_slice() else {
        panic!("one state file, named as the save's file: {files:?}")
    };
    assert_eq!(name.as_str(), "EDIT00000000");
    let written = EditFile::from_bytes(bytes).expect("the state reads as a save");
    assert_eq!(
        written.player(70101).unwrap().stats.speed,
        80,
        "the edited field is in it"
    );
}

// Closing a save is a step: a journal that ends on edits and a close says
// why the bundle's `state/` is empty.
#[test]
fn closing_the_save_records_a_step() {
    let dir = crate::test_support::scratch("close_step");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let mut tool = crate::Tool::new();
    tool.view.open(&path);
    let session = tool.view.session.as_mut().expect("the save opened");
    let mut player = session.file().player(70101).unwrap().clone();
    player.stats.speed = 80;
    session.edit_player(0, player);

    tool.view.close_save();
    let lines = tool.view.recorder.step_lines();
    assert_eq!(
        lines.last().map(String::as_str),
        Some(format!("closed {}", path.display()).as_str()),
        "the close is the last step: {lines:?}"
    );
}

// ST-REP-04's "no save open" clause: the tool reports no state files.
// ST-REP-04
#[test]
fn the_repro_state_is_empty_with_no_save_open() {
    assert!(studio_core::StudioTool::repro_state(&crate::Tool::new()).is_empty());
}

// ST-REP-04's readme clause: the part the tool gives the bundle's
// README.txt names `diff` and `export-toml` in command lines its own CLI
// parses.
// ST-REP-04
#[test]
fn the_repro_readme_names_commands_the_cli_parses() {
    let tool = crate::Tool::new();
    let Some(readme) = studio_core::StudioTool::repro_readme(&tool) else {
        panic!("the Save editor has a part in the bundle's README.txt")
    };
    // A command line stands indented: four spaces, then `UTW ` and the
    // command as the shell would argv it, the tool's id the first word.
    let command_lines: Vec<&str> = readme
        .lines()
        .filter_map(|line| line.strip_prefix("    UTW "))
        .collect();
    assert_eq!(
        command_lines.len(),
        2,
        "the readme's command lines: {readme}"
    );
    for line in &command_lines {
        studio_core::StudioTool::cli_command(&tool)
            .try_get_matches_from(line.split(' '))
            .unwrap_or_else(|error| panic!("the CLI parses {line:?}: {error}"));
    }
    assert!(
        command_lines
            .iter()
            .any(|line| line.starts_with("save-editor diff ")),
        "a command line names diff: {command_lines:?}"
    );
    assert!(
        command_lines
            .iter()
            .any(|line| line.starts_with("save-editor export-toml ")),
        "a command line names export-toml: {command_lines:?}"
    );
    // The bundle puts the tool's state under `state/<tool id>/`.
    let state_folder = format!("state/{}/", studio_core::StudioTool::id(&tool));
    assert!(
        readme.contains(&state_folder),
        "the readme names {state_folder}: {readme}"
    );
}
