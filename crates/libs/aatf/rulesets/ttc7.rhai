// AATF ruleset, a Rhai script. Open it in the Ruleset editor to change it.
const RULESET = #{
    schema: 1,
    name: "Tag Team Cup 7",
    page: "https://implyingrigged.info/wiki/Tag_Team_Cup_7",

    stats: #{
        rating: ["dribbling", "goalkeeping", "finishing", "low_pass", "lofted_pass", "heading",
                 "swerve", "catching", "clearing", "reflexes", "coverage", "body_control",
                 "physical_contact", "kicking_power", "explosive_power", "ball_control",
                 "ball_winning", "jump", "place_kicking", "stamina", "speed", "aggression"],
        at_most: ["attacking_prowess", "defensive_prowess",
                  "injury_resistance", "weak_foot_usage", "weak_foot_accuracy"],
    },

    tiers: [
        #{ id: "gold", label: "Gold", count: 2, rate: 99, form: 8, injury_resistance: 3,
           weak_foot: #{ usage: 4, accuracy: 4 }, cards: 6, free: #{ com: 2 }, a_positions: 2 },
        #{ id: "silver", label: "Silver", count: 4, rate: 89, form: 8, injury_resistance: 2,
           weak_foot: #{ usage: 4, accuracy: 4 }, cards: 5, free: #{ com: 1 }, a_positions: 2 },
        #{ id: "goalkeeper", label: "Goalkeeper", counts_as: "regular", when: #{ positions: ["GK"] },
           rate: 77, form: 4, injury_resistance: 1,
           weak_foot: #{ usage: 2, accuracy: 2 }, cards: 3, a_positions: 1 },
        #{ id: "regular", label: "Regular", when: #{ not: #{ positions: ["GK"] } },
           rate: 77, form: 4, injury_resistance: 1,
           weak_foot: #{ usage: 2, accuracy: 2 }, cards: 4, a_positions: 2 },
    ],

    heights: #{
        brackets: [
            #{ id: "manlet", label: "Manlet", up_to: 175 },
            #{ id: "mid",    label: "Mid",    exactly: [180] },
            #{ id: "tall",   label: "Tall",   exactly: [185] },
            #{ id: "giant",  label: "Giant",  exactly: [194] },
        ],
        systems: [
            #{ id: "red", label: "Red",
               quotas: #{ giant: 6, tall: 6, mid: 5, manlet: 6 } },
        ],
    },

    universal: #{
        registered_position_a: true, fielded_at_a: [1], no_b_ratings: true,
        gk_not_second_a: true,
        age: [15, 50], weight: #{ floor: 30, below: 129, above: 81 },
        captain_required: true, min_goalkeepers: 1, max_skill_cards: 41,
        illegal_formations: true,
    },

    specials: [
        #{ label: "The trick cards are free", then: #{ free_cards: [
            "scissors_feint", "flip_flap", "marseille_turn", "sombrero",
            "cut_behind_and_turn", "scotch_move", "rabona", "malicia"] } },
        #{ label: "The captain's Captaincy card is free", when: #{ captain: true },
           then: #{ free_cards: ["captaincy"] } },
        #{ label: "Medals cannot be goalkeepers",
           when: #{ tiers: ["gold", "silver"], positions: ["GK"] },
           then: #{ forbid: "register him at an outfield position" } },
        #{ label: "Medals cannot be 194cm",
           when: #{ tiers: ["gold", "silver"], height_min: 194 },
           then: #{ forbid: "make him 185cm or lower" } },
        #{ label: "Goalkeepers at 189 count as tall",
           when: #{ positions: ["GK"], height_min: 189, height_max: 189 },
           then: #{ height_allowance: 4 } },
        #{ label: "Tall goalkeepers are 189",
           when: #{ positions: ["GK"], height_min: 181, height_max: 188 },
           then: #{ forbid: "make him 189cm" } },
        #{ label: "The lowest height is 155cm", when: #{ height_max: 154 },
           then: #{ forbid: "make him 155cm or taller" } },
        #{ label: "Manlets", when: #{ brackets: ["manlet"] },
           then: #{ cards: 1, free: #{ com: 1 }, weak_foot: #{ usage: 4, accuracy: 4 } } },
        #{ label: "Outfield manlets",
           when: #{ tiers: ["gold", "silver", "regular"], brackets: ["manlet"] },
           then: #{ a_positions: 1 } },
        #{ label: "Regular manlet bonus",
           when: #{ tiers: ["regular", "goalkeeper"], brackets: ["manlet"] },
           then: #{ choice: [#{ stat_bonus: #{ all: 6 } }] } },
    ],

    team_settings: [
        #{ label: "Support settings", auto_substitution: false, auto_offside_trap: false,
           auto_preset_change: false, auto_attack_defence_levels: false, auto_lineup: false },
    ],

    suggestions: ["cards", "com", "a_positions", "weak_foot", "injury_resistance", "choices"],

    logo: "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",
};

// ==== CUSTOM CHECKS: optional, hand-written; the Ruleset editor keeps this section as it is ====
// What the schema cannot carry: a squad has four silvers, and only three may start. The starting
// eleven is the same in all three presets, so the first answers for it.
fn custom_checks(team) {
    let system = team_height_system(team);
    let silvers = 0;
    for player in team.players {
        if !team.fielded_positions(player, 1).is_empty()
            && player_tier(player, team, system) == "silver" {
            silvers += 1;
        }
    }
    if silvers > 3 {
        [#{ kind: "Custom", text: "More than three silvers in the starting eleven" }]
    } else {
        []
    }
}
