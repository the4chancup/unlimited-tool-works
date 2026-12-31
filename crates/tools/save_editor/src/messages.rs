//! The Save editor's message catalog: each code the commands report, its severity, and the
//! `Message` it is sent as. Every finding is run-wide (`Scope::Run`) and keeps what it is
//! about (`Disposition::Keep`): a command works on one save, not on exports, and a finding
//! that drops something says so with its own code. Each `CATALOG` row also carries the
//! member-facing `when`/`effect` the help's generated Messages topic shows (`spec/save_editor/README.md`
//! "Messages"); the console prints the code with its context fields.

use std::borrow::Cow;

use aatf::{Violation, ViolationKind};
use pes_savefile::interchange::aesthetics_patch::PatchSkip;
use pes_savefile::interchange::team_toml::ImportNote;
use pes_savefile::model::names::display_name;
use pes_savefile::model::roster_order_player_id;
use pes_savefile::ops::compare::{PlayerDiff, TeamDiff};
use studio_core::{CatalogRow, Disposition, Message, MessageCode, Scope, Severity};
use team_widgets::violations::{
    ListedPlayer, Wording, player_label, rule_name, sentence, violation_detail,
};

/// The tool's id: its CLI subcommand, its settings section and the owner of its message codes.
pub(crate) const TOOL_ID: &str = "save-editor";

/// The codes the commands report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Code {
    /// `export-toml` wrote one team's file (`team`, `path`).
    TeamExported,
    /// An import: a key of the team file dropped for the save's version (`path`; `CATALOG`
    /// says when).
    ImportKeyNotInVersion,
    /// An import: a value of the team file that the save's version cannot store (`path`,
    /// `label`; `CATALOG` says which, and what is written).
    ImportValueNotEncodable,
    /// An import: a shirt number above the save's version's highest, or, in a team file of
    /// another version, a face type above its cap, a motion above its last, or a skin colour
    /// it lacks (`SettingKey::version_kind`); written as `to` (`path`, `from`, `to`).
    ImportValueCapped,
    /// An import: a `[players.NN]` whose roster slot is empty; skipped (`slot`).
    ImportSlotEmpty,
    /// An import: a name or shirt name longer than the save's field; cropped to it
    /// (`path`, `cropped`).
    ImportTextCropped,
    /// `apply-patch`: the save holds the team and at least one of its patch players was
    /// written (`team`). A team whose players the save all lacks is not listed.
    PatchTeamApplied,
    /// `apply-patch`: the save has no team with this id; its players were not looked at
    /// (`team`).
    PatchTeamNotInSave,
    /// `apply-patch`: the save has no player with this id (`player`).
    PatchPlayerNotInSave,
    /// `import-texports`: the file was imported onto the team whose id it holds (`team`,
    /// `file`).
    TexportImported,
    /// `import-texports`: the save has no team with the file's id (`team`, `file`).
    TexportTeamNotInSave,
    /// `import-texports`: several files hold one team of the save, and none of them is
    /// imported (`team`, `files`).
    TexportTeamTwice,
    /// `import-texports`: the file cannot be opened, is named as a Texport and cannot be read
    /// as one, or holds something the save cannot take (`file`, `error`).
    TexportNotImported,
    /// `import-texports`: a file that is no Texport, passed over (`file`).
    TexportOtherFile,
    /// `diff`: one field of a player in both saves, old to new (`player`, `field`, `old`,
    /// `new`).
    PlayerDiff,
    /// `diff`: a player in one save alone (`player`, `save`: `first` or `second`).
    PlayerOnlyIn,
    /// `export-teams-list`: a team of the save the list lacked, appended or put into a
    /// placeholder's slot (`team`, `name`).
    TeamsListAdded,
    /// `export-teams-list`: a name in both whose id becomes the save's (`name`, `old`, `new`).
    TeamsListOverridden,
    /// `export-teams-list`: a change dropped because its id collided with another row of the
    /// merged list (`team`, `name`).
    TeamsListUnresolved,
    /// `export-teams-list`: a team of the save left out because an earlier team folds to the
    /// same name, which the list can hold once (`team`, `name`, `kept`).
    TeamsListNameDuplicate,
    /// `export-teams-list`: the working rows that ended unchanged (`count`).
    TeamsListKept,
    /// `export-teams-list`: the merged list was written (`path`).
    TeamsListWritten,
    /// `export-teams-list` without `--yes`: the summary only, the file untouched (`path`).
    TeamsListNotWritten,
    /// `export-teams-list --yes`: the data directory cannot take the file; nothing is
    /// written (`path`, `error`).
    TeamsListReadOnly,
    /// `check-aatf`: one rule the team breaks under the ruleset (`team`; `player` for a
    /// player's violation; `expected`, the team's player who belongs in a slot holding another;
    /// `rule`, the rule's name in words; `problem`, what is wrong). The
    /// severity is the violation's, so `aatf_violation` sets it on the message it builds.
    AatfViolation,
    /// `check-aatf`: the ruleset's check itself failed on the team, which the other teams'
    /// results do not cover (`team`, `error`).
    AatfCheckFailed,
    /// `check-aatf` without `--rules`: the `aatf_ruleset` setting names a ruleset that is gone
    /// from the data folder (or no longer loads), so the first built-in one is checked instead
    /// (`ruleset`, `used`).
    AatfRulesetGone,
    /// The Appearance section's FPC group: the player wears inners under a hidden body, which
    /// breaks the hiding.
    FpcInnersBreakHiding,
    /// The Appearance section's FPC group: the player wears undershorts under a hidden body,
    /// which breaks the hiding.
    FpcUndershortsBreakHiding,
    /// The Appearance section's FPC group: the player wears wrist or ankle taping under a
    /// hidden body, so the taped pieces still show.
    FpcTapingShowsPieces,
    /// The Appearance section's FPC group: outfielder gloves is worn in winter with gloves
    /// ID 0, so the player wears winter gloves in winter conditions.
    FpcGlovesCheckboxWinterGloves,
}

