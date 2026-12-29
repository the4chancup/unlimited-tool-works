//! The toolbar's ruleset dropdown (the draft's `rulesetPicker`): the AATF
//! rulesets built into the binary by description, in the templates'
//! order, then under a separator the imported ones by description, each
//! with an × removing it, then under another `Import rules file…`, a
//! command rather than a ruleset. A pick writes `view.aatf_ruleset`,
//! which `Tool::view` writes back to the setting; the next frame's `show`
//! resolves it, and the caches keyed to the ruleset follow. The import and
//! the × do their file work in `session::rules`: an import that succeeds
//! raises a notice and one refused shows a dialog (`dialog`'s errors
//! dialog, or a refusal), while the × asks first (`dialog`'s Remove
//! question) and reports only a removal that fails.

use std::sync::Arc;

use studio_core::widgets::{
    combo_label, combo_separator, modal, modal_buttons, modal_sentence_gap, step_choice,
    wheel_steps,
};
use studio_core::{Notice, NoticeKind};

use crate::session::journal;
use crate::session::rules::{self, ImportCheck, builtins};
use crate::view::prompt::confirm;
use crate::view::{Refusal, SaveView, comparator};

/// The dropdown's tooltip (the draft's).
const TOOLTIP: &str = "The AATF rules the quick actions, the Cards used badge and Live AATF use";

/// The command row after the rulesets, and its tooltip (the draft's).
const IMPORT_ROW: &str = "Import rules file\u{2026}";
const IMPORT_TOOLTIP: &str = "Add a .4ccrules file to this list; a file with errors is refused";

/// An imported row's × tooltip (the draft's).
const REMOVE_TOOLTIP: &str = "Remove this imported ruleset";

/// The most height the errors dialog's list takes before it scrolls, the
/// unsaved changes table's.
const ERRORS_HEIGHT: f32 = 240.0;

/// The refusal's title when a clean file still cannot be imported.
const NOT_IMPORTED: &str = "The rules file was not imported";

/// The import's or the ×'s dialog, or the import's picker about to open.
pub(super) enum RulesDialog {
    /// Import rules file… was picked: the file picker opens after the
    /// frame's widgets, so an import's new ruleset is resolved on the next
    /// frame rather than halfway through this one.
    Pick,
    /// The picked file does not load: its file name and one line per
    /// finding.
    Errors { file: String, findings: Vec<String> },
    /// An imported row's × was clicked: the copy's file name and its
    /// description, waiting for Remove.
    Remove {
        file_name: String,
        description: String,
    },
}

/// The `rfd` picker for Import rules file…, on `.4ccrules` files.
#[cfg(not(test))]
pub(super) fn default_rules_dialog() -> comparator::OpenSaveDialog {
    Box::new(|| {
        rfd::FileDialog::new()
            .add_filter("AATF rules", &[aatf::RULES_FILE_EXTENSION])
            .pick_file()
    })
}

/// `default_rules_dialog` under `cargo test`: a test reaching a real file
/// dialog panics; tests stub `view.rules_file_dialog`.
#[cfg(test)]
pub(super) fn default_rules_dialog() -> comparator::OpenSaveDialog {
    Box::new(|| panic!("a test reached a real file dialog: stub rules_file_dialog"))
}

/// The import's and the ×'s dialogs for one frame, drawn after the
/// frame's widgets: an import or a removal changes the list and the
/// ruleset, which the next frame resolves.
pub(super) fn dialog(ui: &mut egui::Ui, view: &mut SaveView) {
    // The picker before the dialogs, so the dialog its file needs is drawn
    // on this frame too: a modal's first frame only measures it.
    if matches!(view.rules_dialog, Some(RulesDialog::Pick)) {
        view.rules_dialog =
            (view.rules_file_dialog)().and_then(|path| check(view, ui.ctx(), &path));
    }
    view.rules_dialog = match view.rules_dialog.take() {
        // A pick was answered just above.
        None | Some(RulesDialog::Pick) => None,
        Some(RulesDialog::Errors { file, findings }) => errors_dialog(ui, file, findings),
        Some(RulesDialog::Remove {
            file_name,
            description,
        }) => remove_dialog(ui, view, file_name, description),
    };
}

/// The picked file at `path` checked: its refusal shown, its import done,
/// or the errors dialog returned. The file is read once, into
/// the bytes the journal keeps and the text the check needs: a file that
/// loads is a `picked` step with its bytes (a built-in's name then adds
/// `refused`), and one that does not a `could not read` — the file a
/// member reports is the one that failed.
fn check(view: &mut SaveView, ctx: &egui::Context, path: &std::path::Path) -> Option<RulesDialog> {
    let file = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let bytes: Arc<[u8]> = match std::fs::read(path) {
        Ok(bytes) => bytes.into(),
        Err(error) => {
            journal::read_failed(path, &view.recorder, &error, None);
            return Some(unreadable(file, error));
        }
    };
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        Err(error) => {
            journal::read_failed(path, &view.recorder, error, Some(bytes));
            return Some(unreadable(file, error));
        }
    };
    match rules::check_import(path, text, &view.imported) {
        ImportCheck::Errors(findings) => {
            journal::read_failed(path, &view.recorder, findings.join("; "), Some(bytes));
            Some(RulesDialog::Errors { file, findings })
        }
        ImportCheck::BuiltinName(description) => {
            journal::picked(path, &view.recorder, bytes);
            let message = format!(
                "{file} is named {description}, as a built-in ruleset is. Rename it in its \
                 RULESET block, then import it again."
            );
            journal::refused(path, &view.recorder, &message);
            view.refusal = Some(Refusal {
                title: NOT_IMPORTED,
                message,
            });
            None
        }
        ImportCheck::Clean(import) => {
            journal::picked(path, &view.recorder, bytes);
            finish_import(view, ctx, &file, &import);
            None
        }
    }
}

