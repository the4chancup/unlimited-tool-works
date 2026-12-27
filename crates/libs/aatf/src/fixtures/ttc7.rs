//! Tag Team Cup 7's fixtures, on the sample team as PES 2017 holds it, the
//! game the cup is played on. Every expected number is the cup's rules
//! page's, never read from the ruleset.
//!
//! The legal team, by roster slot:
//!
//! | Height | Regulars | Goalkeeper | Silvers | Golds |
//! |---|---|---|---|---|
//! | 194 | 1, 6, 8, 14, 17, 19 | | | |
//! | 185 | | 0, at 189 | 5, 9, 16 | 2, 10 |
//! | 180 | 7, 12, 13, 18, 21 | | | |
//! | 175 | 3, 4, 15, 22 | 11 | 20 | |
//!
//! Slot 10 is the captain. The silver who does not start is 16, a CMF as
//! the starter 12 is.

use super::*;
use crate::ruleset::{Universal, WeightRule};
use pes_savefile::interchange::team_toml::labels::ABILITY_STATS;
use pes_savefile::model::tactics::TeamTactics;

/// The Tag Team Cup 7 data block.
const TTC7: &str = include_str!("../../rulesets/ttc7.rhai");

/// Skill cards that cost one each: no trick card, no Captaincy.
const PAID_SKILLS: [&str; 8] = [
    "one_touch_pass",
    "weighted_pass",
    "man_marking",
    "super_sub",
    "track_back",
    "first_time_shot",
    "long_range_drive",
    "outside_curler",
];

/// COM styles, one more than a gold has free.
const COM_STYLES: [&str; 3] = ["trickster", "mazing_run", "speeding_bullet"];

/// The page's eight free trick cards.
const TRICK_CARDS: [&str; 8] = [
    "scissors_feint",
    "flip_flap",
    "marseille_turn",
    "sombrero",
    "cut_behind_and_turn",
    "scotch_move",
    "rabona",
    "malicia",
];

/// Tag Team Cup 7's rules loaded.
fn rules() -> Rules {
    Rules::from_data_block(TTC7).expect("Tag Team Cup 7 loads")
}

/// The legal team's records. Every player gets his tier written, even one
/// whom the sample already rates like it: the sample is a PES 2015 team,
/// and the stats that game lacks are 0 on PES 2017.
fn legal_records() -> Records {
    let mut records = Records::sample_on(PesVersion::Pes17);
    let rules = rules();
    for (tier, height, slots) in [
        ("gold", 185, &[2, 10][..]),
        ("silver", 185, &[5, 9, 16]),
        ("silver", 175, &[20]),
        ("goalkeeper", 189, &[0]),
        ("goalkeeper", 175, &[11]),
        ("regular", 194, &[1, 6, 8, 14, 17, 19]),
        ("regular", 180, &[7, 12, 13, 18, 21]),
        ("regular", 175, &[3, 4, 15, 22]),
    ] {
        for &slot in slots {
            records.player_mut(slot).basic.height = height;
            records.apply_tier(&rules, slot, tier);
        }
    }
    records
}

/// `legal_records` viewed.
fn legal_team() -> TeamView {
    legal_records().view()
}

/// A copy of `team` with `edit` applied to the player at `slot`.
fn edited(team: &TeamView, slot: u8, edit: impl FnOnce(&mut PlayerView)) -> TeamView {
    let mut team = team.clone();
    edit(player_mut(&mut team, slot));
    team
}

/// A copy of `team` with the players of `heights`, as (roster slot,
/// height), at those heights.
fn at_heights(team: &TeamView, heights: &[(u8, u8)]) -> TeamView {
    let mut team = team.clone();
    for &(slot, height) in heights {
        player_mut(&mut team, slot).height = height;
    }
    team
}

/// Puts `substitute` in the starting eleven, in `starter`'s place.
fn substitute(team: &mut TeamView, starter: u8, substitute: u8) {
    let index = eleven_index(team, starter);
    team.tactics.starting_eleven[index] = substitute;
}

/// Where in the starting eleven the player at roster `slot` stands.
fn eleven_index(team: &TeamView, slot: u8) -> usize {
    team.tactics
        .starting_eleven
        .iter()
        .position(|starter| *starter == slot)
        .unwrap_or_else(|| panic!("slot {slot} starts"))
}

