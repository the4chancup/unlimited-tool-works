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
use crate::ruleset::PlayStyle;
use pes_savefile::interchange::team_toml::labels::ABILITY_STATS;

/// The VTL12 Friendlies data block.
const VTL12F: &str = include_str!("../../rulesets/vtl12f.rhai");

/// VTL12F's rules loaded.
fn rules() -> Rules {
    Rules::from_data_block(VTL12F).expect("VTL12F loads")
}

/// The playing style `name` names.
fn play_style(name: &str) -> PlayStyle {
    PlayStyle::try_from(name.to_string()).expect("a playing style name")
}

/// `records` (the sample team on PES 21) made legal under VTL12F:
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
fn legalize(mut records: Records) -> Records {
    // Premises on the sample as written.
    assert_eq!(records.team.tactics.set_pieces.captain, 10);
    assert_eq!(records.player_mut(0).positions.registered, position("GK").0);
    assert_eq!(
        records.player_mut(11).positions.registered,
        position("GK").0
    );
    for slot in [15, 22] {
        assert_eq!(
            records.player_mut(slot).positions.registered,
            position("LB").0
        );
        let entry = records.player_mut(slot);
        entry.positions.registered = position("RB").0;
        entry.positions.playable[playable_at("LB")] = 0;
        entry.positions.playable[playable_at("RB")] = 2;
    }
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
        let view = records.view();
        let player = view.player(slot).expect("a filled slot").clone();
        rules
            .apply_tier(
                &reading(&rules, &view),
                &player,
                tier,
                records.player_mut(slot),
            )
            .expect("the tier applies");
    }
    for slot in 0..23u8 {
        let entry = records.player_mut(slot);
        for name in ["malicia", "fighting_spirit", "interception"] {
            let Card::Skill(index) = card(name) else {
                unreachable!("a skill name")
            };
            entry.skills.skills[usize::from(index)] = true;
        }
        if slot == 1 || slot == 13 {
            let Card::Skill(index) = card("track_back") else {
                unreachable!("a skill name")
            };
            entry.skills.skills[usize::from(index)] = true;
        }
    }
    records
}

