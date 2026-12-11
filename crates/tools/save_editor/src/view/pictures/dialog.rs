//! The Team menu's "Save a picture of the formations…" dialog (the draft's
//! `dlgPictureSave`): the folder and the file name on one grid, the
//! settings, Portraits and grain boxes under it, and Save, which writes
//! the PNG — ahead of the write, the File name box takes the warning tint
//! and a hover when the name is already in the folder — and raises a notice
//! with an Open folder action.
//! Its folder row, its boxes and its write are the range dialog's too
//! (`range`).

use std::io;
use std::path::Path;

use pes_savefile::model::TeamEntry;
use studio_core::widgets::{
    CHECKBOX_SPACING, checkbox, dialog_form, modal, modal_buttons, text_box,
};
use studio_core::{ActionEffect, Notice, NoticeAction, NoticeKind};

use super::{PictureOptions, PictureTeam, formations_picture, picture_file_name};
use crate::messages::TOOL_ID;
use crate::session::journal;
use crate::view::SaveView;
use crate::view::generate::PickFolderDialog;

/// The dialog's title, the menu entry's label without its ellipsis.
const TITLE: &str = "Save a picture of the formations";

/// The Portraits box's hover.
const PORTRAITS_TIP: &str =
    "Draw the players' portraits in the picture. Off, the formation's shape is easier to see.";

/// The grain box's hover.
const FLAT_TIP: &str = "Paint the pitch in flat bands, without its grain. The picture looks \
     plainer and its file is smaller, which helps when sharing many.";

/// The folder and file name boxes' width, the draft's.
const FIELD_WIDTH: f32 = 380.0;

/// The dialog's state while it is open (`view.picture`).
pub(crate) struct PictureDialog {
    /// The team the picture is of.
    team_id: u32,
    /// The folder the picture goes to, as typed or picked.
    folder: String,
    /// The picture's file name, as filled in or typed.
    file_name: String,
    /// The Portraits box: this picture's alone, never written back to the
    /// formation bar's setting.
    portraits: bool,
    /// Whether `folder`/`file_name` names a file already in the folder,
    /// looked up when the dialog opens and whenever either changes —
    /// never per frame.
    in_folder: bool,
    /// The folder and file name `in_folder` was last checked for.
    checked: (String, String),
}

impl PictureDialog {
    /// The dialog as the Team menu opens it on `team`: the folder of the
    /// `formation_pictures_folder` setting (`folder_setting`), a relative
    /// one starting from `exe_dir`; the file name from the team's name;
    /// Portraits as the formation bar's box (`portraits`) is.
    pub(crate) fn open(
        team: &TeamEntry,
        folder_setting: &str,
        exe_dir: &Path,
        portraits: bool,
    ) -> PictureDialog {
        // An absolute setting replaces `exe_dir` in the join.
        let folder = exe_dir.join(folder_setting).display().to_string();
        let file_name = picture_file_name(team.id, &team.name);
        let in_folder = Path::new(&folder).join(&file_name).is_file();
        let checked = (folder.clone(), file_name.clone());
        PictureDialog {
            team_id: team.id,
            folder,
            file_name,
            portraits,
            in_folder,
            checked,
        }
    }
}

/// The dialog while `view.picture` holds one. Save writes the picture —
/// ahead of the write, the File name box takes the warning tint and a
/// hover when the name is already in the folder — and a written picture closes the
/// dialog, keeps its
/// folder in `view.formation_pictures_folder` and raises the success
/// notice, and a failed one keeps the dialog open behind an error
/// notice.
pub(crate) fn dialog(ui: &mut egui::Ui, view: &mut SaveView) {
    if view.session.is_none() {
        return;
    }
    let SaveView {
        picture,
        pick_folder_dialog,
        formation_pictures_flat,
        formation_pictures_settings,
        ..
    } = view;
    let Some(dialog) = picture.as_mut() else {
        return;
    };
    if dialog.checked.0 != dialog.folder || dialog.checked.1 != dialog.file_name {
        dialog.in_folder = Path::new(&dialog.folder).join(&dialog.file_name).is_file();
        dialog.checked = (dialog.folder.clone(), dialog.file_name.clone());
    }
    let mut close = false;
    let mut save = false;
    let response = modal(
        ui.ctx(),
        egui::Id::unique("save_editor_picture"),
        TITLE,
        |ui| {
            dialog_form(ui, "save_editor_picture_grid", |ui| {
                folder_row(ui, &mut dialog.folder, pick_folder_dialog);
                let label = ui.label("File name");
                let mut name_edit =
                    egui::TextEdit::singleline(&mut dialog.file_name).desired_width(FIELD_WIDTH);
                if dialog.in_folder {
                    name_edit = name_edit
                        .background_color(crate::view::info_strip::warning_tint(ui.visuals()));
                }
                let response = ui.add(text_box(name_edit)).labelled_by(label.id);
                if dialog.in_folder {
                    response.on_hover_text("Already in the folder: Save replaces it.");
                }
                ui.end_row();
            });
            picture_boxes(
                ui,
                formation_pictures_settings,
                &mut dialog.portraits,
                formation_pictures_flat,
            );
            modal_buttons(ui, |ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                if ui.button("Save").clicked() {
                    save = true;
                }
            });
        },
    );
    if !save {
        close |= response.should_close();
    }
    if save {
        let options = PictureOptions {
            portraits: dialog.portraits,
            flat: *formation_pictures_flat,
            settings: *formation_pictures_settings,
        };
        let (team_id, folder, file_name) = (
            dialog.team_id,
            dialog.folder.clone(),
            dialog.file_name.clone(),
        );
        let written = save_picture(
            ui.visuals(),
            view,
            team_id,
            options,
            &folder,
            &file_name,
            &mut None,
        );
        view.notice = Some(match &written {
            Ok(()) => Notice {
                text: format!("{file_name} written to {folder}"),
                kind: NoticeKind::Success,
                action: Some(NoticeAction {
                    label: "Open folder".to_owned(),
                    effect: ActionEffect::OpenFolder(folder.into()),
                }),
            },
            Err(error) => Notice {
                text: format!("Could not write {file_name}: {error}"),
                kind: NoticeKind::Error,
                action: None,
            },
        });
        close |= written.is_ok();
    }
    if close {
        view.picture = None;
    }
}