/// Gives `p` the first `skills` of `PAID_SKILLS` and the first `com` of
/// `COM_STYLES`, and no other card.
fn hold(p: &mut PlayerView, skills: u8, com: u8) {
    p.cards = PAID_SKILLS[..usize::from(skills)]
        .iter()
        .chain(&COM_STYLES[..usize::from(com)])
        .map(|name| card(name))
        .collect();
}

/// Sets every ability `p` has to `value`.
fn set_stats(p: &mut PlayerView, value: u8) {
    for ability in p.abilities.iter_mut().flatten() {
        *ability = value;
    }
}

/// Sets both halves of `p`'s weak foot to `value`.
fn set_weak_foot(p: &mut PlayerView, value: u8) {
    p.weak_foot_usage = value;
    p.weak_foot_accuracy = value;
}

/// The `Cards` violation on roster `slot`.
fn over_the_cards(slot: u8, non_free: u8, limit: i8) -> Violation {
    error(Some(slot), ViolationKind::Cards { non_free, limit })
}

/// The `TierCount` violation of `tier`.
fn tier_count(tier: &str, count: u8, expected: u8) -> Violation {
    error(
        None,
        ViolationKind::TierCount {
            tier: tier.to_string(),
            count,
            expected,
        },
    )
}

/// The `Stat` violations of the player at roster `slot` with every ability
/// PES 2017 has at `value` where the page says `target`, those of `legal`
/// left out.
fn stats_off(slot: u8, value: u8, target: u8, legal: &[&str]) -> Vec<Violation> {
    ABILITY_STATS
        .into_iter()
        .filter(|name| !["tight_possession", "aggression"].contains(name))
        .filter(|name| !legal.contains(name))
        .map(|name| {
            error(
                Some(slot),
                ViolationKind::Stat {
                    stat: stat(name),
                    value,
                    target,
                    at_most: ["attacking_prowess", "defensive_prowess"].contains(&name),
                },
            )
        })
        .collect()
}

/// Checks the cards of the players of `rows`, as (roster slot, card limit,
/// free COM styles). All of them at their limit with their free COM styles
/// held report nothing. A skill more, or a COM style more, puts each one
/// card over.
fn assert_card_limits(rules: &Rules, team: &TeamView, rows: &[(u8, u8, u8)]) {
    let mut at_limit = team.clone();
    for &(slot, limit, com) in rows {
        hold(player_mut(&mut at_limit, slot), limit, com);
    }
    assert_eq!(problems(rules, &at_limit), vec![]);
    for &(slot, limit, com) in rows {
        let signed_limit = i8::try_from(limit).expect("a small limit");
        for (skills, styles) in [(limit + 1, com), (limit, com + 1)] {
            let team = edited(&at_limit, slot, |p| hold(p, skills, styles));
            assert_eq!(
                problems(rules, &team),
                vec![over_the_cards(slot, limit + 1, signed_limit)],
                "slot {slot}, {skills} skills and {styles} COM styles"
            );
        }
    }
}

#[test]
fn the_legal_team_reports_nothing() {
    let rules = rules();
    assert_eq!(rules.ruleset().name, "Tag Team Cup 7");
    assert_eq!(problems(&rules, &legal_team()), vec![]);
}

// ---- Tiers

#[test]
fn apply_tier_then_check_reports_nothing_for_every_tier() {
    assert_every_tier_applies(
        &rules(),
        legal_records,
        &[
            ("gold", 2),
            ("silver", 5),
            ("goalkeeper", 0),
            ("regular", 12),
        ],
    );
}

