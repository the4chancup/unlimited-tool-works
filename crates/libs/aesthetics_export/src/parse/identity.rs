//! The export's identity, from its display stem's words: the canonical team
//! name from the first, the coverage tag from the second.

use teams_list::TeamName;

/// What a team export covers, from the second word of its name ("Coverage
/// tag"). A referee export carries no tag: it is always `Full`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExportCoverage {
    /// Everything the team has: the compiler rebuilds the team's records from
    /// it alone.
    Full,
    /// Additions: the compiler replaces only what the export holds.
    Midcup,
}

impl ExportCoverage {
    /// The tag's word in an export's name: `Full` or `Midcup`.
    pub fn as_str(self) -> &'static str {
        match self {
            ExportCoverage::Full => "Full",
            ExportCoverage::Midcup => "Midcup",
        }
    }
}

/// The export's canonical team name, from its display stem (the folder name,
/// or the archive name without extension): the first non-empty token of
/// `display_name`, split on `.`, whitespace, `-`, `+` and `_`, folded through
/// `TeamName::new` (it lowercases and wraps in slashes: `co - Spring 2026` →
/// `/co/`). It is the teams-list key, and the reserved `/refs/` and `/balls/`
/// mark a referee export and a balls export, which a consumer routes on
/// before parsing. `None` when the stem has no token or the token does not
/// fold (an export reported as `team_name_unknown` with an empty name).
pub fn team_name(display_name: &str) -> Option<TeamName> {
    let token = tokens(display_name).next()?;
    TeamName::new(token).ok()
}

/// The coverage tag of a display stem: its second token (split as for
/// `team_name`), `Full` or `Midcup` in any letter case (`co Full Spring
/// 2026`, `co midcup day 5`). `None` for any other second token, a missing
/// one included; a later `Full` (`b Spring Full`) does not count.
pub fn coverage(display_name: &str) -> Option<ExportCoverage> {
    tag_of(tokens(display_name).nth(1)?)
}

/// The coverage tag `word` is, in any letter case.
fn tag_of(word: &str) -> Option<ExportCoverage> {
    if word.eq_ignore_ascii_case("full") {
        Some(ExportCoverage::Full)
    } else if word.eq_ignore_ascii_case("midcup") {
        Some(ExportCoverage::Midcup)
    } else {
        None
    }
}

/// `name`, an untagged export's folder or archive name, with `tag` right after
/// its first word, where [`coverage`] reads it. Every other character is kept,
/// an archive's extension included (`asp-Spring` → `asp Full-Spring`,
/// `asp.zip` → `asp Full.zip`).
pub fn with_coverage(name: &str, tag: ExportCoverage) -> String {
    let (team, rest) = split_after_first_word(name);
    format!("{team} {}{rest}", tag.as_str())
}

/// `name` cut right after its first word: the word with any separators before
/// it, then the rest from the next separator on (`_co - Spring` → `_co` and
/// ` - Spring`). The rest is empty when nothing follows the word, or when
/// `name` has no word.
pub fn split_after_first_word(name: &str) -> (&str, &str) {
    let start = name
        .find(|c: char| !is_name_separator(c))
        .unwrap_or(name.len());
    let end = name[start..]
        .find(is_name_separator)
        .map_or(name.len(), |length| start + length);
    name.split_at(end)
}

/// `display_name` with `tag` as its second word, for a name whose second word
/// is no tag: `co Spring 2026` gives `co Full Spring 2026`. A later word that
/// is a tag goes, since the new one takes its place (`b Spring Full` gives `b
/// Full Spring`).
pub(crate) fn tagged_name(display_name: &str, tag: ExportCoverage) -> String {
    let (team, mut rest) = split_after_first_word(display_name);
    let mut renamed = format!("{team} {}", tag.as_str());
    while !rest.is_empty() {
        let (word, after) = split_after_first_word(rest);
        if tag_of(word.trim_start_matches(is_name_separator)).is_none() {
            renamed.push_str(word);
        }
        rest = after;
    }
    renamed
}