/// Which of `diff`'s two saves a finding is about, as the console names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    /// The first save on the command line.
    First,
    /// The second.
    Second,
}

impl Side {
    /// The word the finding's `save` field carries.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Side::First => "first",
            Side::Second => "second",
        }
    }
}

impl Code {
    /// The code as the console prints it and the help window lists it.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Code::TeamExported => "team_exported",
            Code::ImportKeyNotInVersion => "import_key_not_in_version",
            Code::ImportValueNotEncodable => "import_value_not_encodable",
            Code::ImportValueCapped => "import_value_capped",
            Code::ImportSlotEmpty => "import_slot_empty",
            Code::ImportTextCropped => "import_text_cropped",
            Code::PatchTeamApplied => "patch_team_applied",
            Code::PatchTeamNotInSave => "patch_team_not_in_save",
            Code::PatchPlayerNotInSave => "patch_player_not_in_save",
            Code::TexportImported => "texport_imported",
            Code::TexportTeamNotInSave => "texport_team_not_in_save",
            Code::TexportTeamTwice => "texport_team_twice",
            Code::TexportNotImported => "texport_not_imported",
            Code::TexportOtherFile => "texport_other_file",
            Code::PlayerDiff => "player_diff",
            Code::PlayerOnlyIn => "player_only_in",
            Code::TeamsListAdded => "teams_list_added",
            Code::TeamsListOverridden => "teams_list_overridden",
            Code::TeamsListUnresolved => "teams_list_unresolved",
            Code::TeamsListNameDuplicate => "teams_list_name_duplicate",
            Code::TeamsListKept => "teams_list_kept",
            Code::TeamsListWritten => "teams_list_written",
            Code::TeamsListNotWritten => "teams_list_not_written",
            Code::TeamsListReadOnly => "teams_list_read_only",
            Code::AatfViolation => "aatf_violation",
            Code::AatfCheckFailed => "aatf_check_failed",
            Code::AatfRulesetGone => "aatf_ruleset_gone",
            Code::FpcInnersBreakHiding => "fpc_inners_break_hiding",
            Code::FpcUndershortsBreakHiding => "fpc_undershorts_break_hiding",
            Code::FpcTapingShowsPieces => "fpc_taping_shows_pieces",
            Code::FpcGlovesCheckboxWinterGloves => "fpc_gloves_checkbox_winter_gloves",
        }
    }

    /// How serious the finding is: an `Error` makes the command's exit code 1.
    fn severity(self) -> Severity {
        match self {
            // Differences and marks are `diff`'s output, not errors: exit 0.
            Code::TeamExported
            | Code::PatchTeamApplied
            | Code::TexportImported
            | Code::PlayerDiff
            | Code::PlayerOnlyIn
            | Code::TeamsListAdded
            | Code::TeamsListOverridden
            | Code::TeamsListKept
            | Code::TeamsListWritten
            | Code::TeamsListNotWritten
            | Code::FpcTapingShowsPieces => Severity::Info,
            // A value the save did not take as written, or a record the game does not read:
            // worth knowing, not a failure. A cross-version import converts, with a list of
            // warnings. A file that is no Texport is passed over the same way.
            Code::ImportKeyNotInVersion
            | Code::ImportValueNotEncodable
            | Code::ImportValueCapped
            | Code::ImportSlotEmpty
            | Code::ImportTextCropped
            | Code::TexportOtherFile
            | Code::AatfRulesetGone
            | Code::FpcGlovesCheckboxWinterGloves => Severity::Warning,
            // A skipped team or player is an error and the rest is written, if any applied
            // (`apply-patch` exits 1); so is a Texport left out (`import-texports` exits 1), a
            // dropped teams-list change and a list that cannot be written
            // (`export-teams-list` exits 1).
            Code::PatchTeamNotInSave
            | Code::PatchPlayerNotInSave
            | Code::TexportTeamNotInSave
            | Code::TexportTeamTwice
            | Code::TexportNotImported
            | Code::TeamsListUnresolved
            | Code::TeamsListNameDuplicate
            | Code::TeamsListReadOnly
            | Code::FpcInnersBreakHiding
            | Code::FpcUndershortsBreakHiding => Severity::Error,
            // `check-aatf`: a failed check is an error; a violation's own severity decides,
            // and `aatf_violation` overwrites this default with it.
            Code::AatfViolation | Code::AatfCheckFailed => Severity::Error,
        }
    }

    /// Every code, for the catalog test, in the enum's (and `CATALOG`'s) order.
    #[cfg(test)]
    const ALL: &'static [Code] = &[
        Code::TeamExported,
        Code::ImportKeyNotInVersion,
        Code::ImportValueNotEncodable,
        Code::ImportValueCapped,
        Code::ImportSlotEmpty,
        Code::ImportTextCropped,
        Code::PatchTeamApplied,
        Code::PatchTeamNotInSave,
        Code::PatchPlayerNotInSave,
        Code::TexportImported,
        Code::TexportTeamNotInSave,
        Code::TexportTeamTwice,
        Code::TexportNotImported,
        Code::TexportOtherFile,
        Code::PlayerDiff,
        Code::PlayerOnlyIn,
        Code::TeamsListAdded,
        Code::TeamsListOverridden,
        Code::TeamsListUnresolved,
        Code::TeamsListNameDuplicate,
        Code::TeamsListKept,
        Code::TeamsListWritten,
        Code::TeamsListNotWritten,
        Code::TeamsListReadOnly,
        Code::AatfViolation,
        Code::AatfCheckFailed,
        Code::AatfRulesetGone,
        Code::FpcInnersBreakHiding,
        Code::FpcUndershortsBreakHiding,
        Code::FpcTapingShowsPieces,
        Code::FpcGlovesCheckboxWinterGloves,
    ];
}