/// Every stat is exact but the two prowess stats, which may be lower. The
/// lowered players keep their dribbling: a silver with every stat at 88
/// would be read as a regular. 99 is the game's highest, so no gold is
/// raised.
#[test]
fn each_tiers_stats_are_exact_but_for_a_lower_prowess() {
    let rules = rules();
    let legal = legal_team();
    let dribbling = usize::from(stat("dribbling").0);
    for (slot, rate) in [(2, 99), (5, 89), (12, 77), (0, 77)] {
        let lowered = edited(&legal, slot, |p| {
            set_stats(p, rate - 1);
            p.abilities[dribbling] = Some(rate);
        });
        assert_eq!(
            problems(&rules, &lowered),
            stats_off(
                slot,
                rate - 1,
                rate,
                &["dribbling", "attacking_prowess", "defensive_prowess"]
            ),
            "slot {slot} lowered"
        );
        if rate < 99 {
            let raised = edited(&legal, slot, |p| set_stats(p, rate + 1));
            assert_eq!(
                problems(&rules, &raised),
                stats_off(slot, rate + 1, rate, &[]),
                "slot {slot} raised"
            );
        }
    }
}

/// 8 is the game's highest form, so no medal's is raised.
#[test]
fn form_is_8_for_medals_and_4_for_the_others() {
    let rules = rules();
    let legal = legal_team();
    let mut at_target = legal.clone();
    for (slot, form) in [(2, 8), (5, 8), (12, 4), (0, 4)] {
        player_mut(&mut at_target, slot).form = form;
    }
    assert_eq!(problems(&rules, &at_target), vec![]);
    for (slot, value, target) in [
        (2, 7, 8),
        (5, 7, 8),
        (12, 3, 4),
        (12, 5, 4),
        (0, 3, 4),
        (0, 5, 4),
    ] {
        assert_eq!(
            problems(&rules, &edited(&legal, slot, |p| p.form = value)),
            vec![error(Some(slot), ViolationKind::Form { value, target })],
            "slot {slot}"
        );
    }
}

/// 3 is the game's highest injury resistance, so no gold's is raised.
#[test]
fn injury_resistance_is_at_most_3_2_and_1() {
    let rules = rules();
    let legal = legal_team();
    for values in [
        [(2, 3), (5, 2), (12, 1), (0, 1)],
        [(2, 1), (5, 1), (12, 1), (0, 1)],
    ] {
        let mut team = legal.clone();
        for (slot, value) in values {
            player_mut(&mut team, slot).injury_resistance = value;
        }
        assert_eq!(problems(&rules, &team), vec![], "{values:?}");
    }
    for (slot, max) in [(5, 2), (12, 1), (0, 1)] {
        let value = max + 1;
        assert_eq!(
            problems(
                &rules,
                &edited(&legal, slot, |p| p.injury_resistance = value)
            ),
            vec![error(
                Some(slot),
                ViolationKind::InjuryResistance { value, max }
            )],
            "slot {slot}"
        );
    }
}

/// The medals here stand over 175 cm. Those at 175 or below are in
/// `at_175_cm_or_below_every_allowance_grows`.
#[test]
fn weak_foot_is_free_for_medals_and_at_most_2_for_the_others() {
    let rules = rules();
    let legal = legal_team();
    for values in [
        [(2, 4), (5, 4), (12, 2), (0, 2)],
        [(2, 1), (5, 1), (12, 1), (0, 1)],
    ] {
        let mut team = legal.clone();
        for (slot, value) in values {
            set_weak_foot(player_mut(&mut team, slot), value);
        }
        assert_eq!(problems(&rules, &team), vec![], "{values:?}");
    }
    for slot in [12, 0] {
        assert_eq!(
            problems(&rules, &edited(&legal, slot, |p| p.weak_foot_usage = 3)),
            vec![error(
                Some(slot),
                ViolationKind::WeakFootUsage { value: 3, max: 2 }
            )]
        );
        assert_eq!(
            problems(&rules, &edited(&legal, slot, |p| p.weak_foot_accuracy = 3)),
            vec![error(
                Some(slot),
                ViolationKind::WeakFootAccuracy { value: 3, max: 2 }
            )]
        );
    }
}

// ---- Counts

