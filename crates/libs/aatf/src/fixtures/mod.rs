//! The per-ruleset fixtures (`spec/aatf_rules.md` "Development phase and
//! verification"): a known-legal team reports nothing, and each
//! known-violating fixture, a real team changed in its test by the
//! smallest edit that breaks one rule, reports exactly that rule's
//! violation. The base is the sample team (`sample/team.toml`: team 714
//! of the 2026 Summer Cup save, a PES 15 team legal under Spring 26, the
//! ruleset it was built for); each ruleset's module makes it legal under
//! its own rules first.

use std::collections::{BTreeMap, BTreeSet};

use pes_savefile::interchange::team_toml::TeamToml;
use pes_savefile::interchange::team_toml::labels::PLAYABLE_POSITIONS;
use pes_savefile::model::player::PlayerEntry;
use pes_savefile::model::tactics::TeamTactics;
use pes_savefile::model::team::TeamEntry;
use pes_version::PesVersion;

use crate::ruleset::{Card, PlayStyle, Position, Severity, Stat, WeakFoot};
use crate::team::records_from_team_toml;
use crate::values::TierValues;
use crate::violation::ViolationKind;
use crate::{PlayerView, Rules, TeamReading, TeamView, Violation};

mod autumn25;
mod dbc7;
mod interpreter;
mod official;
mod spring26;
mod ttc7;
mod vgl25;
mod vgl26;
mod vgl27;
mod vtl10;
mod vtl11;
mod vtl12f;

/// A team as records, what `apply_tier` writes into, viewed on demand.
struct Records {
    version: PesVersion,
    team: TeamEntry,
    players: Vec<PlayerEntry>,
}

impl Records {
    /// The sample team's records.
    fn sample() -> Records {
        let document = TeamToml::parse(include_str!("../../sample/team.toml"))
            .expect("the sample team parses");
        let (version, team, players) =
            records_from_team_toml(&document).expect("the sample team builds records");
        Records {
            version,
            team,
            players,
        }
    }

    /// The sample team's records on `version`: a Team TOML document is
    /// version-neutral, so setting its `pes_version` before the build
    /// gives the same team on another version (the VGL cups play on
    /// PES 21, whose presets can be fluid; PES 15's cannot).
    fn sample_on(version: PesVersion) -> Records {
        let mut document = TeamToml::parse(include_str!("../../sample/team.toml"))
            .expect("the sample team parses");
        document.pes_version = Some(version);
        let (version, team, players) = records_from_team_toml(&document)
            .expect("the sample team builds records on the version");
        Records {
            version,
            team,
            players,
        }
    }

    /// The records' view.
    fn view(&self) -> TeamView {
        TeamView::view(self.version, &self.team, Vec::new(), |id| {
            self.players.iter().find(|player| player.id == id)
        })
        .expect("the records view")
    }

    /// The record of roster `slot`.
    fn player_mut(&mut self, slot: u8) -> &mut PlayerEntry {
        let id = self.team.roster[usize::from(slot)].player_id;
        self.players
            .iter_mut()
            .find(|player| player.id == id)
            .unwrap_or_else(|| panic!("roster slot {slot} is filled"))
    }

    /// Writes tier `tier`'s targets into the record of roster `slot`
    /// (`Rules::apply_tier`), read from the team as it stands.
    fn apply_tier(&mut self, rules: &Rules, slot: u8, tier: &str) {
        let view = self.view();
        rules
            .apply_tier(
                &reading(rules, &view),
                player(&view, slot),
                tier,
                self.player_mut(slot),
            )
            .expect("the tier applies");
    }

    /// Gives the player at roster `slot` the skill cards `names`.
    fn give_skills(&mut self, slot: u8, names: &[&str]) {
        let player = self.player_mut(slot);
        for name in names {
            let Card::Skill(index) = card(name) else {
                unreachable!("a skill name")
            };
            player.skills.skills[usize::from(index)] = true;
        }
    }

