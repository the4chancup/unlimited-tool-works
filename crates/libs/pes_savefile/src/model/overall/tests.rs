use pes_version::PesVersion;

use super::*;
use crate::interchange::team_toml::labels::{PLAYABLE_POSITIONS, POSITIONS};

/// Overalls read in game, with each player's abilities and positions
/// (`tests/fixtures/README.md` "The overall formula's fixture").
const POINTS: &str = include_str!("../../../tests/fixtures/overall_points.tsv");

/// One fixture row: its version, the player, the position byte and the
/// overall the game showed.
struct Point {
    version: String,
    player: PlayerEntry,
    position: u8,
    shown: u8,
}

fn position_byte(name: &str) -> u8 {
    let index = POSITIONS
        .iter()
        .position(|p| *p == name)
        .unwrap_or_else(|| panic!("no position {name}"));
    u8::try_from(index).expect("thirteen positions")
}

fn points() -> Vec<Point> {
    let mut lines = POINTS.lines();
    let header: Vec<&str> = lines.next().expect("a header").split('\t').collect();
    lines
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            assert_eq!(cells.len(), header.len(), "{line}");
            let cell = |name: &str| {
                let at = header
                    .iter()
                    .position(|h| *h == name)
                    .unwrap_or_else(|| panic!("no column {name}"));
                cells[at]
            };
            let number = |name: &str| -> u8 { cell(name).parse().expect("a number") };
            let mut player = PlayerEntry::default();
            let s = &mut player.stats;
            s.attacking_prowess = number("attacking_prowess");
            s.ball_control = number("ball_control");
            s.dribbling = number("dribbling");
            s.low_pass = number("low_pass");
            s.lofted_pass = number("lofted_pass");
            s.finishing = number("finishing");
            s.place_kicking = number("place_kicking");
            s.kicking_power = number("kicking_power");
            s.heading = number("heading");
            s.defensive_prowess = number("defensive_prowess");
            s.ball_winning = number("ball_winning");
            s.swerve = number("swerve");
            s.speed = number("speed");
            s.explosive_power = number("explosive_power");
            s.body_control = number("body_control");
            s.physical_contact = Some(number("physical_contact"));
            s.jump = number("jump");
            s.goalkeeping = number("goalkeeping");
            s.coverage = Some(number("coverage"));
            s.catching = Some(number("catching"));
            s.clearing = Some(number("clearing"));
            s.reflexes = Some(number("reflexes"));
            s.stamina = number("stamina");
            // "-" for the abilities PES 2017 does not store, and for its weak
            // foot, which its overall does not count.
            let later = |name: &str| (cell(name) != "-").then(|| number(name));
            s.tight_possession = later("tight_possession");
            s.aggression = later("aggression");
            s.weak_foot_usage = later("weak_foot_usage").unwrap_or_default();
            s.weak_foot_accuracy = later("weak_foot_accuracy").unwrap_or_default();
            player.positions.registered = position_byte(cell("registered"));
            // The fixture's letters run in the position byte's order;
            // `playable` runs CF first.
            let letters: Vec<char> = cell("playable").chars().collect();
            for (i, position) in PLAYABLE_ORDER.iter().enumerate() {
                player.positions.playable[i] = match letters[usize::from(*position)] {
                    'C' => 0,
                    'B' => 1,
                    'A' => 2,
                    other => panic!("rating {other}"),
                };
            }
            Point {
                version: cell("version").to_owned(),
                player,
                position: position_byte(cell("position")),
                shown: number("shown"),
            }
        })
        .collect()
}

#[test]
fn overalls_read_in_game() {
    let points = points();
    let count = |version: &str| points.iter().filter(|p| p.version == version).count();
    assert_eq!((count("pes17"), count("pes21")), (172, 224));
    for p in &points {
        assert_eq!(
            p.player.overall_at(p.position),
            Some(p.shown),
            "{} at {}: registered {}",
            p.version,
            POSITIONS[usize::from(p.position)],
            POSITIONS[usize::from(p.player.positions.registered)]
        );
    }
}

