use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::file::EditFile;
use crate::interchange::team_toml::{TeamToml, TeamTomlError};
use crate::model::ingame_face::IngameFace;
use crate::model::team::RIVAL_OFF;
use crate::schema::ingame_face::IngameFaceField;
use crate::test_support::{FIXTURES, open};

/// A foreign stand-in for each of `team`'s rostered slots: a real player
/// of the same save that is not on this roster, re-id'd to the slot.
fn foreign_players(file: &EditFile, team: &TeamEntry) -> Vec<PlayerEntry> {
    let rostered: Vec<u32> = team.roster.iter().map(|slot| slot.player_id).collect();
    let mut others = file
        .players()
        .iter()
        .filter(|player| !rostered.contains(&player.id));
    team.roster
        .iter()
        .filter(|slot| slot.player_id != 0)
        .map(|slot| {
            let mut player = others.next().expect("a spare player").clone();
            player.id = slot.player_id;
            player
        })
        .collect()
}

/// (a) Every fixture version, every team with players: the document
/// reparses to itself, and applying onto foreign stand-ins reproduces
/// every source `PlayerEntry` field for field, plus the roster numbers.
#[test]
fn every_fixture_player_round_trips_through_the_document() {
    for version in FIXTURES {
        let (file, _) = open(version);
        let refs: Vec<&PlayerEntry> = file.players().iter().collect();
        // The text pass (to_toml -> parse == document) costs tens of ms a
        // team, mostly toml_edit; the model pass (from_team -> apply onto
        // foreign targets -> field-for-field) is ~1 ms and stays
        // exhaustive. Text runs on a sample: the first rostered team, the
        // last, and the team whose players carry the most `Some` keys.
        let rostered: Vec<&TeamEntry> = file
            .teams()
            .iter()
            .filter(|team| team.roster.iter().any(|slot| slot.player_id != 0))
            .collect();
        let docs: Vec<TeamToml> = rostered
            .iter()
            .map(|team| TeamToml::from_team(version, team, &refs).expect("from_team"))
            .collect();
        let fullest = docs
            .iter()
            .enumerate()
            .max_by_key(|(_, doc)| doc.players.values().map(some_keys).sum::<usize>())
            .map(|(n, _)| n)
            .expect("a rostered team exists");
        for (n, (team, doc)) in rostered.iter().zip(&docs).enumerate() {
            if n == 0 || n + 1 == rostered.len() || n == fullest {
                let text = doc.to_toml().expect("to_toml");
                let parsed = TeamToml::parse(&text)
                    .unwrap_or_else(|e| panic!("{version:?} team {} reparse: {e}", team.id));
                assert_eq!(parsed, *doc, "{version:?} team {}", team.id);
            }

            // Every rostered slot's number moved off the source's, so the
            // roster comparison below sees each number written.
            let mut target_team = (*team).clone();
            for slot in &mut target_team.roster {
                if slot.player_id != 0 {
                    slot.number = if slot.number == 1 { 2 } else { 1 };
                }
            }
            assert_ne!(
                target_team.roster, team.roster,
                "{version:?} team {}",
                team.id
            );
            let mut targets = foreign_players(&file, team);
            let stand_ins = targets.clone();
            let notes = doc
                .apply(version, &mut target_team, &mut targets)
                .unwrap_or_else(|e| panic!("{version:?} team {} apply: {e}", team.id));
            assert!(notes.is_empty(), "{version:?} team {}: {notes:?}", team.id);
            assert_eq!(
                target_team.roster, team.roster,
                "{version:?} team {} roster",
                team.id
            );
            for slot in &team.roster {
                if slot.player_id == 0 {
                    continue;
                }
                let source = *refs
                    .iter()
                    .find(|player| player.id == slot.player_id)
                    .expect("the rostered player");
                let target = targets
                    .iter()
                    .find(|player| player.id == slot.player_id)
                    .expect("the stand-in");
                let stand_in = stand_ins
                    .iter()
                    .find(|player| player.id == slot.player_id)
                    .expect("the stand-in");
                let mut expected = PlayerEntry {
                    appearance_id: stand_in.appearance_id,
                    ..source.clone()
                };
                // The document's names are the source's: a changed name sets
                // the flag, an equal one leaves the stand-in's own.
                expected.edit_flags.player = stand_in.edit_flags.player
                    || source.name != stand_in.name
                    || source.shirt_name != stand_in.shirt_name;
                // The run's unused bits are no key: the stand-in keeps its
                // own (absent = untouched), so both sides compare at the
                // games' values.
                let mut target = target.clone();
                target.appearance.ingame_face.write_unused();
                expected.appearance.ingame_face.write_unused();
                assert_eq!(
                    target, expected,
                    "{version:?} team {} player {}",
                    team.id, slot.player_id
                );
            }
        }
    }
}

/// `height`/`weight` are `[players.NN]` player-level keys, right after
/// `age` and before the ids: the emitted text shows them there, and a
/// team's round trip through the document keeps them.
#[test]
fn height_and_weight_are_player_level_keys() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let key = u8::try_from(slot + 1).expect("a slot index");
    let source = file
        .players()
        .iter()
        .find(|p| p.id == team.roster[slot].player_id)
        .expect("the rostered player");
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes19, team, &refs).expect("from_team");
    let section = &doc.players[&key];
    assert_eq!(section.height, Some(source.basic.height));
    assert_eq!(section.weight, Some(source.basic.weight));

    // The emitted block holds `height`/`weight` right after `age`.
    let text = doc.to_toml().expect("to_toml");
    let block = text
        .split_once(&format!("\n[players.{key:02}]"))
        .and_then(|(_, rest)| rest.split_once("\n["))
        .map(|(block, _)| block)
        .unwrap_or_else(|| panic!("no [players.{key:02}] block in:\n{text}"));
    let lines: Vec<&str> = block.lines().collect();
    let age = lines
        .iter()
        .position(|line| line.starts_with("age ="))
        .unwrap_or_else(|| panic!("an age line in {block}"));
    assert!(
        lines[age + 1].starts_with(&format!("height = {}", source.basic.height)),
        "height right after age: {block}"
    );
    assert!(
        lines[age + 1].contains("# cm"),
        "the height comment: {}",
        lines[age + 1]
    );
    assert!(
        lines[age + 2].starts_with(&format!("weight = {}", source.basic.weight)),
        "weight after height: {block}"
    );
    assert!(
        lines[age + 2].contains("# kg"),
        "the weight comment: {}",
        lines[age + 2]
    );

    // Emit, parse, apply onto a copy scrambled to zero: the round trip
    // restores every rostered player's height and weight.
    let parsed = TeamToml::parse(&text).expect("the emitted text reparses");
    assert_eq!(parsed, doc);
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    for player in players.iter_mut() {
        player.basic.height = 0;
        player.basic.weight = 0;
    }
    let notes = parsed
        .apply(PesVersion::Pes19, &mut target_team, &mut players)
        .expect("applies");
    assert!(notes.is_empty(), "{notes:?}");
    for rostered in team.roster.iter().filter(|s| s.player_id != 0) {
        let src = file
            .players()
            .iter()
            .find(|p| p.id == rostered.player_id)
            .expect("rostered");
        let dst = players
            .iter()
            .find(|p| p.id == rostered.player_id)
            .expect("applied");
        assert_eq!(
            (dst.basic.height, dst.basic.weight),
            (src.basic.height, src.basic.weight),
            "player {}",
            src.id
        );
    }
}

/// (b) A one-key player document changes exactly that stat of exactly
/// that player.
#[test]
fn a_one_key_player_document_changes_exactly_that_stat() {
    let (file, _) = open(PesVersion::Pes19);
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let doc = TeamToml::parse(&format!(
        "[players.{:02}.stats]\nfinishing = 88\n",
        slot + 1
    ))
    .expect("parses");
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    // The expectation is built from a pre-apply snapshot: deriving it
    // from `players` after `apply` would let any amount of clobbering
    // pass, since expected and actual would share the corruption.
    let mut expected = players.clone();
    let id = team.roster[slot].player_id;
    expected
        .iter_mut()
        .find(|player| player.id == id)
        .expect("the player")
        .stats
        .finishing = 88;
    let notes = doc
        .apply(PesVersion::Pes19, &mut target_team, &mut players)
        .expect("applies");
    assert!(notes.is_empty());
    assert_eq!(target_team.roster, team.roster);
    assert_eq!(players, expected);
}

/// (c) A PES 21 document applied to PES 19: the 20/21-only keys are
/// `NotInThisVersion` notes, not errors, everything else applies, and a
/// face type over the 19 cap is `Capped`.
#[test]
fn a_pes21_document_on_a_pes19_target_notes_and_caps() {
    let (file21, _) = open(PesVersion::Pes21);
    let (file19, _) = open(PesVersion::Pes19);
    let team21 = file21
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let refs: Vec<&PlayerEntry> = file21.players().iter().collect();
    let mut doc = TeamToml::from_team(PesVersion::Pes21, team21, &refs).expect("from_team");

    // Push the first player's facial hair type past the PES 19 cap — the
    // field's bits, an unmeasured column — so it resets to 0 there.
    let cap19 =
        face_type_cap(PesVersion::Pes19, IngameFaceField::FacialHairType).expect("a PES 19 cap");
    let over = cap19 + 1;
    doc.players
        .values_mut()
        .next()
        .expect("a player")
        .appearance
        .face
        .facial_hair_type = Some(over);

    let team19 = file19
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let mut target_team = team19.clone();
    let mut targets: Vec<PlayerEntry> = team19
        .roster
        .iter()
        .filter(|slot| slot.player_id != 0)
        .filter_map(|slot| {
            file19
                .players()
                .iter()
                .find(|player| player.id == slot.player_id)
                .cloned()
        })
        .collect();
    let notes = doc
        .apply(PesVersion::Pes19, &mut target_team, &mut targets)
        .expect("foreign apply is notes, not errors");

    for suffix in [
        ".stats.tight_possession",
        ".stats.aggression",
        ".appearance.presentation.playing_attitude",
        ".positions.stronger_hand",
        ".appearance.motion.dribbling",
    ] {
        assert!(
            notes.iter().any(|note| matches!(
                note,
                ImportNote::NotInThisVersion { path }
                    if path.starts_with("players.") && path.ends_with(suffix)
            )),
            "a NotInThisVersion note ending in {suffix}: {notes:?}"
        );
    }
    assert!(
        notes.iter().any(|note| matches!(
            note,
            ImportNote::Capped { path, from, to }
                if path.ends_with(".appearance.face.facial_hair_type")
                    && *from == over.to_string()
                    && *to == "0"
        )),
        "a Capped note for facial_hair_type, reset to 0: {notes:?}"
    );
    // A field that exists on both versions applied, on the roster slot
    // the section's key names (its first key is 01 = roster[0]).
    let (key, first) = doc.players.iter().next().expect("a player");
    let id = team19.roster[usize::from(*key - 1)].player_id;
    let target = targets
        .iter()
        .find(|player| player.id == id)
        .expect("the player the section lands on");
    let before_name = file19.player(id).expect("the target player").name.clone();
    assert_ne!(
        Some(&before_name),
        first.name.as_ref(),
        "his name differs, or the write is invisible"
    );
    assert_eq!(Some(&target.name), first.name.as_ref());
}

/// A foreign document's supported edit flag applies set to false: PES 17
/// and PES 18 both store the abilities flag, so the false is written like
/// any other value, with no note.
#[test]
fn a_foreign_supported_edit_flag_set_false_is_written() {
    let (file, _) = open(PesVersion::Pes18);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let mut section = PlayerSection::default();
    section.edit_flags.abilities = Some(false);
    let document = one_section(PesVersion::Pes17, slot, section);
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    players
        .iter_mut()
        .find(|player| player.id == id)
        .expect("the rostered player")
        .edit_flags
        .abilities = true;

    let notes = document
        .apply(PesVersion::Pes18, &mut target_team, &mut players)
        .expect("a supported foreign flag applies");

    assert!(
        notes.is_empty(),
        "a supported flag notes nothing: {notes:?}"
    );
    let player = players
        .iter()
        .find(|player| player.id == id)
        .expect("the rostered player");
    assert!(!player.edit_flags.abilities, "the false is written");
}