    /// Re-registers two of the sample's left backs (slots 15 and 22) as right
    /// backs, the A moving with the registration, the first step of each
    /// VTL cup's legal team. Checks the sample's captain and goalkeepers
    /// too, which those teams keep.
    fn right_backs_for_vtl(&mut self) {
        assert_eq!(self.team.tactics.set_pieces.captain, 10);
        for slot in [0, 11] {
            assert_eq!(self.player_mut(slot).positions.registered, position("GK").0);
        }
        for slot in [15, 22] {
            let positions = &mut self.player_mut(slot).positions;
            assert_eq!(positions.registered, position("LB").0);
            positions.registered = position("RB").0;
            positions.playable[playable_at("LB")] = 0;
            positions.playable[playable_at("RB")] = 2;
        }
    }
}

/// Turns one of a team's automatic settings on.
type TurnOn = fn(&mut TeamTactics);

/// Turns each automatic setting of the `legal` team on, one at a time, and checks that `rules` report
/// it when it is one of `wanted_off`, and nothing when it is not.
fn check_support_settings(rules: &Rules, legal: &TeamView, wanted_off: &[&str]) {
    let settings: [(&str, TurnOn); 5] = [
        ("auto_substitution", |t| t.auto.substitution = Some(1)),
        ("auto_offside_trap", |t| t.auto.offside_trap = Some(true)),
        ("auto_preset_change", |t| t.auto.preset_change = Some(true)),
        ("auto_attack_defence_levels", |t| {
            t.auto.attack_defence_levels = Some(true);
        }),
        ("auto_lineup", |t| t.auto_lineup = Some(true)),
    ];
    for (setting, turn_on) in settings {
        let mut team = legal.clone();
        turn_on(&mut team.tactics);
        let expected = if wanted_off.contains(&setting) {
            vec![error(
                None,
                ViolationKind::TeamSetting {
                    label: "Support settings".to_string(),
                    setting: setting.to_string(),
                    wanted: false,
                },
            )]
        } else {
            Vec::new()
        };
        assert_eq!(problems(rules, &team), expected, "{setting}");
    }
}

/// Checks that `records` still rate the sample's golds (slots 2 and 10),
/// silvers (5, 9 and 20) and goalkeepers (0 and 11) as such, by their
/// dribbling.
fn assert_sample_tiers(records: &mut Records) {
    for (slot, dribbling) in [
        (2, 99),
        (10, 99),
        (5, 88),
        (9, 88),
        (20, 88),
        (0, 74),
        (11, 74),
    ] {
        let held = records.player_mut(slot).stats.dribbling;
        assert_eq!(held, dribbling, "slot {slot}");
    }
}

/// Breaks the player at roster `slot` of `records`, a team legal under
/// `rules`: his stats, form, injury resistance, weak foot and name. The
/// team is legal again once `tier`, his own, is applied to him.
fn assert_tier_applies(rules: &Rules, mut records: Records, tier: &str, slot: u8) {
    let entry = records.player_mut(slot);
    set_tier_record(entry, 55, 2, 3);
    entry.stats.weak_foot_usage = 0;
    entry.stats.weak_foot_accuracy = 0;
    entry.name = "NO COLOUR".to_string();
    assert!(
        !problems(rules, &records.view()).is_empty(),
        "{tier} {slot}"
    );
    records.apply_tier(rules, slot, tier);
    assert_eq!(problems(rules, &records.view()), vec![], "{tier} {slot}");
}

/// [`assert_tier_applies`] for every tier of `rules`, on the team `legal`
/// makes: `cases` holds each tier's id, in the file's order, and the roster
/// slot of a player of that tier.
fn assert_every_tier_applies(rules: &Rules, legal: fn() -> Records, cases: &[(&str, u8)]) {
    let tiers = rules.ruleset().tiers.iter().map(|tier| tier.id.as_str());
    assert!(
        tiers.eq(cases.iter().map(|(tier, _)| *tier)),
        "a case for every tier, in the file's order"
    );
    for &(tier, slot) in cases {
        assert_tier_applies(rules, legal(), tier, slot);
    }
}