/// Two golds, four silvers and seventeen regulars: a substitute made a
/// gold or a silver, and a gold made a regular.
#[test]
fn a_medal_too_many_or_too_few_is_refused() {
    let rules = rules();
    let legal = legal_team();
    for (slot, (rate, form, injury_resistance), expected) in [
        (
            7,
            (99, 8, 3),
            [tier_count("gold", 3, 2), tier_count("regular", 16, 17)],
        ),
        (
            7,
            (89, 8, 2),
            [tier_count("silver", 5, 4), tier_count("regular", 16, 17)],
        ),
        (
            2,
            (77, 4, 1),
            [tier_count("gold", 1, 2), tier_count("regular", 18, 17)],
        ),
    ] {
        let team = edited(&legal, slot, |p| {
            set_tier(p, rate, form, injury_resistance);
            set_weak_foot(p, 2);
            hold(p, 0, 0);
        });
        assert_eq!(
            problems(&rules, &team),
            expected,
            "slot {slot} rated {rate}"
        );
    }
}

/// A third goalkeeper in a regular's place leaves seventeen regulars.
#[test]
fn a_goalkeeper_counts_among_the_regulars() {
    let team = edited(&legal_team(), 7, |p| {
        rated_a_at(p, "GK", &[]);
        hold(p, 0, 0);
    });
    assert_eq!(problems(&rules(), &team), vec![]);
}

// ---- Cards

/// Each tier's cards, A positions, free COM styles and weak foot, over 175
/// cm and at 175. The gold at 175 trades heights with the silver there.
#[test]
fn each_tiers_economy_is_the_pages() {
    let rules = rules();
    let legal = legal_team();
    assert_economy(
        &rules,
        &legal,
        &[
            (2, "gold", 6, 2, &[("com", 2)], (4, 4)),
            (5, "silver", 5, 2, &[("com", 1)], (4, 4)),
            (0, "goalkeeper", 3, 1, &[], (2, 2)),
            (12, "regular", 4, 2, &[], (2, 2)),
            (20, "silver", 6, 3, &[("com", 1)], (4, 4)),
            (11, "goalkeeper", 4, 1, &[], (4, 4)),
            (3, "regular", 5, 3, &[], (4, 4)),
        ],
    );
    assert_economy(
        &rules,
        &at_heights(&legal, &[(2, 175), (20, 185)]),
        &[(2, "gold", 7, 3, &[("com", 2)], (4, 4))],
    );
}

#[test]
fn each_tier_over_175_cm_is_held_to_its_cards() {
    assert_card_limits(
        &rules(),
        &legal_team(),
        &[(2, 6, 2), (5, 5, 1), (0, 3, 0), (12, 4, 0)],
    );
}

/// The eight trick cards cost nothing together, on a regular at his limit:
/// twelve skill cards, over the ten the 4cc's own cup allows. No tier makes
/// another card free.
#[test]
fn the_eight_trick_cards_are_free_and_no_other_card_is() {
    let rules = rules();
    let legal = legal_team();
    let team = edited(&legal, 12, |p| {
        hold(p, 4, 0);
        p.cards.extend(TRICK_CARDS.map(card));
    });
    assert_eq!(problems(&rules, &team), vec![]);
    let legal_reading = reading(&rules, &legal);
    for (slot, tier) in [
        (2, "gold"),
        (5, "silver"),
        (0, "goalkeeper"),
        (12, "regular"),
    ] {
        let free: BTreeSet<Card> = rules
            .card_limits(&legal_reading, player(&legal, slot), tier)
            .expect("limits")
            .free_cards
            .into_iter()
            .collect();
        assert_eq!(free, BTreeSet::from(TRICK_CARDS.map(card)), "{tier}");
    }
}

/// A regular at his limit pays for Captaincy, until he is the captain.
#[test]
fn the_captaincy_card_is_free_for_the_captain_alone() {
    let rules = rules();
    let mut team = edited(&legal_team(), 12, |p| {
        hold(p, 4, 0);
        p.cards.push(card("captaincy"));
    });
    assert_eq!(team.captain, Some(10));
    assert_eq!(problems(&rules, &team), vec![over_the_cards(12, 5, 4)]);
    team.captain = Some(12);
    assert_eq!(problems(&rules, &team), vec![]);
}

// ---- A positions