/// A player's `edit_flags.base_copy` — stored only PES 15 to 18 — onto a
/// PES 21 save is noted only when set: `false` drops note-free, `true`
/// notes `NotInThisVersion` at the flag's path.
#[test]
fn a_foreign_base_copy_flag_is_noted_only_when_set() {
    let (file21, _) = open(PesVersion::Pes21);
    let team21 = file21
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let slot = team21
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let path = format!("players.{:02}.edit_flags.base_copy", slot + 1);
    for (set, noted) in [(false, false), (true, true)] {
        let mut section = PlayerSection::default();
        section.edit_flags.base_copy = Some(set);
        let doc = one_section(PesVersion::Pes17, slot, section);
        let mut target_team = team21.clone();
        let mut targets: Vec<PlayerEntry> = team21
            .roster
            .iter()
            .filter(|entry| entry.player_id != 0)
            .filter_map(|entry| {
                file21
                    .players()
                    .iter()
                    .find(|player| player.id == entry.player_id)
                    .cloned()
            })
            .collect();
        let before = targets.clone();
        let notes = doc
            .apply(PesVersion::Pes21, &mut target_team, &mut targets)
            .expect("foreign apply is notes, not errors");
        let expected: Vec<ImportNote> = if noted {
            vec![ImportNote::NotInThisVersion { path: path.clone() }]
        } else {
            Vec::new()
        };
        assert_eq!(notes, expected, "base_copy = {set}");
        // Dropped, noted or not: PES 21 stores no base copy flag.
        assert_eq!(targets, before, "base_copy = {set} writes nothing");
    }
}

/// (d) A foreign document's hair key of the other layout is dropped with
/// a `NotInThisVersion` note, the run left as it was: PES 16's `style`
/// has no bits in PES 15's run.
#[test]
fn a_hair_key_of_the_other_layout_is_dropped_with_a_note() {
    let (file, _) = open(PesVersion::Pes15);
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let doc = TeamToml::parse(&format!(
        "pes_version = 16\n\n[players.{:02}.appearance.hair]\nstyle = 4\n",
        slot + 1
    ))
    .expect("parses");
    let id = team.roster[slot].player_id;
    let before = file
        .player(id)
        .expect("the player")
        .appearance
        .ingame_face
        .clone();
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    let notes = doc
        .apply(PesVersion::Pes15, &mut target_team, &mut players)
        .expect("a foreign key is a note, not an error");
    assert_eq!(
        notes,
        [ImportNote::NotInThisVersion {
            path: format!("players.{:02}.appearance.hair.style", slot + 1)
        }]
    );
    let target = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert_eq!(
        target.appearance.ingame_face, before,
        "the run is untouched"
    );
}

/// A document of the target's own version naming a key which that version
/// lacks is an error that names the player and the table too: PES 15 has
/// no hair `style` (PES 16 to 21's), and PES 19 no `dribbling` motion
/// (PES 20 and 21's).
#[test]
fn a_same_version_key_of_the_other_layout_is_an_error() {
    for (version, number, table, key) in [
        (PesVersion::Pes15, 15, "hair", "style"),
        (PesVersion::Pes19, 19, "motion", "dribbling"),
    ] {
        let (file, _) = open(version);
        let team = file
            .teams()
            .iter()
            .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
            .expect("a team with players");
        let slot = team
            .roster
            .iter()
            .position(|slot| slot.player_id != 0)
            .expect("a rostered slot");
        let section = format!("players.{:02}.appearance.{table}", slot + 1);
        let doc = TeamToml::parse(&format!(
            "pes_version = {number}\n\n[{section}]\n{key} = 1\n"
        ))
        .expect("parses");
        let mut target_team = team.clone();
        let mut players = file.players().to_vec();
        let err = doc
            .apply(version, &mut target_team, &mut players)
            .expect_err("a same-version key the version lacks");
        let TeamTomlError::NotInThisVersion { path } = &err else {
            panic!("{err:?}");
        };
        assert_eq!(*path, format!("{section}.{key}"));
        assert_eq!(
            err.to_string(),
            format!("{section}.{key}: not in this version")
        );
    }
}

/// An import writes the keys it holds and nothing else: the run's
/// measured-unused bits keep the target's own values (absent =
/// untouched), where a settings apply writes the games' values.
#[test]
fn an_import_leaves_the_runs_unused_bits_untouched() {
    let (file, _) = open(PesVersion::Pes16);
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let id = team.roster[slot].player_id;
    let mut players = file.players().to_vec();
    let target_entry = players
        .iter_mut()
        .find(|player| player.id == id)
        .expect("the player");
    // Bytes 46 to 49 are unused on PES 16 to 21 and written 0 by the
    // games: 0xFF shows whether the import wrote them.
    let mut run = target_entry.appearance.ingame_face.bytes().to_vec();
    run[46..50].fill(0xFF);
    target_entry.appearance.ingame_face = IngameFace::from_bytes(run);
    let unused_before = target_entry.appearance.ingame_face.unused();

    let doc = TeamToml::parse(&format!(
        "pes_version = 16\n\n[players.{:02}.appearance.hair]\nstyle = 4\n",
        slot + 1
    ))
    .expect("parses");
    let mut target_team = team.clone();
    doc.apply(PesVersion::Pes16, &mut target_team, &mut players)
        .expect("applies");
    let face = &players
        .iter()
        .find(|player| player.id == id)
        .expect("the player")
        .appearance
        .ingame_face;
    assert_eq!(
        face.get(IngameFaceField::HairStyle).expect("reads"),
        4,
        "the key landed"
    );
    assert_eq!(
        face.unused(),
        unused_before,
        "the unused bits are untouched"
    );
    assert_eq!(face.bytes()[46..50], [0xFF; 4]);
}

/// (e) A slot with no player is an `EmptySlot` note; a slot past the
/// roster's width is `NoSuchSlot`.
#[test]
fn empty_and_missing_slots() {
    let (file, _) = open(PesVersion::Pes19);
    let team = file.teams().first().expect("a team");
    assert!(team.roster.len() >= 30, "the fixture roster has 30+ slots");
    let mut target_team = team.clone();
    target_team.roster[29].player_id = 0;
    let mut players = file.players().to_vec();
    let doc = TeamToml::parse("[players.30]\nname = \"GHOST\"\n").expect("parses");
    let notes = doc
        .apply(PesVersion::Pes19, &mut target_team, &mut players)
        .expect("an empty slot is a note");
    assert_eq!(notes, vec![ImportNote::EmptySlot { slot: 30 }]);

    let (file18, _) = open(PesVersion::Pes18);
    let team18 = file18.teams().first().expect("a team");
    assert_eq!(team18.roster.len(), 32, "PES 18 rosters are 32 wide");
    let doc = TeamToml::parse("[players.40]\nname = \"GHOST\"\n").expect("parses");
    let mut target18 = team18.clone();
    let mut players18 = file18.players().to_vec();
    let err = doc
        .apply(PesVersion::Pes18, &mut target18, &mut players18)
        .expect_err("slot 40 does not exist");
    assert!(matches!(err, TeamTomlError::NoSuchSlot { slot: 40 }));
}

/// The `players` pool contract: an empty slice is a team and tactics dump; a
/// non-empty pool missing a rostered id is `PlayerMissing`, never a
/// silent drop.
#[test]
fn the_player_pool_is_all_or_nothing() {
    let (file, _) = open(PesVersion::Pes19);
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a rostered team");
    let no_players = TeamToml::from_team(PesVersion::Pes19, team, &[])
        .expect("an empty pool is a team and tactics dump");
    assert!(no_players.players.is_empty());

    let missing_id = team
        .roster
        .iter()
        .find(|slot| slot.player_id != 0)
        .expect("a rostered slot")
        .player_id;
    let pool: Vec<&PlayerEntry> = file
        .players()
        .iter()
        .filter(|player| player.id != missing_id)
        .collect();
    let err = TeamToml::from_team(PesVersion::Pes19, team, &pool)
        .expect_err("a partial pool is a caller bug");
    assert!(
        matches!(err, TeamTomlError::PlayerMissing { id } if id == missing_id),
        "{err:?}"
    );
}

/// (f) `base_copy_id` equal to `[team] id` x 100 + slot writes the
/// target's own id; any other value — or no `[team] id` — applies as
/// written.
#[test]
fn the_base_copy_own_id_convention() {
    let (file, _) = open(PesVersion::Pes19);
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let id = team.roster[slot].player_id;
    let path = format!("players.{:02}", slot + 1);
    let convention = 5 * 100 + u32::try_from(slot + 1).expect("a small slot");

    let doc = TeamToml::parse(&format!(
        "[team]\nid = 5\n\n[{path}]\nbase_copy_id = {convention}\n"
    ))
    .expect("parses");
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    doc.apply(PesVersion::Pes19, &mut target_team, &mut players)
        .expect("applies");
    let target = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert_eq!(target.appearance.base_copy_id, id);

    for (text, expected) in [
        (
            format!(
                "[team]\nid = 5\n\n[{path}]\nbase_copy_id = {}\n",
                convention + 1
            ),
            convention + 1,
        ),
        (
            format!("[{path}]\nbase_copy_id = {convention}\n"),
            convention,
        ),
    ] {
        let doc = TeamToml::parse(&text).expect("parses");
        let mut target_team = team.clone();
        let mut players = file.players().to_vec();
        doc.apply(PesVersion::Pes19, &mut target_team, &mut players)
            .expect("applies");
        let target = players
            .iter()
            .find(|player| player.id == id)
            .expect("the player");
        assert_eq!(target.appearance.base_copy_id, expected, "{text:?}");
    }
}

/// A team whose first two players trade places in the roster, exported and imported into the
/// save that has them in order: the slot whose player has a look of his own gives its player
/// one too, and each slot whose player copies another gives it the same one to copy. On PES 2016
/// too, whose players have no appearance id.
#[test]
fn a_look_of_his_own_stays_his_own_out_of_a_roster_in_another_order() {
    for version in [PesVersion::Pes16, PesVersion::Pes21] {
        let (mut save, _) = open(version);
        for (id, copied) in [(70101, 70101), (70102, 70103), (70103, 70101)] {
            let player = save.player_mut(id).expect("a player of /3/");
            player.appearance.base_copy_id = copied;
        }
        let mut sent = save.team(701).expect("team 701").clone();
        assert!(sent.roster_order_breaks().is_empty(), "premise");
        let (first, second) = sent.roster.split_at_mut(1);
        std::mem::swap(&mut first[0].player_id, &mut second[0].player_id);
        let refs: Vec<&PlayerEntry> = save.players().iter().collect();
        let doc = TeamToml::from_team(version, &sent, &refs).expect("from_team");

        let mut team = save.team(701).expect("team 701").clone();
        // None of the three holds what the import gives him.
        let third = save.player_mut(70103).expect("a player of /3/");
        third.appearance.base_copy_id = 70103;
        let mut players = save.players().to_vec();
        doc.apply(version, &mut team, &mut players)
            .expect("applies");
        for (id, copied) in [(70101, 70103), (70102, 70102), (70103, 70101)] {
            let player = players.iter().find(|player| player.id == id);
            let player = player.expect("a player of /3/");
            let copies = player.appearance.base_copy_id;
            assert_eq!(copies, copied, "{version:?}, player {id}");
        }
    }
}

/// (g) Player parse errors.
#[test]
fn malformed_player_keys_are_errors() {
    let err = TeamToml::parse("[players.7]\nname = \"X\"\n").expect_err("players.7");
    assert!(matches!(
        err,
        TeamTomlError::UnknownKey { ref key } if key == "players.7"
    ));
    let err = TeamToml::parse("[players.41]\nname = \"X\"\n").expect_err("players.41");
    assert!(matches!(
        err,
        TeamTomlError::UnknownKey { ref key } if key == "players.41"
    ));
    let err = TeamToml::parse("[players.01.skills]\nskills = [\"heading\", \"heading\"]\n")
        .expect_err("a duplicate skill");
    assert_eq!(
        err.to_string(),
        "players.01.skills.skills: \"heading\" is listed twice"
    );
    let err = TeamToml::parse("[players.01.positions]\nplayable = { CF = \"A\" }\n")
        .expect_err("a missing position");
    assert!(matches!(
        err,
        TeamTomlError::MissingKey { ref key }
            if key == "players.01.positions.playable.GK"
    ));
    // `ingame_face` left the format when its bits moved to
    // `[appearance.unknown] face`: the key is a stranger like any other.
    let err = TeamToml::parse("[players.01]\ningame_face = \"zz\"\n").expect_err("a retired key");
    assert!(matches!(
        err,
        TeamTomlError::UnknownKey { ref key } if key == "players.01.ingame_face"
    ));
    // 0.0.1's team file is refused, not read: its shirt number, star rating
    // and playing attitude now sit under other keys.
    for (text, path) in [
        ("[players.01]\nnumber = 9\n", "players.01.number"),
        ("[players.01.stats]\nstar = 3\n", "players.01.stats.star"),
        (
            "[players.01.stats]\nplaying_attitude = 1\n",
            "players.01.stats.playing_attitude",
        ),
    ] {
        let err = TeamToml::parse(text).expect_err(path);
        assert!(
            matches!(&err, TeamTomlError::UnknownKey { key } if key == path),
            "{path}: {err:?}"
        );
    }
    // `[appearance.unknown]` left it too, once every bit of the run was a
    // key or measured unused.
    let err = TeamToml::parse("[players.01.appearance.unknown]\nface = \"00\"\n")
        .expect_err("a retired table");
    assert!(
        matches!(
            err,
            TeamTomlError::Settings(crate::settings_toml::SettingsError::UnknownKey { ref key })
                if key == "players.01.appearance.unknown"
        ),
        "{err:?}"
    );
}