/// `entry` at a tier's targets: every ability at `rate`, his form and
/// injury resistance set, weak foot kept (through `TierValues::write`,
/// which the fixtures then exercise too).
fn set_tier_record(entry: &mut PlayerEntry, rate: u8, form: u8, injury_resistance: u8) {
    TierValues {
        stats: (0..25u8).map(|index| (Stat(index), rate)).collect(),
        form,
        injury_resistance,
        weak_foot: WeakFoot {
            usage: entry.stats.weak_foot_usage + 1,
            accuracy: entry.stats.weak_foot_accuracy + 1,
        },
    }
    .write(entry);
}

/// The violations of `team` under `rules` that are not suggestions: what
/// a member must fix.
fn problems(rules: &Rules, team: &TeamView) -> Vec<Violation> {
    rules
        .check_team(team)
        .expect("the check runs")
        .violations
        .into_iter()
        .filter(|violation| violation.severity != Severity::Suggestion)
        .collect()
}

/// The player at roster `slot`.
fn player(team: &TeamView, slot: u8) -> &PlayerView {
    team.players
        .iter()
        .find(|player| player.slot == slot)
        .unwrap_or_else(|| panic!("roster slot {slot} is filled"))
}

/// `team` read under `rules` (`Rules::team_reading`), for the per-player
/// calls about it.
fn reading(rules: &Rules, team: &TeamView) -> TeamReading {
    rules.team_reading(team.clone()).expect("the team reads")
}

/// The id of the tier `rules` recognizes roster `slot`'s player of the
/// reading's team as (`Rules::player_tier`), `None` for no tier.
fn tier_of<'r>(rules: &'r Rules, reading: &TeamReading, slot: u8) -> Option<&'r str> {
    rules
        .player_tier(reading, player(reading.team(), slot))
        .expect("the call runs")
        .map(|tier| tier.id.as_str())
}

/// The player at roster `slot`, to edit.
fn player_mut(team: &mut TeamView, slot: u8) -> &mut PlayerView {
    team.players
        .iter_mut()
        .find(|player| player.slot == slot)
        .unwrap_or_else(|| panic!("roster slot {slot} is filled"))
}

/// `player` at a tier's targets: every ability the version has at `rate`,
/// his form and injury resistance set; cards and weak foot untouched.
fn set_tier(player: &mut PlayerView, rate: u8, form: u8, injury_resistance: u8) {
    for ability in player.abilities.iter_mut().flatten() {
        *ability = rate;
    }
    player.form = form;
    player.injury_resistance = injury_resistance;
}

/// `p` registered at `registered`, rated A there and at each of
/// `others`, every other position C.
fn rated_a_at(p: &mut PlayerView, registered: &str, others: &[&str]) {
    p.position = Some(position(registered));
    p.ratings = [0; 13];
    for name in std::iter::once(&registered).chain(others) {
        p.ratings[usize::from(position(name).0)] = 2;
    }
}

/// The suggestions alone, for roster `slot`, as kinds.
fn suggestions_for(rules: &Rules, team: &TeamView, slot: u8) -> Vec<ViolationKind> {
    rules
        .check_team(team)
        .expect("the check runs")
        .violations
        .into_iter()
        .filter(|violation| violation.severity == Severity::Suggestion)
        .filter(|violation| violation.slot == Some(slot))
        .map(|violation| violation.kind)
        .collect()
}

/// An error-severity violation on roster `slot` (`None`: the team).
fn error(slot: Option<u8>, kind: ViolationKind) -> Violation {
    Violation {
        slot,
        severity: Severity::Error,
        kind,
    }
}

/// A warning on roster `slot`.
fn warning(slot: u8, kind: ViolationKind) -> Violation {
    Violation {
        slot: Some(slot),
        severity: Severity::Warning,
        kind,
    }
}

/// A `BracketQuota` of height system `system`, `players` its players as
/// (roster slot, height read).
fn quota(system: &str, bracket: &str, count: u8, quota: u8, players: &[(u8, u8)]) -> Violation {
    error(
        None,
        ViolationKind::BracketQuota {
            system: system.to_string(),
            bracket: bracket.to_string(),
            count,
            quota,
            players: players.to_vec(),
        },
    )
}

