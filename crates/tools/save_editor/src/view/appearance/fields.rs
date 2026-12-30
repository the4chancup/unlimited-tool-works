//! The Appearance section's field tables and the helpers that read them: the
//! control rows (`PHYSIQUE`, `STRIP_ENUMS`, `MOTIONS`), the palette colour
//! tables, and the reader of `settings_toml`'s key spec that gives a
//! combo its options (`combo_options`). A control's label is its settings
//! key's (`SettingKey::label`).

use pes_savefile::model::{PlayerAppearance, PlayerMotion};
use pes_savefile::schema::fields::PlayerField;
use pes_savefile::schema::limits::motion_top;
use pes_savefile::settings_toml::{Kind, SettingKey};
use pes_version::PesVersion;

use crate::view::abilities::SmallStat;

/// One `PlayerAppearance` field's row: `(key, get, set)` — `key` its
/// settings key (the label, the scale and the options come from it),
/// `get`/`set` the stored accessors.
pub(crate) type AppearanceField = (
    SettingKey,
    fn(&PlayerAppearance) -> u8,
    fn(&mut PlayerAppearance, u8),
);

const STAR_LABEL: &str = SettingKey::Star
    .screen_label()
    .expect("the Presentation group draws the star rating");
const ATTITUDE_LABEL: &str = SettingKey::PlayingAttitude
    .screen_label()
    .expect("the Presentation group draws the playing attitude");

/// The Presentation group's two stored fields: star rating 0-7 (PES 19+) and
/// playing attitude 0-3 (PES 20+), stored as shown. They affect no play,
/// so they are aesthetics and lock with the rest of the screen —
/// `abilities`' `SmallStat` because the pair shares the Main stats fields'
/// shape.
pub(crate) const PRESENTATION_STATS: [SmallStat; 2] = [
    SmallStat {
        label: STAR_LABEL,
        shown: STAR_LABEL,
        field: PlayerField::Star,
        min: 0,
        max: 7,
        shift: 0,
        get: |stats| stats.star,
        set: |stats, value| stats.star = Some(value),
    },
    SmallStat {
        label: ATTITUDE_LABEL,
        shown: ATTITUDE_LABEL,
        field: PlayerField::PlayingAttitude,
        min: 0,
        max: 3,
        shift: 0,
        get: |stats| stats.playing_attitude,
        set: |stats, value| stats.playing_attitude = Some(value),
    },
];

/// The 14 physique fields, the draft's order (`Kind::Signed` keys).
pub(crate) const PHYSIQUE: [AppearanceField; 14] = [
    (
        SettingKey::NeckLength,
        |a| a.neck_length,
        |a, v| {
            a.neck_length = v;
        },
    ),
    (
        SettingKey::NeckSize,
        |a| a.neck_size,
        |a, v| {
            a.neck_size = v;
        },
    ),
    (
        SettingKey::ShoulderHeight,
        |a| a.shoulder_height,
        |a, v| {
            a.shoulder_height = v;
        },
    ),
    (
        SettingKey::ShoulderWidth,
        |a| a.shoulder_width,
        |a, v| {
            a.shoulder_width = v;
        },
    ),
    (
        SettingKey::Chest,
        |a| a.chest,
        |a, v| {
            a.chest = v;
        },
    ),
    (
        SettingKey::Waist,
        |a| a.waist,
        |a, v| {
            a.waist = v;
        },
    ),
    (
        SettingKey::ArmSize,
        |a| a.arm_size,
        |a, v| {
            a.arm_size = v;
        },
    ),
    (
        SettingKey::ArmLength,
        |a| a.arm_length,
        |a, v| {
            a.arm_length = v;
        },
    ),
    (
        SettingKey::Thigh,
        |a| a.thigh,
        |a, v| {
            a.thigh = v;
        },
    ),
    (
        SettingKey::Calf,
        |a| a.calf,
        |a, v| {
            a.calf = v;
        },
    ),
    (
        SettingKey::LegLength,
        |a| a.leg_length,
        |a, v| {
            a.leg_length = v;
        },
    ),
    (
        SettingKey::HeadLength,
        |a| a.head_length,
        |a, v| {
            a.head_length = v;
        },
    ),
    (
        SettingKey::HeadWidth,
        |a| a.head_width,
        |a, v| {
            a.head_width = v;
        },
    ),
    (
        SettingKey::HeadDepth,
        |a| a.head_depth,
        |a, v| {
            a.head_depth = v;
        },
    ),
];

