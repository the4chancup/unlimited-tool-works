//! The words a member reads for the settings of a player's look: each key's
//! name and what a stored value of it says. Every tool that lists such
//! settings takes them from here, so a setting reads the same everywhere.

use std::borrow::Cow;

use pes_version::PesVersion;

use super::document::{file_number, toml_form};
use super::keys::{KeyTable, Kind, SettingKey};

/// What the outfielder gloves say for a stored 0, and for any other value.
const GLOVES_WORDS: [&str; 2] = ["Off", "Worn in winter"];

impl SettingKey {
    /// The label of the control that the Save editor's Appearance screen
    /// draws for the key; `None` for a key it draws no control for.
    pub const fn screen_label(self) -> Option<&'static str> {
        Some(match self {
            SettingKey::BootsId => "Boots ID",
            SettingKey::GlovesId => "Gloves ID",
            SettingKey::SkinColor => "Skin",
            SettingKey::IrisColor => "Iris",
            SettingKey::NeckLength => "Neck length",
            SettingKey::NeckSize => "Neck size",
            SettingKey::ShoulderHeight => "Shoulder height",
            SettingKey::ShoulderWidth => "Shoulder width",
            SettingKey::Chest => "Chest",
            SettingKey::Waist => "Waist",
            SettingKey::ArmSize => "Arm size",
            SettingKey::ArmLength => "Arm length",
            SettingKey::Thigh => "Thigh",
            SettingKey::Calf => "Calf",
            SettingKey::LegLength => "Leg length",
            SettingKey::HeadLength => "Head length",
            SettingKey::HeadWidth => "Head width",
            SettingKey::HeadDepth => "Head depth",
            SettingKey::Sleeves => "Sleeves",
            SettingKey::Inners => "Inners",
            SettingKey::Socks => "Socks",
            SettingKey::Undershorts => "Undershorts",
            SettingKey::Untucked => "Shirttail out",
            SettingKey::AnkleTaping => "Ankle taping",
            SettingKey::WristTaping => "Wrist taping",
            SettingKey::WristTapeColorLeft => "Wrist tape left",
            SettingKey::WristTapeColorRight => "Wrist tape right",
            SettingKey::Spectacles => "Spectacles",
            SettingKey::SpectaclesColor => "Spectacles color",
            SettingKey::Gloves => "Outfielder gloves",
            SettingKey::GlovesColor => "Gloves color",
            SettingKey::HunchingDribbling => "Hunching (dribbling)",
            SettingKey::HunchingRunning => "Hunching (running)",
            SettingKey::ArmMovementDribbling => "Arm movement (dribbling)",
            SettingKey::ArmMovementRunning => "Arm movement (running)",
            SettingKey::CornerKick => "Corner kick",
            SettingKey::FreeKick => "Free kick",
            SettingKey::PenaltyKick => "Penalty kick",
            SettingKey::Dribbling => "Dribbling motion",
            SettingKey::GoalCelebration1 => "Goal celebration 1",
            SettingKey::GoalCelebration2 => "Goal celebration 2",
            SettingKey::Star => "Star rating",
            SettingKey::PlayingAttitude => "Playing attitude",
            // The keys of the face and the hair, which no screen draws.
            _ => return None,
        })
    }

    /// The key's label, the same on every version: its control's
    /// (`screen_label`), or its code name in words (`field_words`).
    pub fn label(self) -> Cow<'static, str> {
        match self.screen_label() {
            Some(label) => Cow::Borrowed(label),
            None => Cow::Owned(field_words(&format!("{self:?}"))),
        }
    }

    /// The key's name for a place with no heading over it: its label, a
    /// motion's saying that it is one ("Free kick motion").
    pub fn name_alone(self) -> Cow<'static, str> {
        let label = self.label();
        if self.spec().table == KeyTable::Motion && !label.ends_with("motion") {
            Cow::Owned(format!("{label} motion"))
        } else {
            label
        }
    }

    /// `stored` as the key's control shows it on `version`: a number on the
    /// control's own scale, an option's words, or on or off. The stored
    /// number itself stands for a value that is none of the version's
    /// options (White on PES 21), and for every value of a key that no
    /// control is drawn for.
    pub fn value_words(self, version: PesVersion, stored: u32) -> String {
        let number = i64::from(stored);
        if self.screen_label().is_none() {
            return number.to_string();
        }
        if self == SettingKey::Gloves {
            return GLOVES_WORDS[usize::from(stored != 0)].to_owned();
        }
        // `version_kind` is `None` on a version that lacks the key.
        match self.version_kind(version).unwrap_or(self.spec().kind) {
            Kind::Signed { limit } => (number - i64::from(limit)).to_string(),
            Kind::OneBased { .. } => (number + 1).to_string(),
            Kind::Bool => on_off(stored).to_owned(),
            Kind::Labels { pairs, first } => stored
                .checked_sub(u32::from(first))
                .and_then(|index| pairs.get(usize::try_from(index).ok()?))
                .map_or_else(|| number.to_string(), |(_, words)| (*words).to_owned()),
            // No control is drawn for a key of the last two kinds.
            Kind::Number { .. } | Kind::PlusOne { .. } | Kind::Mapped(_) => number.to_string(),
        }
    }

    /// `stored` as `settings.toml` or `ingame_face.toml` writes it: a number
    /// on the file's scale, `true` or `false`, or an option's text without
    /// its quotes. A value past what the file takes, which a save can hold,
    /// is a number too.
    pub fn file_words(self, stored: u8) -> String {
        match toml_form(self, stored, false) {
            Ok(value) => value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned),
            Err(_) => file_number(self.spec().kind, stored).to_string(),
        }
    }
}

/// A stored flag in words: any set bit reads "on".
pub fn on_off(stored: u32) -> &'static str {
    if stored == 0 { "off" } else { "on" }
}

/// A save field that no screen labels, named in words from its code name: a
/// word starts at a capital or a digit after a small letter, and at a
/// capital after a digit; the words in sentence case, Id as ID and Com as
/// COM, a PES 2015-only field marked so (`NoseHeight` is "Nose height",
/// `Color1Red` "Color 1 red", `EditedComStyles` "Edited COM styles",
/// `Pes15JawDepth` "Jaw depth (PES 2015)").
pub fn field_words(name: &str) -> String {
    let (name, pes15) = match name.strip_prefix("Pes15") {
        Some(rest) => (rest, true),
        None => (name, false),
    };
    let mut spaced = String::new();
    let mut previous: Option<char> = None;
    for c in name.chars() {
        if let Some(previous) = previous
            && ((previous.is_ascii_lowercase() && (c.is_ascii_uppercase() || c.is_ascii_digit()))
                || (previous.is_ascii_digit() && c.is_ascii_uppercase()))
        {
            spaced.push(' ');
        }
        spaced.push(c);
        previous = Some(c);
    }
    let words: Vec<String> = spaced
        .split(' ')
        .map(|word| match word {
            "Id" => "ID".to_owned(),
            "Com" => "COM".to_owned(),
            _ => word.to_lowercase(),
        })
        .collect();
    let mut named = words.join(" ");
    if let Some(first) = named.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    if pes15 {
        named.push_str(" (PES 2015)");
    }
    named
}