/// `legalize` on the sample team built on PES 21.
fn legal_records() -> Records {
    legalize(Records::sample_on(PesVersion::Pes21))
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

/// `p` holding Malicia and two non-free skill cards: one short of
/// `min_cards: 3`, unless an extra A position counts as the third.
fn two_non_free_cards(p: &mut PlayerView) {
    p.cards = Vec::from(["malicia", "fighting_spirit", "interception"].map(card));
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

/// `p` registered at `registered` and rated A at `rated_a` as well
/// (every other position C): the medal A-position setups. The same
/// position twice leaves his registered A alone.
fn rated_a_at(p: &mut PlayerView, registered: &str, rated_a: &str) {
    p.position = Some(position(registered));
    p.ratings = [0; 13];
    p.ratings[usize::from(position(registered).0)] = 2;
    p.ratings[usize::from(position(rated_a).0)] = 2;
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

/// Every `(registered, rated A)` pair the twelve colour specials cover:
/// each special frees an A at one position for a medal registered at
/// any other position of its colour — blue the defence, green the
/// midfield, red the attack.
const COLOUR_PAIRS: &[(&str, &str)] = &[
    ("LB", "CB"),
    ("RB", "CB"),
    ("CB", "LB"),
    ("RB", "LB"),
    ("CB", "RB"),
    ("LB", "RB"),
    ("CMF", "DMF"),
    ("LMF", "DMF"),
    ("RMF", "DMF"),
    ("AMF", "DMF"),
    ("DMF", "CMF"),
    ("LMF", "CMF"),
    ("RMF", "CMF"),
    ("AMF", "CMF"),
    ("DMF", "LMF"),
    ("CMF", "LMF"),
    ("RMF", "LMF"),
    ("AMF", "LMF"),
    ("DMF", "RMF"),
    ("CMF", "RMF"),
    ("LMF", "RMF"),
    ("AMF", "RMF"),
    ("DMF", "AMF"),
    ("CMF", "AMF"),
    ("LMF", "AMF"),
    ("RMF", "AMF"),
    ("RWF", "LWF"),
    ("SS", "LWF"),
    ("CF", "LWF"),
    ("LWF", "RWF"),
    ("SS", "RWF"),
    ("CF", "RWF"),
    ("LWF", "SS"),
    ("RWF", "SS"),
    ("CF", "SS"),
    ("LWF", "CF"),
    ("RWF", "CF"),
    ("SS", "CF"),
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

/// For every tier of the file, a player of that tier in the legal team —
/// stats, form, injury resistance, weak foot and name broken — is legal
/// again after `apply_tier` (the medals' name colours written included).
#[test]
fn apply_tier_then_check_reports_nothing_for_every_tier() {
    let rules = rules();
    let tiers: Vec<&str> = rules
        .ruleset()
        .tiers
        .iter()
        .map(|tier| tier.id.as_str())
        .collect();
    assert_eq!(tiers, ["gold", "silver", "regular", "buffed"]);
    for (tier, slot) in [("gold", 9), ("silver", 5), ("regular", 14), ("buffed", 3)] {
        let mut records = legal_records();
        let entry = records.player_mut(slot);
        set_tier_record(entry, 55, 2, 3);
        entry.stats.weak_foot_usage = 0;
        entry.stats.weak_foot_accuracy = 0;
        entry.name = "NO COLOUR".to_string();
        let broken = records.view();
        assert!(!problems(&rules, &broken).is_empty(), "{tier} {slot}");
        let player = broken.player(slot).expect("filled").clone();
        rules
            .apply_tier(
                &reading(&rules, &broken),
                &player,
                tier,
                records.player_mut(slot),
            )
            .expect("the tier applies");
        assert_eq!(problems(&rules, &records.view()), vec![], "{tier} {slot}");
    }
}

/// A goalkeeper is a regular, whose tier allows two A positions, but the
/// `max_a_positions: 1` special caps him at his registered GK: rated A
/// at a second position he reports the `GkSecondA` flag and the
/// special's `APositions` (the allowance itself is not spent: two A
/// positions are his tier's).
#[test]
fn a_goalkeeper_has_no_second_a_position() {
    let rules = rules();
    let (gk, cmf) = (position("GK"), position("CMF"));
    assert_eq!(
        problems(&rules, &edited(0, |p| p.ratings[usize::from(cmf.0)] = 2)),
        vec![
            error(Some(0), ViolationKind::GkSecondA { rated_a: vec![cmf] }),
            error(
                Some(0),
                ViolationKind::APositions {
                    count: 2,
                    max: 1,
                    rated_a: vec![gk, cmf]
                }
            )
        ]
    );
}

/// `no_b_ratings` refuses a B anywhere: a regular (slot 14) rated B at
/// DMF, and a 185 cm player (slot 3, buffed) rated B at CB — which
/// VTL11 allowed the tall players — each report the `BRating` naming it.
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

/// The fourteen trick cards the free list names cost nothing: a regular
/// (slot 14) at his eight non-free cards holding Malicia and each one in
/// turn reports nothing; Double Touch, which VTL11's list had and this
/// one does not, is one card over.
#[test]
fn the_trick_cards_are_free_and_double_touch_is_not() {
    let rules = rules();
    let mut base = legal_team();
    at_card_limit(player_mut(&mut base, 14));
    for name in TRICK_CARDS {
        let mut team = base.clone();
        let p = player_mut(&mut team, 14);
        if !p.cards.contains(&card(name)) {
            p.cards.push(card(name));
        }
        assert_eq!(problems(&rules, &team), vec![], "{name}");
    }
    let team = edited(14, |p| {
        at_card_limit(p);
        p.cards.push(card("double_touch"));
    });
    assert_eq!(
        problems(&rules, &team),
        vec![error(
            Some(14),
            ViolationKind::Cards {
                non_free: 9,
                limit: 8
            }
        )]
    );
}

/// The pass skills are free to non-medals: One-Touch Pass and Pinpoint
/// Crossing, each alone at the card limit, cost a regular (slot 1) and
/// a buffed (slot 3) nothing; Weighted Pass is one card over.
#[test]
fn weighted_pass_costs_a_non_medal_a_card() {
    let rules = rules();
    for slot in [1, 3] {
        let mut base = legal_team();
        at_card_limit(player_mut(&mut base, slot));
        for name in ["one_touch_pass", "pinpoint_crossing"] {
            let mut team = base.clone();
            player_mut(&mut team, slot).cards.push(card(name));
            assert_eq!(problems(&rules, &team), vec![], "slot {slot} {name}");
        }
        let team = edited(slot, |p| {
            at_card_limit(p);
            p.cards.push(card("weighted_pass"));
        });
        assert_eq!(
            problems(&rules, &team),
            vec![error(
                Some(slot),
                ViolationKind::Cards {
                    non_free: 9,
                    limit: 8
                }
            )],
            "slot {slot} weighted_pass"
        );
    }
}

/// Trickster is the free COM style, taking Long Ranger's place: a
/// regular (slot 14) at his eight non-free cards and his tier's one
/// free COM style (Speeding Bullet) holding Trickster too reports
/// nothing; Long Ranger in Trickster's place is a second COM style past
/// the allowance — the `Cards` violation, one card over.
#[test]
fn trickster_is_the_free_com_style() {
    let rules = rules();
    let at_limit = |p: &mut PlayerView| {
        for name in [
            "long_throw",
            "acrobatic_clear",
            "track_back",
            "penalty_specialist",
        ] {
            p.cards.push(card(name));
        }
    };
    assert_eq!(
        problems(
            &rules,
            &edited(14, |p| {
                at_limit(p);
                p.cards.push(card("speeding_bullet"));
                p.cards.push(card("trickster"));
            })
        ),
        vec![]
    );
    assert_eq!(
        problems(
            &rules,
            &edited(14, |p| {
                at_limit(p);
                p.cards.push(card("speeding_bullet"));
                p.cards.push(card("long_ranger"));
            })
        ),
        vec![error(
            Some(14),
            ViolationKind::Cards {
                non_free: 9,
                limit: 8
            }
        )]
    );
}

/// A medal — gold or silver — playing Goal Poacher, Box-to-Box or
/// Anchor Man has weak foot 2/2: at the tiers' 4/4 each reports the two
/// weak-foot violations, at 2/2 nothing; a regular playing Goal Poacher
/// keeps 4/4 and reports nothing.
#[test]
fn a_medal_playing_goal_poacher_box_to_box_or_anchor_man_has_weak_foot_2_2() {
    let rules = rules();
    for style in ["goal_poacher", "box_to_box", "anchor_man"] {
        let style = play_style(style);
        for slot in [9, 5] {
            let over = vec![
                error(
                    Some(slot),
                    ViolationKind::WeakFootUsage { value: 4, max: 2 },
                ),
                error(
                    Some(slot),
                    ViolationKind::WeakFootAccuracy { value: 4, max: 2 },
                ),
            ];
            assert_eq!(
                problems(&rules, &edited(slot, |p| p.playing_style = Some(style))),
                over,
                "{style:?} slot {slot}"
            );
            assert_eq!(
                problems(
                    &rules,
                    &edited(slot, |p| {
                        p.playing_style = Some(style);
                        p.weak_foot_usage = 2;
                        p.weak_foot_accuracy = 2;
                    })
                ),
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

/// A medal's extra A position within his registered position's colour
/// is free: one row per same-colour (registered, rated A) pair — the
/// table the twelve specials share — for the gold (slot 9) and the
/// silver (slot 5), each at his card limit (eight non-free), so an A
/// that cost a card would put him over.
#[test]
fn a_medals_a_within_his_colour_is_free() {
    let rules = rules();
    for slot in [9, 5] {
        let mut base = legal_team();
        at_card_limit(player_mut(&mut base, slot));
        for &(registered, rated_a) in COLOUR_PAIRS {
            let mut team = base.clone();
            rated_a_at(player_mut(&mut team, slot), registered, rated_a);
            assert_eq!(
                problems(&rules, &team),
                vec![],
                "slot {slot} registered {registered}, A at {rated_a}"
            );
        }
    }
}

/// The same medal rated A at a position of another colour — registered
/// DMF (green), A at CB (blue) — is one card over: the extra A position
/// past his allowance costs a card, and at his limit that is the
/// `Cards` violation. The gold (slot 9) and the silver (slot 5) alike.
#[test]
fn a_medals_a_in_another_colour_costs_a_card() {
    let rules = rules();
    for slot in [9, 5] {
        let team = edited(slot, |p| {
            at_card_limit(p);
            rated_a_at(p, "DMF", "CB");
        });
        assert_eq!(
            problems(&rules, &team),
            vec![error(
                Some(slot),
                ViolationKind::Cards {
                    non_free: 8,
                    limit: 7
                }
            )],
            "slot {slot}"
        );
    }
}

/// A 185 cm player may hold an A at CB — VTL11 forbade it — but not at
/// GK: slot 3 (buffed, keeping his RB) at his card limit, rated A at CB
/// (his second A, inside his tier's `a_positions: 2`), reports nothing;
/// rated A at GK he reports the special's forbid and the `GkSecondA`
/// flag an A at GK beside another always gives.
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
            error(
                Some(3),
                special(
                    "185cm players have no A at GK",
                    "185cm players may not have an A-position at GK"
                )
            )
        ]
    );
}

/// The custom check: a 180 cm player registered at a position a 185 cm
/// player holds is his own violation — slot 19 (regular) moved LB to
/// RB, which the buffed hold.
#[test]
fn a_180cm_player_sharing_a_185cm_players_registered_position_is_refused() {
    let rules = rules();
    let (lb, rb) = (position("LB"), position("RB"));
    let team = edited(19, |p| {
        p.position = Some(rb);
        p.ratings[usize::from(lb.0)] = 0;
        p.ratings[usize::from(rb.0)] = 2;
    });
    assert_eq!(
        problems(&rules, &team),
        vec![custom(
            Some(19),
            "A 180cm player shares a 185cm player's registered position"
        )]
    );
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
/// stat target set back to another cup's fails here.
#[test]
fn each_tiers_ability_stats_are_the_wikis() {
    let rules = rules();
    let mut records = legal_records();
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
        let view = records.view();
        let written = view.player(slot).expect("a filled slot").clone();
        rules
            .apply_tier(
                &reading(&rules, &view),
                &written,
                tier,
                records.player_mut(slot),
            )
            .expect("the tier applies");
        let team = records.view();
        for (index, ability) in player(&team, slot).abilities.iter().enumerate() {
            assert_eq!(
                *ability,
                Some(expected[index]),
                "{tier} {}",
                ABILITY_STATS[index]
            );
        }
    }
}

/// A medal's free A within his colour still counts toward `min_cards`:
/// a gold registered at one position and rated A at another of the
/// colour, holding Malicia and exactly two non-free skill cards,
/// reports nothing — the two cards and the free A make three; the same
/// gold with his registered A alone reports `MinCards`.
#[test]
fn a_medals_free_a_within_his_colour_counts_toward_three_cards() {
    let rules = rules();
    let mut base = legal_team();
    two_non_free_cards(player_mut(&mut base, 9));
    for &(registered, rated_a) in COLOUR_PAIRS {
        let mut with_a = base.clone();
        rated_a_at(player_mut(&mut with_a, 9), registered, rated_a);
        assert_eq!(
            problems(&rules, &with_a),
            vec![],
            "registered {registered}, A at {rated_a}"
        );
        let mut without = base.clone();
        rated_a_at(player_mut(&mut without, 9), registered, registered);
        assert_eq!(
            problems(&rules, &without),
            vec![error(
                Some(9),
                ViolationKind::MinCards {
                    non_free: 2,
                    min: 3
                }
            )],
            "registered {registered} alone"
        );
    }
}

/// The captain's Captaincy card is free: the captain (slot 10, a gold)
/// at his card limit holding it reports nothing — the card costs
/// nothing once the armband is his.
#[test]
fn the_captains_captaincy_card_is_free() {
    let rules = rules();
    let team = legal_team();
    assert_eq!(team.captain, Some(10));
    assert!(player(&team, 10).cards.contains(&card("captaincy")));
    let team = edited(10, |p| {
        at_card_limit(p);
        p.cards.push(card("captaincy"));
    });
    assert_eq!(problems(&rules, &team), vec![]);
}

/// Malicia is required on everyone: a regular (slot 14) without it gets
/// the `RequiredCard` violation (the card is free, so his non-free count
/// is unchanged).
#[test]
fn malicia_is_required() {
    let rules = rules();
    assert!(player(&legal_team(), 14).cards.contains(&card("malicia")));
    assert_eq!(
        problems(
            &rules,
            &edited(14, |p| p.cards.retain(|c| *c != card("malicia")))
        ),
        vec![error(
            Some(14),
            ViolationKind::RequiredCard {
                card: card("malicia")
            }
        )]
    );
}

/// The GK Penalty Specialist card is banned on everyone: a regular
/// (slot 14) holding it gets the special's violation — it is a non-free
/// card, so his non-free count rises to five, still inside the limit.
#[test]
fn the_gk_penalty_specialist_is_banned() {
    let rules = rules();
    assert_eq!(
        problems(
            &rules,
            &edited(14, |p| p.cards.push(card("gk_penalty_specialist")))
        ),
        vec![error(
            Some(14),
            special(
                "The GK Penalty Specialist card is banned",
                "The GK Penalty Specialist card is banned"
            )
        )]
    );
}

/// `min_cards` asks three non-free skill cards, each extra A position
/// counting as one: a gold (slot 9) and a regular (slot 1, two A
/// positions of two allowed) with exactly two non-free skill cards get
/// the `MinCards` violation; the gold's extra A at CF and the regular's
/// third A position each make three and report nothing.
#[test]
fn three_non_free_skill_cards_or_the_extra_a_positions() {
    let rules = rules();
    for slot in [9, 1] {
        let team = edited(slot, two_non_free_cards);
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
    }
    let team = edited(9, |p| {
        two_non_free_cards(p);
        p.ratings[usize::from(position("CF").0)] = 2;
    });
    assert_eq!(problems(&rules, &team), vec![]);
    let team = edited(1, |p| {
        two_non_free_cards(p);
        p.ratings[usize::from(position("DMF").0)] = 2;
    });
    assert_eq!(problems(&rules, &team), vec![]);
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

/// Only a medal may be captain: a regular (slot 14) and a buffed (slot
/// 3) named captain get the special's forbid — the former captain's
/// Captaincy card is non-free once it is no longer his, so it goes too.
#[test]
fn a_regular_cannot_be_captain() {
    let rules = rules();
    for slot in [14, 3] {
        let mut team = legal_team();
        team.captain = Some(slot);
        player_mut(&mut team, 10)
            .cards
            .retain(|c| *c != card("captaincy"));
        assert_eq!(
            problems(&rules, &team),
            vec![error(
                Some(slot),
                special("Regulars cannot be captain", "Regulars can't be captain")
            )],
            "slot {slot}"
        );
    }
}

/// A medal cannot play as goalkeeper: the gold (slot 9) and the silver
/// (slot 5) registered at GK rated A there get the special's forbid and
/// the custom check's third-goalkeeper violation.
#[test]
fn a_medal_cannot_play_as_goalkeeper() {
    let rules = rules();
    for slot in [9, 5] {
        let team = edited(slot, |p| rated_a_at(p, "GK", "GK"));
        assert_eq!(
            problems(&rules, &team),
            vec![
                error(
                    Some(slot),
                    special("Medals cannot be goalkeepers", "Medals cannot play as GK")
                ),
                custom(None, "More than two goalkeepers")
            ],
            "slot {slot}"
        );
    }
}

/// A player no tier's `when` takes has no tier: a regular (slot 14) at
/// 181 cm — between the 180 cm and 185 cm brackets — is read as no
/// tier, where the legal 180 cm one is a regular.
#[test]
fn a_player_no_tier_takes_has_no_tier() {
    let rules = rules();
    assert_eq!(
        tier_of(&rules, &reading(&rules, &legal_team()), 14),
        Some("regular")
    );
    let team = edited(14, |p| p.height = 181);
    assert_eq!(tier_of(&rules, &reading(&rules, &team), 14), None);
}
