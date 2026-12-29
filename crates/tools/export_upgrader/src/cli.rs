//! The `export-upgrader` command line (`spec/export_upgrader.md` "CLI"): a
//! parsed command turned into a run, and the run's outcome turned into the
//! exit code scripts read.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::Arc;

use clap::{Args, Command, FromArgMatches, Subcommand, ValueEnum};
use studio_core::{CliError, ToolContext};

use crate::cancel::RunCancel;
use crate::messages::TOOL_ID;
use crate::upgrade;

// The exit codes are the command line's contract with scripts. They mean
// what the Compiler's do.
/// Exit code of a run whose every export came out clean, by the rule of
/// `upgrade::verdict`.
pub(crate) const CLEAN: u8 = 0;
/// Exit code of a run that finished with an export that did not come out
/// clean, by the same rule (unmigrated content, the unknown team, an export
/// that does not extract).
pub(crate) const ERRORS: u8 = 1;
/// Exit code of a refusal: of the whole command, or of one export among
/// several. Nothing is written for what was refused.
pub(crate) const INVALID: u8 = 2;
/// Exit code of an export aborted: before anything of it is written (the
/// output folder exists, or the staging folder cannot be made), or when a
/// file of the output cannot be written or the staging folder cannot be
/// renamed or removed at the end, which leaves that folder.
pub(crate) const ABORTED: u8 = 3;

#[derive(Debug, Subcommand)]
enum ExportUpgraderCommand {
    /// Migrate an old (AET) export to the new format.
    Upgrade(UpgradeArgs),
}

/// `upgrade [<export>...] [--all <DIR>] [--savefile <EDIT> | --loose] [--coverage full|midcup] [-o <dir>]`.
#[derive(Debug, Args)]
pub(crate) struct UpgradeArgs {
    /// The old exports: each a folder, a .zip or a .7z file.
    #[arg(required_unless_present = "all")]
    pub(crate) exports: Vec<PathBuf>,
    /// Also upgrade every old export in this folder (its folders and its
    /// .zip and .7z files), in name order, after the ones named.
    #[arg(long, value_name = "DIR")]
    pub(crate) all: Option<PathBuf>,
    /// The save (EDIT00000000, EDIT.bin on PES 2015) that says which player wears which
    /// boots and gloves.
    #[arg(long, value_name = "EDIT", conflicts_with = "loose")]
    pub(crate) savefile: Option<PathBuf>,
    /// Without a savefile, the wearer of each boots or gloves folder is
    /// inferred from its ID's position in the team's old block of 25 IDs.
    #[arg(long)]
    pub(crate) loose: bool,
    /// The coverage tag the output's name takes, instead of the one guessed
    /// from the old name.
    #[arg(long, value_enum)]
    pub(crate) coverage: Option<Coverage>,
    /// The folder each output goes in, created when missing; without it, each
    /// output goes beside its input.
    #[arg(short, long, value_name = "DIR")]
    pub(crate) output: Option<PathBuf>,
}

/// `--coverage`'s value: the coverage tag the output's name takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Coverage {
    /// Everything the team has.
    Full,
    /// Additions: only what the export holds.
    Midcup,
}

impl Coverage {
    /// The flag's value as typed, for refusal messages.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Coverage::Full => "full",
            Coverage::Midcup => "midcup",
        }
    }
}

/// The `export-upgrader` subcommand and its own subcommands.
pub(crate) fn command() -> Command {
    ExportUpgraderCommand::augment_subcommands(Command::new(TOOL_ID).subcommand_required(true))
}

/// What `upgrade` followed by `words` asks for, parsed as the command line
/// parses it, or the parser's refusal.
pub(crate) fn upgrade_args(words: &[&OsStr]) -> Result<UpgradeArgs, clap::Error> {
    let command_line = [OsStr::new(TOOL_ID), OsStr::new("upgrade")]
        .into_iter()
        .chain(words.iter().copied());
    let matches = command().try_get_matches_from(command_line)?;
    let ExportUpgraderCommand::Upgrade(args) = ExportUpgraderCommand::from_arg_matches(&matches)?;
    Ok(args)
}

/// Runs a parsed `export-upgrader` command.
pub(crate) fn run(
    matches: &clap::ArgMatches,
    ctx: &ToolContext,
    cancel: &Arc<RunCancel>,
) -> Result<u8, CliError> {
    let command = ExportUpgraderCommand::from_arg_matches(matches)
        .map_err(|error| CliError::new(INVALID, error))?;
    match command {
        ExportUpgraderCommand::Upgrade(args) => upgrade::run(&args, ctx, cancel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bare_command_is_a_usage_error() {
        let error = command()
            .try_get_matches_from(["export-upgrader"])
            .expect_err("a bare `export-upgrader` takes a subcommand");
        assert_eq!(error.exit_code(), i32::from(INVALID));
    }
}