/// Every code this tool emits, in the enum's (and the spec table's) order, with the
/// member-facing `when`/`effect` the help's generated Messages topic shows.
const CATALOG: &[(Code, &str, &str)] = &[
    (
        Code::TeamExported,
        r#"`export-toml` wrote one team's file."#,
        r#"Nothing to do."#,
    ),
    (
        Code::ImportKeyNotInVersion,
        r#"The team file, from another PES version, holds a key the save's version does not store (an edit flag counts only when set)."#,
        r#"The key is dropped from the import, and the rest of the import is written."#,
    ),
    (
        Code::ImportValueNotEncodable,
        r#"The team file holds a value the save's version cannot store: an instruction or a playing style it lacks."#,
        r#"The value is written as off (a playing style as None), and the rest of the import is written."#,
    ),
    (
        Code::ImportValueCapped,
        r#"The team file holds a value outside what the save's version offers: a shirt number above its highest, or, in a file from another PES version, a face type above its cap, a motion above its last, or a skin colour it lacks."#,
        r#"The value is replaced (the shirt number by the highest, the motion by the last, the face type by 0, the skin by light), and the rest of the import is written."#,
    ),
    (
        Code::ImportSlotEmpty,
        r#"The team file holds a player for a roster slot the team leaves empty."#,
        r#"The player is skipped, and the rest of the import is written."#,
    ),
    (
        Code::ImportTextCropped,
        r#"The team file holds a name or shirt name longer than the save's version has room for."#,
        r#"The text is cut to fit, and the rest of the import is written."#,
    ),
    (
        Code::PatchTeamApplied,
        r#"`apply-patch` found the team in the save and wrote at least one of its patch players."#,
        r#"Nothing to do."#,
    ),
    (
        Code::PatchTeamNotInSave,
        r#"`apply-patch` could not find a team with this id in the save, so its players were not looked at."#,
        r#"The rest is written, and the command exits 1. When `--out` is the same file as `--base` and the save holds none of the patch's players, the save is left as it was."#,
    ),
    (
        Code::PatchPlayerNotInSave,
        r#"`apply-patch` could not find a player with this id in the save."#,
        r#"The rest is written, and the command exits 1. When `--out` is the same file as `--base` and the save holds none of the patch's players, the save is left as it was."#,
    ),
    (
        Code::TexportImported,
        r#"`import-texports` imported the file onto the team with the same ID."#,
        r#"Nothing to do."#,
    ),
    (
        Code::TexportTeamNotInSave,
        r#"The file is of a team that the save does not have."#,
        r#"The file is left out, and the command exits 1. When `--out` is the same file as `--base` and no team was imported, the save is left as it was."#,
    ),
    (
        Code::TexportTeamTwice,
        r#"Several files in the folder are of the same team."#,
        r#"None of them is imported, and the command exits 1. Take the wrong ones out of the folder and run the command again."#,
    ),
    (
        Code::TexportNotImported,
        r#"A file or subfolder could not be opened, or a file is named as a Texport but is damaged or still zipped, or holds something that the save cannot take, such as a manager that another team has."#,
        r#"The file, or the subfolder with all that is in it, is left out, and the command exits 1. The line says what is wrong. If it says `not a recognized texport` and the file is a zip, unpack it and take the zip out of the folder. If it is no zip, ask whoever sent it for another copy."#,
    ),
    (
        Code::TexportOtherFile,
        r#"The folder holds a file that is not a Texport, such as a readme or a save."#,
        r#"The file is passed over. If it is a zip that holds a Texport, unpack it and run the command again. If it should have been a Texport, ask whoever sent it for another copy."#,
    ),
    (
        Code::PlayerDiff,
        r#"`diff` lists one field of a player who is in both saves, old value to new."#,
        r#"Nothing to do."#,
    ),
    (
        Code::PlayerOnlyIn,
        r#"`diff` found a player who is in one save alone."#,
        r#"Nothing to do."#,
    ),
    (
        Code::TeamsListAdded,
        r#"`export-teams-list` found a team in the save that the list lacked, and appended it or put it into a placeholder's slot."#,
        r#"The change is merged into the list, which is written only with `--yes`."#,
    ),
    (
        Code::TeamsListOverridden,
        r#"`export-teams-list` found a name in both the save and the list, and gave it the save's id."#,
        r#"The change is merged into the list, which is written only with `--yes`."#,
    ),
    (
        Code::TeamsListUnresolved,
        r#"`export-teams-list` dropped a change because two teams would then share one id in the merged list."#,
        r#"The other changes are written with `--yes`, and the command exits 1."#,
    ),
    (
        Code::TeamsListNameDuplicate,
        r#"`export-teams-list` left a team of the save out because an earlier team has the same name, upper and lower case aside, and the list can hold a name once."#,
        r#"The team is left out, and the command exits 1. Rename one of them in the save to keep both."#,
    ),
    (
        Code::TeamsListKept,
        r#"`export-teams-list` reports how many rows ended unchanged."#,
        r#"Nothing to do."#,
    ),
    (
        Code::TeamsListWritten,
        r#"`export-teams-list` wrote the merged list."#,
        r#"Nothing to do."#,
    ),
    (
        Code::TeamsListNotWritten,
        r#"`export-teams-list` ran without `--yes`, so it printed the summary only and left the file untouched."#,
        r#"Run it again with `--yes` to write the list."#,
    ),
    (
        Code::TeamsListReadOnly,
        r#"`export-teams-list --yes` could not write the file into the data folder, because none is chosen yet or it cannot be written to."#,
        r#"Nothing is written, and the command exits 1."#,
    ),
    (
        Code::AatfViolation,
        r#"`check-aatf` found one rule the team breaks under the ruleset."#,
        r#"Violations that count as errors make the command exit 1, while warnings alone leave it at 0."#,
    ),
    (
        Code::AatfCheckFailed,
        r#"`check-aatf` could not check the team, because the ruleset's check itself failed on it."#,
        r#"The other teams are still checked, but the command exits 1."#,
    ),
    (
        Code::AatfRulesetGone,
        r#"`check-aatf` ran without `--rules`, and the ruleset picked last in the Save editor is gone from the data folder or no longer loads."#,
        r#"The official ruleset built into Unlimited Tool Works is checked instead. Pick the cup's rules again in the dropdown on the Save editor's toolbar."#,
    ),
    (
        Code::FpcInnersBreakHiding,
        r#"The player wears inners under a hidden body, which breaks the hiding."#,
        r#"Take the inners off."#,
    ),
    (
        Code::FpcUndershortsBreakHiding,
        r#"The player wears undershorts under a hidden body, which breaks the hiding."#,
        r#"Take the undershorts off."#,
    ),
    (
        Code::FpcTapingShowsPieces,
        r#"The player wears wrist or ankle taping under a hidden body, so the taped pieces still show."#,
        r#"Some custom setups do this on purpose. If yours does not, take the taping off."#,
    ),
    (
        Code::FpcGlovesCheckboxWinterGloves,
        r#"Outfielder gloves is Worn in winter with Gloves ID 0, so the player wears winter gloves in winter conditions."#,
        r#"Set Outfielder gloves to Off, or give the player a gloves ID, if that is not wanted."#,
    ),
];

