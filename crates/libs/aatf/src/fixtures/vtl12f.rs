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

#[test]
fn the_legal_team_reports_nothing() {
    let rules = rules();
    assert_eq!(rules.ruleset().name, "/vt/ League 12 Friendlies");
    assert_eq!(problems(&rules, &legal_team()), vec![]);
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

/// The four trick cards the free list gained — Scissors Feint, Sombrero,
/// Step On Skill and Heel Trick — cost nothing: a regular (slot 14) at
/// his eight non-free cards holding them is legal; Double Touch, which
/// VTL11's list had and this one does not, is one card over.
#[test]
fn the_trick_cards_are_free_and_double_touch_is_not() {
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
                for name in ["scissors_feint", "sombrero", "step_on_skill", "heel_trick"] {
                    p.cards.push(card(name));
                }
            })
        ),
        vec![]
    );
    assert_eq!(
        problems(
            &rules,
            &edited(14, |p| {
                at_limit(p);
                for name in [
                    "scissors_feint",
                    "sombrero",
                    "step_on_skill",
                    "heel_trick",
                    "double_touch",
                ] {
                    p.cards.push(card(name));
                }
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

/// Weighted Pass left the free list the pass skills share with
/// Pinpoint Crossing: a regular (slot 1) at his eight non-free cards
/// holding Pinpoint Crossing reports nothing; holding Weighted Pass he
/// is one card over.
#[test]
fn weighted_pass_costs_a_non_medal_a_card() {
    let rules = rules();
    let at_limit = |p: &mut PlayerView| {
        for name in [
            "long_throw",
            "acrobatic_clear",
            "penalty_specialist",
            "man_marking",
            "super_sub",
        ] {
            p.cards.push(card(name));
        }
    };
    assert_eq!(
        problems(
            &rules,
            &edited(1, |p| {
                at_limit(p);
                p.cards.push(card("pinpoint_crossing"));
            })
        ),
        vec![]
    );
    assert_eq!(
        problems(
            &rules,
            &edited(1, |p| {
                at_limit(p);
                p.cards.push(card("weighted_pass"));
            })
        ),
        vec![error(
            Some(1),
            ViolationKind::Cards {
                non_free: 9,
                limit: 8
            }
        )]
    );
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
/// is free: one row per outfield position — the gold (slot 9) registered
/// at another position of that position's colour and rated A there too,
/// at his tier's card limit (eight non-free), so an A that cost a card
/// would put him over. Each row is one of the twelve specials.
#[test]
fn a_medals_a_within_his_colour_is_free() {
    let rules = rules();
    let at_limit = |p: &mut PlayerView| {
        for name in ["long_throw", "acrobatic_clear"] {
            p.cards.push(card(name));
        }
    };
    for (registered, rated_a) in [
        ("LB", "CB"),
        ("CB", "LB"),
        ("CB", "RB"),
        ("CMF", "DMF"),
        ("DMF", "CMF"),
        ("DMF", "LMF"),
        ("DMF", "RMF"),
        ("DMF", "AMF"),
        ("RWF", "LWF"),
        ("LWF", "RWF"),
        ("CF", "SS"),
        ("SS", "CF"),
    ] {
        let team = edited(9, |p| {
            at_limit(p);
            p.position = Some(position(registered));
            p.ratings = [0; 13];
            p.ratings[usize::from(position(registered).0)] = 2;
            p.ratings[usize::from(position(rated_a).0)] = 2;
        });
        assert_eq!(
            problems(&rules, &team),
            vec![],
            "registered {registered}, A at {rated_a}"
        );
    }
}

/// The same medal rated A at a position of another colour — registered
/// DMF (green), A at CB (blue) — is one card over: the extra A position
/// past his allowance costs a card, and at his limit that is the
/// `Cards` violation.
#[test]
fn a_medals_a_in_another_colour_costs_a_card() {
    let rules = rules();
    let team = edited(9, |p| {
        for name in ["long_throw", "acrobatic_clear"] {
            p.cards.push(card(name));
        }
        p.position = Some(position("DMF"));
        p.ratings = [0; 13];
        p.ratings[usize::from(position("DMF").0)] = 2;
        p.ratings[usize::from(position("CB").0)] = 2;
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

/// A 185 cm player may hold an A at CB — VTL11 forbade it — but not at
/// GK: rated A at CB (slot 3, buffed, keeping his RB) reports nothing;
/// rated A at GK he reports the special's forbid and the `GkSecondA`
/// flag an A at GK beside another always gives.
#[test]
fn a_185cm_player_may_hold_an_a_at_cb_but_not_at_gk() {
    let rules = rules();
    let (rb, cb, gk) = (position("RB"), position("CB"), position("GK"));
    assert_eq!(
        problems(&rules, &edited(3, |p| p.ratings[usize::from(cb.0)] = 2)),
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