/// A `Height` violation's kind: `height` in no bracket, `fits` the
/// heights it could take, `room` whether they are the brackets with room.
fn no_bracket(height: u8, fits: &[(u8, u8)], room: bool) -> ViolationKind {
    ViolationKind::Height {
        height,
        fits: fits.to_vec(),
        room,
    }
}

/// A `Custom` violation on roster `slot` (`None`: the team).
fn custom(slot: Option<u8>, text: &str) -> Violation {
    error(
        slot,
        ViolationKind::Custom {
            text: text.to_string(),
        },
    )
}

/// An `Unused` suggestion's kind.
fn unused(allowance: &str, used: u8, allowed: u8) -> ViolationKind {
    ViolationKind::Unused {
        allowance: allowance.to_string(),
        used,
        allowed,
    }
}

/// The card `name` names.
fn card(name: &str) -> Card {
    Card::try_from(name.to_string()).expect("a card name")
}

/// The position `name` names.
fn position(name: &str) -> Position {
    Position::try_from(name.to_string()).expect("a position name")
}

/// The playing style `name` names.
fn play_style(name: &str) -> PlayStyle {
    PlayStyle::try_from(name.to_string()).expect("a playing style name")
}

/// The ability stat `name` names.
fn stat(name: &str) -> Stat {
    Stat::try_from(name.to_string()).expect("a stat name")
}

/// A `Special` violation's kind.
fn special(label: &str, text: &str) -> ViolationKind {
    ViolationKind::Special {
        label: label.to_string(),
        text: text.to_string(),
    }
}

/// The index in `entry`'s `playable` table (the save's order, not the
/// position table's) of position `name`.
fn playable_at(name: &str) -> usize {
    PLAYABLE_POSITIONS
        .iter()
        .position(|index| *index == usize::from(position(name).0))
        .expect("a position")
}

/// One tier's economy on one member, as `card_limits` and `tier_values`
/// report it: (roster slot, tier id, card limit, A positions, the exact
/// free counts, weak foot usage and accuracy). `max_a_positions` is
/// expected unset.
type Economy<'a> = (u8, &'a str, i8, u8, &'a [(&'a str, u8)], (u8, u8));

/// Asserts each row of `rows` against `rules` on `team`: the `free` map
/// compared whole, so a group the row does not name fails too.
fn assert_economy(rules: &Rules, team: &TeamView, rows: &[Economy]) {
    let reading = reading(rules, team);
    for &(slot, tier, limit, a_positions, expected_free, (usage, accuracy)) in rows {
        let limits = rules
            .card_limits(&reading, team.player(slot).expect("filled"), tier)
            .expect("limits");
        assert_eq!(
            (limits.limit, limits.a_positions, limits.max_a_positions),
            (limit, a_positions, None),
            "{tier} (slot {slot})"
        );
        let expected_free: BTreeMap<String, u8> = expected_free
            .iter()
            .map(|(group, count)| (group.to_string(), *count))
            .collect();
        assert_eq!(limits.free, expected_free, "{tier} (slot {slot})");
        let weak_foot = rules
            .tier_values(&reading, team.player(slot).expect("filled"), tier)
            .expect("values")
            .weak_foot;
        assert_eq!(
            (weak_foot.usage, weak_foot.accuracy),
            (usage, accuracy),
            "{tier} (slot {slot})"
        );
    }
}

/// Every embedded data block, by its file's name.
pub(crate) const DATA_BLOCKS: [(&str, &str); 11] = [
    ("autumn26", include_str!("../../rulesets/autumn26.rhai")),
    ("autumn25", include_str!("../../rulesets/autumn25.rhai")),
    ("spring26", include_str!("../../rulesets/spring26.rhai")),
    ("vgl25", include_str!("../../rulesets/vgl25.rhai")),
    ("vgl26", include_str!("../../rulesets/vgl26.rhai")),
    ("vgl27", include_str!("../../rulesets/vgl27.rhai")),
    ("vtl10", include_str!("../../rulesets/vtl10.rhai")),
    ("vtl11", include_str!("../../rulesets/vtl11.rhai")),
    ("vtl12f", include_str!("../../rulesets/vtl12f.rhai")),
    ("ttc7", include_str!("../../rulesets/ttc7.rhai")),
    ("dbc7", include_str!("../../rulesets/dbc7.rhai")),
];