/// The catalog rows the help's generated Messages topic is rendered from, in `CATALOG`
/// order (`lib.rs` `help`).
pub(crate) fn catalog() -> Vec<CatalogRow> {
    CATALOG
        .iter()
        .map(|(code, when, effect)| CatalogRow {
            code: code.as_str(),
            severity: catalog_severity(*code),
            when,
            effect,
        })
        .collect()
}

/// The severity the Messages topic spells out: the code's own, the one code whose
/// `Message` overwrites it spelled as its spec row does.
fn catalog_severity(code: Code) -> &'static str {
    match code {
        Code::AatfViolation => "Error or Warning",
        _ => code.severity().name(),
    }
}

/// The message for one import note: what the import did not apply as written, and why.
/// `import-texports`, which reads many files, puts a `file` field before the others.
pub(crate) fn import_note(note: &ImportNote) -> Message {
    match note {
        ImportNote::NotInThisVersion { path } => {
            message(Code::ImportKeyNotInVersion, vec![("path", path.clone())])
        }
        ImportNote::NotEncodable { path, label } => message(
            Code::ImportValueNotEncodable,
            vec![("path", path.clone()), ("label", label.clone())],
        ),
        ImportNote::Capped { path, from, to } => message(
            Code::ImportValueCapped,
            vec![
                ("path", path.clone()),
                ("from", from.clone()),
                ("to", to.clone()),
            ],
        ),
        ImportNote::EmptySlot { slot } => {
            message(Code::ImportSlotEmpty, vec![("slot", format!("{slot:02}"))])
        }
        ImportNote::TextCropped { path, cropped } => message(
            Code::ImportTextCropped,
            // As the game draws it: a colour code's bytes are no text a member reads.
            vec![("path", path.clone()), ("cropped", display_name(cropped))],
        ),
    }
}