/// The picked file's read failure as `check`'s Errors dialog (`cannot
/// read the file: <error>`): the io error and the UTF-8 error alike.
fn unreadable(file: String, error: impl std::fmt::Display) -> RulesDialog {
    RulesDialog::Errors {
        file,
        findings: vec![format!("cannot read the file: {error}")],
    }
}

/// `import` copied into the data folder and picked, with the success
/// notice; a refusal when there is no data folder or the copy fails —
/// either one a `refused` or `could not write` step (`rules::import`
/// records the rest).
fn finish_import(view: &mut SaveView, ctx: &egui::Context, file: &str, import: &rules::Import) {
    let Some(data_dir) = view.data_dir.as_deref() else {
        let message =
            format!("{file} was not imported because there is no data folder to keep its copy in.");
        journal::refused(&import.path, &view.recorder, &message);
        view.refusal = Some(Refusal {
            title: NOT_IMPORTED,
            message,
        });
        return;
    };
    match rules::import(data_dir, import, &view.recorder) {
        Ok(()) => {
            view.aatf_ruleset = import.file_name.clone();
            view.notice = Some(Notice {
                text: import_notice(import),
                kind: NoticeKind::Success,
                action: None,
            });
        }
        Err(error) => {
            view.refusal = Some(Refusal {
                title: NOT_IMPORTED,
                message: format!("{file} could not be copied into the data folder: {error}"),
            });
        }
    }
    // Also after a failure: a replaced copy may be gone by then.
    reread_imports(view, ctx);
}

/// The success notice an import raises: `<description> imported.`, or
/// naming the earlier imports it replaced — `, replacing the earlier
/// import.` for the one of the same file name and description, else
/// `, replacing <description> (<file name>)` each, joined by ` and `.
fn import_notice(import: &rules::Import) -> String {
    let mut text = format!("{} imported", import.description);
    match import.replaces.as_slice() {
        [] => text.push('.'),
        [(description, file_name)]
            if *description == import.description && *file_name == import.file_name =>
        {
            text.push_str(", replacing the earlier import.");
        }
        replaced => {
            let named = replaced
                .iter()
                .map(|(description, file_name)| format!("{description} ({file_name})"))
                .collect::<Vec<_>>()
                .join(" and ");
            text.push_str(&format!(", replacing {named}."));
        }
    }
    text
}

/// The imported copy `file_name` deleted; when it was the ruleset in use,
/// the first built-in one is picked, with no notice, since the member
/// chose to remove it.
fn remove_import(view: &mut SaveView, ctx: &egui::Context, file_name: &str) {
    let data_dir = view
        .data_dir
        .as_deref()
        .expect("an imported row is listed only from a data folder");
    match rules::remove(data_dir, file_name, &view.recorder) {
        Ok(()) => {
            if view.aatf_ruleset == file_name {
                view.aatf_ruleset = rules::FIRST_BUILTIN.to_owned();
            }
        }
        Err(error) => {
            view.refusal = Some(Refusal {
                title: "The ruleset was not removed",
                message: format!(
                    "Its copy in the data folder ({file_name}) could not be deleted: {error}"
                ),
            });
        }
    }
    reread_imports(view, ctx);
}

/// The imported list read again from the data folder, and the ruleset
/// resolved afresh on the next frame along with what was computed under
/// it: the Cards used badge, the medals, the AATF checks and the Squad
/// table's measured column widths. Those are kept under the ruleset's key,
/// its copy's file name, which a copy replaced under the same name keeps:
/// so they are reset here, not left to a change of key.
fn reread_imports(view: &mut SaveView, ctx: &egui::Context) {
    view.imported = rules::imported(view.data_dir.as_deref());
    view.rules = None;
    view.cards.reset();
    view.medals.reset();
    view.live.check.reset();
    view.multi_aatf.check.reset();
    super::squad::forget_widths(ctx);
}

