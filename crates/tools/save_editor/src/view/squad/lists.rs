//! The Squad table's pick lists, Pos's and Playing style's (the draft's `squadPick`).

/// Draws the list `id` at `cell` while egui holds it open: a row per text of `texts`, the
/// player's own, `marked`, marked. The keyboard is on that row, or on the first. Returns the
/// text picked.
pub(super) fn show(
    ui: &egui::Ui,
    id: egui::Id,
    cell: egui::Rect,
    texts: &[String],
    mut marked: Option<usize>,
) -> Option<String> {
    let rows = egui::Popup::new(id, ui.ctx().clone(), cell, ui.layer_id())
        .open_memory(None)
        .width(cell.width())
        .show(|ui| {
            egui::ScrollArea::vertical()
                .max_height(ui.spacing().combo_height)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    let start = marked.unwrap_or(0);
                    // egui's own move of the keyboard is called off, since it could leave the
                    // list for a control behind it. This comes before the rows, because Tab
                    // moves the keyboard while the row that holds it is drawn.
                    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                    let mut row = |(at, text): (usize, &String)| {
                        studio_core::widgets::combo_item(ui, &mut marked, Some(at), text)
                    };
                    let rows: Vec<_> = texts.iter().enumerate().map(&mut row).collect();
                    hold_keyboard(ui, &rows, start);
                    rows
                })
                .inner
        })?
        .inner;
    let picked = rows.iter().position(egui::Response::clicked)?;
    egui::Popup::close_id(ui.ctx(), id);
    Some(texts[picked].clone())
}

/// Keeps the keyboard on one of the list's `rows`, `start` at first, Up and Down moving it by
/// one.
fn hold_keyboard(ui: &egui::Ui, rows: &[egui::Response], start: usize) {
    let at = match rows.iter().position(egui::Response::has_focus) {
        None => start,
        Some(at) if ui.input(|input| input.key_pressed(egui::Key::ArrowDown)) => at + 1,
        Some(at) if ui.input(|input| input.key_pressed(egui::Key::ArrowUp)) => at.saturating_sub(1),
        Some(_) => return,
    };
    if let Some(row) = rows.get(at) {
        row.request_focus();
        row.scroll_to_me(None);
    }
}
