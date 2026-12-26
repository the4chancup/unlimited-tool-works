//! VTL12 Friendlies' fixtures (`/vt/ League 12 Friendlies`, played on
//! PES 2021, so the base is the sample team on that version). The
//! sample team made legal under it: the tiers read off exact heights —
//! slots 9 and 10 gold at 197 cm, 2, 5 and 20 silver at 192, 3, 4, 6,
//! 7, 12, 15, 16, 18, 21 and 22 buffed at 185, and 0, 1, 8, 11, 13, 14,
//! 17 and 19 regulars at 180, the goalkeepers 0 and 11 among them
//! (slots 18 and 21 leave the regulars for the buffed, and 15 and 22
//! are re-registered LB to RB, so no 180 cm player shares a 185 cm
//! player's registered position: the buffed hold RB, CMF and DMF, the
//! regulars GK, SS, CB and LB). Every player holds Malicia (required)
//! and enough non-free skill cards for `min_cards`; slots 1 and 13,
//! whose held skills are all free under this ruleset, get a third
//! non-free card. The captain stays a gold (slot 10), still playing
//! Goal Poacher: the cup's exe enables every style at every position,
//! so the style stays and `apply_tier` writes his weak foot 2/2.

use super::*;
use crate::ruleset::{Universal, WeightRule};
use pes_savefile::interchange::team_toml::labels::ABILITY_STATS;

/// The VTL12 Friendlies data block.
const VTL12F: &str = include_str!("../../rulesets/vtl12f.rhai");

/// VTL12F's rules loaded.
fn rules() -> Rules {
    Rules::from_data_block(VTL12F).expect("VTL12F loads")
}

/// The sample team on PES 21 made legal under VTL12F:
///
/// - slots 15 and 22 re-registered LB to RB — the A moving with the
///   registration — so the 185 cm players' registered positions (RB,
///   CMF, DMF) are ones no 180 cm player holds;
/// - heights by hand, then each tier's targets through
///   `Rules::apply_tier` (which also writes the medals' name colours,
///   the goalkeepers' form 8 and the Goal Poacher medal's weak foot
///   2/2): slots 9 and 10 gold (197), 2, 5 and 20 silver (192), 3, 4,
///   6, 7, 12, 15, 16, 18, 21 and 22 buffed (185), the rest regulars at
///   180, the goalkeepers 0 and 11 among them;
/// - Malicia (required) and two non-free skill cards — fighting_spirit,
///   interception — to every player: the held cards already fit (the
///   trick cards free on everyone, the pass skills on non-medals, the
///   COM styles inside the free counts, Trickster free by name), and
///   the additions put everyone at or over `min_cards`; slots 1 and 13,
///   whose three held skills are all free, get a third non-free card
///   (track_back) as well.
fn legal_records() -> Records {
    let mut records = Records::sample_on(PesVersion::Pes21);
    records.right_backs_for_vtl();
    let rules = rules();
    for (slot, tier, height) in [
        (9, "gold", 197),
        (10, "gold", 197),
        (2, "silver", 192),
        (5, "silver", 192),
        (20, "silver", 192),
        (3, "buffed", 185),
        (4, "buffed", 185),
        (6, "buffed", 185),
        (7, "buffed", 185),
        (12, "buffed", 185),
        (15, "buffed", 185),
        (16, "buffed", 185),
        (18, "buffed", 185),
        (21, "buffed", 185),
        (22, "buffed", 185),
        (0, "regular", 180),
        (1, "regular", 180),
        (8, "regular", 180),
        (11, "regular", 180),
        (13, "regular", 180),
        (14, "regular", 180),
        (17, "regular", 180),
        (19, "regular", 180),
    ] {
        records.player_mut(slot).basic.height = height;
        records.apply_tier(&rules, slot, tier);
    }
    for slot in 0..23u8 {
        records.give_skills(slot, &["malicia", "fighting_spirit", "interception"]);
        if slot == 1 || slot == 13 {
            records.give_skills(slot, &["track_back"]);
        }
    }
    records
}

/// `legal_records` viewed.
fn legal_team() -> TeamView {
    legal_records().view()
}

/// `legal_team` with `edit` applied to the player at `slot`.
fn edited(slot: u8, edit: impl FnOnce(&mut PlayerView)) -> TeamView {
    let mut team = legal_team();
    edit(player_mut(&mut team, slot));
    team
}

