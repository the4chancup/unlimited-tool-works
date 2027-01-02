//! The output folder's name (`spec/export_upgrader.md` "CLI"): the resolved
//! team's key, the coverage tag, then the rest of the old name — so the
//! compiler reads the output's team from its first word. The tag and what
//! decided it come back with the name, reported as `coverage_tag_chosen`, so
//! the name and the report cannot disagree.

use aesthetics_export::{ExportCoverage, coverage, split_after_first_word, team_name};
use anyhow::anyhow;
use studio_core::CliError;

use crate::cli::Coverage;
use crate::upgrade::{Identity, invalid};

/// What decided a team export's coverage tag, as `coverage_tag_chosen`'s
/// `source` context prints it (`spec/export_upgrader.md` "CLI").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagSource {
    /// The `--coverage` flag.
    Flag,
    /// The name's second word already is the tag.
    Name,
    /// The `midcup` text the name holds.
    Midcup,
    /// The `additions` text the name holds.
    Additions,
    /// The name holds none of them: `Full` by default.
    Default,
}

impl TagSource {
    /// The `source` context's value.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            TagSource::Flag => "flag",
            TagSource::Name => "name",
            TagSource::Midcup => "midcup",
            TagSource::Additions => "additions",
            TagSource::Default => "default",
        }
    }
}

/// The coverage tag a team export's output name takes and what decided it:
/// `coverage_tag_chosen`'s `tag` and `source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TagChoice {
    /// `Full` or `Midcup`.
    pub(crate) tag: &'static str,
    /// What decided the tag.
    pub(crate) source: TagSource,
}

/// The output name `output_name` builds.
#[derive(Debug)]
pub(crate) struct OutputName {
    /// The output folder's name.
    pub(crate) name: String,
    /// The coverage tag and its source; `None` for a referee export, which
    /// takes no tag.
    pub(crate) tag: Option<TagChoice>,
}

/// `export_name`'s coverage tag for a team export (`spec/export_upgrader.md`
/// "CLI"), and the first `source` that holds: `name` when the name's second
/// word already is `Full` or `Midcup` (a `--coverage` naming the other tag
/// is refused, the member's word kept rather than renamed), `flag` for
/// `--coverage`, `midcup` or `additions` for the text the name holds (the
/// first of them found), `default` when it holds neither.
pub(crate) fn coverage_choice(
    export_name: &str,
    flag: Option<Coverage>,
) -> Result<TagChoice, CliError> {
    let Some(flag) = flag else {
        let (guess, source) = guessed_coverage(export_name);
        return Ok(TagChoice {
            tag: guess.as_str(),
            source,
        });
    };
    let flagged = flagged_coverage(flag);
    match coverage(export_name) {
        None => Ok(TagChoice {
            tag: flagged.as_str(),
            source: TagSource::Flag,
        }),
        Some(carried) if carried == flagged => Ok(TagChoice {
            tag: flagged.as_str(),
            source: TagSource::Name,
        }),
        Some(carried) => Err(invalid(anyhow!(
            "--coverage {} does not apply, because the export's name already carries \
             the {} tag",
            flag.as_str(),
            carried.as_str()
        ))),
    }
}

/// The coverage whose tag `--coverage`'s value `flag` asks for.
pub(crate) fn flagged_coverage(flag: Coverage) -> ExportCoverage {
    match flag {
        Coverage::Full => ExportCoverage::Full,
        Coverage::Midcup => ExportCoverage::Midcup,
    }
}

/// The coverage a team export's name `export_name` gives with no
/// `--coverage`, and what in the name decided it (`coverage_choice` says how).
pub(crate) fn guessed_coverage(export_name: &str) -> (ExportCoverage, TagSource) {
    if let Some(carried) = coverage(export_name) {
        return (carried, TagSource::Name);
    }
    let lowered = export_name.to_lowercase();
    match (lowered.find("midcup"), lowered.find("additions")) {
        (None, None) => (ExportCoverage::Full, TagSource::Default),
        (Some(midcup), Some(additions)) if additions < midcup => {
            (ExportCoverage::Midcup, TagSource::Additions)
        }
        (Some(_), _) => (ExportCoverage::Midcup, TagSource::Midcup),
        (None, Some(_)) => (ExportCoverage::Midcup, TagSource::Additions),
    }
}

/// The text of `export_name` that `source` stands for, as the name spells it:
/// `Additions` in `co Day 8 Additions`. `None` for a source that is no such
/// text.
pub(crate) fn source_text(export_name: &str, source: TagSource) -> Option<&str> {
    let text = match source {
        TagSource::Midcup | TagSource::Additions => source.as_str(),
        TagSource::Flag | TagSource::Name | TagSource::Default => return None,
    };
    // Unlike `to_lowercase`, it keeps every byte's place.
    let at = export_name.to_ascii_lowercase().find(text)?;
    Some(&export_name[at..at + text.len()])
}