/// The refusal for a file that does not load: its findings, one a line
/// in the monospace font, scrolling past `ERRORS_HEIGHT`, then OK. Returns
/// the dialog while it stays up.
fn errors_dialog(ui: &egui::Ui, file: String, findings: Vec<String>) -> Option<RulesDialog> {
    let mut close = false;
    let id = egui::Id::unique("save_editor_rules_errors");
    let response = modal(ui.ctx(), id, "The rules file has errors", |ui| {
        ui.label(format!(
            "{file} was not imported. Fix these errors, then import it again:"
        ));
        modal_sentence_gap(ui);
        // The default bar floats over the end of the longest error.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        // Its place belongs to the errors: once some are fixed, the ones
        // left open at the first.
        egui::ScrollArea::vertical()
            .id_salt(&findings)
            .max_height(ERRORS_HEIGHT)
            .show(ui, |ui| {
                for (index, finding) in findings.iter().enumerate() {
                    if index > 0 {
                        modal_sentence_gap(ui);
                    }
                    ui.label(egui::RichText::new(finding).monospace());
                }
            });
        close = modal_buttons(ui, |ui| ui.button("OK").clicked());
    });
    (!close && !response.should_close()).then_some(RulesDialog::Errors { file, findings })
}

/// The ×'s confirmation, naming the ruleset; Remove deletes its copy,
/// Cancel changes nothing. Returns the dialog while it stays up.
fn remove_dialog(
    ui: &egui::Ui,
    view: &mut SaveView,
    file_name: String,
    description: String,
) -> Option<RulesDialog> {
    let text = format!(
        "Remove {description} from the list? Its copy in the data folder is deleted; the file you \
         imported it from ({file_name}) stays."
    );
    let answer = confirm(
        ui,
        "save_editor_rules_remove",
        "Remove an imported ruleset?",
        &text,
        "Remove",
    );
    match answer {
        Some(true) => {
            remove_import(view, ui.ctx(), &file_name);
            None
        }
        Some(false) => None,
        None => Some(RulesDialog::Remove {
            file_name,
            description,
        }),
    }
}

/// The dropdown for one frame: the active ruleset's description closed,
/// as wide as its widest row so a pick never resizes the toolbar.
pub(super) fn show(ui: &mut egui::Ui, view: &mut SaveView) {
    let active = view
        .rules
        .as_ref()
        .expect("`show` resolves the ruleset before the toolbar draws");
    let key = active.key.clone();
    let selected = active.rules.ruleset().name.clone();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_width = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    };
    // An imported row's × sits inside the row at its right end, as wide
    // as a control is high and over the row's whole height: its room
    // counts in the row's width, so the text never runs under it.
    let remove_width = ui.spacing().interact_size.y;
    let widest = builtins()
        .iter()
        .map(|(_, name)| text_width(name))
        .chain(
            view.imported
                .iter()
                .map(|import| text_width(&import.rules.ruleset().name) + remove_width),
        )
        .chain([text_width(IMPORT_ROW)])
        .fold(0.0_f32, f32::max);
    // The closed combo's chrome around its text: the button's padding on
    // both sides, the gap and the arrow.
    let chrome = {
        let spacing = ui.spacing();
        2.0 * spacing.button_padding.x + spacing.icon_spacing + spacing.icon_width
    };
    let mut picked = None;
    let mut asked = None;
    let combo = egui::ComboBox::from_id_salt("save_editor_ruleset")
        .selected_text(selected)
        .width(widest + chrome)
        .show_ui(ui, |ui| {
            for &(stem, name) in builtins() {
                if combo_label(ui, key == *stem, name).clicked() {
                    picked = Some(stem.to_owned());
                }
            }
            if !view.imported.is_empty() {
                combo_separator(ui);
            }
            for import in &view.imported {
                let name = &import.rules.ruleset().name;
                let row = combo_label(ui, key == import.file_name, name);
                if row.clicked() {
                    picked = Some(import.file_name.clone());
                }
                // Added after the row, over its right end, so the clicks
                // there are the ×'s and the row's hover still spans the
                // popup's width.
                let rect = egui::Rect::from_min_max(
                    egui::pos2(row.rect.max.x - remove_width, row.rect.min.y),
                    row.rect.max,
                );
                let remove = ui.put(
                    rect,
                    egui::Button::new(studio_core::icons::X)
                        .frame(false)
                        .small(),
                );
                remove.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Remove {name}"))
                });
                if remove.on_hover_text(REMOVE_TOOLTIP).clicked() {
                    asked = Some(RulesDialog::Remove {
                        file_name: import.file_name.clone(),
                        description: name.clone(),
                    });
                }
            }
            combo_separator(ui);
            if combo_label(ui, false, IMPORT_ROW)
                .on_hover_text(IMPORT_TOOLTIP)
                .clicked()
            {
                asked = Some(RulesDialog::Pick);
            }
            // egui by itself closes the list on the pointer's click alone,
            // not on a row or an × pressed from the keyboard or by a screen
            // reader.
            if picked.is_some() || asked.is_some() {
                ui.close();
            }
        })
        .response
        .on_hover_text(TOOLTIP);
    // The wheel steps among the rulesets alone: Import rules file… is a
    // command, not a value.
    let rulesets = builtins()
        .iter()
        .map(|(stem, _)| (*stem).to_owned())
        .chain(view.imported.iter().map(|import| import.file_name.clone()));
    if let Some(next) = step_choice(rulesets, &key, wheel_steps(ui, &combo)) {
        picked = Some(next);
    }
    if let Some(picked) = picked {
        view.aatf_ruleset = picked;
    }
    if let Some(asked) = asked {
        view.rules_dialog = Some(asked);
    }
}
