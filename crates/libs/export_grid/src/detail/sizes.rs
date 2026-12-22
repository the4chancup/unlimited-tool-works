//! The window's sizes in the Sizes colouring (the draft's `sizesBlock`): the cell's totals, the
//! shared folders they take in, and what weighs most in it.

use egui::{Align, Label, Layout, RichText, TextStyle, Ui, vec2};

use crate::cells::{Cell, NamedSize, SizeKind, megabytes};

/// The room above the block. The findings under it start with as much of their own.
const BLOCK_GAP: f32 = 6.0;
/// The room above the heading of the largest files.
const HEADING_GAP: f32 = 4.0;

/// `cell`'s sizes, or a line saying it is not measured yet.
pub(super) fn block(ui: &mut Ui, cell: &Cell) {
    ui.add_space(BLOCK_GAP);
    let Some(size) = cell.size else {
        ui.label(RichText::new("Not measured yet").weak());
        return;
    };
    let detail = &cell.size_detail;
    ui.label(format!("On disk: {}", megabytes(size.disk)));
    let vram = match (size.vram, detail.assumed_dxt5) {
        (None, _) => "not measured".to_owned(),
        (Some(bytes), 0) => megabytes(bytes),
        (Some(bytes), 1) => format!(
            "{} (a texture counted as DXT5 until a compile)",
            megabytes(bytes)
        ),
        (Some(bytes), count) => {
            format!(
                "{} ({count} textures counted as DXT5 until a compile)",
                megabytes(bytes)
            )
        }
    };
    ui.label(format!("In VRAM: {vram}"));
    for folder in &detail.shared {
        let text = format!(
            "Includes {}, {}, a shared folder he links to",
            folder.name,
            megabytes(folder.disk)
        );
        ui.label(RichText::new(text).weak());
    }
    if detail.largest.is_empty() {
        return;
    }
    ui.add_space(HEADING_GAP);
    let heading = match size.kind {
        SizeKind::Export => "Largest players, on disk",
        SizeKind::Player | SizeKind::Portraits | SizeKind::Kit => "Largest files, on disk",
    };
    ui.label(RichText::new(heading).weak());
    for file in &detail.largest {
        named_size(ui, file);
    }
}

/// `file` on a line of its own: its size at the window's right edge, and its name in the room
/// left of it, cut with an ellipsis when it is longer.
fn named_size(ui: &mut Ui, file: &NamedSize) {
    let line = vec2(ui.available_width(), ui.text_style_height(&TextStyle::Body));
    // The size is laid first, so a long name cannot take its room.
    ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
        ui.label(megabytes(file.disk));
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(Label::new(RichText::new(&file.name).monospace()).truncate());
        });
    });
}
