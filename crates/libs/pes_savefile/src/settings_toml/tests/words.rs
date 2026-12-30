//! The words a member reads for each key: its label, its name alone and its
//! stored values, against the words written out here.

use super::*;
use crate::settings_toml::field_words;

/// Every key the Appearance screen draws a control for, with its label and
/// its name alone.
const DRAWN: [(SettingKey, &str, &str); 43] = [
    (SettingKey::BootsId, "Boots ID", "Boots ID"),
    (SettingKey::GlovesId, "Gloves ID", "Gloves ID"),
    (SettingKey::SkinColor, "Skin", "Skin"),
    (SettingKey::IrisColor, "Iris", "Iris"),
    (SettingKey::NeckLength, "Neck length", "Neck length"),
    (SettingKey::NeckSize, "Neck size", "Neck size"),
    (
        SettingKey::ShoulderHeight,
        "Shoulder height",
        "Shoulder height",
    ),
    (
        SettingKey::ShoulderWidth,
        "Shoulder width",
        "Shoulder width",
    ),
    (SettingKey::Chest, "Chest", "Chest"),
    (SettingKey::Waist, "Waist", "Waist"),
    (SettingKey::ArmSize, "Arm size", "Arm size"),
    (SettingKey::ArmLength, "Arm length", "Arm length"),
    (SettingKey::Thigh, "Thigh", "Thigh"),
    (SettingKey::Calf, "Calf", "Calf"),
    (SettingKey::LegLength, "Leg length", "Leg length"),
    (SettingKey::HeadLength, "Head length", "Head length"),
    (SettingKey::HeadWidth, "Head width", "Head width"),
    (SettingKey::HeadDepth, "Head depth", "Head depth"),
    (SettingKey::Sleeves, "Sleeves", "Sleeves"),
    (SettingKey::Inners, "Inners", "Inners"),
    (SettingKey::Socks, "Socks", "Socks"),
    (SettingKey::Undershorts, "Undershorts", "Undershorts"),
    (SettingKey::Untucked, "Shirttail out", "Shirttail out"),
    (SettingKey::AnkleTaping, "Ankle taping", "Ankle taping"),
    (SettingKey::WristTaping, "Wrist taping", "Wrist taping"),
    (
        SettingKey::WristTapeColorLeft,
        "Wrist tape left",
        "Wrist tape left",
    ),
    (
        SettingKey::WristTapeColorRight,
        "Wrist tape right",
        "Wrist tape right",
    ),
    (SettingKey::Spectacles, "Spectacles", "Spectacles"),
    (
        SettingKey::SpectaclesColor,
        "Spectacles color",
        "Spectacles color",
    ),
    (SettingKey::Gloves, "Outfielder gloves", "Outfielder gloves"),
    (SettingKey::GlovesColor, "Gloves color", "Gloves color"),
    (
        SettingKey::HunchingDribbling,
        "Hunching (dribbling)",
        "Hunching (dribbling) motion",
    ),
    (
        SettingKey::HunchingRunning,
        "Hunching (running)",
        "Hunching (running) motion",
    ),
    (
        SettingKey::ArmMovementDribbling,
        "Arm movement (dribbling)",
        "Arm movement (dribbling) motion",
    ),
    (
        SettingKey::ArmMovementRunning,
        "Arm movement (running)",
        "Arm movement (running) motion",
    ),
    (SettingKey::CornerKick, "Corner kick", "Corner kick motion"),
    (SettingKey::FreeKick, "Free kick", "Free kick motion"),
    (
        SettingKey::PenaltyKick,
        "Penalty kick",
        "Penalty kick motion",
    ),
    (
        SettingKey::Dribbling,
        "Dribbling motion",
        "Dribbling motion",
    ),
    (
        SettingKey::GoalCelebration1,
        "Goal celebration 1",
        "Goal celebration 1 motion",
    ),
    (
        SettingKey::GoalCelebration2,
        "Goal celebration 2",
        "Goal celebration 2 motion",
    ),
    (SettingKey::Star, "Star rating", "Star rating"),
    (
        SettingKey::PlayingAttitude,
        "Playing attitude",
        "Playing attitude",
    ),
];

/// The keys of the face and the hair are named from their code names, the
/// PES 2015-only ones marked; every other key has the label of its control.
#[test]
fn every_key_has_its_label_and_its_name_alone() {
    for key in SettingKey::ALL {
        let drawn = DRAWN.iter().find(|(listed, ..)| *listed == key);
        let on_the_face = matches!(key.spec().table, KeyTable::Face | KeyTable::Hair);
        assert_eq!(drawn.is_none(), on_the_face, "{key:?}");
        assert_eq!(
            key.screen_label(),
            drawn.map(|(_, label, _)| *label),
            "{key:?}"
        );
    }
    let named_in_words = [
        (SettingKey::JawHeight, "Jaw height", "Jaw height"),
        (SettingKey::HairLength, "Hair length", "Hair length"),
        (
            SettingKey::Pes15JawDepth,
            "Jaw depth (PES 2015)",
            "Jaw depth (PES 2015)",
        ),
        (
            SettingKey::Pes15NoseAngle,
            "Nose angle (PES 2015)",
            "Nose angle (PES 2015)",
        ),
        (
            SettingKey::Pes15HairLength,
            "Hair length (PES 2015)",
            "Hair length (PES 2015)",
        ),
    ];
    for (key, label, name) in DRAWN.into_iter().chain(named_in_words) {
        assert_eq!(key.label(), label, "{key:?}'s label");
        assert_eq!(key.name_alone(), name, "{key:?}'s name alone");
    }
}