/// One extra A position is free, two at 175 cm or below, and each one after
/// takes a card off the limit. So a regular with no card may have five
/// extra, four of them traded, and not six.
#[test]
fn an_extra_a_position_past_the_free_ones_costs_a_card() {
    let rules = rules();
    let legal = legal_team();
    for (slot, registered, extra, skills, over) in [
        (12, "CMF", &["DMF"][..], 4, None),
        (12, "CMF", &["DMF", "AMF"], 4, Some(3)),
        (12, "CMF", &["DMF", "AMF", "LMF", "RMF", "SS"], 0, None),
        (
            12,
            "CMF",
            &["DMF", "AMF", "LMF", "RMF", "SS", "CF"],
            0,
            Some(-1),
        ),
        (5, "CMF", &["DMF", "AMF"], 5, Some(4)),
        (2, "CF", &["SS", "AMF"], 6, Some(5)),
        (3, "RB", &["CB", "LB"], 5, None),
        (3, "RB", &["CB", "LB", "DMF"], 5, Some(4)),
        (20, "CB", &["DMF", "LB", "RB"], 6, Some(5)),
    ] {
        let team = edited(&legal, slot, |p| {
            rated_a_at(p, registered, extra);
            hold(p, skills, 0);
        });
        let expected: Vec<Violation> = over
            .map(|limit| over_the_cards(slot, skills, limit))
            .into_iter()
            .collect();
        assert_eq!(
            problems(&rules, &team),
            expected,
            "slot {slot}, A at {extra:?} too"
        );
    }
}

/// An outfielder's extra A is never GK, and neither goalkeeper, at 189 or at
/// 175 cm, has an extra one.
#[test]
fn an_a_at_gk_is_a_players_only_a() {
    let rules = rules();
    let legal = legal_team();
    for (slot, extra, outfield) in [(12, "GK", "CMF"), (0, "CB", "CB"), (11, "CB", "CB")] {
        let team = edited(&legal, slot, |p| {
            p.ratings[usize::from(position(extra).0)] = 2;
        });
        assert_eq!(
            problems(&rules, &team),
            vec![error(
                Some(slot),
                ViolationKind::GkSecondA {
                    rated_a: vec![position(outfield)]
                }
            )],
            "slot {slot}"
        );
    }
}

#[test]
fn a_b_rating_is_refused() {
    let dmf = position("DMF");
    let team = edited(&legal_team(), 12, |p| p.ratings[usize::from(dmf.0)] = 1);
    assert_eq!(
        problems(&rules(), &team),
        vec![error(
            Some(12),
            ViolationKind::BRating { rated_b: vec![dmf] }
        )]
    );
}

// ---- At 175 cm or below

/// A regular, a goalkeeper and a silver of the lowest bracket, each with all
/// it gives him: cards, A positions, weak foot 4/4 and, but for the silver,
/// every stat 6 higher.
#[test]
fn at_175_cm_or_below_every_allowance_grows() {
    let rules = rules();
    let mut team = legal_team();
    let regular = player_mut(&mut team, 3);
    set_tier(regular, 83, 4, 1);
    hold(regular, 5, 0);
    rated_a_at(regular, "RB", &["CB", "LB"]);
    let goalkeeper = player_mut(&mut team, 11);
    set_tier(goalkeeper, 83, 4, 1);
    hold(goalkeeper, 4, 0);
    let silver = player_mut(&mut team, 20);
    hold(silver, 6, 1);
    rated_a_at(silver, "CB", &["DMF", "LB"]);
    for height in [175, 174, 155] {
        for slot in [3, 11, 20] {
            let p = player_mut(&mut team, slot);
            p.height = height;
            // Within the weight rule at each of the three heights.
            p.weight = 60;
            set_weak_foot(p, 4);
        }
        assert_eq!(problems(&rules, &team), vec![], "{height} cm");
    }
}

/// The gold stands in the silver's place in the bracket.
#[test]
fn each_tier_at_175_cm_is_held_to_one_card_more() {
    assert_card_limits(
        &rules(),
        &at_heights(&legal_team(), &[(2, 175), (20, 185)]),
        &[(2, 7, 2), (11, 4, 0), (3, 5, 0)],
    );
}