/// The grid row `Folder`, which both picture dialogs hold: `folder`'s box
/// and Browse…, whose pick replaces it.
pub(super) fn folder_row(
    ui: &mut egui::Ui,
    folder: &mut String,
    pick_folder_dialog: &mut PickFolderDialog,
) {
    let label = ui.label("Folder");
    ui.horizontal(|ui| {
        ui.add(text_box(
            egui::TextEdit::singleline(folder).desired_width(FIELD_WIDTH),
        ))
        .labelled_by(label.id);
        if ui.button("Browse\u{2026}").clicked()
            && let Some(picked) = pick_folder_dialog()
        {
            *folder = picked.display().to_string();
        }
    });
    ui.end_row();
}

/// The three boxes under both picture dialogs' grids, one under the other
/// and `CHECKBOX_SPACING` apart: the settings box, Portraits and the grain
/// box.
pub(super) fn picture_boxes(
    ui: &mut egui::Ui,
    settings: &mut bool,
    portraits: &mut bool,
    flat: &mut bool,
) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CHECKBOX_SPACING;
        checkbox(ui, settings, "With each preset's settings beside its row");
        checkbox(ui, portraits, "Portraits").on_hover_text(PORTRAITS_TIP);
        checkbox(ui, flat, "Without the pitch's grain (smaller file)").on_hover_text(FLAT_TIP);
    });
}

/// Writes team `team_id`'s picture as `file_name` in `folder`
/// (`write_picture`), for either picture dialog, `placeholder` their
/// shared read of the install's `player-dummy.png` (`&mut None` for the
/// single-picture dialog's one write): on success the folder is
/// kept as the `formation_pictures_folder` setting, the journal gets a
/// `wrote` step and the PNG is kept as an output, as every file the member
/// saves is; a failure is a `could not write` step.
pub(super) fn save_picture(
    visuals: &egui::Visuals,
    view: &mut SaveView,
    team_id: u32,
    options: PictureOptions,
    folder: &str,
    file_name: &str,
    placeholder: &mut Option<Option<egui::ColorImage>>,
) -> io::Result<()> {
    let session = view.session.as_ref().expect("the dialog's save");
    let file = session.file();
    let team = PictureTeam {
        file,
        team: file.team(team_id).expect("the dialog's team"),
        rules: view.rules.as_ref().map(|active| active.rules.as_ref()),
        pes_folder: view.pes_folder.as_deref(),
    };
    let path = Path::new(folder).join(file_name);
    match write_picture(
        &team,
        visuals,
        options,
        Path::new(folder),
        file_name,
        placeholder,
    ) {
        Ok(png) => {
            let recorder = session.recorder();
            recorder.step(TOOL_ID, format!("wrote {}", path.display()));
            recorder.keep_output(TOOL_ID, &path, png.into());
            view.formation_pictures_folder = folder.to_owned();
            Ok(())
        }
        Err(error) => {
            journal::write_failed(&path, session.recorder(), &error);
            Err(error)
        }
    }
}

/// `team`'s picture painted in `visuals` and written as a PNG named
/// `file_name` in `folder`, the folder created when missing; returns the
/// PNG's bytes. `placeholder` is the picture dialogs' shared read of the
/// install's `player-dummy.png` (`save_picture`). The PNG is written to a
/// temporary file beside it, then renamed onto its name, so a failed
/// write leaves the picture that was there before whole.
fn write_picture(
    team: &PictureTeam<'_>,
    visuals: &egui::Visuals,
    options: PictureOptions,
    folder: &Path,
    file_name: &str,
    placeholder: &mut Option<Option<egui::ColorImage>>,
) -> io::Result<Vec<u8>> {
    std::fs::create_dir_all(folder)?;
    let image = formations_picture(team, visuals, options, placeholder);
    let mut png = io::Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    studio_core::files::replace_file(&folder.join(file_name), |temporary| {
        std::fs::write(temporary, png.get_ref())
    })?;
    Ok(png.into_inner())
}
