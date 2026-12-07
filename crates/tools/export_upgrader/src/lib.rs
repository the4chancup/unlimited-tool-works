//! The Export upgrader: exports in the old (AET) layout migrated to the Studio
//! player-folder format the Compiler reads (`spec/export_upgrader.md`).
//!
//! `Tool` registers the tool with the shell: its help chapter and its
//! `export-upgrader` command line. The window is not built; `view` shows a
//! placeholder line. The migration itself lives in `upgrade`:
//! the old export is read through `source`, its Note through `note`, the
//! roster through `roster`, the player folders planned by `players` (a
//! referee export's roster and folders by `referees`), the kit folders by
//! `kits`, the carried folders by `carried`, the `.mtl` rewrites by
//! `materials`, the `face.xml` respells by `face_xml`, the distance-hidden
//! models' drop by `far`, the `.dds`/`.ftex` stem pairs by `texture_pairs`,
//! the kit magic by `kit_magic`, the pre-Fox model renames by `model_names`,
//! the `settings.toml` files by `settings`, the output's name through
//! `naming`, the staging folder by `staging`, and every finding goes through
//! the `messages` catalog.

mod carried;
mod cli;
mod face_xml;
mod far;
mod kit_magic;
mod kits;
mod materials;
mod messages;
mod model_names;
mod naming;
mod note;
mod players;
mod referees;
mod roster;
mod settings;
mod source;
mod staging;
#[cfg(any(test, feature = "test-support"))]
pub mod test_exports;
#[cfg(test)]
mod test_support;
mod texture_pairs;
mod upgrade;

use studio_core::{CliError, HelpSection, HelpTopic, StudioTool, ToolContext};

use crate::messages::TOOL_ID;

/// The Export upgrader, as registered with the `studio` binary. No window
/// state yet: the view is a placeholder.
#[derive(Default)]
pub struct Tool;

impl Tool {
    /// The tool.
    pub fn new() -> Tool {
        Tool
    }
}

impl StudioTool for Tool {
    fn id(&self) -> &'static str {
        TOOL_ID
    }

    fn label(&self) -> &'static str {
        "Export upgrader"
    }

    fn icon(&self) -> &'static str {
        studio_core::icons::EXPORT_UPGRADER
    }

    fn view(&mut self, ui: &mut egui::Ui, _ctx: &ToolContext) {
        ui.label(
            "The Export upgrader's window is not built yet; its command runs from a terminal.",
        );
    }

    /// The tool has no settings.
    fn default_settings(&self) -> toml::Table {
        toml::Table::new()
    }

    fn help(&self) -> HelpSection {
        HelpSection {
            title: "Export upgrader",
            topics: vec![
                HelpTopic {
                    slug: "command-line",
                    title: "Running from a terminal",
                    body: include_str!("../help/01_command_line.md"),
                },
                HelpTopic {
                    slug: "unmigrated-content",
                    title: "Fixing unmigrated content",
                    body: include_str!("../help/02_unmigrated_content.md"),
                },
            ],
            messages: messages::catalog(),
        }
    }

    fn cli_command(&self) -> clap::Command {
        cli::command()
    }

    fn cli_run(&self, matches: &clap::ArgMatches, ctx: &ToolContext) -> Result<u8, CliError> {
        cli::run(matches, ctx)
    }

    /// The window's save discovery looks for saves of the version the sidebar's
    /// selector holds.
    fn targets_pes_version(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_is_registered_as_the_export_upgrader() {
        let tool = Tool::new();
        assert_eq!(tool.id(), "export-upgrader");
        assert_eq!(tool.label(), "Export upgrader");
        assert!(tool.default_settings().is_empty());
        assert_eq!(tool.help().topics.len(), 2);
        assert!(tool.targets_pes_version());
    }

    #[test]
    fn one_frame_of_the_view_paints_the_placeholder_line() {
        let (ctx, _events_rx) = crate::test_support::test_ctx();
        let mut tool = Tool::new();
        let egui_ctx = egui::Context::default();
        let mut output = egui_ctx.run_ui(egui::RawInput::default(), |ui| tool.view(ui, &ctx));
        let shapes = std::mem::take(&mut output.shapes);
        // Nothing renders here, so the frame's texture deltas are dropped on purpose.
        output.drop_without_applying_deltas();
        assert!(
            shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(shape) if shape.galley.text().contains("window is not built yet")
            )),
            "no painted text carried the placeholder line"
        );
    }
}
