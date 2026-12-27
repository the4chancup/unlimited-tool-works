//! A player's overall rating at a position, by the games' own computation,
//! read from their executables. There are two: PES 2016 to 2019 hold one set
//! of tables, and PES 2020 and 2021 another, which also weighs the two
//! abilities they added and the weak foot. Every overall read in game, on
//! PES 2017 and PES 2021, is the number they give. PES 2015's is not read,
//! and takes PES 2016's.

use super::player::{PlayerEntry, PlayerStats};

/// Which abilities a weight row reads. The executables read them unnamed;
/// each row's ability is the one its weights' profile names (the finishing
/// row weighs CF 36, the heading row CB 23). Overalls read in game settled
/// the rows it left open. In PES 2017, the row weighing DMF 12 reads swerve,
/// not kicking power; the one weighing SS 6 reads kicking power; and the one
/// weighing DMF 13 reads the mean of body control and physical contact, not
/// body control alone. In PES 2021, two rows weigh GK 11: one reads jump,
/// the other physical contact, not body control.
#[derive(Clone, Copy)]
enum Term {
    /// One ability.
    Ability(fn(&PlayerStats) -> u8),
    /// The mean, rounded down, of the abilities the save's version stores:
    /// PES 2015 has no clearing, reflexes or coverage, PES 2015 and 2016 no
    /// physical contact, and a mean over the ones they have keeps the term on
    /// the same scale. An ability that only some versions store is a mean of
    /// one.
    Mean(&'static [fn(&PlayerStats) -> Option<u8>]),
}

impl Term {
    fn value(self, stats: &PlayerStats) -> u32 {
        match self {
            Term::Ability(get) => u32::from(get(stats)),
            Term::Mean(gets) => {
                let (sum, count) = gets
                    .iter()
                    .filter_map(|get| get(stats))
                    .fold((0, 0), |(sum, count), value| {
                        (sum + u32::from(value), count + 1)
                    });
                // A formula's versions all store the first ability of each
                // of its means (PES 2015's catching is its Saving). A record
                // holding none counts 0 rather than dividing by zero.
                sum / count.max(1)
            }
        }
    }
}

/// One of the two computations: its weight rows, each a weight per position
/// in the position byte's order (GK CB LB RB DMF CMF LMF RMF AMF LWF RWF SS
/// CF). The executables' columns put some right-side positions before their
/// left twins; the twins' weights are equal, so this order reads the same
/// numbers.
struct Formula {
    /// The abilities' rows. Each enters as `max(1, value - 25)`.
    abilities: &'static [(Term, [u32; 13])],
    /// The weak foot's row.
    weak_foot: [u32; 13],
    /// What the weak foot counts, multiplied by its row's weight.
    weak_foot_value: fn(&PlayerStats) -> u32,
}

/// PES 2016 to 2019's. Its weak foot is taken as an ability is, 25 off and
/// at least 1, so the 2-bit field counts 1 whatever it holds.
const PES16: Formula = Formula {
    abilities: &PES16_ABILITIES,
    weak_foot: [0, 24, 58, 58, 24, 24, 56, 56, 38, 47, 47, 38, 38],
    weak_foot_value: |_| 1,
};

/// PES 2020 and 2021's. Its weak foot counts as stored, 0 to 3. That it is
/// the usage and not the accuracy is inferred from what the game does with
/// the same value in a match: every player read in game had the two equal.
const PES20: Formula = Formula {
    abilities: &PES20_ABILITIES,
    weak_foot: [0, 23, 56, 56, 23, 23, 56, 56, 37, 47, 47, 37, 38],
    weak_foot_value: |s| u32::from(s.weak_foot_usage),
};

impl Formula {
    /// The formula of the version `stats` come from: PES 2020 is the first
    /// whose saves hold Tight Possession.
    fn of(stats: &PlayerStats) -> &'static Formula {
        if stats.tight_possession.is_some() {
            &PES20
        } else {
            &PES16
        }
    }
}