/// Two rows of one table never read the same, whatever the version.
#[test]
fn no_two_keys_of_a_table_share_a_name() {
    let mut names = HashSet::new();
    for key in SettingKey::ALL {
        let name = key.name_alone();
        assert!(!name.is_empty(), "{key:?} has a name");
        assert!(
            names.insert((key.spec().table.path(), name.clone())),
            "{key:?}: another key of its table is named {name}"
        );
    }
}

/// Stored values in the words of the key's control: each kind of control,
/// and both sides of what its options hold.
#[test]
fn stored_values_read_as_their_control_shows_them() {
    use PesVersion::{Pes15, Pes17, Pes18, Pes20, Pes21};
    for (version, key, stored, words) in [
        // The IDs, past a byte too.
        (Pes17, SettingKey::BootsId, 0, "0"),
        (Pes17, SettingKey::GlovesId, 3601, "3601"),
        // The motions count from 1, the celebrations from the stored 0.
        (Pes17, SettingKey::FreeKick, 0, "1"),
        (Pes17, SettingKey::HunchingRunning, 2, "3"),
        (Pes21, SettingKey::Dribbling, 3, "4"),
        (Pes17, SettingKey::GoalCelebration1, 0, "0"),
        (Pes17, SettingKey::GoalCelebration2, 7, "7"),
        // The physique, less its limit.
        (Pes17, SettingKey::NeckLength, 0, "-7"),
        (Pes17, SettingKey::NeckLength, 7, "0"),
        (Pes17, SettingKey::Waist, 14, "7"),
        (Pes21, SettingKey::Star, 7, "7"),
        (Pes21, SettingKey::PlayingAttitude, 0, "0"),
        // The options, and a stored value past them.
        (Pes17, SettingKey::Sleeves, 0, "Seasonal"),
        (Pes17, SettingKey::Undershorts, 2, "Winter Long"),
        (Pes17, SettingKey::WristTapeColorLeft, 0, "Strip Colour"),
        (Pes17, SettingKey::WristTapeColorLeft, 3, "Beige"),
        (Pes17, SettingKey::WristTapeColorLeft, 4, "4"),
        (Pes17, SettingKey::GlovesColor, 6, "Pink"),
        (Pes17, SettingKey::IrisColor, 10, "Violet"),
        // The flags, and the gloves' own words.
        (Pes17, SettingKey::Untucked, 0, "off"),
        (Pes17, SettingKey::Untucked, 1, "on"),
        (Pes17, SettingKey::Gloves, 0, "Off"),
        (Pes17, SettingKey::Gloves, 1, "Worn in winter"),
        // The skin colours are the version's: Custom until PES 17, no White
        // on PES 21.
        (Pes17, SettingKey::SkinColor, 7, "Custom"),
        (Pes18, SettingKey::SkinColor, 7, "7"),
        (Pes20, SettingKey::SkinColor, 0, "White"),
        (Pes21, SettingKey::SkinColor, 0, "0"),
        (Pes21, SettingKey::SkinColor, 1, "Light"),
        (Pes21, SettingKey::SkinColor, 6, "Black"),
        (Pes21, SettingKey::SkinColor, 7, "7"),
        // A key without a control reads as stored, whatever its kind.
        (Pes17, SettingKey::JawHeight, 3, "3"),
        (Pes17, SettingKey::HairWaveLevel, 3, "3"),
        (Pes17, SettingKey::EyebrowStyle, 1, "1"),
        (Pes17, SettingKey::HairAccessory, 1, "1"),
        (Pes15, SettingKey::Pes15HairVariation, 5, "5"),
    ] {
        assert_eq!(
            key.value_words(version, stored),
            words,
            "{version:?} {key:?} {stored}"
        );
    }
}

/// Stored values as the files write them, each kind of face and hair key,
/// and values past what the file takes, which a save can hold.
#[test]
fn stored_values_read_as_the_file_writes_them() {
    for (key, stored, words) in [
        // On the file's scale: around 0, from -1, as stored.
        (SettingKey::JawHeight, 3, "-4"),
        (SettingKey::JawHeight, 7, "0"),
        (SettingKey::HairWaveLevel, 0, "-1"),
        (SettingKey::FacialHairType, 12, "12"),
        // The file's own order of the presets.
        (SettingKey::HairColorPreset, 5, "1"),
        // An option's text has no quotes.
        (SettingKey::EyebrowStyle, 1, "thick"),
        (SettingKey::Untucked, 1, "true"),
        // Past the file's -7 to 7 and past the last option.
        (SettingKey::JawHeight, 15, "8"),
        (SettingKey::EyebrowStyle, 3, "3"),
    ] {
        assert_eq!(key.file_words(stored), words, "{key:?} {stored}");
    }
}

/// The draft's examples, and the words the rule spells its own way:
/// Id, Color and a leading Pes15.
#[test]
fn field_words_names_a_field_in_words() {
    for (name, words) in [
        ("NoseHeight", "Nose height"),
        ("Color1Red", "Color 1 red"),
        // A digit run is one word: the break sits after it, before a
        // capital, never inside it.
        ("Color12Red", "Color 12 red"),
        ("Pes15JawDepth", "Jaw depth (PES 2015)"),
        ("TeamId", "Team ID"),
        ("EditedAbilities", "Edited abilities"),
        ("EditedComStyles", "Edited COM styles"),
        ("HairColorRed", "Hair color red"),
    ] {
        assert_eq!(field_words(name), words, "{name}");
    }
}