/// The stored-ranges deviation, kept deliberate: a stored value past every
/// version's editor cap rides the document unchanged (and `settings.toml`'s
/// strict `from_player` still refuses it). `goal_celebration_2` 200: its 8
/// bits hold it, the widest range of 162 does not (a face type's range is
/// its field's bits now, so the bump is a motion's).
#[test]
fn a_stored_value_above_the_widest_range_round_trips() {
    use crate::settings_toml::{PlayerSettings, SettingsError};

    let (file, _) = open(PesVersion::Pes15);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let mut players = file.players().to_vec();
    let player = players
        .iter_mut()
        .find(|p| p.id == id)
        .expect("the rostered player");
    player.motion.goal_celebration_2 = 200;
    let player = player.clone();

    // settings.toml's contract is intact: it refuses the same player.
    assert!(matches!(
        PlayerSettings::from_player(&player),
        Err(SettingsError::OutOfRange { .. })
    ));

    let refs: Vec<&PlayerEntry> = players.iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes15, team, &refs).expect("from_team");
    let text = doc.to_toml().expect("to_toml");
    let parsed = TeamToml::parse(&text).expect("stored ranges reparse");
    assert_eq!(parsed, doc);
    let mut target_team = team.clone();
    // The save's own players: the one built above is back to his
    // stored celebration there.
    let mut targets = file.players().to_vec();
    parsed
        .apply(PesVersion::Pes15, &mut target_team, &mut targets)
        .expect("applies");
    let target = targets.iter().find(|p| p.id == id).expect("rostered");
    assert_eq!(target, &player);
}

/// The first rostered team of `file` and its first rostered slot.
fn first_slot(file: &EditFile) -> (&TeamEntry, usize) {
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        .expect("a team with players");
    let slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    (team, slot)
}

/// A `[players.NN]`-only document carrying `section` at `slot` (0-based).
fn one_section(from: PesVersion, slot: usize, section: PlayerSection) -> TeamToml {
    TeamToml {
        pes_version: Some(from),
        players: BTreeMap::from([(u8::try_from(slot + 1).expect("a slot index"), section)]),
        ..TeamToml::default()
    }
}

/// The premises of a document that names `team`'s player at `slot` "FIRST"
/// and is refused at the slot after his: the name changes him, and the next
/// slot has a player too.
fn assert_two_players(file: &EditFile, team: &TeamEntry, slot: usize) {
    let first = file
        .player(team.roster[slot].player_id)
        .expect("the player");
    assert_ne!(first.name, "FIRST", "premise: the name applies");
    assert_ne!(
        team.roster[slot + 1].player_id,
        0,
        "premise: a second player"
    );
}

/// A `players` map key of 0 (only a built document carries one) is
/// `NoSuchSlot`, not an underflowing index — `slot - 1` on `u8` would
/// panic in a debug build.
#[test]
fn a_players_key_zero_is_no_such_slot() {
    let (file, _) = open(PesVersion::Pes18);
    let (team, _) = first_slot(&file);
    let document = TeamToml {
        pes_version: Some(PesVersion::Pes18),
        players: BTreeMap::from([(0, PlayerSection::default())]),
        ..TeamToml::default()
    };
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    assert!(
        matches!(
            document
                .apply(PesVersion::Pes18, &mut target, &mut players)
                .expect_err("a key 0"),
            TeamTomlError::NoSuchSlot { slot: 0 }
        ),
        "a key 0"
    );
}

/// A skill the document's source version cannot store is not written at
/// all — the target's value stands, note-free (a pair-wide rule). The
/// same `false` under the target's own version clears it.
#[test]
fn a_skill_the_source_version_lacks_is_left_untouched() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    // Double Touch: stored on PES 19+, absent on 15 to 18 (at most 28
    // skills there).
    const DOUBLE_TOUCH: usize = 28;
    assert_eq!(
        crate::schema::first_version_with(PlayerField::Skill(28)),
        Some(PesVersion::Pes19)
    );
    assert!(!schema_for(PesVersion::Pes16).player_has(PlayerField::Skill(28)));
    assert!(schema_for(PesVersion::Pes19).player_has(PlayerField::Skill(28)));

    let mut section = PlayerSection::default();
    section.skills.skills = Some([false; 41]);
    let mut players = file.players().to_vec();
    players
        .iter_mut()
        .find(|player| player.id == id)
        .expect("the player")
        .skills
        .skills[DOUBLE_TOUCH] = true;

    let notes = one_section(PesVersion::Pes16, slot, section.clone())
        .apply(PesVersion::Pes19, &mut team.clone(), &mut players)
        .expect("applies");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(
        players
            .iter()
            .find(|player| player.id == id)
            .expect("the player")
            .skills
            .skills[DOUBLE_TOUCH],
        "a skill PES 16 cannot store is left alone"
    );

    let notes = one_section(PesVersion::Pes19, slot, section)
        .apply(PesVersion::Pes19, &mut team.clone(), &mut players)
        .expect("applies");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(
        !players
            .iter()
            .find(|player| player.id == id)
            .expect("the player")
            .skills
            .skills[DOUBLE_TOUCH],
        "the same false under the target's own version clears"
    );
}

/// A skill the target's own version cannot store, set in a document of
/// that version or of none, is `NotInThisVersion` and nothing is written:
/// Double Touch on PES 17, which stores 28 skills.
#[test]
fn a_same_version_skill_the_version_lacks_is_an_error() {
    assert!(!schema_for(PesVersion::Pes17).player_has(PlayerField::Skill(28)));
    assert_eq!(labels::SKILLS[28], "double_touch");
    let (file, _) = open(PesVersion::Pes17);
    let (team, slot) = first_slot(&file);
    assert_ne!(team.roster[slot].number, 99, "premise: the number applies");
    // The number changes the team, and the name the player before the
    // refused one.
    assert_two_players(&file, team, slot);
    let refused = slot + 2;
    for header in ["pes_version = 17\n\n", ""] {
        let doc = TeamToml::parse(&format!(
            "{header}[players.{:02}]\nname = \"FIRST\"\nshirt_number = 99\n\n\
             [players.{refused:02}.skills]\nskills = [\"double_touch\"]\n",
            slot + 1
        ))
        .expect("parses");
        let mut target_team = team.clone();
        let mut players = file.players().to_vec();
        let err = doc
            .apply(PesVersion::Pes17, &mut target_team, &mut players)
            .expect_err("a skill PES 17 lacks");
        assert!(
            matches!(
                err,
                TeamTomlError::NotInThisVersion { ref path }
                    if *path == format!("players.{refused:02}.skills.skills.double_touch")
            ),
            "{header:?}: {err:?}"
        );
        assert_eq!(target_team, *team, "{header:?}");
        assert_eq!(players, file.players(), "{header:?}");
    }
}

/// A converted document's skill that its source version cannot store is
/// still not written and gets no note, whether the target stores it or
/// not: Double Touch in a PES 16 document, onto PES 17 and PES 19.
#[test]
fn a_converted_skill_the_source_version_lacks_is_still_dropped_silently() {
    assert!(!schema_for(PesVersion::Pes16).player_has(PlayerField::Skill(28)));
    for to in [PesVersion::Pes17, PesVersion::Pes19] {
        let (file, _) = open(to);
        let (team, slot) = first_slot(&file);
        let id = team.roster[slot].player_id;
        let before = file.player(id).expect("the player").clone();
        assert!(
            !before.skills.skills[28],
            "{to:?}: he lacks it, or a write is invisible"
        );
        let doc = TeamToml::parse(&format!(
            "pes_version = 16\n\n[players.{:02}.skills]\nskills = [\"double_touch\"]\n",
            slot + 1
        ))
        .expect("parses");
        let mut players = file.players().to_vec();
        let notes = doc
            .apply(to, &mut team.clone(), &mut players)
            .expect("a converted document applies");
        assert_eq!(notes, [], "{to:?}");
        let after = players
            .iter()
            .find(|player| player.id == id)
            .expect("the player");
        assert!(!after.skills.skills[28], "{to:?}: not written");
    }
}

/// A skill the document's source version stores but the target's does
/// not is a `NotInThisVersion` note at the skill's own key, and the
/// target's slot stands: Double Touch in a PES 19 document, onto PES 18.
/// A skill both versions store is written — without one, a foreign path
/// that notes but writes no skill would pass.
#[test]
fn a_foreign_skill_the_target_lacks_is_a_note_and_not_written() {
    const DOUBLE_TOUCH: usize = 28;
    assert!(!schema_for(PesVersion::Pes18).player_has(PlayerField::Skill(28)));
    assert!(schema_for(PesVersion::Pes19).player_has(PlayerField::Skill(28)));
    assert_eq!(labels::SKILLS[DOUBLE_TOUCH], "double_touch");
    let (file, _) = open(PesVersion::Pes18);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let before = file.player(id).expect("the player");
    // The document's array is the player's own, with Double Touch and a
    // shared skill set: every other slot writes back what it holds.
    let mut skills = before.skills.skills;
    skills[DOUBLE_TOUCH] = true;
    let shared = (0..DOUBLE_TOUCH)
        .find(|&i| !before.skills.skills[i])
        .expect("a skill both versions store that he lacks");
    for version in [PesVersion::Pes18, PesVersion::Pes19] {
        assert!(
            schema_for(version).player_has(PlayerField::Skill(
                u8::try_from(shared).expect("a skill fits u8")
            )),
            "{version:?} stores skill {shared}"
        );
    }
    skills[shared] = true;
    let mut section = PlayerSection::default();
    section.skills.skills = Some(skills);

    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    let notes = one_section(PesVersion::Pes19, slot, section)
        .apply(PesVersion::Pes18, &mut target_team, &mut players)
        .expect("applies");
    assert_eq!(
        notes,
        [ImportNote::NotInThisVersion {
            path: format!("players.{:02}.skills.skills.double_touch", slot + 1),
        }],
        "{notes:?}"
    );
    let after = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    let mut expected = before.skills.skills;
    expected[shared] = true;
    assert_eq!(
        after.skills.skills, expected,
        "the noted slot stands, the shared skill wrote"
    );
}

/// A `pes_version = 15` document's `pes15_nose_angle` onto a PES 19
/// target: the key is a `NotInThisVersion` note at its own path, and the
/// player's face — every appearance field — is unchanged.
#[test]
fn a_pes15_nose_angle_on_a_later_target_is_a_note_and_writes_nothing() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let doc = TeamToml::parse(&format!(
        "pes_version = 15\n\n[players.{:02}.appearance.face]\npes15_nose_angle = -1\n",
        slot + 1
    ))
    .expect("parses");
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    let notes = doc
        .apply(PesVersion::Pes19, &mut target_team, &mut players)
        .expect("applies");
    assert_eq!(
        notes,
        [ImportNote::NotInThisVersion {
            path: format!("players.{:02}.appearance.face.pes15_nose_angle", slot + 1),
        }],
        "{notes:?}"
    );
    assert_eq!(players, file.players(), "the face fields stand");
    assert_eq!(&target_team, team);
}

/// A converted document's COM style is written: every version stores all
/// seven, so the source-version rule that drops a skill never drops one.
/// Trickster in a PES 16 document, onto PES 17.
#[test]
fn a_converted_com_style_is_written() {
    let (file, _) = open(PesVersion::Pes17);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    assert!(
        !file.player(id).expect("the player").skills.com_styles[0],
        "he lacks it, or a write is invisible"
    );
    assert_eq!(labels::COM_STYLES[0], "trickster");
    let doc = TeamToml::parse(&format!(
        "pes_version = 16\n\n[players.{:02}.skills]\ncom_styles = [\"trickster\"]\n",
        slot + 1
    ))
    .expect("parses");
    let mut players = file.players().to_vec();
    let notes = doc
        .apply(PesVersion::Pes17, &mut team.clone(), &mut players)
        .expect("a converted document applies");
    assert_eq!(notes, []);
    let after = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert!(after.skills.com_styles[0], "written");
}