// The weak foot counts from PES 2020 on, by how well he kicks with it and not
// by how often, as stored: 0 adds nothing. With every ability at 80, a left
// back sums 7535 there and each step of the accuracy adds 56, so 7535, 7591,
// 7647 and 7703. On PES 2019 he sums 7645, and the weak foot adds 58 whatever
// it is.
#[test]
fn only_pes_20_and_later_count_the_weak_foots_accuracy() {
    let left_back = 2;
    for (version, by_accuracy) in [
        (PesVersion::Pes19, [77, 77, 77, 77]),
        (PesVersion::Pes21, [75, 76, 76, 77]),
    ] {
        let mut player = PlayerEntry::bare(version);
        for index in 0..25 {
            player.stats.set_ability(index, 80);
        }
        for (accuracy, overall) in (0..).zip(by_accuracy) {
            for usage in [0, 3] {
                player.stats.weak_foot_usage = usage;
                player.stats.weak_foot_accuracy = accuracy;
                assert_eq!(
                    player.overall_at(left_back),
                    Some(overall),
                    "{version:?}: usage {usage}, accuracy {accuracy}"
                );
            }
        }
    }
}

#[test]
fn a_position_past_cf_has_no_overall() {
    let player = points().remove(0).player;
    assert!(player.overall_at(12).is_some());
    assert_eq!(player.overall_at(13), None);
}

#[test]
fn the_playable_order_is_the_labels() {
    let ours: Vec<usize> = PLAYABLE_ORDER.iter().map(|&p| usize::from(p)).collect();
    assert_eq!(ours, PLAYABLE_POSITIONS);
}

// Away from his registered position the rating adds its bonus and nothing
// else: B the B table's, A the A table's, C none. Each position of a real
// player, registered aside.
#[test]
fn a_rating_adds_its_bonus() {
    let base = points()
        .into_iter()
        .find(|p| p.version == "pes17")
        .expect("a PES 2017 point")
        .player;
    for position in 0..13u8 {
        if position == base.positions.registered {
            continue;
        }
        let slot = PLAYABLE_ORDER
            .iter()
            .position(|&p| p == position)
            .expect("every position rated");
        let rated = |rating: u8| {
            let mut player = base.clone();
            player.positions.playable[slot] = rating;
            u32::from(player.overall_at(position).expect("a position"))
        };
        let col = usize::from(position);
        assert_eq!(rated(1) - rated(0), RATED_B[col], "B at {position}");
        assert_eq!(rated(2) - rated(0), RATED_A[col], "A at {position}");
    }
}

// A keeper's term is the mean of the abilities the version stores: PES 2015's
// record has no clearing, reflexes, coverage or physical contact, and a keeper
// whose stored ones equal the missing ones rates the same.
#[test]
fn a_keeper_mean_counts_the_stored_abilities() {
    let keeper = points()
        .into_iter()
        .find(|p| p.version == "pes17" && p.position == 0)
        .expect("a keeper read in PES 2017");
    let mut pes15 = keeper.player.clone();
    pes15.stats.coverage = None;
    pes15.stats.clearing = None;
    pes15.stats.reflexes = None;
    pes15.stats.physical_contact = None;
    pes15.stats.catching = Some(pes15.stats.goalkeeping);
    let mut full = pes15.clone();
    full.stats.physical_contact = Some(full.stats.body_control);
    full.stats.coverage = Some(full.stats.goalkeeping);
    full.stats.clearing = Some(full.stats.goalkeeping);
    full.stats.reflexes = Some(full.stats.goalkeeping);
    assert_eq!(pes15.overall_at(0), full.overall_at(0));
    // And not a zero standing in for the missing ones.
    let mut zeros = full.clone();
    zeros.stats.coverage = Some(0);
    assert_ne!(zeros.overall_at(0), full.overall_at(0));
}

/// A keeper whose `catching`, `clearing` and `reflexes` are all 40, the rest
/// of his abilities 60: raising `clearing` or `reflexes` alone to 99 moves
/// the mean the keeper's position weighs, so his overall there rises.
fn equal_keeper() -> PlayerEntry {
    let mut player = PlayerEntry::bare(PesVersion::Pes21);
    for index in 0..25 {
        player.stats.set_ability(index, 60);
    }
    player.stats.catching = Some(40);
    player.stats.clearing = Some(40);
    player.stats.reflexes = Some(40);
    player
}