/// The roster slot and the tier of one player of each tier.
const TIER_PLAYERS: [(u8, &str); 4] = [(9, "gold"), (5, "silver"), (14, "regular"), (3, "buffed")];

/// `p` holding Malicia, two non-free skill cards and four COM styles,
/// more than any tier has free: one card short of `min_cards: 3`, which
/// counts no COM style, unless an A position past his tier's is the third.
fn two_non_free_skills(p: &mut PlayerView) {
    p.cards = Vec::from(
        [
            "malicia",
            "fighting_spirit",
            "interception",
            "speeding_bullet",
            "incisive_run",
            "long_ball_expert",
            "early_cross",
        ]
        .map(card),
    );
}

/// The eight non-free skill cards `at_card_limit` holds with Malicia:
/// none is a trick card, a pass skill, Captaincy or a COM style, so
/// each counts toward `cards: 8`, and a test can add a card of those
/// kinds without the player holding it twice.
const LIMIT_CARDS: [&str; 8] = [
    "fighting_spirit",
    "interception",
    "super_sub",
    "man_marking",
    "track_back",
    "long_throw",
    "acrobatic_clear",
    "penalty_specialist",
];

/// `p` at his card limit: Malicia (required, and free) and the eight
/// `LIMIT_CARDS` — `cards: 8` of every tier, his limit while no extra A
/// position or special moves it.
fn at_card_limit(p: &mut PlayerView) {
    p.cards = std::iter::once("malicia")
        .chain(LIMIT_CARDS)
        .map(card)
        .collect();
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

/// The fourteen trick cards the special "The trick cards are free"
/// lists, in its order.
const TRICK_CARDS: [&str; 14] = [
    "scissors_feint",
    "flip_flap",
    "sombrero",
    "marseille_turn",
    "scotch_move",
    "crossover_turn",
    "step_on_skill",
    "heading",
    "heel_trick",
    "acrobatic_finishing",
    "first_time_shot",
    "rabona",
    "no_look_pass",
    "malicia",
];

/// The outfield positions by colour: blue the defence, green the
/// midfield, red the attack.
const COLOURS: [&[&str]; 3] = [
    &["CB", "LB", "RB"],
    &["DMF", "CMF", "LMF", "RMF", "AMF"],
    &["LWF", "RWF", "SS", "CF"],
];

/// The wiki's ability targets for one tier as an `ABILITY_STATS`-ordered
/// array: `base` for every stat but the `overrides`' `(stat, value)`
/// pairs — the wiki rules page's "Base Stats and Adjustments": golds on
/// 99, silvers on 88, non-medals on 77,
/// the 185 cm and 180 cm brackets adjusting from there.
fn wiki_stats(base: u8, overrides: &[(&str, u8)]) -> [u8; 25] {
    let mut stats = [base; 25];
    for &(name, value) in overrides {
        stats[usize::from(stat(name).0)] = value;
    }
    stats
}

#[test]
fn the_legal_team_reports_nothing() {
    let rules = rules();
    assert_eq!(rules.ruleset().name, "/vt/ League 12 Friendlies");
    let team = legal_team();
    // The goalkeepers' form 8 is the special's 4 over the regular tier's
    // 4: `apply_tier` and the check read the same value, so only the
    // literal holds it.
    for slot in [0, 11] {
        assert_eq!(player(&team, slot).form, 8, "slot {slot} form");
    }
    assert_eq!(problems(&rules, &team), vec![]);
}

/// The medals' name colours included.
#[test]
fn apply_tier_then_check_reports_nothing_for_every_tier() {
    let rules = rules();
    assert_every_tier_applies(
        &rules,
        legal_records,
        &[("gold", 9), ("silver", 5), ("regular", 14), ("buffed", 3)],
    );
}

/// A goalkeeper's A is at GK alone: rated A at a second position he
/// reports the `GkSecondA` flag, though his tier allows two A positions.
#[test]
fn a_goalkeeper_has_no_second_a_position() {
    let rules = rules();
    let cmf = position("CMF");
    assert_eq!(
        problems(&rules, &edited(0, |p| p.ratings[usize::from(cmf.0)] = 2)),
        vec![error(
            Some(0),
            ViolationKind::GkSecondA { rated_a: vec![cmf] }
        )]
    );
}

/// `no_b_ratings` refuses a B anywhere: a regular (slot 14) rated B at
/// DMF, and a 185 cm player (slot 3, buffed) rated B at CB — which
/// VTL11 allowed its tallest non-medals — each report the `BRating`
/// naming it.
#[test]
fn a_b_rating_is_refused() {
    let rules = rules();
    let (dmf, cb) = (position("DMF"), position("CB"));
    assert_eq!(
        problems(&rules, &edited(14, |p| p.ratings[usize::from(dmf.0)] = 1)),
        vec![error(
            Some(14),
            ViolationKind::BRating { rated_b: vec![dmf] }
        )]
    );
    assert_eq!(
        problems(&rules, &edited(3, |p| p.ratings[usize::from(cb.0)] = 1)),
        vec![error(Some(3), ViolationKind::BRating { rated_b: vec![cb] })]
    );
}

/// `captain_required`: the armband gone is the `Captain` violation (the
/// former captain's Captaincy card is non-free once it is no longer
/// his, but he is under the limit either way, so it is the only one).
#[test]
fn a_team_without_a_captain_is_refused() {
    let rules = rules();
    let mut team = legal_team();
    assert_eq!(team.captain, Some(10));
    team.captain = None;
    assert_eq!(
        problems(&rules, &team),
        vec![error(None, ViolationKind::Captain)]
    );
}

/// `max_skill_cards` is fifteen on both sides of the limit: a regular
/// (slot 14) holding fifteen skills — the nine added ones trick cards,
/// free, so his non-free count does not move — reports nothing; a
/// sixteenth is the cap alone.
#[test]
fn a_player_may_hold_fifteen_skill_cards_and_no_more() {
    let rules = rules();
    let fifteen = |p: &mut PlayerView| {
        for name in [
            "flip_flap",
            "sombrero",
            "step_on_skill",
            "heel_trick",
            "acrobatic_finishing",
            "rabona",
            "no_look_pass",
            "scissors_feint",
            "heading",
        ] {
            p.cards.push(card(name));
        }
    };
    assert_eq!(player(&legal_team(), 14).cards.len(), 6);
    assert_eq!(problems(&rules, &edited(14, fifteen)), vec![]);
    let team = edited(14, |p| {
        fifteen(p);
        p.cards.push(card("marseille_turn"));
    });
    assert_eq!(
        problems(&rules, &team),
        vec![error(
            Some(14),
            ViolationKind::SkillCardCap { count: 16, max: 15 }
        )]
    );
}

/// The rules on every player and on the squad, whole: what each one
/// checks is the interpreter's tests' part. No target is an upper limit
/// (`at_most`), so a player under one is refused too.
#[test]
fn the_universal_rules_are_the_pages() {
    let rules = rules();
    let ruleset = rules.ruleset();
    assert_eq!(
        ruleset.universal,
        Universal {
            registered_position_a: true,
            fielded_at_a: vec![],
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
            min_goalkeepers: 2,
            max_skill_cards: 15,
            max_com_styles: Some(5),
            illegal_formations: false,
        }
    );
    assert!(ruleset.stats.at_most.is_empty());
}

/// The free cards: the fourteen trick cards and Trickster for everyone,
/// One Touch Pass and Pinpoint Crossing for the non-medals too, and
/// Captaincy for the captain alone, whatever his tier.
#[test]
fn the_free_cards_are_the_pages() {
    let rules = rules();
    let mut team = legal_team();
    for (slot, tier) in TIER_PLAYERS {
        for captain in [10, slot] {
            team.captain = Some(captain);
            let mut expected = BTreeSet::from(TRICK_CARDS.map(card));
            expected.insert(card("trickster"));
            if matches!(tier, "regular" | "buffed") {
                expected.extend(["one_touch_pass", "pinpoint_crossing"].map(card));
            }
            if captain == slot {
                expected.insert(card("captaincy"));
            }
            let free: BTreeSet<Card> = rules
                .card_limits(&reading(&rules, &team), player(&team, slot), tier)
                .expect("limits")
                .free_cards
                .into_iter()
                .collect();
            assert_eq!(free, expected, "{tier}, slot {captain} the captain");
        }
    }
}

/// A card of the free list costs nothing and any other one does: a
/// regular (slot 14) at his eight non-free cards may hold Flip Flap
/// too, and is one card over with Double Touch, which VTL11's list had.
#[test]
fn a_free_card_costs_nothing_at_the_limit() {
    let rules = rules();
    let holding = |name: &str| {
        edited(14, |p| {
            at_card_limit(p);
            p.cards.push(card(name));
        })
    };
    assert_eq!(problems(&rules, &holding("flip_flap")), vec![]);
    assert_eq!(
        problems(&rules, &holding("double_touch")),
        vec![error(
            Some(14),
            ViolationKind::Cards {
                non_free: 9,
                limit: 8
            }
        )]
    );
}

/// Each tier's non-free cards, A positions, free COM styles and weak foot.
#[test]
fn each_tiers_economy_is_the_pages() {
    assert_economy(
        &rules(),
        &legal_team(),
        &[
            (9, "gold", 8, 1, &[("com", 3)], (4, 4)),
            (5, "silver", 8, 1, &[("com", 2)], (4, 4)),
            (14, "regular", 8, 2, &[("com", 1)], (4, 4)),
            (3, "buffed", 8, 2, &[("com", 1)], (4, 4)),
        ],
    );
}

/// A medal — gold or silver — playing Goal Poacher, Box-to-Box or
/// Anchor Man has weak foot 2/2: at the tiers' 4/4 each reports the two
/// weak-foot violations, at 2/2 nothing; a regular playing Goal Poacher
/// keeps 4/4 and reports nothing.
#[test]
fn a_medal_playing_goal_poacher_box_to_box_or_anchor_man_has_weak_foot_2_2() {
    let rules = rules();
    let legal = legal_team();
    for style in ["goal_poacher", "box_to_box", "anchor_man"].map(play_style) {
        for slot in [9, 5] {
            let mut team = legal.clone();
            player_mut(&mut team, slot).playing_style = Some(style);
            assert_eq!(
                problems(&rules, &team),
                vec![
                    error(
                        Some(slot),
                        ViolationKind::WeakFootUsage { value: 4, max: 2 },
                    ),
                    error(
                        Some(slot),
                        ViolationKind::WeakFootAccuracy { value: 4, max: 2 },
                    ),
                ],
                "{style:?} slot {slot}"
            );
            let medal = player_mut(&mut team, slot);
            medal.weak_foot_usage = 2;
            medal.weak_foot_accuracy = 2;
            assert_eq!(
                problems(&rules, &team),
                vec![],
                "{style:?} slot {slot} at 2/2"
            );
        }
    }
    assert_eq!(
        problems(
            &rules,
            &edited(14, |p| p.playing_style = Some(play_style("goal_poacher")))
        ),
        vec![]
    );
}

/// A medal's A position besides his registered one costs a card only
/// outside his registered position's colour: his card limit for every
/// pair of outfield positions, and for one of each kind at once. It
/// is a card given back inside the colour, never a second A position
/// allowed, so that the A still counts toward the minimum of three.
#[test]
fn a_medals_a_costs_a_card_only_outside_his_colour() {
    let rules = rules();
    let team = legal_team();
    let reading = reading(&rules, &team);
    for (slot, tier) in [(9, "gold"), (5, "silver")] {
        let limits = |registered: &str, others: &[&str]| {
            let mut medal = player(&team, slot).clone();
            rated_a_at(&mut medal, registered, others);
            let limits = rules
                .card_limits(&reading, &medal, tier)
                .expect("the limits");
            (limits.limit, limits.a_positions)
        };
        for colour in COLOURS {
            for &registered in colour {
                for rated_a in COLOURS.concat() {
                    let expected = if colour.contains(&rated_a) { 8 } else { 7 };
                    assert_eq!(
                        limits(registered, &[rated_a]),
                        (expected, 1),
                        "{tier} registered {registered}, A at {rated_a}"
                    );
                }
            }
        }
        assert_eq!(limits("DMF", &["CMF", "LMF", "CF"]), (7, 1), "{tier}");
    }
}

/// The card a medal's A in another colour costs is checked: registered
/// DMF (green) and rated A at CB (blue), he is one card over at his
/// limit.
#[test]
fn a_medals_a_in_another_colour_puts_him_over_his_limit() {
    let rules = rules();
    let team = edited(9, |p| {
        at_card_limit(p);
        rated_a_at(p, "DMF", &["CB"]);
    });
    assert_eq!(
        problems(&rules, &team),
        vec![error(
            Some(9),
            ViolationKind::Cards {
                non_free: 8,
                limit: 7
            }
        )]
    );
}

/// A 185 cm player may hold an A at CB — VTL11 forbade it to its tallest
/// non-medals — but not at GK: slot 3 (buffed, keeping his RB) at his
/// card limit, rated A at CB (his second A, inside his tier's
/// `a_positions: 2`), reports nothing; rated A at GK he reports the
/// special's forbid and the `GkSecondA` flag an A at GK beside another
/// always gives.
#[test]
fn a_185cm_player_may_hold_an_a_at_cb_but_not_at_gk() {
    let rules = rules();
    let (rb, cb, gk) = (position("RB"), position("CB"), position("GK"));
    assert_eq!(
        problems(
            &rules,
            &edited(3, |p| {
                at_card_limit(p);
                p.ratings[usize::from(cb.0)] = 2;
            })
        ),
        vec![]
    );
    assert_eq!(
        problems(&rules, &edited(3, |p| p.ratings[usize::from(gk.0)] = 2)),
        vec![
            error(Some(3), ViolationKind::GkSecondA { rated_a: vec![rb] }),
            error(Some(3), no_a_at_gk_at_185cm())
        ]
    );
}

/// The forbid on a 185 cm player rated A at GK.
fn no_a_at_gk_at_185cm() -> ViolationKind {
    special(
        "185cm players have no A at GK",
        "only a 180cm goalkeeper has one",
    )
}

/// A 185 cm goalkeeper (slot 3 registered at GK, his only A) is refused
/// for that A, and not for his form, 8 as every goalkeeper's. The squad
/// has three goalkeepers then, and the two at 180 cm share a 185 cm
/// player's position.
#[test]
fn a_185cm_player_cannot_be_a_goalkeeper() {
    let rules = rules();
    let team = edited(3, |p| {
        rated_a_at(p, "GK", &[]);
        p.form = 8;
    });
    let shared = "A 180cm player shares a 185cm player's registered position";
    assert_eq!(
        problems(&rules, &team),
        vec![
            custom(Some(0), shared),
            error(Some(3), no_a_at_gk_at_185cm()),
            custom(Some(11), shared),
            custom(None, "More than two goalkeepers"),
        ]
    );
}

/// The custom check: a 180 cm player registered at a position a 185 cm
/// player holds is his own violation — slot 19 (regular) moved from LB
/// to each of the three the buffed hold.
#[test]
fn a_180cm_player_sharing_a_185cm_players_registered_position_is_refused() {
    let rules = rules();
    for shared in ["RB", "CMF", "DMF"] {
        assert_eq!(
            problems(&rules, &edited(19, |p| rated_a_at(p, shared, &[]))),
            vec![custom(
                Some(19),
                "A 180cm player shares a 185cm player's registered position"
            )],
            "{shared}"
        );
    }
}

/// What VTL11 checked and this ruleset drops: a gold Creative Playmaker
/// at the gold's own targets reports nothing (no playing-style stat
/// bonus moves them — his stamina and defensive prowess are the tier's
/// 93 and 55, not a bonus's), and a player playing Goal Poacher rated A
/// at CF — the captain, slot 10 — reports no warning.
#[test]
fn vtl11s_gold_bonuses_and_cf_warnings_are_gone() {
    let rules = rules();
    let team = legal_team();
    let gold = player(&team, 9);
    assert_eq!(gold.playing_style, Some(play_style("creative_playmaker")));
    assert_eq!(
        gold.abilities[usize::from(stat("stamina").0)],
        Some(93),
        "the tier's stamina, no bonus"
    );
    assert_eq!(
        gold.abilities[usize::from(stat("defensive_prowess").0)],
        Some(55),
        "the tier's defensive prowess, no bonus"
    );
    assert_eq!(problems(&rules, &team), vec![]);
    let captain = player(&team, 10);
    assert_eq!(captain.playing_style, Some(play_style("goal_poacher")));
    assert_eq!(captain.position, Some(position("CF")));
    assert_eq!(
        captain.ratings[usize::from(position("CF").0)],
        2,
        "rated A at CF"
    );
}

/// Each tier's ability stats are the wiki's "Base Stats and Adjustments"
/// (`wiki_stats`'s table): `apply_tier` writes them, and every ability
/// stat on PES 2021 reads back the literal the wiki gives — a tier's
/// stat target set back to another cup's fails here. His form and injury
/// resistance too.
#[test]
fn each_tiers_ability_stats_are_the_wikis() {
    let team = legal_team();
    for (slot, tier, expected) in [
        (
            9,
            "gold",
            wiki_stats(
                99,
                &[
                    ("place_kicking", 93),
                    ("speed", 93),
                    ("ball_winning", 93),
                    ("stamina", 93),
                    ("explosive_power", 93),
                    ("physical_contact", 93),
                    ("defensive_prowess", 55),
                ],
            ),
        ),
        (
            5,
            "silver",
            wiki_stats(
                88,
                &[
                    ("heading", 95),
                    ("jump", 95),
                    ("tight_possession", 95),
                    ("defensive_prowess", 66),
                ],
            ),
        ),
        (
            14,
            "regular",
            wiki_stats(
                77,
                &[
                    ("attacking_prowess", 87),
                    ("ball_control", 87),
                    ("dribbling", 87),
                    ("low_pass", 87),
                    ("lofted_pass", 87),
                    ("finishing", 87),
                    ("place_kicking", 70),
                    ("swerve", 87),
                    ("ball_winning", 72),
                    ("kicking_power", 87),
                    ("physical_contact", 72),
                    ("jump", 72),
                    ("catching", 70),
                    ("reflexes", 73),
                    ("coverage", 73),
                    ("stamina", 67),
                    ("tight_possession", 87),
                    ("aggression", 95),
                ],
            ),
        ),
        (
            3,
            "buffed",
            wiki_stats(
                77,
                &[
                    ("attacking_prowess", 92),
                    ("ball_control", 87),
                    ("dribbling", 92),
                    ("low_pass", 87),
                    ("lofted_pass", 87),
                    ("finishing", 87),
                    ("place_kicking", 70),
                    ("swerve", 87),
                    ("defensive_prowess", 47),
                    ("ball_winning", 60),
                    ("kicking_power", 92),
                    ("speed", 92),
                    ("explosive_power", 92),
                    ("body_control", 92),
                    ("catching", 70),
                    ("reflexes", 73),
                    ("coverage", 73),
                    ("stamina", 62),
                    ("tight_possession", 87),
                    ("aggression", 87),
                ],
            ),
        ),
    ] {
        for (index, ability) in player(&team, slot).abilities.iter().enumerate() {
            assert_eq!(
                *ability,
                Some(expected[index]),
                "{tier} {}",
                ABILITY_STATS[index]
            );
        }
    }
    for (slot, form) in [(9, 8), (5, 8), (14, 4), (3, 4)] {
        let p = player(&team, slot);
        assert_eq!((p.form, p.injury_resistance), (form, 1), "slot {slot}");
    }
}

/// Malicia is required on everyone: a player of any tier without it gets
/// the `RequiredCard` violation (the card is free, so his non-free count
/// is unchanged).
#[test]
fn malicia_is_required() {
    let rules = rules();
    let malicia = card("malicia");
    for (slot, tier) in TIER_PLAYERS {
        assert_eq!(
            problems(&rules, &edited(slot, |p| p.cards.retain(|c| *c != malicia))),
            vec![error(
                Some(slot),
                ViolationKind::RequiredCard { card: malicia }
            )],
            "{tier}"
        );
    }
}

/// The GK Penalty Specialist card is banned on everyone: a player of any
/// tier holding it gets the special's violation alone, inside his card
/// limit.
#[test]
fn the_gk_penalty_specialist_is_banned() {
    let rules = rules();
    for (slot, tier) in TIER_PLAYERS {
        assert_eq!(
            problems(
                &rules,
                &edited(slot, |p| p.cards.push(card("gk_penalty_specialist")))
            ),
            vec![error(
                Some(slot),
                special(
                    "The GK Penalty Specialist card is banned",
                    "take it off the player"
                )
            )],
            "{tier}"
        );
    }
}

/// `min_cards` asks three non-free skill cards, each A position past the
/// tier's counting as one: a player of any tier with two gets the
/// `MinCards` violation, whatever COM styles he pays for, and an A
/// position more makes three. A medal's is one within his colour, which
/// costs him nothing and counts all the same.
#[test]
fn three_non_free_skill_cards_or_the_extra_a_positions() {
    let rules = rules();
    let cases: [(u8, &str, &[&str], &[&str]); 4] = [
        (9, "CMF", &[], &["DMF"]),
        (5, "CMF", &[], &["DMF"]),
        (14, "CB", &["LB"], &["LB", "DMF"]),
        (3, "RB", &["LB"], &["LB", "DMF"]),
    ];
    for (slot, registered, allowed, one_more) in cases {
        let mut team = edited(slot, |p| {
            two_non_free_skills(p);
            rated_a_at(p, registered, allowed);
        });
        assert_eq!(
            problems(&rules, &team),
            vec![error(
                Some(slot),
                ViolationKind::MinCards {
                    non_free: 2,
                    min: 3
                }
            )],
            "slot {slot}"
        );
        rated_a_at(player_mut(&mut team, slot), registered, one_more);
        assert_eq!(problems(&rules, &team), vec![], "slot {slot}, one A more");
    }
}

/// The medals' name colours are checked against their codes, `cc9900ff` for
/// a gold and `51bbc4ff` for a silver, and not through `apply_tier`: a gold
/// with silver's code, a silver with none and a regular with gold's code
/// each get the `NameColor` violation.
#[test]
fn the_name_colours_are_checked() {
    let rules = rules();
    let team = legal_team();
    assert_eq!(player(&team, 9).name_color.as_deref(), Some("cc9900ff"));
    assert_eq!(player(&team, 5).name_color.as_deref(), Some("51bbc4ff"));
    assert_eq!(
        problems(
            &rules,
            &edited(9, |p| p.name_color = Some("51bbc4ff".to_string()))
        ),
        vec![error(
            Some(9),
            ViolationKind::NameColor {
                color: Some("51bbc4ff".to_string()),
                expected: Some("cc9900ff".to_string())
            }
        )]
    );
    assert_eq!(
        problems(&rules, &edited(5, |p| p.name_color = None)),
        vec![error(
            Some(5),
            ViolationKind::NameColor {
                color: None,
                expected: Some("51bbc4ff".to_string())
            }
        )]
    );
    assert_eq!(
        problems(
            &rules,
            &edited(14, |p| p.name_color = Some("cc9900ff".to_string()))
        ),
        vec![error(
            Some(14),
            ViolationKind::NameColor {
                color: Some("cc9900ff".to_string()),
                expected: None
            }
        )]
    );
}

/// Only a medal may be captain, with the Captaincy card, free to him, at
/// his card limit or without it.
#[test]
fn a_non_medal_cannot_be_captain() {
    let rules = rules();
    for (slot, tier) in TIER_PLAYERS {
        for captaincy in [false, true] {
            let mut team = edited(slot, |p| {
                at_card_limit(p);
                if captaincy {
                    p.cards.push(card("captaincy"));
                }
            });
            team.captain = Some(slot);
            let expected = if matches!(tier, "gold" | "silver") {
                vec![]
            } else {
                vec![error(
                    Some(slot),
                    special("Non-medals cannot be captain", "choose a gold or a silver"),
                )]
            };
            assert_eq!(
                problems(&rules, &team),
                expected,
                "{tier}, Captaincy {captaincy}"
            );
        }
    }
}

/// A medal cannot be a goalkeeper: the gold (slot 9) and the silver
/// (slot 5) registered at GK rated A there get the special's forbid and
/// the custom check's third-goalkeeper violation.
#[test]
fn a_medal_cannot_be_a_goalkeeper() {
    let rules = rules();
    for slot in [9, 5] {
        let team = edited(slot, |p| rated_a_at(p, "GK", &[]));
        assert_eq!(
            problems(&rules, &team),
            vec![
                error(
                    Some(slot),
                    special(
                        "Medals cannot be goalkeepers",
                        "register him at an outfield position"
                    )
                ),
                custom(None, "More than two goalkeepers")
            ],
            "slot {slot}"
        );
    }
}

/// Each tier takes one height, and a medal's asks for his Curl too: a
/// player at any other height, or at a medal's with another's Curl, has
/// no tier.
#[test]
fn a_height_and_a_medals_curl_say_the_tier() {
    let rules = rules();
    let team = legal_team();
    let reading = reading(&rules, &team);
    let mut p = player(&team, 9).clone();
    for height in 170..=205 {
        for curl in [87, 88, 99] {
            p.height = height;
            p.abilities[usize::from(stat("swerve").0)] = Some(curl);
            let expected = match (height, curl) {
                (197, 99) => Some("gold"),
                (192, 88) => Some("silver"),
                (185, _) => Some("buffed"),
                (180, _) => Some("regular"),
                _ => None,
            };
            let tier = rules.player_tier(&reading, &p).expect("the call runs");
            assert_eq!(
                tier.map(|tier| tier.id.as_str()),
                expected,
                "{height} cm, Curl {curl}"
            );
        }
    }
}