/// A face type over the target's cap resets to 0 with a `Capped` note,
/// never a clamp; a value at the cap is not capped.
#[test]
fn a_face_type_over_the_cap_resets_and_at_the_cap_is_untouched() {
    // Facial hair's PES 19 cap is the field's bits, an unmeasured column:
    // the over-cap value is a document-side stored 32, the at-cap one 31.
    let (file, _) = open(PesVersion::Pes19);
    let cap =
        face_type_cap(PesVersion::Pes19, IngameFaceField::FacialHairType).expect("a PES 19 cap");
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let face_value = |players: &[PlayerEntry]| {
        players
            .iter()
            .find(|player| player.id == id)
            .expect("the player")
            .appearance
            .ingame_face
            .get(IngameFaceField::FacialHairType)
            .expect("a stored type")
    };
    // The fixture carries 0 for him: set his stored type to 5 first,
    // or the reset and the write would be invisible.
    let set_face = |players: &mut [PlayerEntry]| {
        players
            .iter_mut()
            .find(|player| player.id == id)
            .expect("the player")
            .appearance
            .ingame_face
            .set(IngameFaceField::FacialHairType, 5)
            .expect("writes");
    };

    let mut section = PlayerSection::default();
    section.appearance.face.facial_hair_type = Some(cap + 1);
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    set_face(&mut players);
    let notes = one_section(PesVersion::Pes21, slot, section)
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("applies");
    assert_eq!(
        notes,
        vec![ImportNote::Capped {
            path: format!("players.{:02}.appearance.face.facial_hair_type", slot + 1),
            from: (cap + 1).to_string(),
            to: "0".to_string(),
        }]
    );
    assert_eq!(face_value(&players), 0);

    let mut section = PlayerSection::default();
    section.appearance.face.facial_hair_type = Some(cap);
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    set_face(&mut players);
    let notes = one_section(PesVersion::Pes21, slot, section)
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("applies");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(face_value(&players), cap);
}

/// A skin the target lacks resets to 1 with a `Capped` note: skin 7, the
/// custom skin, where the target has none (PES 18+), and skin 0, White,
/// on PES 21. Both stand where the target has them, and an ordinary
/// preset skin, PES 21's last (6, Black) included, never notes.
#[test]
fn a_skin_the_target_lacks_resets_to_light_and_notes_it() {
    for (from, to, skin, lost) in [
        (PesVersion::Pes21, PesVersion::Pes19, 7, Some("\"custom\"")),
        (PesVersion::Pes19, PesVersion::Pes17, 7, None),
        (PesVersion::Pes21, PesVersion::Pes18, 2, None),
        (PesVersion::Pes19, PesVersion::Pes21, 0, Some("\"white\"")),
        (PesVersion::Pes19, PesVersion::Pes21, 6, None),
        (PesVersion::Pes21, PesVersion::Pes20, 0, None),
    ] {
        let case = format!("{skin} from {from:?} to {to:?}");
        let (file, _) = open(to);
        let (team, slot) = first_slot(&file);
        let id = team.roster[slot].player_id;
        let mut players = file.players().to_vec();
        // His stored skin starts at 3, which no case expects: the reset
        // and the writes both show.
        let player = players
            .iter_mut()
            .find(|player| player.id == id)
            .expect("the player");
        player
            .appearance
            .ingame_face
            .set(IngameFaceField::SkinColor, 3)
            .expect("writes");
        let mut section = PlayerSection::default();
        section.appearance.skin_color = Some(skin);
        let mut target = team.clone();
        let notes = one_section(from, slot, section)
            .apply(to, &mut target, &mut players)
            .expect("applies");
        let stored = players
            .iter()
            .find(|player| player.id == id)
            .expect("the player")
            .appearance
            .ingame_face
            .get(IngameFaceField::SkinColor)
            .expect("a stored skin");
        let noted = lost.map(|name| ImportNote::Capped {
            path: format!("players.{:02}.appearance.skin_color", slot + 1),
            from: name.to_string(),
            to: "\"light\"".to_string(),
        });
        assert_eq!(notes, Vec::from_iter(noted), "{case}");
        assert_eq!(stored, if lost.is_some() { 1 } else { skin }, "{case}");
    }
}

/// A name longer than the target field writes its `crop_player_text`
/// result — cut at whole spans — with a `TextCropped` note naming the
/// player's slot and the text as cut (`spec/pes_savefile/operations.md`
/// "Team TOML").
#[test]
fn a_name_longer_than_the_field_crops_to_it_with_a_note() {
    let (file, _) = open(PesVersion::Pes16);
    let (team, slot) = first_slot(&file);
    let max = usize::try_from(
        schema_for(PesVersion::Pes16)
            .player
            .texts
            .iter()
            .find(|spec| spec.text == PlayerText::Name)
            .expect("a name field")
            .len,
    )
    .expect("fits usize");
    assert_eq!(max, 46, "the field holds 46 bytes");

    // A section that writes cleanly at a lower slot, and an overlong one:
    // both write, the long one as its crop.
    assert!(
        team.roster[slot + 1].player_id != 0,
        "the next slot is rostered"
    );
    let mut doc = TeamToml {
        pes_version: Some(PesVersion::Pes19),
        ..TeamToml::default()
    };
    doc.players.insert(
        u8::try_from(slot + 1).expect("a slot index"),
        PlayerSection {
            name: Some("FINE".to_string()),
            ..PlayerSection::default()
        },
    );
    doc.players.insert(
        u8::try_from(slot + 2).expect("a slot index"),
        PlayerSection {
            name: Some("N".repeat(60)),
            ..PlayerSection::default()
        },
    );
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    let notes = doc
        .apply(PesVersion::Pes16, &mut target, &mut players)
        .expect("a long name crops, never refuses");
    assert_eq!(
        notes,
        [ImportNote::TextCropped {
            path: format!("players.{:02}.name", slot + 2),
            cropped: "N".repeat(46),
        }]
    );
    assert_eq!(
        players
            .iter()
            .find(|p| p.id == team.roster[slot + 1].player_id)
            .expect("the cropped player")
            .name,
        "N".repeat(46),
        "the name cut to the field"
    );
    assert_eq!(
        players
            .iter()
            .find(|p| p.id == team.roster[slot].player_id)
            .expect("the earlier player")
            .name,
        "FINE",
        "the earlier slot wrote cleanly"
    );
}

/// A name or shirt name of exactly the field's capacity applies; one
/// over crops to the field with a `TextCropped` note (`apply` crops,
/// never refuses, a longer name or shirt name).
#[test]
fn a_player_text_at_the_fields_capacity_applies_and_one_more_crops() {
    let (file, _) = open(PesVersion::Pes16);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let texts = schema_for(PesVersion::Pes16).player.texts;
    let name_max = text_max(texts, PlayerText::Name);
    let shirt_max = text_max(texts, PlayerText::ShirtName);

    let section = PlayerSection {
        name: Some("N".repeat(name_max)),
        shirt_name: Some("S".repeat(shirt_max)),
        ..PlayerSection::default()
    };
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    one_section(PesVersion::Pes16, slot, section)
        .apply(PesVersion::Pes16, &mut target, &mut players)
        .expect("at capacity applies");
    let applied = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert_eq!(applied.name, "N".repeat(name_max));
    assert_eq!(applied.shirt_name, "S".repeat(shirt_max));

    for (name_over, shirt_over, leaf, cropped) in [
        (true, false, "name", "N".repeat(name_max)),
        (false, true, "shirt_name", "S".repeat(shirt_max)),
    ] {
        let section = PlayerSection {
            name: Some("N".repeat(name_max + usize::from(name_over))),
            shirt_name: Some("S".repeat(shirt_max + usize::from(shirt_over))),
            ..PlayerSection::default()
        };
        let mut target = team.clone();
        let mut players = file.players().to_vec();
        let notes = one_section(PesVersion::Pes16, slot, section)
            .apply(PesVersion::Pes16, &mut target, &mut players)
            .expect("one over crops");
        assert_eq!(
            notes,
            [ImportNote::TextCropped {
                path: format!("players.{:02}.{leaf}", slot + 1),
                cropped,
            }],
            "{leaf}"
        );
        let applied = players
            .iter()
            .find(|player| player.id == id)
            .expect("the player");
        if leaf == "name" {
            assert_eq!(applied.name, "N".repeat(name_max));
        } else {
            assert_eq!(applied.shirt_name, "S".repeat(shirt_max));
        }
    }
}

/// PES 16's shirt field is the one outlier the portable limit leaves
/// out: a shirt name past its 16 chars crops to 16 with a `TextCropped`
/// note, never a refusal (`spec/pes_savefile/operations.md` "Team TOML").
#[test]
fn a_pes16_shirt_name_past_the_field_crops_to_16_with_a_note() {
    let (file, _) = open(PesVersion::Pes16);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let text = "ABCDEFGHIJKLMNOPQRST"; // 20 chars over PES 16's 16-char field.

    let section = PlayerSection {
        shirt_name: Some(text.to_string()),
        ..PlayerSection::default()
    };
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    let notes = one_section(PesVersion::Pes16, slot, section)
        .apply(PesVersion::Pes16, &mut target, &mut players)
        .expect("a PES 16 shirt name crops, never refuses");
    assert_eq!(
        notes,
        [ImportNote::TextCropped {
            path: format!("players.{:02}.shirt_name", slot + 1),
            cropped: "ABCDEFGHIJKLMNOP".to_string(),
        }]
    );
    let applied = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert_eq!(applied.shirt_name, "ABCDEFGHIJKLMNOP");
}

/// A PES 21 document's 52-byte name, applied to the PES 17 save (46-byte
/// field), writes the 46-byte crop with one note — the cross-version case
/// the portable limits exist for.
#[test]
fn a_pes21_name_applied_to_pes17_writes_the_46_byte_crop() {
    let (file, _) = open(PesVersion::Pes17);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let section = PlayerSection {
        name: Some("N".repeat(52)),
        ..PlayerSection::default()
    };
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    let notes = one_section(PesVersion::Pes21, slot, section)
        .apply(PesVersion::Pes17, &mut target, &mut players)
        .expect("the longer name crops, never refuses");
    assert_eq!(
        notes,
        [ImportNote::TextCropped {
            path: format!("players.{:02}.name", slot + 1),
            cropped: "N".repeat(46),
        }]
    );
    let applied = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert_eq!(applied.name, "N".repeat(46));
}

/// A `shirt_name` of exactly the field's capacity applies; one more char
/// crops to the field with a `TextCropped` note — on every version, not
/// only PES 16 (`spec/pes_savefile/operations.md` "Team TOML").
#[test]
fn a_shirt_name_at_capacity_applies_and_one_more_crops() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let max = text_max(
        schema_for(PesVersion::Pes19).player.texts,
        PlayerText::ShirtName,
    );

    let section = PlayerSection {
        shirt_name: Some("a".repeat(max)),
        ..PlayerSection::default()
    };
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    one_section(PesVersion::Pes19, slot, section)
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("at capacity applies");
    let applied = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert_eq!(applied.shirt_name, "a".repeat(max));

    let section = PlayerSection {
        shirt_name: Some("a".repeat(max + 1)),
        ..PlayerSection::default()
    };
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    let notes = one_section(PesVersion::Pes19, slot, section)
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("one char over crops");
    assert_eq!(
        notes,
        [ImportNote::TextCropped {
            path: format!("players.{:02}.shirt_name", slot + 1),
            cropped: "a".repeat(max),
        }]
    );
    let applied = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player");
    assert_eq!(applied.shirt_name, "a".repeat(max));
}

/// The `NotEncodable` note names the label of the style the target
/// cannot store — not some other style's.
#[test]
fn an_unencodable_playing_style_notes_its_own_label() {
    // Roaming Flank is a PES 19+ style; 17/18 cannot store it.
    let (file, _) = open(PesVersion::Pes18);
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let mut section = PlayerSection::default();
    section.positions.playing_style = Some(PlayStyle::RoamingFlank);
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    let notes = one_section(PesVersion::Pes19, slot, section)
        .apply(PesVersion::Pes18, &mut target, &mut players)
        .expect("applies");
    assert_eq!(
        notes,
        vec![ImportNote::NotEncodable {
            path: format!("players.{:02}.positions.playing_style", slot + 1),
            label: "roaming_flank".to_string(),
        }]
    );
    let before = file.player(id).expect("the player").positions.playing_style;
    let none =
        playstyle::encode(PesVersion::Pes18, PlayStyle::None).expect("every list holds none");
    assert_ne!(before, none, "the fallback would be invisible");
    let stored = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player")
        .positions
        .playing_style;
    assert_eq!(stored, none, "the stored style falls back to none");
}

