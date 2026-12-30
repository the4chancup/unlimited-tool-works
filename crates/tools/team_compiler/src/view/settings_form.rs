//! The Compiler's section of the settings menu, as the draft `docs/prototypes/index.html`'s
//! `TOOL_SETTINGS_SPEC` draws it: one row per `[compiler]` key, in the draft's order, each
//! with the draft's label and tip and the widget its setting's type takes. It writes each
//! change a member makes into the table it is given; the tool stores that table.

use std::collections::BTreeMap;

use studio_core::widgets::{
    CHECKBOX_ROW_HEIGHT, FIELD_SPACING, PathKind, checkbox_row, checkbox_without_text, combo_item,
    combo_width, number_arrows, number_box, number_wheel_steps, path_row, row_label, step_choice,
    step_number, text_row, wheel_steps,
};

use crate::settings::DdsCompression;

/// The widget a row draws, from its setting's type.
#[derive(Clone, Copy)]
enum Kind {
    /// A CPK name: a text edit.
    Text,
    /// A path: a text edit and a Browse button that picks this kind of path.
    Path(PathKind),
    /// An on or off setting: a checkbox.
    Bool,
    /// A count of bytes: a number box.
    Bytes,
    /// `dds_compression`: a combo of Auto, On and Off.
    DdsCompression,
}

/// One row of the section: the settings key, the label a member reads, the widget, and
/// the tip the label's tooltip gives after the key.
struct Row {
    key: &'static str,
    label: &'static str,
    kind: Kind,
    tip: &'static str,
}

/// The section's rows, in the draft's order.
const ROWS: [Row; 14] = [
    Row {
        key: "cpk_name",
        label: "Output CPK name",
        kind: Kind::Text,
        tip: "The name of the CPK the compile makes, without .cpk, when Cup DLC mode is \
              off. The game loads only a CPK its DpFileList.bin lists.",
    },
    Row {
        key: "output_folder_path",
        label: "Output folder",
        kind: Kind::Path(PathKind::Folder),
        tip: "Where the compile writes its aesthetics patch, its team notes and any CPK \
              it does not install in the game. A relative path starts from the folder \
              UTW.exe is in.",
    },
    Row {
        key: "savefile_path",
        label: "Savefile",
        kind: Kind::Path(PathKind::AnyFile),
        tip: "The save the compile's aesthetics patch is applied to. auto is the game's \
              own save in Documents\\KONAMI, for the PES version above.",
    },
    Row {
        key: "multicpk_mode",
        label: "Cup DLC mode",
        kind: Kind::Bool,
        tip: "For making a cup's DLC: the teams are split over numbered teams CPKs, each \
              filled up to the part size cap, and the files every team shares go into \
              the bins CPK. Off, the teams and the files they share go into the one \
              CPK named above.",
    },
    Row {
        key: "teams_cpk_name",
        label: "Teams CPK name",
        kind: Kind::Text,
        tip: "Cup DLC mode only. The name the teams CPKs share: each CPK the cup's \
              official DpFileList.bin lists as <prefix>_<number>_<this name>, such as \
              4cc_41_teams, is one, and they are filled in order of their number.",
    },
    Row {
        key: "cpk_part_max_size",
        label: "Teams part size cap",
        kind: Kind::Bytes,
        tip: "In Cup DLC mode, the most bytes one teams CPK holds before the next is \
              started. With the mode off, a CPK bigger than this gets a warning. \
              3221225472 bytes are 3 GiB.",
    },
    Row {
        key: "bins_cpk_name",
        label: "Bins CPK name",
        kind: Kind::Text,
        tip: "Cup DLC mode only. The name of the CPK that holds the files every team \
              shares, without .cpk.",
    },
    Row {
        key: "refs_cpk_name",
        label: "Refs CPK name",
        kind: Kind::Text,
        tip: "The name of the referees CPK, without .cpk. It is made when the exports \
              include a /refs/ export.",
    },
    Row {
        key: "dds_compression",
        label: "DDS compression",
        kind: Kind::DdsCompression,
        tip: "PES 2015 to 2017 only. Whether textures are compressed, which makes the \
              CPKs smaller. Auto compresses them in Cup DLC mode.",
    },
    Row {
        key: "strict_file_type_check",
        label: "Strict file type check",
        kind: Kind::Bool,
        tip: "On, a file whose type an export may not hold is an error; off, it only gets \
              an info message.",
    },
    Row {
        key: "pass_through",
        label: "Keep folders with errors",
        kind: Kind::Bool,
        tip: "Usually only for making a cup's DLC: a file or folder with a content error \
              is compiled anyway, where it can be. A folder whose name, roster number or \
              required files are wrong is still left out.",
    },
    Row {
        key: "teams_list_path",
        label: "Teams list file",
        kind: Kind::Path(PathKind::File {
            name: "Teams list",
            extensions: &["txt"],
        }),
        tip: "The teams list each team's ID is taken from. A relative path starts from \
              the data folder.",
    },
    Row {
        key: "quick_compile_close_on_success",
        label: "Close after quick compile",
        kind: Kind::Bool,
        tip: "When quick_compile.bat started the compile, the window closes once the run \
              ends with no error. It stays open after an error, a cancel, CPKs that could \
              not be installed in the game, or the warning that the compile wrote over \
              changes in the save. Other warnings do not keep it open.",
    },
    Row {
        key: "run_pes",
        label: "Launch PES after compiling",
        kind: Kind::Bool,
        tip: "PES starts from its game folder once a compile in the window ends with no \
              error. It does not start after a cancel, a test compile or CPKs that could \
              not be installed in the game, nor when it is already running.",
    },
];

