// AATF ruleset, a Rhai script. Open it in the Ruleset editor to change it.
const RULESET = #{
    schema: 1,
    name: "/vt/ League 12 Friendlies",
    page: "https://implyingrigged.info/wiki//vt/_League_12_Friendlies",

    stats: #{
        rating: ["clearing"],
        at_most: [],
    },

    tiers: [
        #{ id: "gold", label: "Gold", count: 2,
           when: #{ height_min: 197, height_max: 197, ranges: #{ swerve: [99, 99] } },
           rate: 99, form: 8, injury_resistance: 1,
           stats: #{ place_kicking: 93, defensive_prowess: 55, ball_winning: 93,
                     speed: 93, explosive_power: 93, physical_contact: 93, stamina: 93 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 3 }, a_positions: 1,
           name_color: "cc9900ff" },
        #{ id: "silver", label: "Silver", count: 3,
           when: #{ height_min: 192, height_max: 192, ranges: #{ swerve: [88, 88] } },
           rate: 88, form: 8, injury_resistance: 1,
           stats: #{ heading: 95, defensive_prowess: 66, jump: 95, tight_possession: 95 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 2 }, a_positions: 1,
           name_color: "51bbc4ff" },
        #{ id: "regular", label: "Regular", count: 8,
           when: #{ height_min: 180, height_max: 180 },
           rate: 77, form: 4, injury_resistance: 1,
           stats: #{ attacking_prowess: 87, ball_control: 87, dribbling: 87,
                    low_pass: 87, lofted_pass: 87, finishing: 87,
                    place_kicking: 70, swerve: 87, ball_winning: 72,
                    kicking_power: 87, physical_contact: 72, jump: 72,
                    catching: 70, reflexes: 73, coverage: 73, stamina: 67,
                    tight_possession: 87, aggression: 95 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 1 }, a_positions: 2 },
        #{ id: "buffed", label: "Buffed", count: 10,
           when: #{ height_min: 185, height_max: 185 },
           rate: 77, form: 4, injury_resistance: 1,
           stats: #{ attacking_prowess: 92, ball_control: 87, dribbling: 92,
                    low_pass: 87, lofted_pass: 87, finishing: 87,
                    place_kicking: 70, swerve: 87, defensive_prowess: 47,
                    ball_winning: 60, kicking_power: 92, speed: 92,
                    explosive_power: 92, body_control: 92, catching: 70,
                    reflexes: 73, coverage: 73, stamina: 62,
                    tight_possession: 87, aggression: 87 },
           weak_foot: #{ usage: 4, accuracy: 4 },
           cards: 8, min_cards: 3, free: #{ com: 1 }, a_positions: 2 },
    ],

    universal: #{
        registered_position_a: true, no_b_ratings: true, gk_not_second_a: true,
        captain_required: true,
        age: [15, 50], weight: #{ floor: 30, below: 129, above: 81 },
        min_goalkeepers: 2, max_skill_cards: 15, max_com_styles: 5,
    },

    specials: [
        #{ label: "The trick cards are free", then: #{ free_cards: [
            "scissors_feint", "flip_flap", "sombrero", "marseille_turn",
            "scotch_move", "crossover_turn", "step_on_skill", "heading",
            "heel_trick", "acrobatic_finishing", "first_time_shot", "rabona",
            "no_look_pass", "malicia"] } },
        #{ label: "The pass skills are free to non-medals",
           when: #{ tiers: ["regular", "buffed"] },
           then: #{ free_cards: ["one_touch_pass", "pinpoint_crossing"] } },
        #{ label: "The captain's Captaincy card is free",
           when: #{ captain: true }, then: #{ free_cards: ["captaincy"] } },
        #{ label: "Trickster is a free COM style",
           then: #{ free_cards: ["trickster"] } },
        #{ label: "Malicia is required", then: #{ require_cards: ["malicia"] } },
        #{ label: "The GK Penalty Specialist card is banned",
           when: #{ holds: ["gk_penalty_specialist"] },
           then: #{ forbid: "The GK Penalty Specialist card is banned" } },
        #{ label: "Regulars cannot be captain",
           when: #{ tiers: ["regular", "buffed"], captain: true },
           then: #{ forbid: "Regulars can't be captain" } },
        #{ label: "Medals cannot be goalkeepers",
           when: #{ tiers: ["gold", "silver"], positions: ["GK"] },
           then: #{ forbid: "Medals cannot play as GK" } },
        #{ label: "185cm players have no A at GK",
           when: #{ tiers: ["buffed"], rated_a_at: ["GK"] },
           then: #{ forbid: "185cm players may not have an A-position at GK" } },
        #{ label: "A goalkeeper's form is 8",
           when: #{ tiers: ["regular"], positions: ["GK"] },
           then: #{ form: 4 } },
        #{ label: "A goalkeeper has no second A position",
           when: #{ positions: ["GK"] },
           then: #{ max_a_positions: 1 } },
        #{ label: "Medals playing Goal Poacher, Box-to-Box or Anchor Man are 2/2 weak foot",
           when: #{ tiers: ["gold", "silver"],
                    playing_styles: ["goal_poacher", "box_to_box", "anchor_man"] },
           then: #{ weak_foot: #{ usage: 2, accuracy: 2 } } },
        #{ label: "A medal's A at CB is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LB", "RB"], rated_a_at: ["CB"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at LB is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["CB", "RB"], rated_a_at: ["LB"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at RB is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["CB", "LB"], rated_a_at: ["RB"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at DMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["CMF", "LMF", "RMF", "AMF"],
                    rated_a_at: ["DMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at CMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "LMF", "RMF", "AMF"],
                    rated_a_at: ["CMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at LMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "CMF", "RMF", "AMF"],
                    rated_a_at: ["LMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at RMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "CMF", "LMF", "AMF"],
                    rated_a_at: ["RMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at AMF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["DMF", "CMF", "LMF", "RMF"],
                    rated_a_at: ["AMF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at LWF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["RWF", "SS", "CF"], rated_a_at: ["LWF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at RWF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LWF", "SS", "CF"], rated_a_at: ["RWF"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at SS is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LWF", "RWF", "CF"], rated_a_at: ["SS"] },
           then: #{ a_positions: 1 } },
        #{ label: "A medal's A at CF is free within his colour",
           when: #{ tiers: ["gold", "silver"], positions: ["LWF", "RWF", "SS"], rated_a_at: ["CF"] },
           then: #{ a_positions: 1 } },
    ],

    logo: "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",
};

// ==== CUSTOM CHECKS: optional, hand-written; the Ruleset editor keeps this section as it is ====
// What the schema cannot carry: the goalkeeper maximum (min_goalkeepers is a floor), and the
// 185cm players' registered positions, which no 180cm player may share.
fn custom_checks(team) {
    let found = [];
    let goalkeepers = 0;
    for player in team.players {
        if player.position == "GK" { goalkeepers += 1; }
    }
    if goalkeepers > 2 {
        found.push(#{ kind: "Custom", text: "More than two goalkeepers" });
    }
    let positions = [];
    for player in team.players {
        if player.height == 185 && player.position != () {
            positions.push(player.position);
        }
    }
    for player in team.players {
        if player.height == 180 && player.position in positions {
            found.push(#{ kind: "Custom",
                          text: "A 180cm player shares a 185cm player's registered position",
                          slot: player.slot });
        }
    }
    found
}