/// `from_team` carries every rostered slot's shirt number into
/// `players[NN].shirt_number`.
#[test]
fn from_team_carries_every_rostered_slots_shirt_number() {
    for version in FIXTURES {
        let (file, _) = open(version);
        let refs: Vec<&PlayerEntry> = file.players().iter().collect();
        for team in file
            .teams()
            .iter()
            .filter(|team| team.roster.iter().any(|slot| slot.player_id != 0))
        {
            let doc = TeamToml::from_team(version, team, &refs).expect("from_team");
            for (i, slot) in team.roster.iter().enumerate() {
                if slot.player_id == 0 {
                    continue;
                }
                let key = u8::try_from(i + 1).expect("a slot index");
                assert_eq!(
                    doc.players
                        .get(&key)
                        .and_then(|section| section.shirt_number),
                    Some(slot.number),
                    "{version:?} team {} slot {key}",
                    team.id
                );
            }
        }
    }
}

/// A name or shirt name past the portable limit emits a note on its own
/// line, in the file the dump writes (`spec/pes_savefile/operations.md`
/// "Team TOML", the portable text limits).
#[test]
fn a_name_or_shirt_name_past_the_portable_limits_carries_a_note() {
    let (mut file, _) = open(PesVersion::Pes21);
    let (team_id, slot, player_id) = {
        let (team, slot) = first_slot(&file);
        (team.id, slot, team.roster[slot].player_id)
    };
    let player = file.player_mut(player_id).expect("the player");
    player.name = "N".repeat(59);
    player.shirt_name = "S".repeat(19);
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let doc = TeamToml::from_team(
        PesVersion::Pes21,
        file.team(team_id).expect("the team"),
        &refs,
    )
    .expect("from_team");
    let text = doc.to_toml().expect("to_toml");
    let block = text
        .split_once(&format!("\n[players.{:02}]", slot + 1))
        .and_then(|(_, rest)| rest.split_once("\n["))
        .map(|(block, _)| block)
        .expect("the player's block");
    let name_line = block
        .lines()
        .find(|line| line.starts_with("name ="))
        .expect("the name line");
    assert!(
        name_line.contains("# name past 46 bytes: cut on PES 15 to 19"),
        "{name_line}"
    );
    let shirt_line = block
        .lines()
        .find(|line| line.starts_with("shirt_name ="))
        .expect("the shirt_name line");
    assert!(
        shirt_line
            .contains("# shirt name past 18 letters: cut on PES 15 to 19 (on PES 16, past 16)"),
        "{shirt_line}"
    );
    // A text inside the limits gets no note.
    let line = text
        .lines()
        .find(|line| line.starts_with("name =") && !line.contains("past 46"))
        .expect("an unnoted name line");
    assert!(line.contains("name = "), "{line}");
    // Exactly the limit gets none either (46 bytes of name, 18 letters of
    // shirt): a `>=` would stamp a "cut" note nothing makes.
    for (which, text) in [
        (PlayerText::Name, "n".repeat(46)),
        (PlayerText::ShirtName, "s".repeat(18)),
    ] {
        assert!(
            portable_note(which, Some(&text)).is_empty(),
            "{which:?} at the limit noted: {:?}",
            portable_note(which, Some(&text))
        );
    }
}

/// A key the document's version lacks emits the commented neutral line,
/// comment included.
#[test]
fn a_key_the_version_lacks_emits_its_commented_neutral_line() {
    // star_rating is PES 19+: on a PES 18 document it is `# star_rating = 0`.
    let (file, _) = open(PesVersion::Pes18);
    let (team, _) = first_slot(&file);
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes18, team, &refs).expect("from_team");
    let text = doc.to_toml().expect("to_toml");
    let line = text
        .lines()
        .find(|line| line.contains("star_rating ="))
        .expect("a star_rating line, commented or not");
    assert!(line.starts_with("# star_rating = 0"), "{line}");
    assert!(line.contains("# 0 to 7 (PES 19 and later)"), "{line}");
}

/// The star rating and playing attitude export under
/// `[players.NN.appearance.presentation]` alone, as `star_rating` and
/// `playing_attitude`, never under `stats`, and read back from there.
#[test]
fn the_presentation_keys_export_under_appearance_and_read_back() {
    use crate::settings_toml::{SettingKey, get_appearance};

    let (file, _) = open(PesVersion::Pes21);
    let (team, _) = first_slot(&file);
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes21, team, &refs).expect("from_team");
    let section = &doc.players[&1];
    let source = file
        .player(team.roster[0].player_id)
        .expect("the rostered player");
    assert_eq!(
        get_appearance(&section.appearance, SettingKey::Star),
        source.stats.star,
        "the player's star is the section's presentation key"
    );
    assert_eq!(
        get_appearance(&section.appearance, SettingKey::PlayingAttitude),
        source.stats.playing_attitude
    );
    let text = doc.to_toml().expect("to_toml");
    let table = |name: &str| {
        text.split_once(&format!("[players.01.{name}]"))
            .and_then(|(_, rest)| rest.split_once("\n["))
            .map(|(block, _)| block)
            .unwrap_or_else(|| panic!("a [players.01.{name}] table in:\n{text}"))
    };
    let stats = table("stats");
    assert!(
        !stats.contains("star") && !stats.contains("playing_attitude"),
        "no star or playing_attitude line under stats: {stats}"
    );
    let presentation = table("appearance.presentation");
    let star = source.stats.star.expect("PES 21 stores the star");
    assert!(
        presentation.contains(&format!("\nstar_rating = {star} "))
            && presentation.contains("playing_attitude = "),
        "the presentation table holds both keys: {presentation}"
    );
    let read = TeamToml::parse(&text).expect("the written file parses");
    assert_eq!(
        get_appearance(&read.players[&1].appearance, SettingKey::Star),
        Some(star),
        "star_rating reads back into the star"
    );
}

/// Stored-ranges mode is bounded by the field's widest bit width: neck
/// length's 4 bits refuse 20 (stored 27), and the refusal names the
/// written number and the width in the file's units — the signed key's
/// stored 0 to 15 less its 7.
#[test]
fn a_stored_value_past_the_fields_widest_width_is_out_of_range() {
    use crate::settings_toml::SettingsError;

    let err = TeamToml::parse("[players.01.appearance.physique]\nneck_length = 20\n")
        .expect_err("out of range");
    assert!(
        matches!(
            err,
            TeamTomlError::Settings(SettingsError::OutOfRange {
                value: 20,
                ref range,
                ..
            }) if range == "-7 to 8"
        ),
        "{err:?}"
    );
}

/// Stored-ranges mode bounds a 1-based and a plus-one key by the stored
/// width too, where `ingame_face.toml` keeps the editor ranges. A refusal
/// names the number the file wrote and the width in the file's units.
/// PES 15's hair variation is 1 to 82 in the editor and 8 bits stored:
/// 256 (stored 255) is accepted, 257 refused "1 to 256". Wave level is
/// -1 to 6 in the editor, stored plus one in 3 bits: 7 is refused
/// "-1 to 6", which the width and the editor range spell alike here.
#[test]
fn a_one_based_or_plus_one_key_is_bounded_by_its_stored_width() {
    use crate::settings_toml::{IngameFaceSettings, SettingKey, SettingsError, get_appearance};

    let stored = |text: &str, key: SettingKey| {
        let doc = TeamToml::parse(&format!("[players.01.appearance.hair]\n{text}\n"))
            .unwrap_or_else(|e| panic!("{text}: {e}"));
        get_appearance(&doc.players[&1].appearance, key)
    };
    assert_eq!(
        stored("pes15_variation = 83", SettingKey::Pes15HairVariation),
        Some(82)
    );
    assert_eq!(
        stored("pes15_variation = 256", SettingKey::Pes15HairVariation),
        Some(255)
    );
    assert_eq!(stored("wave_level = 6", SettingKey::HairWaveLevel), Some(7));
    for (text, key, value, range) in [
        (
            "wave_level = 7",
            "players.01.appearance.hair.wave_level",
            7,
            "-1 to 6",
        ),
        (
            "pes15_variation = 257",
            "players.01.appearance.hair.pes15_variation",
            257,
            "1 to 256",
        ),
    ] {
        let err =
            TeamToml::parse(&format!("[players.01.appearance.hair]\n{text}\n")).expect_err(text);
        assert!(
            matches!(
                err,
                TeamTomlError::Settings(SettingsError::OutOfRange {
                    key: ref got_key,
                    value: got_value,
                    range: ref got_range,
                }) if got_key == key && got_value == value && got_range == range
            ),
            "{text}: {err:?}"
        );
    }

    for (text, range) in [
        ("pes15_variation = 83", "1 to 82"),
        ("wave_level = 7", "-1 to 6"),
    ] {
        let err = IngameFaceSettings::parse(&format!("[hair]\n{text}\n")).expect_err(text);
        assert!(
            matches!(err, SettingsError::OutOfRange { range: ref r, .. } if r == range),
            "{text}: {err:?}"
        );
    }
}

/// A wrist tape colour the game's editor never offers still fits the
/// field's 3-bit stored width: an import keeps it, where `settings.toml`'s
/// editor range would refuse it.
#[test]
fn a_wrist_tape_colour_past_the_editor_range_imports_as_stored() {
    use crate::settings_toml::{SettingKey, get_appearance};

    let doc = TeamToml::parse("[players.01.appearance.strip]\nwrist_tape_color_left = 5\n")
        .expect("5 fits the 3-bit field");
    assert_eq!(
        get_appearance(&doc.players[&1].appearance, SettingKey::WristTapeColorLeft),
        Some(5)
    );

    let (file, _) = open(PesVersion::Pes19);
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.first().is_some_and(|slot| slot.player_id != 0))
        .expect("a team with slot 01 rostered");
    let id = team.roster[0].player_id;
    let mut players = file.players().to_vec();
    let mut target = team.clone();
    doc.apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("the stored value imports");
    let written = players
        .iter()
        .find(|player| player.id == id)
        .expect("the player")
        .appearance
        .wrist_tape_color_left;
    assert_eq!(written, 5);
}

/// A stored value a `Kind::Labels` list does not name emits as the
/// integer and reparses to the same document.
#[test]
fn a_width_valid_stored_label_without_a_label_round_trips_as_an_integer() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, _) = first_slot(&file);
    // sleeves: labels 0..=2, a 2-bit stored field — 3 fits the width.
    let mut players: Vec<PlayerEntry> = file.players().to_vec();
    let id = team
        .roster
        .iter()
        .find(|slot| slot.player_id != 0)
        .expect("a rostered slot")
        .player_id;
    players
        .iter_mut()
        .find(|player| player.id == id)
        .expect("the player")
        .appearance
        .sleeves = 3;
    let refs: Vec<&PlayerEntry> = players.iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes19, team, &refs).expect("from_team");
    let text = doc.to_toml().expect("to_toml");
    assert!(
        text.lines().any(|line| line.starts_with("sleeves = 3")),
        "the stored integer emits, not a panic:\n{}",
        text.lines()
            .find(|line| line.contains("sleeves"))
            .unwrap_or("(no sleeves line)")
    );
    let parsed = TeamToml::parse(&text).expect("reparses");
    assert_eq!(parsed, doc);
}

/// A stored iris past the eleven names emits as the integer and reparses
/// to the same document, as the sleeves case above; one inside them emits
/// its name.
#[test]
fn a_stored_iris_past_the_names_emits_as_the_integer() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, _) = first_slot(&file);
    // iris_color: names 0..=10, a 4-bit stored field — 12 fits the width.
    let slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let id = team.roster[slot].player_id;
    // The edited player's own tables: a teammate's iris line must not
    // stand in for the edited one.
    let own = format!("[players.{:02}.", slot + 1);
    for (stored, emitted) in [(12u8, "iris_color = 12"), (4, "iris_color = \"navy_blue\"")] {
        let mut players: Vec<PlayerEntry> = file.players().to_vec();
        players
            .iter_mut()
            .find(|player| player.id == id)
            .expect("the player")
            .appearance
            .ingame_face
            .set(IngameFaceField::IrisColor, stored)
            .expect("inside the 4-bit field");
        let refs: Vec<&PlayerEntry> = players.iter().collect();
        let doc = TeamToml::from_team(PesVersion::Pes19, team, &refs).expect("from_team");
        let text = doc.to_toml().expect("to_toml");
        let line = text
            .lines()
            .skip_while(|line| !line.starts_with(&own))
            .take_while(|line| !line.starts_with("[players.") || line.starts_with(&own))
            .find(|line| line.starts_with("iris_color"));
        assert!(
            line.is_some_and(|line| line.starts_with(emitted)),
            "{emitted} emits in {own}: {line:?}"
        );
        let parsed = TeamToml::parse(&text).expect("reparses");
        assert_eq!(parsed, doc);
    }
}