/// The `dds_compression` combo's choices, in its list's order.
pub(crate) const DDS_CHOICES: [DdsCompression; 3] = [
    DdsCompression::Auto,
    DdsCompression::On,
    DdsCompression::Off,
];

/// The section's state across frames: the text and path rows' edit buffers, by settings
/// key, each following the table's value while its edit has no focus.
#[derive(Default)]
pub(crate) struct SettingsForm {
    buffers: BTreeMap<&'static str, String>,
}

impl SettingsForm {
    /// Draws the section over `table`, the `[compiler]` table as read this frame, and
    /// writes into it each value a member changed, as the settings file spells it,
    /// returning whether any changed. One click can change two rows (it ends an edit and
    /// ticks a checkbox), so each row's change is written. A value of a type its row
    /// cannot show is drawn as an empty edit, off, 0 or Auto, and left in the table as it
    /// is until the row is changed.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, table: &mut toml::Table) -> bool {
        let mut changed = false;
        egui::Grid::new("compiler-settings")
            .num_columns(2)
            .spacing(egui::vec2(ui.spacing().item_spacing.x, FIELD_SPACING))
            .min_row_height(CHECKBOX_ROW_HEIGHT)
            .show(ui, |ui| {
                for row in &ROWS {
                    if let Some(value) = self.row(ui, row, table.get(row.key)) {
                        table.insert(row.key.to_owned(), value);
                        changed = true;
                    }
                }
            });
        changed
    }

    /// One row over `value`, the table's value of its key; the new value when the member
    /// changed it.
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        row: &Row,
        value: Option<&toml::Value>,
    ) -> Option<toml::Value> {
        match row.kind {
            Kind::Text => self.edit(ui, row, value, None),
            Kind::Path(kind) => self.edit(ui, row, value, Some(kind)),
            Kind::Bool => {
                let label = row_label(ui, row.label, row.key, row.tip);
                let mut on = value.and_then(toml::Value::as_bool).unwrap_or_default();
                let changed = checkbox_row(ui, |ui| checkbox_without_text(ui, &mut on))
                    .labelled_by(label.id)
                    .changed();
                ui.end_row();
                changed.then_some(toml::Value::Boolean(on))
            }
            Kind::Bytes => {
                let label = row_label(ui, row.label, row.key, row.tip);
                let mut bytes = value.and_then(toml::Value::as_integer).unwrap_or_default();
                // Typed digits commit on Enter or focus loss, so a half-typed size never
                // reaches the file; Escape drops them, as in every egui number box.
                let range = 0..=i64::MAX;
                let mut response = number_arrows(ui, &mut bytes, range.clone(), |ui, value| {
                    ui.add(number_box(
                        egui::DragValue::new(value)
                            .range(range.clone())
                            .update_while_editing(false)
                            .clamp_existing_to_range(false),
                    ))
                })
                .labelled_by(label.id);
                if step_number(&mut bytes, number_wheel_steps(ui, &response), range) {
                    response.mark_changed();
                }
                ui.end_row();
                response.changed().then_some(toml::Value::Integer(bytes))
            }
            Kind::DdsCompression => {
                let label = row_label(ui, row.label, row.key, row.tip);
                let stored = value
                    .and_then(|value| value.clone().try_into::<DdsCompression>().ok())
                    .unwrap_or(DdsCompression::Auto);
                let mut picked = stored;
                let combo = egui::ComboBox::from_id_salt(("compiler-settings", row.key))
                    .selected_text(dds_label(picked))
                    .width(combo_width(ui, DDS_CHOICES.map(dds_label)))
                    .show_ui(ui, |ui| {
                        for choice in DDS_CHOICES {
                            combo_item(ui, &mut picked, choice, dds_label(choice));
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if let Some(next) = step_choice(DDS_CHOICES, &picked, wheel_steps(ui, &combo)) {
                    picked = next;
                }
                ui.end_row();
                (picked != stored).then(|| {
                    toml::Value::try_from(picked)
                        .expect("a choice is written as a bool or \"auto\"")
                })
            }
        }
    }

    /// A text row, or a path row whose Browse picks `browse`, over `value`; the new text
    /// once an edit or a pick commits it.
    fn edit(
        &mut self,
        ui: &mut egui::Ui,
        row: &Row,
        value: Option<&toml::Value>,
        browse: Option<PathKind>,
    ) -> Option<toml::Value> {
        let mut current = value
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let buffer = self.buffers.entry(row.key).or_default();
        let committed = match browse {
            Some(kind) => path_row(ui, row.label, row.key, row.tip, kind, buffer, &mut current),
            None => text_row(ui, row.label, row.key, row.tip, buffer, &mut current),
        };
        committed.then_some(toml::Value::String(current))
    }
}

/// The combo's text for `choice`.
pub(crate) fn dds_label(choice: DdsCompression) -> &'static str {
    match choice {
        DdsCompression::Auto => "Auto",
        DdsCompression::On => "On",
        DdsCompression::Off => "Off",
    }
}