/// The bonus is optional, 77 being legal as well as 83, and it is on every
/// stat or on none: with a single one at 83, the others are under theirs,
/// but for the two prowess ones. Past 83 a stat is
/// over it, a prowess included. A silver at 175 cm and a regular at 180 get
/// none. A gold at 175 gets none either, which only the suggestions can
/// show: he is at the game's highest already.
#[test]
fn only_non_medals_at_175_cm_or_below_have_higher_stats() {
    let rules = rules();
    let legal = legal_team();
    let mut team = legal.clone();
    for slot in [3, 11] {
        let p = player_mut(&mut team, slot);
        set_tier(p, 77, 4, 1);
        assert_eq!(p.height, 175);
    }
    assert_eq!(problems(&rules, &team), vec![], "at 77");
    let one_at_83 = edited(&team, 3, |p| {
        p.abilities[usize::from(stat("dribbling").0)] = Some(83);
    });
    assert_eq!(
        problems(&rules, &one_at_83),
        stats_off(
            3,
            77,
            83,
            &["dribbling", "attacking_prowess", "defensive_prowess"]
        ),
        "one at 83"
    );
    let mut expected = vec![];
    for slot in [3, 11] {
        let p = player_mut(&mut team, slot);
        set_tier(p, 83, 4, 1);
        for (name, at_most) in [("attacking_prowess", true), ("dribbling", false)] {
            p.abilities[usize::from(stat(name).0)] = Some(84);
            expected.push(error(
                Some(slot),
                ViolationKind::Stat {
                    stat: stat(name),
                    value: 84,
                    target: 83,
                    at_most,
                },
            ));
        }
    }
    assert_eq!(problems(&rules, &team), expected, "past 83");
    for (slot, height, value, target) in [(20, 175, 95, 89), (12, 180, 83, 77)] {
        let team = edited(&legal, slot, |p| {
            assert_eq!(p.height, height);
            set_stats(p, value);
        });
        assert_eq!(
            problems(&rules, &team),
            stats_off(slot, value, target, &[]),
            "slot {slot}"
        );
    }
    let gold_at_175 = at_heights(&legal, &[(2, 175), (20, 185)]);
    assert!(
        !suggestions_for(&rules, &gold_at_175, 2)
            .iter()
            .any(|kind| matches!(kind, ViolationKind::UnusedChoice { .. }))
    );
}

// ---- Heights

/// The other two quotas are held by the legal team, which meets all four.
#[test]
fn a_194_moved_to_185_breaks_both_quotas() {
    assert_eq!(
        problems(&rules(), &at_heights(&legal_team(), &[(8, 185)])),
        vec![
            quota(
                "red",
                "tall",
                7,
                6,
                &[
                    (0, 185),
                    (2, 185),
                    (5, 185),
                    (8, 185),
                    (9, 185),
                    (10, 185),
                    (16, 185)
                ]
            ),
            quota(
                "red",
                "giant",
                5,
                6,
                &[(1, 194), (6, 194), (14, 194), (17, 194), (19, 194)]
            ),
        ]
    );
}

/// On both sides of each bracket, and an outfielder at the goalkeepers' 189
/// cm. Out of the lowest bracket a regular's weak foot is at most 2/2 again,
/// so it is lowered too.
#[test]
fn a_height_between_the_brackets_is_refused() {
    let rules = rules();
    let legal = legal_team();
    let manlets = [(4, 175), (11, 175), (15, 175), (20, 175), (22, 175)];
    let mids = [(12, 180), (13, 180), (18, 180), (21, 180)];
    let talls = [(0, 185), (2, 185), (5, 185), (9, 185), (10, 185)];
    let giants = [(1, 194), (6, 194), (14, 194), (17, 194), (19, 194)];
    for (slot, height, fits, bracket, quota_of, left) in [
        (3, 176, (0, 175), "manlet", 6, &manlets[..]),
        (7, 179, (180, 180), "mid", 5, &mids),
        (7, 181, (180, 180), "mid", 5, &mids),
        (16, 184, (185, 185), "tall", 6, &talls),
        (16, 186, (185, 185), "tall", 6, &talls),
        (16, 189, (185, 185), "tall", 6, &talls),
        (8, 193, (194, 194), "giant", 6, &giants),
        (8, 195, (194, 194), "giant", 6, &giants),
    ] {
        let team = edited(&legal, slot, |p| {
            p.height = height;
            set_weak_foot(p, 2);
        });
        assert_eq!(
            problems(&rules, &team),
            vec![
                error(Some(slot), no_bracket(height, &[fits], true)),
                quota("red", bracket, quota_of - 1, quota_of, left),
            ],
            "{height} cm"
        );
    }
}