/// An integer inside a named key's list, the form every Team TOML held
/// before the names, imports as that stored value.
#[test]
fn an_integer_inside_a_named_keys_list_imports_as_stored() {
    use crate::settings_toml::{SettingKey, get_appearance};

    let doc = TeamToml::parse(
        "[players.01.appearance]\niris_color = 7\n\
         [players.01.appearance.strip]\nspectacles = 2\n",
    )
    .expect("integers inside the lists parse");
    let appearance = &doc.players[&1].appearance;
    assert_eq!(get_appearance(appearance, SettingKey::IrisColor), Some(7));
    assert_eq!(get_appearance(appearance, SettingKey::Spectacles), Some(2));
}

/// The stored ranges that take an integer for a named key still take a
/// name exactly: the screen's words and a name with another case are
/// `UnknownLabel`, as in the export files.
#[test]
fn a_named_keys_screen_words_and_another_case_are_no_name() {
    use crate::settings_toml::SettingsError;

    for (text, key, label) in [
        (
            "[players.01.appearance]\niris_color = \"Dark brown\"\n",
            "players.01.appearance.iris_color",
            "Dark brown",
        ),
        (
            "[players.01.appearance]\niris_color = \"Dark_brown\"\n",
            "players.01.appearance.iris_color",
            "Dark_brown",
        ),
        (
            "[players.01.appearance.strip]\nspectacles = \"Rectangle half frame\"\n",
            "players.01.appearance.strip.spectacles",
            "Rectangle half frame",
        ),
    ] {
        match TeamToml::parse(text) {
            Err(TeamTomlError::Settings(SettingsError::UnknownLabel {
                key: got,
                label: got_label,
                ..
            })) => assert_eq!((got.as_str(), got_label.as_str()), (key, label), "{text:?}"),
            other => panic!("{text:?}: expected UnknownLabel, got {other:?}"),
        }
    }
}

/// A shirt number wider than the target's roster field is written as the
/// field's last value, with a note, from a document of the target's own
/// version too. PES 18's field is 8 bits; PES 19's is 16. Two players'
/// numbers that end alike are two notes, each naming its own slot.
#[test]
fn a_number_past_the_target_fields_width_is_capped() {
    /// The numbers written and stored, from slot 01 on.
    type Numbers = &'static [(u16, u16)];
    let cases: [(PesVersion, u8, Numbers); 5] = [
        (PesVersion::Pes18, 19, &[(999, 255)]),
        (PesVersion::Pes18, 18, &[(999, 255)]),
        (PesVersion::Pes18, 19, &[(255, 255)]),
        (PesVersion::Pes19, 19, &[(999, 999)]),
        (PesVersion::Pes18, 19, &[(256, 255), (450, 255)]),
    ];
    for (to, from, numbers) in cases {
        let case = format!("{numbers:?} from PES {from} into {to:?}");
        let (file, _) = open(to);
        let (team, first) = first_slot(&file);
        assert_eq!(first, 0, "premise: slot 01 is rostered");
        let mut text = format!("pes_version = {from}\n");
        let mut expected = Vec::new();
        for (slot, &(number, stored)) in numbers.iter().enumerate() {
            let held = &team.roster[slot];
            assert_ne!(held.player_id, 0, "{case}, premise: a filled slot");
            assert_ne!(held.number, stored, "{case}, premise: the number changes");
            let key = format!("players.{:02}", slot + 1);
            text.push_str(&format!("\n[{key}]\nshirt_number = {number}\n"));
            if number != stored {
                expected.push(ImportNote::Capped {
                    path: format!("{key}.shirt_number"),
                    from: number.to_string(),
                    to: stored.to_string(),
                });
            }
        }
        let doc = TeamToml::parse(&text).expect("parses");
        let mut team = team.clone();
        let mut players = file.players().to_vec();
        let notes = doc
            .apply(to, &mut team, &mut players)
            .expect("a number too high is no refusal");
        assert_eq!(notes, expected, "{case}");
        for (slot, &(_, stored)) in team.roster.iter().zip(numbers) {
            assert_eq!(slot.number, stored, "{case}");
        }
    }
}

/// Hostile integers reach the stored-width check through checked math:
/// the shifts of Signed and OneBased keys do not overflow-panic, and the
/// refusal names the written integer and the range in the file's units.
#[test]
fn extreme_integers_are_out_of_range_not_a_panic() {
    use crate::settings_toml::SettingsError;

    for (table, key, value, range) in [
        ("physique", "neck_length", i64::MAX, "-7 to 8"),
        ("motion", "hunching_dribbling", i64::MIN, "1 to 8"),
    ] {
        let doc = format!("[players.01.appearance.{table}]\n{key} = {value}\n");
        let err = TeamToml::parse(&doc).expect_err("out of range");
        assert!(
            matches!(
                err,
                TeamTomlError::Settings(SettingsError::OutOfRange {
                    value: got_value,
                    range: ref got_range,
                    ..
                }) if got_value == value && got_range == range
            ),
            "{key} = {value}: {err:?}"
        );
    }
}

/// The own-id convention compares with checked math: a team id near
/// `u32::MAX` cannot be `id * 100 + slot`, so it compares false and the
/// document's value lands, rather than panicking in debug builds.
#[test]
fn a_maximal_team_id_does_not_overflow_the_own_id_check() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let mut players = file.players().to_vec();
    let mut target = team.clone();
    let doc = TeamToml::parse(&format!(
        "pes_version = 19\n\n[team]\nid = 4294967295\n\n[players.{:02}]\nbase_copy_id = 7\n",
        slot + 1
    ))
    .expect("parses");
    doc.apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("applies");
    let id = team.roster[slot].player_id;
    let player = players.iter().find(|p| p.id == id).expect("rostered");
    assert_eq!(player.appearance.base_copy_id, 7);
}

/// A stored value the target version's field cannot hold is refused at
/// apply — `write_player` would reject it afterwards, breaking the
/// all-or-nothing contract. `free_kick` is stored 4 bits on 15-19 and
/// 5 bits on 20/21, so `free_kick = 17` (stored 16) is a real width
/// difference between versions.
#[test]
fn a_value_past_the_target_fields_width_is_refused() {
    let (file19, _) = open(PesVersion::Pes19);
    let (team19, slot) = first_slot(&file19);
    let doc = TeamToml::parse(&format!(
        "pes_version = 19\n\n[players.{:02}.appearance.motion]\nfree_kick = 17\n",
        slot + 1
    ))
    .expect("parses");

    let mut players19 = file19.players().to_vec();
    let mut target19 = team19.clone();
    let err = doc
        .apply(PesVersion::Pes19, &mut target19, &mut players19)
        .expect_err("16 does not fit a 4-bit field");
    assert!(
        matches!(
            err,
            TeamTomlError::OutOfRange {
                ref key,
                value: 17,
                ref range,
            } if key.ends_with(".appearance.motion.free_kick") && range == "1 to 16"
        ),
        "{err:?}"
    );
    assert_eq!(&target19, team19, "the team changed");
    assert_eq!(players19, file19.players(), "a player changed");

    let (file21, _) = open(PesVersion::Pes21);
    let (team21, slot21) = first_slot(&file21);
    let doc21 = TeamToml::parse(&format!(
        "pes_version = 21\n\n[players.{:02}.appearance.motion]\nfree_kick = 17\n",
        slot21 + 1
    ))
    .expect("parses");
    let mut players21 = file21.players().to_vec();
    let mut target21 = team21.clone();
    doc21
        .apply(PesVersion::Pes21, &mut target21, &mut players21)
        .expect("PES 21's 5-bit field holds it");
}

/// The boundary, not just a miss: `boots_id`'s 14-bit field takes 16383
/// and refuses 16384.
#[test]
fn a_value_at_the_width_boundary_applies_and_one_over_is_refused() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let doc = |value| {
        TeamToml::parse(&format!(
            "pes_version = 19\n\n[players.{:02}]\nboots_id = {value}\n",
            slot + 1
        ))
        .expect("parses")
    };

    let mut players = file.players().to_vec();
    let mut target = team.clone();
    doc(16383)
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("16383 fits 14 bits");

    let mut players = file.players().to_vec();
    let mut target = team.clone();
    let err = doc(16384)
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect_err("16384 does not fit 14 bits");
    assert!(
        matches!(
            err,
            TeamTomlError::OutOfRange {
                ref key,
                value: 16384,
                ref range,
            } if key.ends_with(".boots_id") && range == "0 to 16383"
        ),
        "{err:?}"
    );
    assert_eq!(&target, team);
    assert_eq!(players, file.players());
}

/// The same check on a caller-built document (no parse): an appearance
/// value wider than its field — `sleeves` is 2 bits — is refused.
#[test]
fn a_caller_built_appearance_value_past_the_field_width_is_refused() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let mut section = PlayerSection::default();
    section.appearance.strip.sleeves = Some(5);
    let mut doc = TeamToml::default();
    doc.players
        .insert(u8::try_from(slot + 1).expect("a slot"), section);

    let mut players = file.players().to_vec();
    let mut target = team.clone();
    let err = doc
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect_err("5 does not fit a 2-bit field");
    assert!(
        matches!(
            err,
            TeamTomlError::OutOfRange {
                ref key,
                value: 5,
                ref range,
            } if key.ends_with(".appearance.strip.sleeves") && range == "0 to 3"
        ),
        "{err:?}"
    );
    assert_eq!(&target, team);
    assert_eq!(players, file.players());
}

/// A char above U+00FF cannot encode into the single-byte fields:
/// `shirt_name = "Ā"` is refused at apply with nothing written, and a
/// caller-built document with a NUL in `name` is refused the same way.
#[test]
fn unencodable_text_is_refused_at_apply() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let key = u8::try_from(slot + 1).expect("a slot");

    assert_eq!(
        team.tactics.switch_presets,
        Some(true),
        "premise: the switch applies"
    );
    assert_two_players(&file, team, slot);
    let doc = TeamToml::parse(&format!(
        "pes_version = 19\n\n[tactics]\nswitch_preset_tactics = false\n\n\
         [players.{key:02}]\nname = \"FIRST\"\n\n[players.{:02}]\nshirt_name = \"Ā\"\n",
        key + 1
    ))
    .expect("parses");
    let mut players = file.players().to_vec();
    let mut target = team.clone();
    let err = doc
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect_err("Ā is above U+00FF");
    assert!(
        matches!(err, TeamTomlError::WrongType { ref key, .. } if key.ends_with(".shirt_name")),
        "{err:?}"
    );
    assert_eq!(&target, team);
    assert_eq!(players, file.players());

    let named = |name: &str| PlayerSection {
        name: Some(name.to_string()),
        ..PlayerSection::default()
    };
    let mut doc = TeamToml::default();
    doc.players.insert(key, named("FIRST"));
    doc.players.insert(key + 1, named("A\0B"));
    let mut players = file.players().to_vec();
    let mut target = team.clone();
    let err = doc
        .apply(PesVersion::Pes19, &mut target, &mut players)
        .expect_err("a NUL is refused");
    assert!(
        matches!(err, TeamTomlError::WrongType { ref key, .. } if key.ends_with(".name")),
        "{err:?}"
    );
    assert_eq!(&target, team);
    assert_eq!(players, file.players());
}

/// `é` and `ÿ` (U+00FF, the last single-byte char) are one byte each in
/// the single-byte encoding: they apply and survive a
/// `write_player`/`read_player` round trip on the PES 19 fixture.
#[test]
fn a_latin1_shirt_name_round_trips_through_the_codec() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let doc = TeamToml::parse(&format!(
        "pes_version = 19\n\n[players.{:02}]\nshirt_name = \"éÿ\"\n",
        slot + 1
    ))
    .expect("parses");
    let mut players = file.players().to_vec();
    let mut target = team.clone();
    doc.apply(PesVersion::Pes19, &mut target, &mut players)
        .expect("applies");

    let id = team.roster[slot].player_id;
    let player = players.iter().find(|p| p.id == id).expect("rostered");
    assert_eq!(player.shirt_name, "éÿ");
    let schema = schema_for(PesVersion::Pes19);
    let mut record = vec![0u8; schema.player.size];
    crate::codec::write_player(player, &mut record, schema.player).expect("write_player");
    let back = crate::codec::read_player(&record, schema.player).expect("read_player");
    assert_eq!(back.shirt_name, "éÿ");
}