const PES16_ABILITIES: [(Term, [u32; 13]); 19] = [
    (
        Term::Ability(|s| s.attacking_prowess),
        [0, 0, 6, 6, 7, 5, 7, 7, 14, 17, 17, 15, 31],
    ),
    (
        Term::Ability(|s| s.ball_control),
        [0, 0, 10, 10, 18, 24, 15, 15, 24, 19, 19, 19, 24],
    ),
    (
        Term::Ability(|s| s.dribbling),
        [0, 0, 14, 14, 15, 24, 25, 25, 24, 22, 22, 19, 14],
    ),
    (
        Term::Ability(|s| s.low_pass),
        [0, 0, 0, 0, 18, 24, 7, 7, 22, 5, 5, 9, 0],
    ),
    (
        Term::Ability(|s| s.lofted_pass),
        [0, 0, 14, 14, 19, 21, 12, 12, 14, 9, 9, 9, 0],
    ),
    (
        Term::Ability(|s| s.finishing),
        [0, 0, 0, 0, 0, 0, 0, 0, 17, 11, 11, 14, 36],
    ),
    (Term::Ability(|s| s.place_kicking), [0; 13]),
    (
        Term::Ability(|s| s.swerve),
        [0, 0, 0, 0, 12, 0, 4, 4, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.heading),
        [0, 23, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3],
    ),
    (
        Term::Ability(|s| s.defensive_prowess),
        [0, 26, 14, 14, 8, 3, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.ball_winning),
        [0, 26, 13, 13, 4, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.kicking_power),
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 5, 6, 3],
    ),
    (
        Term::Ability(|s| s.speed),
        [0, 10, 16, 16, 3, 4, 24, 24, 5, 15, 15, 9, 5],
    ),
    (
        Term::Ability(|s| s.explosive_power),
        [0, 0, 14, 14, 3, 6, 22, 22, 7, 15, 15, 22, 5],
    ),
    (
        Term::Mean(&[|s| Some(s.body_control), |s| s.physical_contact]),
        [11, 20, 12, 12, 13, 5, 0, 0, 5, 6, 6, 7, 9],
    ),
    (
        Term::Ability(|s| s.jump),
        [11, 20, 12, 12, 5, 0, 0, 0, 0, 0, 0, 0, 3],
    ),
    (
        Term::Mean(&[|s| Some(s.goalkeeping), |s| s.coverage]),
        [49, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Mean(&[|s| s.catching, |s| s.clearing, |s| s.reflexes]),
        [49, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.stamina),
        [0, 9, 14, 14, 14, 17, 13, 13, 3, 6, 6, 4, 0],
    ),
];

const PES20_ABILITIES: [(Term, [u32; 13]); 22] = [
    (
        Term::Ability(|s| s.attacking_prowess),
        [0, 0, 6, 6, 7, 5, 7, 7, 14, 17, 17, 15, 31],
    ),
    (
        Term::Ability(|s| s.ball_control),
        [0, 0, 9, 9, 18, 23, 15, 15, 23, 19, 19, 19, 23],
    ),
    (
        Term::Ability(|s| s.dribbling),
        [0, 0, 9, 9, 10, 16, 17, 17, 17, 15, 15, 13, 9],
    ),
    (
        Term::Mean(&[|s| s.tight_possession]),
        [0, 0, 5, 5, 5, 8, 8, 8, 7, 7, 7, 6, 5],
    ),
    (
        Term::Ability(|s| s.low_pass),
        [0, 0, 0, 0, 18, 23, 7, 7, 21, 5, 5, 9, 0],
    ),
    (
        Term::Ability(|s| s.lofted_pass),
        [0, 0, 14, 14, 19, 21, 12, 12, 14, 9, 9, 9, 0],
    ),
    (
        Term::Ability(|s| s.finishing),
        [0, 0, 0, 0, 0, 0, 0, 0, 17, 11, 11, 14, 36],
    ),
    (
        Term::Ability(|s| s.place_kicking),
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.swerve),
        [0, 0, 0, 0, 12, 0, 4, 4, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.heading),
        [0, 22, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3],
    ),
    (
        Term::Ability(|s| s.defensive_prowess),
        [0, 25, 14, 14, 7, 3, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.ball_winning),
        [0, 17, 8, 8, 3, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Mean(&[|s| s.aggression]),
        [0, 8, 5, 5, 1, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.kicking_power),
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 5, 6, 3],
    ),
    (
        Term::Ability(|s| s.speed),
        [0, 10, 16, 16, 3, 4, 24, 24, 5, 15, 15, 9, 5],
    ),
    (
        Term::Ability(|s| s.explosive_power),
        [0, 0, 14, 14, 3, 6, 21, 21, 7, 15, 15, 21, 5],
    ),
    (
        Term::Mean(&[|s| s.physical_contact]),
        [11, 19, 8, 8, 9, 3, 0, 0, 2, 2, 2, 2, 8],
    ),
    (
        Term::Ability(|s| s.body_control),
        [0, 0, 4, 4, 4, 2, 0, 0, 3, 4, 4, 5, 2],
    ),
    (
        Term::Ability(|s| s.jump),
        [11, 19, 11, 11, 5, 0, 0, 0, 0, 0, 0, 0, 3],
    ),
    (
        Term::Mean(&[|s| Some(s.goalkeeping), |s| s.coverage]),
        [50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Mean(&[|s| s.catching, |s| s.clearing, |s| s.reflexes]),
        [48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        Term::Ability(|s| s.stamina),
        [0, 9, 14, 14, 14, 17, 13, 13, 3, 6, 6, 4, 0],
    ),
];

/// The bonus at the registered position, in the position byte's order. The
/// bonuses and the blend are the same in both formulas.
const REGISTERED: [u32; 13] = [8, 8, 9, 9, 9, 8, 8, 8, 8, 10, 10, 9, 8];
/// The bonus at a playable position rated A.
const RATED_A: [u32; 13] = [5, 5, 4, 4, 4, 5, 5, 5, 5, 4, 4, 5, 5];
/// The bonus at a playable position rated B (a C has none).
const RATED_B: [u32; 13] = [3, 3, 2, 2, 2, 3, 3, 3, 3, 2, 2, 3, 3];

/// The registered position's blend term by the ability terms' mean, 0 to 99.
const BLEND: [u32; 100] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48,
    49, 50, 51, 52, 56, 59, 62, 65, 67, 70, 73, 75, 77, 79, 82, 83, 85, 87, 89, 90, 92, 93, 94, 95,
    96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113,
];

