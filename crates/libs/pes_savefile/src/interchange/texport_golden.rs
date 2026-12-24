//! Parity of `interchange::texport` with the reference editor's Texport read
//! walk, held as the literals measured on the real files (four PES 18, eleven
//! 19, one 20 and five 21 texports; the fixtures are one of each, whole): the key
//! index, where the tactics and player records start, the roster width, and
//! what the records say. The 15-17 half opens through the container: the
//! PES 17 `TEXPORT00000000`'s payload is the fixture, sliced as a save's is.

use std::io::Read;

use pes_version::PesVersion;

use crate::codec::{read_player, read_player_into, read_tactics_into};
use crate::container::{MasterKey, SaveContainer, Scheme};
use crate::fixtures::{pes17_texport, pes17_texport_container, pes17_texport_payload};
use crate::interchange::team_toml::TeamToml;
use crate::interchange::texport::{Texport, TexportError, file_records};
use crate::model::names::display_name;
use crate::model::player::PlayerEntry;
use crate::model::team::TeamEntry;
use crate::ops::compare::{PlayerDiff, TeamDiff, compare_players, compare_teams};
use crate::schema::fields::{PlayerField, RosterField, TacticsField, TeamField};
use crate::schema::schema_for;
use crate::schema::texport::texport_old;
use crate::test_support::{open, test_salt};

/// One measured file.
struct Layout {
    version: PesVersion,
    bytes: &'static [u8],
    /// First key byte the reference XORs with.
    key_index: usize,
    /// The reference's `tacticsPos`.
    tactics_at: usize,
    /// The reference's `playersPos`.
    players_at: usize,
    /// Player record slots the file has room for (the roster width).
    width: usize,
    team: u32,
    team_name: &'static str,
    short_name: &'static str,
    /// Players actually present (roster slots filled).
    filled: usize,
    first_player: &'static str,
    first_boots: u32,
}

const LAYOUTS: [Layout; 4] = [
    Layout {
        version: PesVersion::Pes18,
        bytes: include_bytes!("../../tests/fixtures/pes18_texport.ted"),
        key_index: 0x12,
        tactics_at: 0x32C,
        players_at: 0x834,
        width: 32,
        team: 736,
        team_name: "/o/",
        short_name: "O",
        filled: 23,
        first_player: "BLACK ICE TREE",
        first_boots: 38,
    },
    Layout {
        version: PesVersion::Pes19,
        bytes: include_bytes!("../../tests/fixtures/pes19_texport.ted"),
        key_index: 0x13,
        tactics_at: 0x33C,
        players_at: 0x844,
        width: 40,
        team: 841,
        team_name: "/98hu/",
        short_name: "I1",
        filled: 23,
        first_player: "YOUR SKILL: A FAILURE",
        first_boots: 3601,
    },
    // Exported by the game for this fixture (team /3/ of the cup's base DLC,
    // every player a placeholder); `first_boots` is the codec's read, the
    // record being PES 21's layout.
    Layout {
        version: PesVersion::Pes20,
        bytes: include_bytes!("../../tests/fixtures/pes20_texport.ted"),
        key_index: 0x14,
        tactics_at: 0x3D4,
        players_at: 0x8DC,
        width: 40,
        team: 701,
        team_name: "/3/",
        short_name: "3",
        filled: 23,
        first_player: "PLACEHOLDER",
        first_boots: 0,
    },
    Layout {
        version: PesVersion::Pes21,
        bytes: include_bytes!("../../tests/fixtures/pes21_texport.ted"),
        key_index: 0x15,
        tactics_at: 0x410,
        players_at: 0x918,
        width: 40,
        team: 841,
        team_name: "/98hu/",
        short_name: "2HU",
        filled: 23,
        first_player: "YOUR SKILL: A FAILURE",
        first_boots: 3601,
    },
];

