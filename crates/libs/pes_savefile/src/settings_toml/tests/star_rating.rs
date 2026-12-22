use super::*;

use crate::settings_toml::document::{AppearanceDocument, emit_appearance, parse_appearance};

// The minus before `star_rating`: read, written and kept in a `settings.toml` alone.

/// The key's comment in a `settings.toml`.
const SETTINGS_COMMENT: &str = "0 to 7 (PES 19 and later): how likely the player is to show up as the team's featured player in the pre-match screen. If he has fpc_on and none of his models shows the kit, the Compiler writes 0 instead; a minus sign (-7) keeps the number, only for special occasions";

/// A `settings.toml` whose `star_rating` line is `line`.
fn text_with(line: &str) -> String {
    format!("[appearance.presentation]\n{line}\nplaying_attitude = 1\n")
}

/// Settings holding the star rating `star` alone, `kept` its minus.
fn rated(star: Option<u8>, kept: bool) -> PlayerSettings {
    let mut settings = PlayerSettings {
        star_rating_kept: kept,
        ..PlayerSettings::default()
    };
    settings.appearance.presentation.star = star;
    settings
}

#[test]
fn a_settings_file_s_star_rating_takes_a_minus() {
    for (written, star, kept) in [
        ("-7", 7, true),
        ("7", 7, false),
        ("0", 0, false),
        ("-0", 0, false),
    ] {
        let settings = PlayerSettings::parse(&text_with(&format!("star_rating = {written}")))
            .unwrap_or_else(|error| panic!("{written}: {error}"));
        assert_eq!(settings.appearance.presentation.star, Some(star));
        assert_eq!(settings.star_rating_kept, kept, "{written}");
    }
    for (written, number) in [("8", 8), ("-8", -8)] {
        match PlayerSettings::parse(&text_with(&format!("star_rating = {written}"))) {
            Err(SettingsError::OutOfRange { key, value, range }) => assert_eq!(
                (key.as_str(), value, range.as_str()),
                ("appearance.presentation.star_rating", number, "-7 to 7")
            ),
            other => panic!("{written}: {other:?}"),
        }
    }
}

#[test]
fn to_toml_writes_the_minus_and_parse_reads_it_back() {
    for (star, kept, line) in [
        (Some(7), true, "star_rating = -7 "),
        (Some(7), false, "star_rating = 7 "),
        // No number to keep: the commented default has no minus.
        (None, true, "# star_rating = 0 "),
    ] {
        let text = rated(star, kept).to_toml().expect("emit");
        assert!(
            text.lines().any(|written| written.starts_with(line)),
            "{line}: {text}"
        );
        let read = PlayerSettings::parse(&text).expect("the written file parses");
        assert_eq!(read.appearance.presentation.star, star, "{line}");
        assert_eq!(read.star_rating_kept, kept && star.is_some(), "{line}");
    }
}

/// A save holds no minus, so a file updated from one keeps its own while the
/// number is the save's.
#[test]
fn update_toml_keeps_the_minus_of_a_number_the_save_still_holds() {
    for (line, saved, updated) in [
        (
            "star_rating = -7  # a note",
            7,
            "star_rating = -7  # a note",
        ),
        ("star_rating = -7  # a note", 5, "star_rating = 5  # a note"),
        ("star_rating = 7", 7, "star_rating = 7"),
    ] {
        let mut document: DocumentMut = text_with(line).parse().expect("TOML");
        rated(Some(saved), false)
            .update_toml(&mut document)
            .expect("the update");
        assert_eq!(
            document.to_string(),
            text_with(updated),
            "{line} over {saved}"
        );
    }
}

/// Neither file goes through the Compiler's rule, so neither takes the minus.
#[test]
fn the_team_toml_and_the_patch_refuse_the_minus() {
    let text: DocumentMut = "[presentation]\nstar_rating = -7\n".parse().expect("TOML");
    for document in [
        AppearanceDocument::Team,
        AppearanceDocument::Patch(PesVersion::Pes21),
    ] {
        match parse_appearance(text.as_item(), "appearance", document) {
            Err(SettingsError::OutOfRange { key, value, range }) => assert_eq!(
                (key.as_str(), value, range.as_str()),
                ("appearance.presentation.star_rating", -7, "0 to 7"),
                "{document:?}"
            ),
            other => panic!("{document:?}: {other:?}"),
        }
    }
}

#[test]
fn only_a_settings_file_s_comment_tells_of_the_minus() {
    let settings = rated(Some(7), false);
    let mut team = String::new();
    emit_appearance(
        &mut team,
        "players.05.appearance",
        &settings.appearance,
        AppearanceDocument::Team,
        false,
    )
    .expect("emit");
    let shared = SettingKey::Star.spec().comment;
    assert!(!shared.contains("minus"), "premise: {shared}");
    for (text, comment) in [
        (settings.to_toml().expect("emit"), SETTINGS_COMMENT),
        (team, shared),
    ] {
        let line = text
            .lines()
            .find(|line| line.starts_with("star_rating = 7"))
            .expect("the key's line");
        assert_eq!(line.split_once("# ").expect("a comment").1, comment);
    }
}