#[test]
fn the_lowest_height_is_155_cm() {
    let rules = rules();
    let too_short = special("The lowest height is 155cm", "make him 155cm or taller");
    for (height, expected) in [(155, vec![]), (154, vec![error(Some(3), too_short)])] {
        let team = edited(&legal_team(), 3, |p| {
            p.height = height;
            // Within the weight rule at both heights.
            p.weight = 60;
        });
        assert_eq!(problems(&rules, &team), expected, "{height} cm");
    }
}

/// Each medal trades heights with a 194 cm regular, so the quotas are met.
#[test]
fn a_medal_at_194_cm_is_refused() {
    let rules = rules();
    let legal = legal_team();
    for slot in [2, 5] {
        assert_eq!(
            problems(&rules, &at_heights(&legal, &[(slot, 194), (8, 185)])),
            vec![error(
                Some(slot),
                special("Medals cannot be 194cm", "make him 185cm or lower")
            )],
            "slot {slot}"
        );
    }
}

/// The legal team has the goalkeeper who counts at 185 cm, slot 0 at 189. A
/// regular makes room for him at 194.
#[test]
fn a_goalkeeper_stands_at_189_cm_for_185_and_may_stand_at_194() {
    let rules = rules();
    let legal = legal_team();
    assert_eq!(
        problems(&rules, &at_heights(&legal, &[(0, 185)])),
        vec![error(
            Some(0),
            special("Tall goalkeepers are 189", "make him 189cm")
        )]
    );
    assert_eq!(
        problems(&rules, &at_heights(&legal, &[(0, 194), (8, 185)])),
        vec![]
    );
}

// ---- Medals in goal and on the pitch

/// A gold and a silver registered at GK, rated A there and at the
/// goalkeepers' 189 cm, are still read as a gold and a silver: the medal
/// tiers come before the goalkeepers'. Both are substitutes, the gold by
/// giving his place to a regular who can play there, or the first preset
/// would field him away from his A.
#[test]
fn a_medal_cannot_be_a_goalkeeper() {
    let rules = rules();
    let mut gold_benched = legal_team();
    rated_a_at(player_mut(&mut gold_benched, 1), "CF", &[]);
    substitute(&mut gold_benched, 2, 1);
    for (slot, tier) in [(2, "gold"), (16, "silver")] {
        let team = edited(&gold_benched, slot, |p| {
            rated_a_at(p, "GK", &[]);
            p.height = 189;
        });
        assert_eq!(tier_of(&rules, &reading(&rules, &team), slot), Some(tier));
        assert_eq!(
            problems(&rules, &team),
            vec![error(
                Some(slot),
                special(
                    "Medals cannot be goalkeepers",
                    "register him at an outfield position"
                )
            )],
            "{tier}"
        );
    }
}

/// The fourth silver starts for a regular of his position: as he is, at 175
/// cm with the silver there in his 185, with a low Attacking Prowess, and
/// fielded at his extra A position. Three silvers starting and one not, with
/// both golds starting, is the legal team.
#[test]
fn a_fourth_silver_in_the_starting_eleven_is_refused() {
    let rules = rules();
    let mut team = legal_team();
    assert_eq!(player(&team, 16).position, player(&team, 12).position);
    substitute(&mut team, 12, 16);
    let prowess = usize::from(stat("attacking_prowess").0);
    let mut at_his_extra_a = edited(&team, 16, |p| rated_a_at(p, "CMF", &["DMF"]));
    let index = eleven_index(&team, 16);
    let preset = &mut at_his_extra_a.tactics.presets[0];
    assert_eq!(
        preset.style.fluid,
        Some(false),
        "premise: he is fielded in one formation"
    );
    let place = &mut preset.formations[0].players[index];
    assert_eq!(place.position, position("CMF").0);
    place.position = position("DMF").0;
    for (case, team) in [
        ("as he is", team.clone()),
        ("at 175 cm", at_heights(&team, &[(16, 175), (20, 185)])),
        (
            "with a low prowess",
            edited(&team, 16, |p| p.abilities[prowess] = Some(55)),
        ),
        ("at his extra A position", at_his_extra_a),
    ] {
        assert_eq!(
            problems(&rules, &team),
            vec![custom(
                None,
                "More than three silvers in the starting eleven"
            )],
            "{case}"
        );
    }
}