/// The strip grid's `Kind::Labels` combos: the cells' keys and the
/// stored accessors, `STRIP_ORDER`'s `StripCell::Enum`s.
pub(crate) const STRIP_ENUMS: [AppearanceField; 4] = [
    (
        SettingKey::Sleeves,
        |a| a.sleeves,
        |a, v| {
            a.sleeves = v;
        },
    ),
    (
        SettingKey::Inners,
        |a| a.inners,
        |a, v| {
            a.inners = v;
        },
    ),
    (
        SettingKey::Socks,
        |a| a.socks,
        |a, v| {
            a.socks = v;
        },
    ),
    (
        SettingKey::Undershorts,
        |a| a.undershorts,
        |a, v| {
            a.undershorts = v;
        },
    ),
];

/// One motion control: its settings key, whether the shown scale is
/// 1-based (a celebration is stored as shown, 0 being OFF), and the
/// `PlayerMotion` accessors.
#[derive(Clone, Copy)]
pub(crate) struct MotionField {
    /// The settings key, which gives the label and the save field.
    pub(crate) key: SettingKey,
    /// A 1-based motion shows `stored + 1`.
    pub(crate) one_based: bool,
    /// The stored value.
    pub(super) get: fn(&PlayerMotion) -> u8,
    /// The stored write.
    pub(super) set: fn(&mut PlayerMotion, u8),
}

impl MotionField {
    /// The greatest stored motion that `version`'s game has.
    pub(super) fn top(&self, version: PesVersion) -> u8 {
        self.key
            .player_field()
            .and_then(|field| motion_top(version, field))
            .expect("a motion field has a top")
    }
}

/// The motion controls in the draft's order: the two hunching and two arm
/// fields, the three kick motions, then the two celebrations (the dribbling
/// motion is drawn separately, between the kicks and the celebrations, and
/// Randomize never touches it).
pub(crate) const MOTIONS: [MotionField; 9] = [
    MotionField {
        key: SettingKey::HunchingDribbling,
        one_based: true,
        get: |m| m.hunching_dribbling,
        set: |m, v| m.hunching_dribbling = v,
    },
    MotionField {
        key: SettingKey::HunchingRunning,
        one_based: true,
        get: |m| m.hunching_running,
        set: |m, v| m.hunching_running = v,
    },
    MotionField {
        key: SettingKey::ArmMovementDribbling,
        one_based: true,
        get: |m| m.arm_movement_dribbling,
        set: |m, v| m.arm_movement_dribbling = v,
    },
    MotionField {
        key: SettingKey::ArmMovementRunning,
        one_based: true,
        get: |m| m.arm_movement_running,
        set: |m, v| m.arm_movement_running = v,
    },
    MotionField {
        key: SettingKey::CornerKick,
        one_based: true,
        get: |m| m.corner_kick,
        set: |m, v| m.corner_kick = v,
    },
    MotionField {
        key: SettingKey::FreeKick,
        one_based: true,
        get: |m| m.free_kick,
        set: |m, v| m.free_kick = v,
    },
    MotionField {
        key: SettingKey::PenaltyKick,
        one_based: true,
        get: |m| m.penalty_kick,
        set: |m, v| m.penalty_kick = v,
    },
    MotionField {
        key: SettingKey::GoalCelebration1,
        one_based: false,
        get: |m| m.goal_celebration_1,
        set: |m, v| m.goal_celebration_1 = v,
    },
    MotionField {
        key: SettingKey::GoalCelebration2,
        one_based: false,
        get: |m| m.goal_celebration_2,
        set: |m, v| m.goal_celebration_2 = v,
    },
];

/// The skin palette's swatch colours, the draft's approximations; the last
/// is Custom (the invisible body), which pre-Fox alone has.
const SKIN_COLORS: [[u8; 3]; 8] = [
    [0xF2, 0xD5, 0xC0],
    [0xE8, 0xBF, 0xA0],
    [0xD8, 0xA8, 0x80],
    [0xB8, 0x87, 0x5F],
    [0x9A, 0x73, 0x50],
    [0x6E, 0x4B, 0x30],
    [0x3F, 0x2A, 0x1C],
    [0x2A, 0x3A, 0x1E],
];

/// The iris palette's swatch colours, the draft's approximations.
const IRIS_COLORS: [[u8; 3]; 11] = [
    [0x14, 0x10, 0x0E],
    [0x2E, 0x1F, 0x14],
    [0x5A, 0x3A, 0x22],
    [0x6E, 0x52, 0x38],
    [0x2A, 0x3A, 0x5C],
    [0x3A, 0x3A, 0x3A],
    [0x8C, 0x8C, 0x8C],
    [0x3A, 0x6E, 0xC0],
    [0x8A, 0x4B, 0x24],
    [0x3F, 0x7A, 0x46],
    [0x6A, 0x4B, 0x8A],
];

/// What a palette row draws: the settings key the label and the entry names
/// come from, the first and last index drawn and the swatch colours (the
/// draft's approximations).
pub(crate) struct Palette {
    /// The settings key: its label is the swatch labels' stem, and its
    /// options name the entries (`combo_options`).
    pub(super) key: SettingKey,
    /// The first entry index drawn: 1 for PES 21's skin, which lacks
    /// White, else 0.
    pub(super) first: u8,
    /// The last entry index drawn.
    pub(super) top: u8,
    /// The swatch colours, one per stored index up to the key's top.
    pub(super) colors: &'static [[u8; 3]],
}