/// One `diff` row's texts: the field by its schema name (`BootsId`, `FacialHairType`,
/// `Name`; `face_run` for the run's bits no field names, whose values are the two runs'
/// fingerprints) and the old and new values. The JSON report carries the three strings;
/// the finding carries the two values beside the field as the views label it.
pub(crate) fn diff_fields(row: &PlayerDiff) -> (String, String, String) {
    match row {
        PlayerDiff::Field { field, old, new } => {
            (format!("{field:?}"), old.to_string(), new.to_string())
        }
        PlayerDiff::Text { text, old, new } => (format!("{text:?}"), old.clone(), new.clone()),
        PlayerDiff::Face { field, old, new } => {
            (format!("{field:?}"), old.to_string(), new.to_string())
        }
        PlayerDiff::FaceRun { old, new, .. } => {
            ("face_run".to_owned(), old.to_string(), new.to_string())
        }
    }
}

/// `diff_fields` for a `TeamDiff`: the differing field by its schema name (a roster or
/// tactics field's `Debug`, which carries its slot or index) and the old and new values.
pub(crate) fn team_diff_fields(row: &TeamDiff) -> (String, String, String) {
    let (field, old, new) = match row {
        TeamDiff::Field { field, old, new } => (format!("{field:?}"), old, new),
        TeamDiff::Roster { field, old, new } => (format!("{field:?}"), old, new),
        TeamDiff::Tactics { field, old, new } => (format!("{field:?}"), old, new),
        TeamDiff::Text { text, old, new } => {
            return (format!("{text:?}"), old.clone(), new.clone());
        }
    };
    (field, old.to_string(), new.to_string())
}

/// The message for one `diff` row of `player`: `field` is the field as the views label it
/// (`terms::row_term`), `old` and `new` are `diff_fields`' stored values.
pub(crate) fn player_diff(player: u32, field: &str, old: &str, new: &str) -> Message {
    message(
        Code::PlayerDiff,
        vec![
            ("player", player.to_string()),
            ("field", field.to_owned()),
            ("old", old.to_owned()),
            ("new", new.to_owned()),
        ],
    )
}

/// The message for one patch item the save had no target for.
pub(crate) fn patch_skip(skip: PatchSkip) -> Message {
    match skip {
        PatchSkip::TeamNotInSave { team } => {
            message(Code::PatchTeamNotInSave, vec![("team", team.to_string())])
        }
        PatchSkip::PlayerNotInSave { player } => message(
            Code::PatchPlayerNotInSave,
            vec![("player", player.to_string())],
        ),
    }
}

/// The message for one `check-aatf` violation of `team`, worded as the window's AATF rows
/// word it: `players` are the team's, of whom the line names the violation's own and, for a
/// slot holding the wrong one, the player who belongs there when he is among them; `severity`
/// is the violation's (a suggestion is filtered by the caller, which prints nothing for it),
/// `rule` the rule's name in words and `problem` the sentence saying what is wrong, worded as `wording` says: tiers, brackets and systems by their labels in the rules
/// the check ran under, stats as the checked save's game names them. A height row's lines
/// naming its players (`violation_detail` over `players`, the team's) follow the sentence
/// in `problem`, each after `; `.
pub(crate) fn aatf_violation(
    team: u32,
    players: &[ListedPlayer<'_>],
    violation: &Violation,
    wording: Wording<'_>,
    severity: Severity,
) -> Message {
    let mut context = vec![("team", team.to_string())];
    if let Some(slot) = violation.slot {
        let named = |player: &ListedPlayer<'_>| player_label(player.id, player.number, player.name);
        let held = players.iter().find(|player| player.slot == slot);
        context.extend(held.map(|player| ("player", named(player))));
        if matches!(violation.kind, ViolationKind::RosterOrder { .. }) {
            let id = roster_order_player_id(team, slot);
            let expected = players.iter().find(|player| player.id == id);
            context.extend(expected.map(|player| ("expected", named(player))));
        }
    }
    context.push(("rule", rule_name(&violation.kind, wording.version)));
    let mut problem = sentence(violation, team, wording);
    for line in violation_detail(violation, players, wording) {
        problem.push_str("; ");
        problem.push_str(&line);
    }
    context.push(("problem", problem));
    let mut message = message(Code::AatfViolation, context);
    message.severity = severity;
    message
}

/// The message for a team whose `check-aatf` run failed (a bug in the logic or in a custom
/// check): `error` is the `TeamViewError`'s or `CheckError`'s text.
pub(crate) fn aatf_check_failed(team: u32, error: String) -> Message {
    message(
        Code::AatfCheckFailed,
        vec![("team", team.to_string()), ("error", error)],
    )
}

/// The message for an `aatf_ruleset` setting naming a ruleset that is gone: `ruleset` is
/// the setting's value, `used` the description of the first built-in ruleset checked instead.
pub(crate) fn aatf_ruleset_gone(ruleset: &str, used: &str) -> Message {
    message(
        Code::AatfRulesetGone,
        vec![("ruleset", ruleset.to_owned()), ("used", used.to_owned())],
    )
}

/// The message for one `fpc::check` finding of the Appearance section's FPC group: the code
/// it maps to and the finding's own severity. The group checks with `hidden` from
/// `is_fpc_player`, under which the custom-skin code cannot be emitted, so a code outside
/// the four is a programming error and panics naming it.
pub(crate) fn fpc_finding(finding: &fpc::Finding) -> Message {
    let code = match finding.code {
        "fpc_inners_break_hiding" => Code::FpcInnersBreakHiding,
        "fpc_undershorts_break_hiding" => Code::FpcUndershortsBreakHiding,
        "fpc_taping_shows_pieces" => Code::FpcTapingShowsPieces,
        "fpc_gloves_checkbox_winter_gloves" => Code::FpcGlovesCheckboxWinterGloves,
        other => panic!("the FPC group maps four of fpc::check's codes, got {other}"),
    };
    let mut message = message(code, vec![]);
    message.severity = match finding.severity {
        fpc::Severity::Info => Severity::Info,
        fpc::Severity::Warning => Severity::Warning,
        fpc::Severity::Error => Severity::Error,
    };
    message
}

/// The `when` text `CATALOG` spells for `message`'s code: the sentence a view draws
/// for the finding (the Appearance section's FPC findings).
pub(crate) fn when_text(message: &Message) -> &'static str {
    when_and_effect(message).0
}