/// `PlayerPositions::playable`'s order as position bytes: entry `i` rates
/// the position `PLAYABLE_ORDER[i]` (CF first, GK last).
const PLAYABLE_ORDER: [u8; 13] = [12, 11, 9, 10, 8, 4, 5, 6, 7, 1, 2, 3, 0];

impl PlayerEntry {
    /// The player's overall at `position` (a position byte, GK 0 to CF 12) by
    /// his version's formula; `None` for a byte past CF. The weighted terms,
    /// summed and rounded to hundredths' units; the position's bonus
    /// (registered, A, B); at his registered position, unless it is GK, 60%
    /// of that and 40% of the blend table at the ability terms' mean; clamped
    /// to 40-109.
    pub fn overall_at(&self, position: u8) -> Option<u8> {
        let col = usize::from(position);
        if col >= REGISTERED.len() {
            return None;
        }
        let stats = &self.stats;
        let formula = Formula::of(stats);
        let abilities: u32 = formula
            .abilities
            .iter()
            .map(|(term, weights)| weights[col] * term.value(stats).saturating_sub(25).max(1))
            .sum();
        let sum = abilities + formula.weak_foot[col] * (formula.weak_foot_value)(stats);
        let registered = self.positions.registered == position;
        let bonus = if registered {
            REGISTERED[col]
        } else {
            let slot = PLAYABLE_ORDER
                .iter()
                .position(|&p| p == position)
                .expect("PLAYABLE_ORDER holds every position byte below 13");
            let rating = self.positions.playable[slot];
            // 3, a rating no save holds, reads as an A, as the executable's
            // "at least A" test does.
            match rating {
                2.. => RATED_A[col],
                1 => RATED_B[col],
                _ => 0,
            }
        };
        let mut overall = (sum + 50) / 100 + bonus;
        if registered && position != 0 {
            let terms: u32 = formula
                .abilities
                .iter()
                .map(|(term, _)| term.value(stats))
                .sum();
            let count = u32::try_from(formula.abilities.len()).expect("a short table");
            // Abilities stop at 99 in game, so the mean does; a save holding
            // more reads the table's last entry rather than past its end.
            let mean = usize::try_from(((terms * 100 / count + 50) / 100).min(99))
                .expect("99 fits a usize");
            overall = (overall * 60 + 50 + BLEND[mean] * 40) / 100;
        }
        Some(u8::try_from(overall.clamp(40, 109)).expect("109 fits a u8"))
    }
}

#[cfg(test)]
mod tests;