/// Slot 9, rated A at SS alone, fielded at AMF.
#[test]
fn a_starter_is_fielded_only_at_his_a_positions_in_preset_1() {
    let rules = rules();
    let legal = legal_team();
    let (ss, amf) = (position("SS"), position("AMF"));
    let index = eleven_index(&legal, 9);
    let fielded_at_amf = |preset: usize| {
        let mut team = legal.clone();
        let place = &mut team.tactics.presets[preset - 1].formations[0].players[index];
        assert_eq!(place.position, ss.0);
        place.position = amf.0;
        team
    };
    assert_eq!(
        problems(&rules, &fielded_at_amf(1)),
        vec![error(
            Some(9),
            ViolationKind::FieldedNotA {
                preset: 1,
                position: amf,
                rated_a: vec![ss]
            }
        )]
    );
    assert_eq!(problems(&rules, &fielded_at_amf(2)), vec![]);
}

// ---- The team's settings and the universal rules

/// Turns one of a team's automatic settings on.
type TurnOn = fn(&mut TeamTactics);

#[test]
fn each_support_setting_must_be_off() {
    let rules = rules();
    let legal = legal_team();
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
        assert_eq!(
            problems(&rules, &team),
            vec![error(
                None,
                ViolationKind::TeamSetting {
                    label: "Support settings".to_string(),
                    setting: setting.to_string(),
                    wanted: false
                }
            )]
        );
    }
}

/// The rules on every player and on the squad, whole: what each one checks,
/// on both sides of its limits, is the official ruleset's fixtures' part.
#[test]
fn the_universal_rules_are_the_pages() {
    assert_eq!(
        rules().ruleset().universal,
        Universal {
            registered_position_a: true,
            fielded_at_a: vec![1],
            no_b_ratings: true,
            b_uses_a_allowance: false,
            gk_not_second_a: true,
            age: Some((15, 50)),
            weight: Some(WeightRule {
                floor: 30,
                below: 129,
                above: 81
            }),
            captain_required: true,
            min_goalkeepers: 1,
            max_skill_cards: 41,
            max_com_styles: None,
            illegal_formations: true,
        }
    );
}

// ---- Suggestions

/// What a player who uses none of his allowances is told: a regular over 175
/// cm, a goalkeeper at 175, who has no A position to add, a regular at 175
/// with the stat bonus untaken, and a silver.
#[test]
fn each_unused_allowance_is_suggested() {
    let rules = rules();
    let mut team = legal_team();
    for slot in [12, 11, 3, 5] {
        let p = player_mut(&mut team, slot);
        hold(p, 0, 0);
        set_weak_foot(p, 1);
        p.injury_resistance = 1;
    }
    let bonus = ViolationKind::UnusedChoice {
        special: "Regular manlet bonus".to_string(),
    };
    for (slot, expected) in [
        (
            12,
            vec![
                unused("cards", 0, 4),
                unused("a_positions", 1, 2),
                unused("weak_foot_usage", 1, 2),
                unused("weak_foot_accuracy", 1, 2),
            ],
        ),
        (
            11,
            vec![
                unused("cards", 0, 4),
                unused("weak_foot_usage", 1, 4),
                unused("weak_foot_accuracy", 1, 4),
                bonus.clone(),
            ],
        ),
        (
            3,
            vec![
                unused("cards", 0, 5),
                unused("a_positions", 1, 3),
                unused("weak_foot_usage", 1, 4),
                unused("weak_foot_accuracy", 1, 4),
                bonus,
            ],
        ),
        (
            5,
            vec![
                unused("cards", 0, 5),
                unused("com", 0, 1),
                unused("weak_foot_usage", 1, 4),
                unused("weak_foot_accuracy", 1, 4),
                unused("injury_resistance", 1, 2),
            ],
        ),
    ] {
        assert_eq!(
            suggestions_for(&rules, &team, slot),
            expected,
            "slot {slot}"
        );
    }
}