/// An export carries the run as keys, `[appearance.hair]` included, the
/// text holds no `ingame_face` or `[appearance.unknown]`, and the
/// document applied back onto the save it came from leaves every player
/// identical — the claim
/// `every_fixture_player_round_trips_through_the_document` makes on
/// every fixture, witnessed here on one.
#[test]
fn an_exported_player_carries_his_hair_and_the_document_imports_identical() {
    let (file, _) = open(PesVersion::Pes21);
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let (team, slot) = first_slot(&file);
    let id = team.roster[slot].player_id;
    let player = file.player(id).expect("rostered");
    let doc = TeamToml::from_team(PesVersion::Pes21, team, &refs).expect("from_team");
    let key = u8::try_from(slot + 1).expect("a slot index");
    let face = &player.appearance.ingame_face;
    let hair = &doc.players[&key].appearance.hair;
    assert_eq!(
        hair.style,
        Some(face.get(IngameFaceField::HairStyle).expect("reads"))
    );
    assert_eq!(
        hair.color_red,
        Some(face.get(IngameFaceField::HairColorRed).expect("reads"))
    );
    assert_eq!(hair.pes15_length, None, "PES 15's keys are not PES 21's");
    let text = doc.to_toml().expect("to_toml");
    assert!(text.contains(&format!("[players.{key:02}.appearance.hair]")));
    assert!(
        !text.contains("ingame_face") && !text.contains("unknown"),
        "the retired keys are out of the text"
    );
    let parsed = TeamToml::parse(&text).expect("the emitted text reparses");
    assert_eq!(parsed, doc);
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    parsed
        .apply(PesVersion::Pes21, &mut target_team, &mut players)
        .expect("applies");
    assert_eq!(&target_team, team);
    assert_eq!(players, file.players(), "every player identical");
}

/// `stripped` is no key: an export writes none, not even as a comment, and
/// a player block holding one is refused as any stranger is.
#[test]
fn stripped_is_an_unknown_player_key() {
    let (file, _) = open(PesVersion::Pes21);
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let (team, slot) = first_slot(&file);
    let text = TeamToml::from_team(PesVersion::Pes21, team, &refs)
        .expect("from_team")
        .to_toml()
        .expect("to_toml");
    let header = format!("[players.{:02}]", slot + 1);
    assert!(text.contains(&header), "a player block is written");
    assert!(!text.contains("stripped"), "{text}");

    let err = TeamToml::parse("[players.01]\nstripped = false\n").expect_err("a retired key");
    assert!(
        matches!(
            err,
            TeamTomlError::UnknownKey { ref key } if key == "players.01.stripped"
        ),
        "{err:?}"
    );
}

/// A document of `[team] id`, one name and one physique key writes the
/// name, the edited-player flag a changed name sets, and the physique key
/// onto slot 3's player — every other field of his, appearance fields
/// included, and every other player and team, is unchanged.
#[test]
fn a_minimal_document_writes_only_its_keys() {
    let (file, _) = open(PesVersion::Pes21);
    let team = file
        .teams()
        .iter()
        .find(|team| team.roster.len() >= 3 && team.roster[2].player_id != 0)
        .expect("a team whose slot 3 is rostered");
    let id = team.roster[2].player_id;
    let player = file.player(id).expect("the player");
    assert!(
        !player.edit_flags.player,
        "the premise: his edited-player flag starts clear"
    );
    assert_ne!(
        player.name, "PATCH",
        "the premise: his name is not already the written one"
    );
    assert_ne!(
        player.appearance.neck_length, 9,
        "the premise: his neck_length is not already the written one"
    );
    let doc = TeamToml::parse(&format!(
        "[team]\nid = {}\n\n[players.03]\nname = \"PATCH\"\n\n[players.03.appearance.physique]\nneck_length = 2\n",
        team.id
    ))
    .expect("parses");
    let mut target = team.clone();
    let mut players = file.players().to_vec();
    let notes = doc
        .apply(PesVersion::Pes21, &mut target, &mut players)
        .expect("applies");
    assert!(notes.is_empty(), "{notes:?}");
    let mut expected: Vec<PlayerEntry> = file.players().to_vec();
    {
        let patched = expected
            .iter_mut()
            .find(|p| p.id == id)
            .expect("the player");
        patched.name = "PATCH".to_string();
        patched.edit_flags.player = true;
        // `neck_length = 2` is the TOML number: stored + 7.
        patched.appearance.neck_length = 9;
    }
    assert_eq!(players, expected, "only slot 3's keys changed");
    assert_eq!(&target, team, "no team field was written");
}

/// Every value `document` writes, by its dotted key, as its text spells it.
fn written_values(document: &TeamToml) -> BTreeMap<String, String> {
    fn walk(path: &str, item: &toml_edit::Item, values: &mut BTreeMap<String, String>) {
        if let Some(table) = item.as_table_like() {
            for (key, item) in table.iter() {
                let path = if path.is_empty() {
                    key.to_owned()
                } else {
                    format!("{path}.{key}")
                };
                walk(&path, item, values);
            }
        } else if let Some(value) = item.as_value() {
            let text = value.clone().decorated("", "").to_string();
            values.insert(path.to_owned(), text);
        }
    }
    let text = document.to_toml().expect("to_toml");
    let parsed: toml_edit::DocumentMut = text.parse().expect("its own text parses");
    let mut values = BTreeMap::new();
    walk("", parsed.as_item(), &mut values);
    values
}

/// A team taken to another version keeps every value that version stores: its own, its
/// tactics' and its players'. The values are read back by the export, never by the import
/// under test, and onto a blank team with other players, so that a value left out shows.
/// A value the target cannot store has its note, but for an edit flag that marks nothing, and
/// no other value has one.
#[test]
fn a_team_taken_to_another_version_keeps_every_value_it_stores() {
    // A name brought in marks its team or player as edited, so that the game shows it, and
    // the document's version is its own.
    let changes_by_itself = |key: &str| {
        key == "pes_version" || key == "team.edit_flags.name" || key.ends_with(".edit_flags.player")
    };
    let versions = [PesVersion::Pes17, PesVersion::Pes19, PesVersion::Pes21];
    let files = versions.map(|version| open(version).0);
    let mut lost = Vec::new();
    let pes21_to_17 = [
        "players.NN.appearance.motion.dribbling",
        "players.NN.appearance.presentation.playing_attitude",
        "players.NN.appearance.presentation.star_rating",
        "players.NN.positions.stronger_hand",
        "players.NN.stats.aggression",
        "players.NN.stats.tight_possession",
        "tactics.switch_preset_tactics",
    ];
    for (source, target, not_stored) in [
        (2, 0, &pes21_to_17[..]),
        (0, 1, &["team.kit_slots"]),
        (1, 2, &[]),
    ] {
        let (from, to) = (versions[source], versions[target]);
        let (source_file, target_file) = (&files[source], &files[target]);
        let mut source_team = source_file
            .team(701)
            .expect("team 701 is in every fixture")
            .clone();
        // The fixtures' team has these as an empty one does, so losing them would not show.
        source_team.rivals = [702, RIVAL_OFF, 714];
        source_team.banners[1].text = "PURE LOVE".to_owned();
        source_team.tactics.auto_lineup = Some(true);
        let refs: Vec<&PlayerEntry> = source_file.players().iter().collect();
        let document = TeamToml::from_team(from, &source_team, &refs).expect("from_team");

        let mut team = TeamEntry {
            id: source_team.id,
            roster: source_team.roster.clone(),
            ..TeamEntry::default()
        };
        // Every shirt number moved off the source's, so that one left unwritten shows.
        for slot in &mut team.roster {
            slot.number = if slot.number == 1 { 2 } else { 1 };
        }
        let mut players = foreign_players(target_file, &team);
        // A skill the document's version lacks stays as the target player has it.
        for player in &mut players {
            player.skills = Default::default();
        }
        let notes = document
            .apply(to, &mut team, &mut players)
            .expect("a foreign apply is notes, not errors");
        let refs: Vec<&PlayerEntry> = players.iter().collect();
        let after = written_values(&TeamToml::from_team(to, &team, &refs).expect("from_team"));

        let noted_paths: Vec<&str> = notes
            .iter()
            .filter_map(|note| match note {
                ImportNote::NotInThisVersion { path }
                | ImportNote::NotEncodable { path, .. }
                | ImportNote::Capped { path, .. }
                | ImportNote::TextCropped { path, .. } => Some(path.as_str()),
                ImportNote::EmptySlot { .. } => None,
            })
            .collect();
        let noted_keys: BTreeSet<String> = noted_paths
            .iter()
            .map(|path| {
                let of_a_player = path
                    .strip_prefix("players.")
                    .and_then(|p| p.split_once('.'));
                of_a_player.map_or(path.to_string(), |(_, key)| format!("players.NN.{key}"))
            })
            .collect();
        assert_eq!(
            Vec::from_iter(&noted_keys),
            not_stored,
            "{from:?} to {to:?}"
        );
        for (key, value) in written_values(&document) {
            let kept = after.get(&key);
            // A note on one skill of a list names it after the list's key.
            let noted = noted_paths
                .iter()
                .any(|path| *path == key || path.starts_with(&format!("{key}.")));
            let clear_flag = key.contains(".edit_flags.") && value == "false" && kept.is_none();
            if kept != Some(&value) && !noted && !clear_flag && !changes_by_itself(&key) {
                lost.push(format!(
                    "{from:?} to {to:?}, {key}: {value} became {kept:?}"
                ));
            }
        }
    }
    assert_eq!(lost, Vec::<String>::new());
}

/// A PES 21 document on a PES 18 target converts — a face type over the
/// older cap is written 0 with a `Capped` note, a key the older version
/// lacks is a `NotInThisVersion` note, and a shared field applies as
/// stored. PES 18's facial-hair cap is the field's bits (31, an unmeasured
/// column), so a document value past it is made by hand.
#[test]
fn a_pes21_document_on_a_pes18_target_converts() {
    let (file21, _) = open(PesVersion::Pes21);
    let (file18, _) = open(PesVersion::Pes18);
    let team21 = file21.team(701).expect("team 701 is in both fixtures");
    let team18 = file18.team(701).expect("team 701 is in both fixtures");
    let refs: Vec<&PlayerEntry> = file21.players().iter().collect();
    let mut doc = TeamToml::from_team(PesVersion::Pes21, team21, &refs).expect("from_team");
    let cap18 =
        face_type_cap(PesVersion::Pes18, IngameFaceField::FacialHairType).expect("a PES 18 cap");
    let over = cap18 + 1;
    let first = doc.players.values_mut().next().expect("a player");
    first.appearance.face.facial_hair_type = Some(over);
    // A celebration past PES 18's shown top (127) and a free kick past its
    // 4-bit field: both write at the target's top, each with its note. The
    // free kick's 21 is past even PES 21's editor (1 to 20) but inside its
    // 5-bit field, so its note shows it only through the stored ranges.
    first.appearance.motion.goal_celebration_1 = Some(162);
    first.appearance.motion.free_kick = Some(20);
    let mut target_team = team18.clone();
    let mut targets: Vec<PlayerEntry> = file18.players().to_vec();
    let notes = doc
        .apply(PesVersion::Pes18, &mut target_team, &mut targets)
        .expect("a foreign apply is notes, not errors");
    assert!(
        notes.iter().any(|note| matches!(
            note,
            ImportNote::Capped { path, from, to }
                if path.ends_with(".appearance.face.facial_hair_type")
                    && *from == over.to_string()
                    && *to == "0"
        )),
        "a Capped note for facial_hair_type, reset to 0: {notes:?}"
    );
    for (suffix, from, to) in [
        (".appearance.motion.goal_celebration_1", "162", "127"),
        (".appearance.motion.free_kick", "21", "16"),
    ] {
        assert!(
            notes.iter().any(|note| matches!(
                note,
                ImportNote::Capped { path, from: f, to: t }
                    if path.ends_with(suffix) && *f == from && *t == to
            )),
            "a Capped note for {suffix}, {from} to {to} as the document shows them: {notes:?}"
        );
    }
    assert!(
        notes.iter().any(|note| matches!(
            note,
            ImportNote::NotInThisVersion { path }
                if path.ends_with(".appearance.motion.dribbling")
        )),
        "a 20/21-only key is a note: {notes:?}"
    );
    let first_slot = team18
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let target = targets
        .iter()
        .find(|player| player.id == team18.roster[first_slot].player_id)
        .expect("the player");
    assert_eq!(
        target
            .appearance
            .ingame_face
            .get(IngameFaceField::FacialHairType)
            .expect("a stored type"),
        0,
        "the over-cap face type is written 0"
    );
    assert_eq!(
        target.motion.goal_celebration_1, 127,
        "the over-top celebration is written at PES 18's top"
    );
    assert_eq!(
        target.motion.free_kick, 15,
        "the over-wide free kick is written at PES 18's top"
    );
    let source = file21
        .player(team18.roster[first_slot].player_id)
        .expect("the source player");
    // The carry witness is `playable` (his only field that differs
    // between the fixtures: `[0; 13]` on 21 against a CF rating on 18);
    // the stats are identical for him, which is why it is not `finishing`.
    let before_playable = file18
        .player(team18.roster[first_slot].player_id)
        .expect("the target player")
        .positions
        .playable;
    assert_ne!(
        before_playable, source.positions.playable,
        "his playable ratings differ, or the carry is invisible"
    );
    assert_eq!(
        target.positions.playable, source.positions.playable,
        "a field both versions hold carries its value"
    );
    // And nobody outside the roster was touched: every other player of
    // the PES 18 save is his before.
    let rostered: Vec<u32> = team18.roster.iter().map(|slot| slot.player_id).collect();
    for player in targets.iter().filter(|p| !rostered.contains(&p.id)) {
        assert_eq!(
            player,
            file18.player(player.id).expect("in the save"),
            "player {} outside the roster",
            player.id
        );
    }
}