/// The `when` and `effect` texts `CATALOG` spells for `message`'s code: the team file
/// panel draws both, once per code, as the tooltip of that code's heading.
pub(crate) fn when_and_effect(message: &Message) -> (&'static str, &'static str) {
    CATALOG
        .iter()
        .find(|(code, ..)| code.as_str() == message.code.code)
        .map(|(_, when, effect)| (*when, *effect))
        .expect("every emitted code has a catalog row")
}

/// The message for `code` with its context fields, in template order.
pub(crate) fn message(code: Code, context: Vec<(&'static str, String)>) -> Message {
    Message {
        code: MessageCode {
            tool_id: TOOL_ID,
            code: Cow::Borrowed(code.as_str()),
        },
        severity: code.severity(),
        disposition: Disposition::Keep,
        scope: Scope::Run,
        context: context
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use pes_version::PesVersion;

    use super::*;

    #[test]
    fn a_message_carries_its_code_severity_and_context_run_wide() {
        let message = message(
            Code::TeamExported,
            vec![("team", "714".to_owned()), ("path", "714.toml".to_owned())],
        );
        assert_eq!(message.code.tool_id, "save-editor");
        assert_eq!(message.code.code, "team_exported");
        assert_eq!(message.severity, Severity::Info);
        assert_eq!(message.disposition, Disposition::Keep);
        assert_eq!(message.scope, Scope::Run);
        assert_eq!(
            message.context,
            vec![
                ("team".to_owned(), "714".to_owned()),
                ("path".to_owned(), "714.toml".to_owned())
            ]
        );
    }

    /// Severity, code and context of a message as one line, the way the tests read them.
    fn line(message: &Message) -> String {
        let context: Vec<String> = message
            .context
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        format!(
            "{:?} {} ({})",
            message.severity,
            message.code.code,
            context.join(", ")
        )
    }

    #[test]
    fn each_import_note_is_a_warning_with_its_fields() {
        let path = || "players.03.stats.tight_possession".to_owned();
        assert_eq!(
            line(&import_note(&ImportNote::NotInThisVersion { path: path() })),
            "Warning import_key_not_in_version (path=players.03.stats.tight_possession)"
        );
        assert_eq!(
            line(&import_note(&ImportNote::NotEncodable {
                path: path(),
                label: "anchoring".to_owned()
            })),
            "Warning import_value_not_encodable (path=players.03.stats.tight_possession, label=anchoring)"
        );
        assert_eq!(
            line(&import_note(&ImportNote::Capped {
                path: path(),
                from: "19".to_owned(),
                to: "0".to_owned()
            })),
            "Warning import_value_capped (path=players.03.stats.tight_possession, from=19, to=0)"
        );
        assert_eq!(
            line(&import_note(&ImportNote::EmptySlot { slot: 7 })),
            "Warning import_slot_empty (slot=07)"
        );
        assert_eq!(
            line(&import_note(&ImportNote::TextCropped {
                path: "players.02.shirt_name".to_owned(),
                cropped: "ABCDEFGHIJKLMNOP".to_owned()
            })),
            "Warning import_text_cropped (path=players.02.shirt_name, cropped=ABCDEFGHIJKLMNOP)"
        );
        // A coloured name is shown as the game draws it, its codes left out.
        assert_eq!(
            line(&import_note(&ImportNote::TextCropped {
                path: "players.03.name".to_owned(),
                cropped: "\x11cFF0000FFAKI\x11dRA".to_owned()
            })),
            "Warning import_text_cropped (path=players.03.name, cropped=AKIRA)"
        );
    }

    #[test]
    fn each_diff_row_kind_is_an_info_line_with_the_field_old_and_new() {
        use pes_savefile::ops::fingerprint::FaceHash;
        use pes_savefile::schema::fields::{PlayerField, PlayerText};
        use pes_savefile::schema::ingame_face::IngameFaceField;
        let line_of = |row: &PlayerDiff| {
            let (field, old, new) = diff_fields(row);
            line(&player_diff(70105, &field, &old, &new))
        };
        assert_eq!(
            line_of(&PlayerDiff::Field {
                field: PlayerField::BootsId,
                old: 3601,
                new: 12
            }),
            "Info player_diff (player=70105, field=BootsId, old=3601, new=12)"
        );
        assert_eq!(
            line_of(&PlayerDiff::Text {
                text: PlayerText::ShirtName,
                old: "A".to_owned(),
                new: "B".to_owned()
            }),
            "Info player_diff (player=70105, field=ShirtName, old=A, new=B)"
        );
        assert_eq!(
            line_of(&PlayerDiff::Face {
                field: IngameFaceField::NoseType,
                old: 1,
                new: 2
            }),
            "Info player_diff (player=70105, field=NoseType, old=1, new=2)"
        );
        assert_eq!(
            line_of(&PlayerDiff::FaceRun {
                old: FaceHash([0, 1, 0xab, 0xff]),
                new: FaceHash([0; 4]),
                old_bits: Vec::new(),
                new_bits: Vec::new()
            }),
            "Info player_diff (player=70105, field=face_run, old=0001abff, new=00000000)"
        );
    }

    /// On a PES 2021 save a Form violation's `rule` is Conditioning, as its
    /// sentence reads.
    #[test]
    fn a_pes_2021_form_violation_names_its_rule_conditioning() {
        let rules = aatf::Rules::official();
        let wording = Wording {
            ruleset: rules.ruleset(),
            version: PesVersion::Pes21,
        };
        let form = Violation {
            slot: Some(1),
            severity: aatf::Severity::Error,
            kind: ViolationKind::Form {
                value: 8,
                target: 4,
            },
        };
        let players = [ListedPlayer {
            slot: 1,
            id: 71802,
            number: 11,
            name: "Bob",
            height: 180,
        }];
        assert_eq!(
            line(&aatf_violation(
                718,
                &players,
                &form,
                wording,
                Severity::Error
            )),
            "Error aatf_violation (team=718, player=71802 - 11 - Bob, rule=Conditioning, \
             problem=Conditioning 8, over the 4 the rules allow)"
        );
    }

    #[test]
    fn each_patch_skip_is_an_error_naming_its_item() {
        assert_eq!(
            line(&patch_skip(PatchSkip::TeamNotInSave { team: 999 })),
            "Error patch_team_not_in_save (team=999)"
        );
        assert_eq!(
            line(&patch_skip(PatchSkip::PlayerNotInSave { player: 71499 })),
            "Error patch_player_not_in_save (player=71499)"
        );
    }

    /// A violation's line names the team, the rostered player for a player's violation, the
    /// rule in words and the sentence the window's rows print, under the rules the check ran
    /// under (the official ruleset's, and DBC7's for the height quota, its brackets and
    /// systems by their labels), a height row's lines after the sentence. A team's own violation names no player, and the severity
    /// is the violation's.
    #[test]
    fn a_violation_line_names_the_rule_in_words_and_the_problem() {
        let rules = aatf::Rules::official();
        let wording = Wording {
            ruleset: rules.ruleset(),
            version: PesVersion::Pes17,
        };
        let violation = |slot, severity, kind| Violation {
            slot,
            severity,
            kind,
        };
        // Slots 0 and 1 hold each other's players.
        let swapped =
            [(0, 71802, "\x11cff0000ffBob"), (1, 71801, "Alice")].map(|(slot, id, name)| {
                ListedPlayer {
                    slot,
                    id,
                    number: u16::from(slot) + 10,
                    name,
                    height: 180,
                }
            });
        let stat = violation(
            Some(1),
            aatf::Severity::Error,
            ViolationKind::Stat {
                stat: "attacking_prowess".to_owned().try_into().unwrap(),
                value: 82,
                target: 77,
                at_most: true,
            },
        );
        assert_eq!(
            line(&aatf_violation(
                718,
                // Slot 0 empty: a slot is no index into the players.
                &swapped[1..],
                &stat,
                wording,
                Severity::Error
            )),
            "Error aatf_violation (team=718, player=71801 - 11 - Alice, rule=Stat, \
             problem=Attacking Prowess 82, over the 77 the rules allow)"
        );
        // The slot's player is the one the slot holds, which the sentence compares with
        // the id the rule puts in the slot (slot 0 of team 718: 71801).
        let roster_order = violation(
            Some(0),
            aatf::Severity::Error,
            ViolationKind::RosterOrder { player: 71802 },
        );
        assert_eq!(
            line(&aatf_violation(
                718,
                &swapped,
                &roster_order,
                wording,
                Severity::Error
            )),
            "Error aatf_violation (team=718, player=71802 - 10 - Bob, \
             expected=71801 - 11 - Alice, rule=Roster order, \
             problem=the slot holds player 71802, not 71801)"
        );
        // A height quota under DBC7, whose `giga` system and `mid` bracket print as
        // GigaHeight and Mid: team 897 /暁Records/ of DBC6's save, its players (roster slot,
        // name, own height) from its Team TOML. The problem names them after the sentence,
        // by the height read, each line after `; `.
        let dbc7 = aatf::builtin("dbc7").expect("dbc7 is built in");
        let dbc7_wording = Wording {
            ruleset: dbc7.ruleset(),
            version: PesVersion::Pes17,
        };
        let records: Vec<ListedPlayer> = [
            (0, "Stack Bros.", 189),
            (1, "HELLOHELL", 185),
            (2, "Let's Ghost", 180),
            (3, "Love East", 180),
            (11, "Karmanations", 180),
            (12, "Kenkon Itteki!", 189),
            (17, "Shout it out loud!", 180),
            (18, "Midnight Parade", 185),
            (19, "Dance Anarchy", 185),
        ]
        .into_iter()
        .map(|(slot, name, height)| ListedPlayer {
            slot,
            id: 89701 + u32::from(slot),
            number: u16::from(slot) + 1,
            name,
            height,
        })
        .collect();
        let quota = violation(
            None,
            aatf::Severity::Error,
            ViolationKind::BracketQuota {
                system: "giga".to_owned(),
                bracket: "mid".to_owned(),
                count: 9,
                quota: 10,
                players: vec![
                    (0, 185),
                    (1, 185),
                    (2, 180),
                    (3, 180),
                    (11, 180),
                    (12, 185),
                    (17, 180),
                    (18, 185),
                    (19, 185),
                ],
            },
        );
        assert_eq!(
            line(&aatf_violation(
                897,
                &records,
                &quota,
                dbc7_wording,
                Severity::Error
            )),
            "Error aatf_violation (team=897, rule=Height quota, \
             problem=9 players in the Mid bracket of the GigaHeight system, where its quota is \
             10; At 185: Stack Bros. (189), HELLOHELL, Kenkon Itteki! (189), Midnight Parade, \
             Dance Anarchy; At 180: Let's Ghost, Love East, Karmanations, Shout it out loud!)"
        );
        // The nearest quota system, a team's warning, under DBC7, whose `height` system and
        // `mid` and `tall` brackets print as Height, Mid and Tall.
        let nearest = violation(
            None,
            aatf::Severity::Warning,
            ViolationKind::NearestSystem {
                system: "height".to_owned(),
                off: vec![("mid".to_owned(), 6, 5), ("tall".to_owned(), 5, 6)],
            },
        );
        assert_eq!(
            line(&aatf_violation(
                893,
                &[],
                &nearest,
                dbc7_wording,
                Severity::Warning
            )),
            "Warning aatf_violation (team=893, rule=Nearest system, \
             problem=fits no quota system; the nearest is Height, with Mid 6 of 5 and Tall 5 of 6)"
        );
        assert_eq!(
            line(&aatf_check_failed(
                701,
                "the check's script failed: x".to_owned()
            )),
            "Error aatf_check_failed (team=701, error=the check's script failed: x)"
        );
    }

    #[test]
    fn every_code_has_exactly_one_catalog_row_and_every_row_its_text() {
        for code in Code::ALL {
            let rows = CATALOG.iter().filter(|(known, ..)| known == code).count();
            assert_eq!(rows, 1, "{}", code.as_str());
        }
        for (index, (code, ..)) in CATALOG.iter().enumerate() {
            assert!(
                CATALOG[index + 1..].iter().all(|(other, ..)| other != code),
                "{} appears twice",
                code.as_str()
            );
        }
        for (code, when, effect) in CATALOG {
            assert!(!when.is_empty() && !effect.is_empty(), "{}", code.as_str());
        }
    }

    #[test]
    fn the_help_chapter_lists_the_whole_catalog_in_order() {
        use studio_core::StudioTool;

        let help = crate::Tool::new().help();
        let codes: Vec<&str> = help.messages.iter().map(|row| row.code).collect();
        let catalog: Vec<&str> = CATALOG.iter().map(|(code, ..)| code.as_str()).collect();
        assert_eq!(codes, catalog);
    }

    #[test]
    fn a_rows_text_is_written_for_a_member() {
        let row = CATALOG
            .iter()
            .find(|(code, ..)| *code == Code::TeamExported)
            .unwrap();
        assert_eq!(row.1, "`export-toml` wrote one team's file.");
        assert_eq!(row.2, "Nothing to do.");
        // The code whose `Message` overwrites the severity, spelled out as the Messages
        // topic shows it.
        assert_eq!(catalog_severity(Code::AatfViolation), "Error or Warning");
    }
}