/// Whether `c` separates the words of an export's display name: `.`, `-`,
/// `+`, `_` or whitespace (the first word is the team's key, the second the
/// coverage tag).
fn is_name_separator(c: char) -> bool {
    c == '.' || c == '-' || c == '+' || c == '_' || c.is_whitespace()
}

/// The non-empty tokens of a display stem, split on `.`, whitespace, `-`, `+`
/// and `_`.
fn tokens(display_name: &str) -> impl Iterator<Item = &str> {
    display_name
        .split(is_name_separator)
        .filter(|token| !token.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_token_becomes_the_team_name() {
        assert_eq!(
            team_name("co - Spring 2026").map(|name| name.as_str().to_owned()),
            Some("/co/".to_owned())
        );
        assert_eq!(team_name("--- ").map(|name| name.as_str().to_owned()), None);
        assert!(team_name("refs Winter").unwrap().is_referees());
        assert_eq!(
            team_name("_x+y").map(|name| name.as_str().to_owned()),
            Some("/x/".to_owned())
        );
    }

    #[test]
    fn the_second_token_is_the_coverage_tag_in_any_case() {
        assert_eq!(coverage("co Full Spring 2026"), Some(ExportCoverage::Full));
        assert_eq!(coverage("co midcup day 5"), Some(ExportCoverage::Midcup));
        assert_eq!(coverage("a FULL v2"), Some(ExportCoverage::Full));
        // `team_name`'s separators split the tag off too.
        assert_eq!(coverage("co - Midcup"), Some(ExportCoverage::Midcup));
    }

    #[test]
    fn the_tagged_name_moves_a_later_tag_word_and_coverage_reads_it_back() {
        for (name, full, midcup) in [
            (
                "co Spring 2026",
                "co Full Spring 2026",
                "co Midcup Spring 2026",
            ),
            ("co-Spring", "co Full-Spring", "co Midcup-Spring"),
            ("co", "co Full", "co Midcup"),
            ("b Spring Full", "b Full Spring", "b Midcup Spring"),
            ("b Spring Full Midcup", "b Full Spring", "b Midcup Spring"),
            ("b spring full", "b Full spring", "b Midcup spring"),
        ] {
            for (tag, expected) in [
                (ExportCoverage::Full, full),
                (ExportCoverage::Midcup, midcup),
            ] {
                let renamed = tagged_name(name, tag);
                assert_eq!(renamed, expected, "{name} as {tag:?}");
                assert_eq!(coverage(&renamed), Some(tag), "{name} as {tag:?}");
            }
        }
    }

    #[test]
    fn only_a_whole_second_token_is_a_coverage_tag() {
        assert_eq!(coverage("b Spring Full"), None);
        assert_eq!(coverage("co Spring"), None);
        assert_eq!(coverage("co"), None);
        assert_eq!(coverage("co Fullback"), None);
    }

    #[test]
    fn the_tag_goes_after_the_first_word_whatever_parts_the_words() {
        for (name, full, midcup) in [
            (
                "asp Aesthetics",
                "asp Full Aesthetics",
                "asp Midcup Aesthetics",
            ),
            (
                "asp-Spring 2026",
                "asp Full-Spring 2026",
                "asp Midcup-Spring 2026",
            ),
            ("asp", "asp Full", "asp Midcup"),
            ("asp.zip", "asp Full.zip", "asp Midcup.zip"),
            (
                "_asp - Spring",
                "_asp Full - Spring",
                "_asp Midcup - Spring",
            ),
        ] {
            assert_eq!(coverage(name), None, "premise: {name} is untagged");
            for (tag, expected) in [
                (ExportCoverage::Full, full),
                (ExportCoverage::Midcup, midcup),
            ] {
                let tagged = with_coverage(name, tag);
                assert_eq!(tagged, expected);
                assert_eq!(coverage(&tagged), Some(tag), "{tagged}");
                assert_eq!(team_name(&tagged), team_name(name), "{tagged}");
            }
        }
    }
}