/// The reference's loop: the body from 0x50 XOR'd with the 32-byte key at
/// 0x30, starting at `key_index` and wrapping.
fn reference_decrypt(bytes: &[u8], key_index: usize) -> Vec<u8> {
    let key = &bytes[0x30..0x50];
    let mut out = bytes.to_vec();
    let mut k = key_index;
    for b in out.iter_mut().skip(0x50) {
        *b ^= key[k];
        k = (k + 1) % 0x20;
    }
    out
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

#[test]
fn the_reference_walk_finds_the_records_at_the_literal_offsets() {
    for l in &LAYOUTS {
        let dec = reference_decrypt(l.bytes, l.key_index);
        assert_eq!(
            u32_at(&dec, l.tactics_at),
            l.team,
            "{:?} tactics id",
            l.version
        );
        let stride = (dec.len() - 12 - l.players_at) / l.width;
        assert_eq!(
            l.players_at + l.width * stride + 12,
            dec.len(),
            "{:?} width",
            l.version
        );
        let mut ids: Vec<u32> = (0..l.width)
            .map(|i| u32_at(&dec, l.players_at + i * stride))
            .collect();
        let empty = ids.split_off(l.filled);
        assert!(
            empty.iter().all(|&id| id == 0),
            "{:?} empty slots",
            l.version
        );
        let expected: Vec<u32> = (0..l.filled as u32).map(|i| l.team * 100 + 1 + i).collect();
        assert_eq!(ids, expected, "{:?} player ids", l.version);
    }
}

#[test]
fn from_bytes_decodes_what_the_reference_reads_and_detects_the_version() {
    for l in &LAYOUTS {
        let t = Texport::from_bytes(l.bytes, None).expect("opens");
        assert_eq!(t.version(), l.version);
        let team = t.team();
        assert_eq!(team.id, l.team);
        assert_eq!(display_name(&team.name), l.team_name);
        assert_eq!(team.short_name, l.short_name);
        assert_eq!(
            team.roster.iter().filter(|s| s.player_id != 0).count(),
            l.filled,
            "{:?} roster",
            l.version
        );
        let players = t.players();
        assert_eq!(players.len(), l.filled);
        for (i, p) in players.iter().enumerate() {
            assert_eq!(
                p.id,
                l.team * 100 + 1 + i as u32,
                "{:?} slot {i}",
                l.version
            );
            assert_eq!(
                p.id, team.roster[i].player_id,
                "{:?} roster slot {i}",
                l.version
            );
        }
        assert_eq!(display_name(&players[0].name), l.first_player);
        assert_eq!(players[0].appearance.boots_id, l.first_boots);
        // Every stat of every player is a real ability, not a misaligned read.
        for p in players {
            for v in [
                p.stats.attacking_prowess,
                p.stats.ball_control,
                p.stats.speed,
                p.stats.stamina,
                p.stats.goalkeeping,
            ] {
                assert!(
                    (40..=99).contains(&v),
                    "{:?} player {} stat {v}",
                    l.version,
                    p.id
                );
            }
        }
        let explicit = Texport::from_bytes(l.bytes, Some(l.version)).expect("opens");
        assert_eq!(explicit.team(), t.team());
        assert_eq!(explicit.players(), t.players());
    }
}

/// The schema codec applied at literal offsets: the oracle for what a
/// `Texport` must have decoded. `tactics_at` is the tactics record;
/// `players_at` the first player record, `stride` apart (player record, then
/// the appearance record on the versions that split it).
fn codec_reads(
    plain: &[u8],
    version: PesVersion,
    tactics_at: usize,
    players_at: usize,
    stride: usize,
    count: usize,
) -> (TeamEntry, Vec<PlayerEntry>) {
    let schema = schema_for(version);
    let mut team = TeamEntry {
        id: u32_at(plain, tactics_at),
        ..TeamEntry::default()
    };
    read_tactics_into(
        &mut team,
        &plain[tactics_at..tactics_at + schema.tactic.size],
        schema.tactic,
    )
    .expect("tactics decode");
    let players = (0..count)
        .map(|i| {
            let at = players_at + i * stride;
            let mut player =
                read_player(&plain[at..at + schema.player.size], schema.player).expect("decodes");
            if let Some((_, appearance)) = &schema.appearance {
                let at = at + schema.player.size;
                read_player_into(&mut player, &plain[at..at + appearance.size], appearance)
                    .expect("appearance decodes");
            }
            player
        })
        .collect();
    (team, players)
}

#[test]
fn every_record_decodes_to_what_the_codec_reads_at_the_literal_offsets() {
    for l in &LAYOUTS {
        let dec = reference_decrypt(l.bytes, l.key_index);
        let stride = (dec.len() - 12 - l.players_at) / l.width;
        let (team, players) = codec_reads(
            &dec,
            l.version,
            l.tactics_at,
            l.players_at,
            stride,
            l.filled,
        );
        let t = Texport::from_bytes(l.bytes, None).expect("opens");
        assert_eq!(t.team().tactics, team.tactics, "{:?} tactics", l.version);
        assert_eq!(t.players(), &players[..], "{:?} players", l.version);
        // Not vacuous: a real formation and a real ability behind the equality.
        assert!(
            team.tactics.presets[0].formations[0]
                .players
                .iter()
                .any(|s| s.x != 0 || s.y != 0),
            "{:?} formation",
            l.version
        );
        assert_eq!(players[0].appearance.boots_id, l.first_boots);
    }
}

/// Each real Texport, turned into a Team TOML's text and imported onto teams
/// of a save, gives them all that the crate reads from it. What differs after
/// is what a Team TOML leaves out on purpose (the bench's last nine places, the
/// shirt number of an empty roster slot, the edited flags of the rivals and the
/// banners) and the team's and the players' name flags, which an import sets
/// with the names.
#[test]
fn a_team_toml_carries_all_that_is_read_from_a_texport() {
    let mut files = vec![pes16_texport_bytes(), pes17_texport()];
    files.extend(LAYOUTS.iter().map(|layout| layout.bytes.to_vec()));
    for bytes in files {
        let texport = Texport::from_bytes(&bytes, None).expect("opens");
        let version = texport.version();
        let schema = schema_for(version);
        let (team, players) = (texport.team(), texport.players());
        let text = texport
            .to_team_toml()
            .and_then(|doc| doc.to_toml())
            .expect("the document");
        let doc = TeamToml::parse(&text).expect("parses");
        let left_out = |diff: &TeamDiff| match diff {
            TeamDiff::Field {
                field: TeamField::EditedRivals | TeamField::EditedBanners,
                ..
            }
            | TeamDiff::Field {
                field: TeamField::EditedName,
                new: 1,
                ..
            } => true,
            TeamDiff::Roster {
                field: RosterField::Number(slot),
                ..
            } => team.roster[usize::from(*slot)].player_id == 0,
            TeamDiff::Tactics {
                field: TacticsField::Bench(place),
                ..
            } => *place >= 12,
            _ => false,
        };

        let (file, _) = open(version);
        let has_room = |other: &&TeamEntry| {
            let filled = other.roster.iter().filter(|slot| slot.player_id != 0);
            filled.count() >= players.len()
        };
        for other in file.teams().iter().filter(has_room).step_by(10) {
            let theirs = other.roster.iter().map(|slot| file.player(slot.player_id));
            // The team takes the Texport's ids, which a Team TOML never
            // carries, and its players the appearance ids, which no import
            // changes.
            let mut onto = other.clone();
            onto.id = team.id;
            for (slot, own) in onto.roster.iter_mut().zip(&team.roster) {
                slot.player_id = own.player_id;
            }
            let mut onto_players: Vec<PlayerEntry> = players
                .iter()
                .zip(theirs)
                .map(|(player, their)| PlayerEntry {
                    id: player.id,
                    appearance_id: player.appearance_id,
                    ..their.expect("in the save").clone()
                })
                .collect();
            let notes = doc
                .apply(version, &mut onto, &mut onto_players)
                .expect("applies");
            let label = format!("{version:?}, onto team {}", other.id);
            assert!(notes.is_empty(), "{label}: {notes:?}");

            let mut lost = compare_teams(team, &onto, schema).expect("compares");
            lost.retain(|diff| !left_out(diff));
            assert!(lost.is_empty(), "{label}: {lost:?}");
            for (player, onto) in players.iter().zip(&mut onto_players) {
                // The face's unused bits are no key, so both sides take the game's.
                let mut player = player.clone();
                player.appearance.ingame_face.write_unused();
                onto.appearance.ingame_face.write_unused();
                let mut lost = compare_players(&player, onto, schema).expect("compares");
                lost.retain(|diff| {
                    !matches!(
                        diff,
                        PlayerDiff::Field {
                            field: PlayerField::EditedPlayer,
                            new: 1,
                            ..
                        }
                    )
                });
                assert!(lost.is_empty(), "{label}, player {}: {lost:?}", player.id);
            }
        }
    }
}

#[test]
fn a_file_of_another_size_is_refused_for_the_named_version() {
    let err = Texport::from_bytes(LAYOUTS[1].bytes, Some(PesVersion::Pes18)).expect_err("refused");
    assert!(
        matches!(
            err,
            TexportError::WrongSize {
                version: PesVersion::Pes18,
                ..
            }
        ),
        "{err:?}"
    );
    let err = Texport::from_bytes(&LAYOUTS[0].bytes[..0x50], None).expect_err("refused");
    assert!(matches!(err, TexportError::UnknownVersion), "{err:?}");
}

#[test]
fn round_trip_is_byte_identical_on_every_fixture() {
    for l in &LAYOUTS {
        let t = Texport::from_bytes(l.bytes, None).expect("opens");
        let out = t.to_bytes(&test_salt()).expect("encodes");
        assert_eq!(out, l.bytes, "{:?} round trip", l.version);
    }
}

#[test]
fn pes17_texport_opens_through_the_container_and_round_trips() {
    let bytes = pes17_texport();
    let t = Texport::from_bytes(&bytes, None).expect("opens");
    assert_eq!(t.version(), PesVersion::Pes17);
    // The reference reads the tactics record at 0x10330 and the players at 0x510840.
    assert_eq!(t.team().id, 736);
    // The team record carries its metadata and the roster record the shirt
    // numbers, both read at the measured offsets.
    assert!(!t.team().name.is_empty(), "the team record's name");
    let doc = t.to_team_toml().expect("to_team_toml");
    for (key, section) in &doc.players {
        let index = usize::from(*key - 1);
        assert_eq!(
            section.shirt_number,
            Some(t.team().roster[index].number),
            "the roster's shirt number at slot {key}"
        );
    }
    let players = t.players();
    assert_eq!(players.len(), 23);
    let schema = schema_for(PesVersion::Pes17);
    let stride = schema
        .appearance
        .as_ref()
        .map_or(schema.player.size, |(_, a)| schema.player.size + a.size);
    let (team, expected) = codec_reads(
        &pes17_texport_payload(),
        PesVersion::Pes17,
        0x10330,
        0x510840,
        stride,
        23,
    );
    assert_eq!(t.team().tactics, team.tactics);
    assert_eq!(players, &expected[..]);
    assert!(
        team.tactics.presets[0].formations[0]
            .players
            .iter()
            .any(|s| s.x != 0 || s.y != 0),
        "a real formation"
    );
    assert_eq!(display_name(&players[0].name), "BLACK ICE TREE");
    assert_eq!(display_name(&players[1].name), "JAMES MAY");
    for (i, p) in players.iter().enumerate() {
        assert_eq!(p.id, 736 * 100 + 1 + i as u32);
    }
    assert_eq!(t.to_bytes(&test_salt()).expect("encodes"), bytes);
}

/// A PES 2017 Texport written from the fixture's own team, players and
/// records: its payload, the records included, is the fixture's at every
/// byte but `0x30..0x50`, the per-file bytes, and `0x50..0x10050`, the
/// emblem, which the writer leaves zero; its container carries the game's
/// labels, the suite's thumbnail and the caller's serial, and reads back to
/// the same team and players.
#[test]
fn a_pes17_texport_is_written_from_its_own_records() {
    let fixture = Texport::from_bytes(&pes17_texport(), None).expect("opens");
    let (records, player_records) = file_records(&fixture);
    let players: Vec<(&PlayerEntry, &[u8])> =
        fixture.players().iter().zip(player_records).collect();
    let serial: Vec<u8> = "S-1-5-21-0-0-0-1000"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let made = Texport::new(
        PesVersion::Pes17,
        fixture.team(),
        &records,
        &players,
        &serial,
    )
    .expect("writes");
    let bytes = made.to_bytes(&test_salt()).expect("encodes");
    let container = SaveContainer::decrypt(&bytes).expect("decrypts");
    assert_eq!(container.scheme, Scheme::Keyed(MasterKey::Pes17));

    let real = pes17_texport_payload();
    assert!(
        real[0x30..0x50].iter().any(|&b| b != 0),
        "premise: the fixture's per-file bytes are not zero"
    );
    assert!(
        real[0x50..0x10050].iter().any(|&b| b != 0),
        "premise: the fixture's emblem is not zero"
    );
    assert_eq!(container.payload.len(), real.len(), "the payload's size");
    // The records are written over the fixture's own, so they equal it byte
    // for byte, the bytes the codec does not model (id copies, text past a
    // name's terminator) included. Every byte outside them is the
    // template's, so it equals the fixture's too.
    let blanked = 0x30..0x10050;
    let first =
        container
            .payload
            .iter()
            .zip(&real)
            .enumerate()
            .find(|&(offset, (&written, &real))| {
                written != if blanked.contains(&offset) { 0 } else { real }
            });
    if let Some((offset, (written, real))) = first {
        panic!(
            "first difference at {offset:#x}: written {written:#04x}, the fixture's {real:#04x} \
             (expected zero in 0x30..0x50, the per-file bytes, and 0x50..0x10050, the emblem; \
             the fixture's byte elsewhere, the records included)"
        );
    }

    let name = fixture.team().name.as_bytes();
    assert!(!name.is_empty(), "premise: the team has a name");
    let mut description = b"Team Export Data 01".to_vec();
    description.resize(0x80, 0);
    description.extend_from_slice(name);
    description.resize(384, 0);
    assert_eq!(container.description, description, "the description");
    assert_eq!(
        container.logo,
        include_bytes!("../../../../../resources/thumbnails/team_export.png"),
        "the thumbnail"
    );
    let mut identifier = vec![0; MasterKey::Pes17.header_size() - 80];
    identifier[64..71].copy_from_slice(b"TEXPORT");
    assert_eq!(container.identifier, identifier, "the identifier");
    assert_eq!(container.serial, serial, "the caller's serial");

    let back = Texport::from_bytes(&bytes, None).expect("reopens");
    assert_eq!(back.version(), PesVersion::Pes17);
    assert_eq!(back.team(), fixture.team());
    assert_eq!(back.players(), fixture.players());
}

/// The 15-17 open's premise: the team, roster and tactics records carry
/// one team id in every measured file, so a file whose team record — or
/// roster record — alone names another is not laid out as a texport and
/// is refused (`IdsDisagree` reporting the three ids the file holds).
#[test]
fn a_pes17_texport_whose_team_or_roster_id_alone_disagrees_is_refused() {
    let old = texport_old(PesVersion::Pes17).expect("a 15-17 layout");
    for (at, team, roster) in [(old.team_at, 737, 736), (old.roster_at, 736, 737)] {
        let mut payload = pes17_texport_payload();
        assert_eq!(
            u32_at(&payload, at),
            736,
            "the record's own id is the team's"
        );
        payload[at..at + 4].copy_from_slice(&737u32.to_le_bytes());
        let err =
            Texport::from_bytes(&pes17_texport_container(payload), None).expect_err("refused");
        assert!(
            matches!(
                err,
                TexportError::IdsDisagree {
                    team: t,
                    roster: r,
                    tactics: 736,
                } if t == team && r == roster
            ),
            "id changed at {at:#x}: {err:?}"
        );
    }
}

/// The PES 16 texport's decrypted payload, sliced as a save fixture's is.
fn pes16_payload() -> Vec<u8> {
    let mut payload = Vec::new();
    flate2::read::ZlibDecoder::new(
        &include_bytes!("../../tests/fixtures/pes16_texport_payload.bin.zz")[..],
    )
    .read_to_end(&mut payload)
    .expect("inflates");
    payload
}

/// The PES 16 texport as a container around the sliced payload (logo and
/// serial dropped, as the save fixtures are). The description is the real
/// file's: its label, then the team's name `VGL 4` at 0x80.
fn pes16_texport_bytes() -> Vec<u8> {
    let payload = pes16_payload();
    let mut description = b"Team Export Data 02".to_vec();
    description.resize(0x80, 0);
    description.extend_from_slice(b"VGL 4");
    description.resize(384, 0);
    SaveContainer {
        scheme: Scheme::Keyed(MasterKey::Pes16),
        description,
        logo: Vec::new(),
        payload,
        identifier: vec![0; MasterKey::Pes16.header_size() - 80],
        serial: Vec::new(),
    }
    .to_bytes(&test_salt())
    .expect("container encodes")
}

/// The one real file whose roster is not id-sorted (team 804): the
/// records follow the roster's order, which the consecutive-id scan
/// read two players of before dropping the other 21 without an error.
#[test]
fn pes16_texport_reads_players_in_the_rosters_order() {
    let bytes = pes16_texport_bytes();
    let t = Texport::from_bytes(&bytes, None).expect("opens");
    assert_eq!(t.version(), PesVersion::Pes16);
    assert_eq!(t.team().id, 804);
    assert!(!t.team().name.is_empty(), "the team record's name");
    let expected: Vec<u32> = vec![
        80401, 80402, 80423, 80404, 80405, 80407, 80422, 80408, 80410, 80411, 80409, 80413, 80414,
        80403, 80415, 80421, 80418, 80419, 80412, 80417, 80416, 80420, 80406,
    ];
    // The roster record itself holds the ids in the file's order.
    assert_eq!(
        t.team()
            .roster
            .iter()
            .filter(|slot| slot.player_id != 0)
            .map(|slot| slot.player_id)
            .collect::<Vec<_>>(),
        expected,
        "the roster's order"
    );
    let players = t.players();
    assert_eq!(
        players.iter().map(|p| p.id).collect::<Vec<_>>(),
        expected,
        "players in the roster's order"
    );
    // The shirt numbers are the roster's, carried into the document.
    let doc = t.to_team_toml().expect("to_team_toml");
    for (key, section) in &doc.players {
        let index = usize::from(*key - 1);
        assert_eq!(
            section.shirt_number,
            Some(t.team().roster[index].number),
            "slot {key}"
        );
    }
    assert_eq!(t.to_bytes(&test_salt()).expect("encodes"), bytes);
}

/// An opened PES 16 texport renamed through `team_mut` is written with the
/// new name in the team record and in the description, the name the game
/// lists, the old name's longer tail cleared: `VGL 4` to `VGL`, two bytes
/// shorter, so a NUL after the new name alone would leave the `4` behind.
#[test]
fn a_pes16_rename_reaches_the_team_record_and_the_description() {
    // The team record at 0x1002C, its 70-byte name at byte 148 of it.
    const NAME_AT: usize = 0x1002C + 148;
    let bytes = pes16_texport_bytes();
    let before = SaveContainer::decrypt(&bytes).expect("decrypts");
    assert_eq!(
        &before.payload[NAME_AT..NAME_AT + 6],
        b"VGL 4\0",
        "the fixture's"
    );
    let mut t = Texport::from_bytes(&bytes, None).expect("opens");
    t.team_mut().name = "VGL".to_string();
    let out = t.to_bytes(&test_salt()).expect("encodes");
    let after = SaveContainer::decrypt(&out).expect("decrypts");
    assert_eq!(
        &after.payload[NAME_AT..NAME_AT + 4],
        b"VGL\0",
        "the team record"
    );
    let mut description = b"Team Export Data 02".to_vec();
    description.resize(0x80, 0);
    description.extend_from_slice(b"VGL");
    description.resize(384, 0);
    assert_eq!(after.description, description, "the description");
    let back = Texport::from_bytes(&out, None).expect("reopens");
    assert_eq!(back.team().name, "VGL");
}

/// An opened PES 16 texport edited through `team_mut` and `players_mut` —
/// a roster number, a tactics slider, a stat and a boots id — writes the
/// roster, the tactics, the player record and his appearance record, and
/// reads every edit back (the team record is the rename test's above).
#[test]
fn pes16_edits_through_the_mut_accessors_survive_the_round_trip() {
    let bytes = pes16_texport_bytes();
    let mut t = Texport::from_bytes(&bytes, None).expect("opens");
    // The last filled slot and the last player, so a writer that stops
    // after the first fails.
    let slot = t
        .team()
        .roster
        .iter()
        .rposition(|slot| slot.player_id != 0)
        .expect("a filled slot");
    let last = t.players().len() - 1;
    assert!(slot > 0 && last > 0, "premise: past the first");
    let number = t.team().roster[slot].number % 99 + 1;
    let slider = t.team().tactics.presets[0].sliders.support_range % 10 + 1;
    let prowess = t.players()[last].stats.attacking_prowess % 99 + 1;
    // Every bit of the 14-bit field flipped: a writer narrower than the
    // field loses the high bits, which a small id never sets.
    let boots = t.players()[last].appearance.boots_id ^ 0x3FFF;
    assert_ne!(t.team().roster[slot].number, number, "premise");
    assert_ne!(
        t.team().tactics.presets[0].sliders.support_range,
        slider,
        "premise"
    );
    assert_ne!(
        t.players()[last].stats.attacking_prowess,
        prowess,
        "premise"
    );
    assert_ne!(t.players()[last].appearance.boots_id, boots, "premise");
    assert!(boots < 16384, "premise: inside the 14-bit field");
    t.team_mut().roster[slot].number = number;
    t.team_mut().tactics.presets[0].sliders.support_range = slider;
    t.players_mut()[last].stats.attacking_prowess = prowess;
    t.players_mut()[last].appearance.boots_id = boots;
    let out = t.to_bytes(&test_salt()).expect("encodes");
    let back = Texport::from_bytes(&out, None).expect("reopens");
    assert_eq!(back.team().roster[slot].number, number);
    assert_eq!(back.team().tactics.presets[0].sliders.support_range, slider);
    assert_eq!(back.players()[last].stats.attacking_prowess, prowess);
    assert_eq!(back.players()[last].appearance.boots_id, boots);
    // And the fields beside it kept: a writer wider than the field
    // spills into its neighbours.
    assert_eq!(back.players()[last], t.players()[last]);
}