/// A foreign motion stored at the target's top is not over it: the value
/// writes as stored and no `Capped` note names the key. 127 and 15 are
/// PES 18's tops in `motion_top`'s stored units (a celebration is stored
/// as shown, a 1-based key one below what the editor shows).
#[test]
fn a_foreign_motion_at_the_targets_top_converts_with_no_note() {
    let (file21, _) = open(PesVersion::Pes21);
    let (file18, _) = open(PesVersion::Pes18);
    let team21 = file21.team(701).expect("team 701 is in both fixtures");
    let team18 = file18.team(701).expect("team 701 is in both fixtures");
    let refs: Vec<&PlayerEntry> = file21.players().iter().collect();
    let mut doc = TeamToml::from_team(PesVersion::Pes21, team21, &refs).expect("from_team");
    let first = doc.players.values_mut().next().expect("a player");
    first.appearance.motion.goal_celebration_1 = Some(127);
    first.appearance.motion.free_kick = Some(15);
    let mut target_team = team18.clone();
    let mut targets: Vec<PlayerEntry> = file18.players().to_vec();
    let notes = doc
        .apply(PesVersion::Pes18, &mut target_team, &mut targets)
        .expect("a foreign apply is notes, not errors");
    for suffix in [
        ".appearance.motion.goal_celebration_1",
        ".appearance.motion.free_kick",
    ] {
        assert!(
            !notes.iter().any(|note| matches!(
                note,
                ImportNote::Capped { path, .. } if path.ends_with(suffix)
            )),
            "no Capped note for {suffix}: {notes:?}"
        );
    }
    let first_slot = team18
        .roster
        .iter()
        .position(|slot| slot.player_id != 0)
        .expect("a rostered slot");
    let target = targets
        .iter()
        .find(|player| player.id == team18.roster[first_slot].player_id)
        .expect("the player");
    assert_eq!(
        target.motion.goal_celebration_1, 127,
        "the celebration at PES 18's top is stored as is"
    );
    assert_eq!(
        target.motion.free_kick, 15,
        "the free kick at PES 18's top is stored as is"
    );
}

/// The `[players.NN]` header lines of `text`, in slot order (the `.stats`
/// et al. sub-headers differ at byte 11).
fn player_headers(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.starts_with("[players.") && line.as_bytes().get(11) == Some(&b']'))
        .collect()
}

/// The roster-order note: team 701 of the PES 21 fixture with slots 0 and 1's player
/// ids swapped carries the note on those headers alone.
#[test]
fn a_broken_roster_order_notes_the_held_ids_on_the_headers() {
    let (mut file, _) = open(PesVersion::Pes21);
    let team = file.team_mut(701).expect("team 701");
    assert_eq!(team.roster[0].player_id, 70101, "premise: slot 0's player");
    assert_eq!(team.roster[1].player_id, 70102, "premise: slot 1's player");
    (team.roster[0].player_id, team.roster[1].player_id) = (70102, 70101);
    let team = file.team(701).expect("team 701");
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes21, team, &refs).expect("from_team");
    assert_eq!(doc.roster_breaks, vec![(0, 70102), (1, 70101)]);
    let text = doc.to_toml().expect("to_toml");
    let headers = player_headers(&text);
    assert_eq!(
        headers[0],
        "[players.01]                    # roster slot 01 to 40 (01 to 32 on PES 15 to 18); holds player 70102, not 70101: an import writes this record to slot 01, so it may no longer match 70102's aesthetics export"
    );
    assert_eq!(
        headers[1],
        "[players.02]                    # roster slot 01 to 40 (01 to 32 on PES 15 to 18); holds player 70101, not 70102: an import writes this record to slot 02, so it may no longer match 70101's aesthetics export"
    );
    assert_eq!(
        headers
            .iter()
            .filter(|line| line.contains("holds player"))
            .count(),
        2,
        "no other header notes"
    );
}

/// An export whose roster keeps the order emits the headers it always
/// did: no note, the range comment as it is.
#[test]
fn an_ordered_roster_emits_no_note() {
    let (file, _) = open(PesVersion::Pes21);
    let team = file.team(701).expect("team 701");
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes21, team, &refs).expect("from_team");
    let text = doc.to_toml().expect("to_toml");
    assert!(!text.contains("holds player"), "no note anywhere");
    let headers = player_headers(&text);
    assert_eq!(
        headers[0],
        "[players.01]                    # roster slot 01 to 40 (01 to 32 on PES 15 to 18)"
    );
}

/// A Team TOML's key comments give the game's editor ranges while its import
/// accepts the stored ones; each player's `appearance` header says so, and
/// no other table's header does.
#[test]
fn only_the_appearance_header_notes_the_stored_ranges() {
    let (file, _) = open(PesVersion::Pes21);
    let team = file.team(701).expect("team 701");
    let refs: Vec<&PlayerEntry> = file.players().iter().collect();
    let doc = TeamToml::from_team(PesVersion::Pes21, team, &refs).expect("from_team");
    let text = doc.to_toml().expect("to_toml");
    let noted: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("an import accepts the stored range"))
        .collect();
    assert_eq!(
        noted.first().copied(),
        Some(
            "[players.01.appearance]         # the comments give the game's editor range; \
             an import accepts the stored range"
        ),
        "the first player's appearance header carries the note"
    );
    assert!(
        noted.iter().all(|line| line
            .split_once(']')
            .is_some_and(|(header, _)| header.ends_with(".appearance"))),
        "only appearance headers carry it: {noted:?}"
    );
}

/// `section` applied to the fixture's first rostered player on PES 19, his
/// edited-player flag first set to `flag`.
fn apply_to_first_rostered(file: &EditFile, section: PlayerSection, flag: bool) -> PlayerEntry {
    let (team, slot) = first_slot(file);
    let id = team.roster[slot].player_id;
    let mut target_team = team.clone();
    let mut players = file.players().to_vec();
    players
        .iter_mut()
        .find(|player| player.id == id)
        .expect("the rostered player")
        .edit_flags
        .player = flag;
    one_section(PesVersion::Pes19, slot, section)
        .apply(PesVersion::Pes19, &mut target_team, &mut players)
        .expect("applies");
    players
        .into_iter()
        .find(|player| player.id == id)
        .expect("the player")
}

/// A `name` that differs from the stored one sets the edited-player flag,
/// which PES 19 needs before the name shows in game.
#[test]
fn a_changed_name_sets_the_edited_player_flag() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let stored = file
        .player(team.roster[slot].player_id)
        .expect("the rostered player");
    let name = if stored.name == "RENAMED" {
        "RENAMED2"
    } else {
        "RENAMED"
    };
    assert_ne!(
        stored.name, name,
        "the name differs, or the write is invisible"
    );
    let section = PlayerSection {
        name: Some(name.to_string()),
        ..PlayerSection::default()
    };

    let player = apply_to_first_rostered(&file, section, false);

    assert_eq!(player.name, name);
    assert!(player.edit_flags.player, "the changed name sets the flag");
}

/// A `shirt_name` that differs from the stored one sets the flag too.
#[test]
fn a_changed_shirt_name_sets_the_edited_player_flag() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let stored = file
        .player(team.roster[slot].player_id)
        .expect("the rostered player");
    let shirt_name = if stored.shirt_name == "X" { "Y" } else { "X" };
    assert_ne!(
        stored.shirt_name, shirt_name,
        "the shirt name differs, or the write is invisible"
    );
    let section = PlayerSection {
        shirt_name: Some(shirt_name.to_string()),
        ..PlayerSection::default()
    };

    let player = apply_to_first_rostered(&file, section, false);

    assert_eq!(player.shirt_name, shirt_name);
    assert!(
        player.edit_flags.player,
        "the changed shirt name sets the flag"
    );
}

/// With `name` present the file's own `edit_flags.player` is not read: a
/// changed name sets the flag even where the file says false.
#[test]
fn a_changed_name_does_not_read_the_files_edited_player_flag() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let stored = file
        .player(team.roster[slot].player_id)
        .expect("the rostered player");
    let name = if stored.name == "RENAMED" {
        "RENAMED2"
    } else {
        "RENAMED"
    };
    assert_ne!(
        stored.name, name,
        "the name differs, or the write is invisible"
    );
    let mut section = PlayerSection {
        name: Some(name.to_string()),
        ..PlayerSection::default()
    };
    section.edit_flags.player = Some(false);

    let player = apply_to_first_rostered(&file, section, false);

    assert!(
        player.edit_flags.player,
        "the changed name sets the flag the file left clear"
    );
}

/// An equal `name` changes nothing, and the file's `edit_flags.player` is
/// still not read beside it: a file's true cannot set the flag the player
/// does not hold.
#[test]
fn an_equal_name_leaves_the_edited_player_flag_and_ignores_the_files() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let stored = file
        .player(team.roster[slot].player_id)
        .expect("the rostered player");
    let mut section = PlayerSection {
        name: Some(stored.name.clone()),
        ..PlayerSection::default()
    };
    section.edit_flags.player = Some(true);

    let player = apply_to_first_rostered(&file, section, false);

    assert_eq!(player.name, stored.name);
    assert!(
        !player.edit_flags.player,
        "the equal name leaves the flag clear"
    );
}

/// A `shirt_name` alone, equal to the stored one, keeps the file's
/// `edit_flags.player` out of the key loop just as `name` does: its true
/// cannot set the flag the player does not hold.
#[test]
fn an_equal_shirt_name_leaves_the_edited_player_flag_and_ignores_the_files() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let stored = file
        .player(team.roster[slot].player_id)
        .expect("the rostered player");
    let mut section = PlayerSection {
        shirt_name: Some(stored.shirt_name.clone()),
        ..PlayerSection::default()
    };
    section.edit_flags.player = Some(true);

    let player = apply_to_first_rostered(&file, section, false);

    assert_eq!(player.shirt_name, stored.shirt_name);
    assert!(
        !player.edit_flags.player,
        "the equal shirt name leaves the flag clear"
    );
}

/// The same from a set flag: an equal `name` beside the file's
/// `edit_flags.player = false` leaves the flag the player holds.
#[test]
fn an_equal_name_keeps_a_set_edited_player_flag() {
    let (file, _) = open(PesVersion::Pes19);
    let (team, slot) = first_slot(&file);
    let stored = file
        .player(team.roster[slot].player_id)
        .expect("the rostered player");
    let mut section = PlayerSection {
        name: Some(stored.name.clone()),
        ..PlayerSection::default()
    };
    section.edit_flags.player = Some(false);

    let player = apply_to_first_rostered(&file, section, true);

    assert_eq!(player.name, stored.name);
    assert!(
        player.edit_flags.player,
        "the equal name leaves the set flag set"
    );
}

/// With neither name key the file's `edit_flags.player` is written as it
/// stands: true sets the flag, false clears it.
#[test]
fn without_a_name_key_the_files_edited_player_flag_is_written() {
    let (file, _) = open(PesVersion::Pes19);
    let mut section = PlayerSection::default();
    section.edit_flags.player = Some(true);
    let player = apply_to_first_rostered(&file, section, false);
    assert!(player.edit_flags.player, "the file's true sets the flag");

    let mut section = PlayerSection::default();
    section.edit_flags.player = Some(false);
    let player = apply_to_first_rostered(&file, section, true);
    assert!(
        !player.edit_flags.player,
        "the file's false clears the flag"
    );
}