#[test]
fn a_keepers_overall_follows_clearing_and_reflexes_alone() {
    let keeper = equal_keeper();
    let before = keeper.overall_at(0).expect("a keeper's position");
    for raised in [
        (|s: &mut PlayerStats| s.clearing = Some(99)) as fn(&mut PlayerStats),
        (|s: &mut PlayerStats| s.reflexes = Some(99)) as fn(&mut PlayerStats),
    ] {
        let mut player = keeper.clone();
        raised(&mut player.stats);
        let after = player.overall_at(0).expect("a keeper's position");
        assert!(after > before, "{after} did not rise over {before}");
    }
}

// Every ability at its lowest stored value: each weighted term counts at
// least 1, so the weighted sum is at its minimum and every position clamps
// to 40.
#[test]
fn a_player_at_the_lowest_abilities_overalls_40_everywhere() {
    let player = PlayerEntry::bare(PesVersion::Pes21);
    for position in 0..13 {
        assert_eq!(player.overall_at(position), Some(40), "position {position}");
    }
}

// A save can hold abilities past the game's 99. The blend at the registered
// position then reads its table's last entry, and the overall stops at 109.
#[test]
fn abilities_past_99_overall_109_at_the_registered_position() {
    let mut player = PlayerEntry::bare(PesVersion::Pes21);
    player.positions.registered = 12;
    for index in 0..25 {
        player.stats.set_ability(index, 120);
    }
    assert_eq!(player.overall_at(12), Some(109));
}

// A registered goalkeeper with every ability 60 but jump 0 and body
// control 50 — the 50 puts the sums below near the rounding edge. The
// floored terms (jump at 0, the two-bit field at 1) still count 1 each:
// LB and RB sum 4455 and read 45, DMF 4654 and 47. A floor lost on the
// jump term alone gives 4443 and 4649, on the two-bit term alone 4397
// and 4630, each reading one overall lower.
#[test]
fn a_keeper_with_no_jump_overalls_45_at_full_back() {
    let mut player = PlayerEntry::bare(PesVersion::Pes19);
    player.positions.registered = 0;
    for index in 0..25 {
        player.stats.set_ability(index, 60);
    }
    player.stats.jump = 0;
    player.stats.body_control = 50;
    assert_eq!(player.overall_at(2), Some(45), "LB");
    assert_eq!(player.overall_at(3), Some(45), "RB");
    assert_eq!(player.overall_at(4), Some(47), "DMF");
}

// The abilities the weights read, `PlayerStats`' field names in
// `abilities()`' order; the last two, which PES 2020 added, only from there.
const READ: [(&str, usize); 25] = [
    ("attacking_prowess", 0),
    ("ball_control", 1),
    ("dribbling", 2),
    ("low_pass", 3),
    ("lofted_pass", 4),
    ("finishing", 5),
    ("place_kicking", 6),
    ("swerve", 7),
    ("heading", 8),
    ("defensive_prowess", 9),
    ("ball_winning", 10),
    ("kicking_power", 11),
    ("speed", 12),
    ("explosive_power", 13),
    ("body_control", 14),
    ("physical_contact", 15),
    ("jump", 16),
    ("goalkeeping", 17),
    ("catching", 18),
    ("clearing", 19),
    ("reflexes", 20),
    ("coverage", 21),
    ("stamina", 22),
    ("tight_possession", 23),
    ("aggression", 24),
];

// Each ability raised alone from a common base moves the overall of at
// least one position. The weights' terms are function pointers that do not
// name their ability, so the set they read is found behaviourally: an
// ability a row reads moves an overall (through its column's weights, or
// through the registered position's blend mean, which every ability row
// feeds), and one no row reads moves none; the
// sweep over all 25 `abilities()` slots is therefore the weights' set, and
// the hand list must equal it.
#[test]
fn each_ability_the_weights_read_moves_some_positions_overall() {
    for (version, read) in [(PesVersion::Pes19, 23), (PesVersion::Pes21, 25)] {
        let mut base = PlayerEntry::bare(version);
        base.positions.registered = 12;
        for index in 0..25 {
            base.stats.set_ability(index, 60);
        }
        let mut movers = Vec::new();
        for index in 0..25 {
            let mut player = base.clone();
            player.stats.set_ability(index, 99);
            let moved =
                (0..13).any(|position| player.overall_at(position) != base.overall_at(position));
            if moved {
                movers.push(index);
            }
        }
        let expected: Vec<usize> = READ[..read].iter().map(|(_, index)| *index).collect();
        assert_eq!(movers, expected, "{version:?}");
    }
}