/// The palette `key` draws at `version`, the Colors group's swatch rows:
/// its swatch set and drawn entries.
pub(crate) fn palette(version: PesVersion, key: SettingKey) -> Palette {
    let colors = match key {
        SettingKey::SkinColor => SKIN_COLORS.as_slice(),
        SettingKey::IrisColor => IRIS_COLORS.as_slice(),
        _ => unreachable!("{key:?} is not a palette key"),
    };
    let Some(Kind::Labels { pairs, first }) = key.version_kind(version) else {
        unreachable!("{key:?} has no label list at {version:?}")
    };
    Palette {
        key,
        first,
        top: first + u8::try_from(pairs.len() - 1).expect("a palette's names fit u8"),
        colors,
    }
}

/// The words the Appearance screen shows for each of `key`'s values, in
/// stored order (its combos and swatch hovers): a Labels kind's words
/// column. Every key passed here is one (the Outfielder gloves combo, a
/// true/false key, draws its own words).
pub(super) fn combo_options(key: SettingKey) -> Vec<String> {
    match key.spec().kind {
        Kind::Labels { pairs, .. } => pairs.iter().map(|(_, words)| (*words).to_owned()).collect(),
        Kind::Number { .. }
        | Kind::Signed { .. }
        | Kind::OneBased { .. }
        | Kind::PlusOne { .. }
        | Kind::Mapped(_)
        | Kind::Bool => unreachable!("{key:?} is not a combo key"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A Labels key's words column is the screen's, taken as is: the iris's
    // two-word names capitalize only the first, while the undershorts'
    // capitalize both — the game's capitals follow no rule, so no casing
    // rule makes one column from the other, and each key's words are
    // written out here, in stored order.
    #[test]
    fn combo_options_gives_the_screens_words() {
        const STRIP_COLORS: [&str; 8] = [
            "White",
            "Black",
            "Red",
            "Blue",
            "Yellow",
            "Green",
            "Pink",
            "Turquoise",
        ];
        const WRIST_TAPE_COLORS: [&str; 4] = ["Strip Colour", "White", "Black", "Beige"];
        let cases: [(SettingKey, &[&str]); 15] = [
            (
                SettingKey::SkinColor,
                &[
                    "White", "Light", "Fair", "Medium", "Olive", "Brown", "Black", "Custom",
                ],
            ),
            (SettingKey::Sleeves, &["Seasonal", "Short", "Long"]),
            (SettingKey::Inners, &["Off", "Normal", "Turtleneck"]),
            (SettingKey::Socks, &["Standard", "Long", "Short"]),
            (
                SettingKey::Undershorts,
                &["Off", "Short", "Winter Long", "Short Winter Long"],
            ),
            (SettingKey::WristTaping, &["Off", "Right", "Left", "Both"]),
            (SettingKey::WristTapeColorLeft, &WRIST_TAPE_COLORS),
            (SettingKey::WristTapeColorRight, &WRIST_TAPE_COLORS),
            (
                SettingKey::Spectacles,
                &[
                    "None",
                    "Rectangle rimless",
                    "Rectangle half frame",
                    "Rectangle full frame",
                    "Oval rimless",
                    "Oval half frame",
                    "Oval full frame",
                    "Round full frame",
                ],
            ),
            (SettingKey::SpectaclesColor, &STRIP_COLORS),
            (SettingKey::GlovesColor, &STRIP_COLORS),
            (
                SettingKey::IrisColor,
                &[
                    "Black",
                    "Dark brown",
                    "Brown",
                    "Sable",
                    "Navy blue",
                    "Charcoal",
                    "Gray",
                    "Blue",
                    "Sienna",
                    "Green",
                    "Violet",
                ],
            ),
            (SettingKey::EyebrowStyle, &["Normal", "Thick", "Thin"]),
            (
                SettingKey::HairAccessoryColor,
                &[
                    "White",
                    "Dark grey",
                    "Red",
                    "Blue",
                    "Yellow",
                    "Green",
                    "Magenta",
                    "Cyan",
                ],
            ),
            (
                SettingKey::Pes15HairType,
                &["None", "Straight", "Wavy", "Permed", "Dreadlocks"],
            ),
        ];
        for (key, words) in cases {
            assert_eq!(combo_options(key), words, "{key:?}");
        }
        // Every Labels key has its row: one added later is not left out.
        for key in SettingKey::ALL {
            if matches!(key.spec().kind, Kind::Labels { .. }) {
                assert!(
                    cases.iter().any(|(listed, _)| *listed == key),
                    "{key:?} has no row"
                );
            }
        }
    }
}
