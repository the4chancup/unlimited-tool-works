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

/// `display_name` with `tag` as its second word, for a name whose second word
/// is no tag: `co Spring 2026` gives `co Full Spring 2026`. A later word that
/// is a tag goes, since the new one takes its place (`b Spring Full` gives `b
/// Full Spring`).
pub(crate) fn tagged_name(display_name: &str, tag: ExportCoverage) -> String {
    let next_word = |text: &str| {
        let start = text.find(|c| !is_name_separator(c))?;
        let length = text[start..].find(is_name_separator);
        Some((start, length.map_or(text.len(), |length| start + length)))
    };
    let first_end = next_word(display_name).map_or(0, |(_, end)| end);
    let (first, mut rest) = display_name.split_at(first_end);
    let tag = match tag {
        ExportCoverage::Full => "Full",
        ExportCoverage::Midcup => "Midcup",
    };
    let mut renamed = format!("{first} {tag}");
    while let Some((start, end)) = next_word(rest) {
        if tag_of(&rest[start..end]).is_none() {
            renamed.push_str(&rest[..end]);
        }
        rest = &rest[end..];
    }
    renamed + rest
}

/// Whether `c` separates the words of an export's display name: `.`, `-`,
/// `+`, `_` or whitespace (the first word is the team's key, the second the
/// coverage tag).
pub fn is_name_separator(c: char) -> bool {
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
}