/// `player_tier` answers `None` on exactly the slots `check_team`
/// reports `NoTier` for: every embedded data block, the sample team on
/// three versions, every slot.
#[test]
fn player_tier_is_none_exactly_where_check_team_reports_no_tier() {
    let (mut none, mut some) = (0usize, 0usize);
    for (name, block) in DATA_BLOCKS {
        let rules = Rules::from_data_block(block).unwrap_or_else(|e| panic!("{name}: {e}"));
        for version in [PesVersion::Pes15, PesVersion::Pes17, PesVersion::Pes21] {
            let team = Records::sample_on(version).view();
            let reported: BTreeSet<u8> = rules
                .check_team(&team)
                .unwrap_or_else(|e| panic!("{name} {version:?}: {e}"))
                .violations
                .iter()
                .filter_map(|v| {
                    if matches!(v.kind, ViolationKind::NoTier { .. }) {
                        v.slot
                    } else {
                        None
                    }
                })
                .collect();
            let mut unanswered = BTreeSet::new();
            let reading = reading(&rules, &team);
            for p in &team.players {
                if tier_of(&rules, &reading, p.slot).is_some() {
                    some += 1;
                } else {
                    none += 1;
                    unanswered.insert(p.slot);
                }
            }
            assert_eq!(reported, unanswered, "{name} {version:?}");
        }
    }
    assert!(none > 0 && some > 0, "{none} `None`, {some} `Some`");
}

/// A registered goalkeeper rated under every tier's target is read as a
/// goalkeeper, not as the regular the search ends on: every data block
/// with a tier for goalkeepers, at 180 cm, the one height VGL26 takes a
/// regular at, and on either side of it.
#[test]
fn a_goalkeeper_under_every_target_is_read_as_one() {
    let sample = TeamView::sample_team();
    let mut read = 0;
    for (name, block) in DATA_BLOCKS {
        let rules = Rules::from_data_block(block).unwrap_or_else(|e| panic!("{name}: {e}"));
        let tiers = &rules.ruleset().tiers;
        let Some(tier) = tiers
            .iter()
            .find(|tier| tier.when.positions == [position("GK")])
        else {
            continue;
        };
        read += 1;
        for height in [175, 180, 185] {
            let mut team = sample.clone();
            let goalkeeper = player_mut(&mut team, 0);
            assert_eq!(goalkeeper.position, Some(position("GK")));
            goalkeeper.height = height;
            set_tier(goalkeeper, 40, 4, 1);
            assert_eq!(
                tier_of(&rules, &reading(&rules, &team), 0),
                Some(tier.id.as_str()),
                "{name} at {height} cm"
            );
        }
    }
    assert!(read > 0, "a data block has a tier for goalkeepers");
}

/// A team's reading names the height system `check_team` reads it under:
/// every embedded data block, the sample team on three versions.
#[test]
fn team_reading_names_the_system_check_team_reads_the_team_under() {
    let mut systems = BTreeSet::new();
    for (name, block) in DATA_BLOCKS {
        let rules = Rules::from_data_block(block).unwrap_or_else(|e| panic!("{name}: {e}"));
        for version in [PesVersion::Pes15, PesVersion::Pes17, PesVersion::Pes21] {
            let team = Records::sample_on(version).view();
            let checked = rules
                .check_team(&team)
                .unwrap_or_else(|e| panic!("{name} {version:?}: {e}"))
                .height_system;
            let read = reading(&rules, &team).height_system().cloned();
            assert_eq!(read, checked, "{name} {version:?}");
            systems.insert(read);
        }
    }
    assert!(
        systems.len() > 1,
        "premise: the cases tell systems apart: {systems:?}"
    );
}