/// The output folder's name (`spec/export_upgrader.md` "CLI"): the resolved
/// team's key without its slashes, then the coverage tag `coverage_choice`
/// decided, then the rest of the old name. When the name's first token
/// folds to the key, the rest is the name after that token, its separator
/// kept (`co - Spring` → `co Full - Spring`), and a second token already
/// reading as a tag is kept rather than doubled; otherwise the rest is a
/// space and the whole name (`Numbers` → `co Full Numbers`). A referee
/// export takes no tag. A result equal to `export_name` ignoring ASCII case
/// gets ` upgraded`, so the input is never written into.
pub(crate) fn output_name(
    export_name: &str,
    identity: &Identity,
    flag: Option<Coverage>,
) -> Result<OutputName, CliError> {
    let (key, choice) = match identity {
        Identity::Referees => ("refs", None),
        Identity::Team { name, .. } => (
            name.as_str().trim_matches('/'),
            Some(coverage_choice(export_name, flag)?),
        ),
    };
    let tag = choice.map(|choice| choice.tag);
    let first_is_key = match team_name(export_name) {
        Some(found) => match identity {
            Identity::Team { name, .. } => found == *name,
            Identity::Referees => found.is_referees(),
        },
        None => false,
    };
    let mut output = key.to_owned();
    if first_is_key {
        if coverage(export_name).is_none()
            && let Some(tag) = tag
        {
            output.push(' ');
            output.push_str(tag);
        }
        output.push_str(split_after_first_word(export_name).1);
    } else {
        if let Some(tag) = tag {
            output.push(' ');
            output.push_str(tag);
        }
        output.push(' ');
        output.push_str(export_name);
    }
    if output.eq_ignore_ascii_case(export_name) {
        output.push_str(" upgraded");
    }
    Ok(OutputName {
        name: output,
        tag: choice,
    })
}

#[cfg(test)]
mod tests {
    use teams_list::TeamName;

    use super::*;

    /// `/co/`'s identity (the acceptance section's test team).
    fn co() -> Identity {
        Identity::Team {
            name: TeamName::new("co").unwrap(),
        }
    }

    /// `output_name` for /co/'s identity, unwrapped.
    fn named(export_name: &str, flag: Option<Coverage>) -> OutputName {
        output_name(export_name, &co(), flag).unwrap()
    }

    #[test]
    fn the_tag_is_inserted_after_the_key_with_the_separator_kept() {
        // EU-CLI-01's four names.
        assert_eq!(named("co - Spring", None).name, "co Full - Spring");
        assert_eq!(
            named("co Day 8 Additions", None).name,
            "co Midcup Day 8 Additions"
        );
        assert_eq!(
            named("co midcup Day 5", None).name,
            "co midcup Day 5 upgraded"
        );
        assert_eq!(
            named("co Full Spring", None).name,
            "co Full Spring upgraded"
        );
        // A name whose first token is not the key keeps the whole name as the
        // rest.
        assert_eq!(named("Numbers", None).name, "co Full Numbers");
        assert_eq!(named("day5", None).name, "co Full day5");
        // The first separator is kept with the rest, whatever it is.
        assert_eq!(named("co.Spring", None).name, "co Full.Spring");
        assert_eq!(named("co+Spring", None).name, "co Full+Spring");
        assert_eq!(named("co_Spring", None).name, "co Full_Spring");
        // A leading separator is not part of the rest: the first token is
        // still `co`, and what follows it is ` Spring`.
        assert_eq!(named("_co Spring", None).name, "co Full Spring");
        // Case-insensitive equality still collides on Windows, so ` upgraded`
        // is appended.
        assert_eq!(
            named("CO Full Spring", None).name,
            "co Full Spring upgraded"
        );
        // A referee export takes no tag.
        let referees = output_name("refs Spring", &Identity::Referees, None).unwrap();
        assert_eq!(referees.name, "refs Spring upgraded");
        assert!(referees.tag.is_none());
        assert_eq!(
            output_name("refs Cup", &Identity::Referees, None)
                .unwrap()
                .name,
            "refs Cup upgraded"
        );
    }

    #[test]
    fn the_tag_and_what_decided_it_come_back_with_the_name() {
        // EU-CLI-09's sources.
        for (export_name, expected) in [
            ("co - Spring", ("Full", TagSource::Default)),
            ("co Day 8 Additions", ("Midcup", TagSource::Additions)),
            ("co midcup Day 5", ("Midcup", TagSource::Name)),
            ("co Day 5 midcup", ("Midcup", TagSource::Midcup)),
            ("co Day 5 midcup additions", ("Midcup", TagSource::Midcup)),
            (
                "co Day 8 additions midcup",
                ("Midcup", TagSource::Additions),
            ),
            // Inside another word, in any letter case.
            ("co SpringAdDiTiOnS", ("Midcup", TagSource::Additions)),
            ("co Full Spring", ("Full", TagSource::Name)),
            ("co Full Additions", ("Full", TagSource::Name)),
        ] {
            let choice = named(export_name, None)
                .tag
                .expect("a team export's name takes a tag");
            assert_eq!((choice.tag, choice.source), expected, "{export_name}");
        }
        // The text that decided it, as the name spells it.
        for (export_name, expected) in [
            ("co Day 8 Additions", Some("Additions")),
            // `İ` takes more bytes in lower case.
            ("co Dİa 8 ADDITIONS midcup", Some("ADDITIONS")),
            ("co Day 5 MidCup", Some("MidCup")),
            ("co midcup Day 5", None),
            ("co - Spring", None),
        ] {
            let (_, source) = guessed_coverage(export_name);
            assert_eq!(source_text(export_name, source), expected, "{export_name}");
        }
        // `--coverage` sets the tag in place of the name's guess.
        let flagged = named("co - Spring", Some(Coverage::Midcup));
        assert_eq!(flagged.name, "co Midcup - Spring");
        assert_eq!(
            flagged.tag.map(|choice| (choice.tag, choice.source)),
            Some(("Midcup", TagSource::Flag))
        );
        // The flag naming the tag the name already carries reports `name`;
        // naming the other tag is refused.
        let agreed = named("co Full Spring", Some(Coverage::Full));
        assert_eq!(agreed.name, "co Full Spring upgraded");
        assert_eq!(
            agreed.tag.map(|choice| (choice.tag, choice.source)),
            Some(("Full", TagSource::Name))
        );
        let error = output_name("co Full Spring", &co(), Some(Coverage::Midcup))
            .expect_err("the name already carries the other tag");
        assert_eq!(error.exit_code, crate::cli::INVALID, "{error}");
    }
}
