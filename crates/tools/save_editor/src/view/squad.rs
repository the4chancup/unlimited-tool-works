//! The Squad screen (the draft's `squadView`): the whole team in one
//! table, one player per row, so a member sees and edits the team at a
//! glance. Its head holds the Team selector at the player list's place
//! and the title's row as the other screens draw it; under it, the
//! roster's players in order, each row its place and its name.

use team_widgets::names::{append_name, plain_format};

use crate::session::cup::cup_teams;
use crate::session::selection::{self, TeamCategory, TeamChoice};
use crate::view::{
    LIST_RIGHT_MARGIN, LIST_TOP_MARGIN, LIST_WIDTH, PANE_BAR_MARGIN, SaveView, TITLE_MARGIN,
    info_strip, player_list, selected_team_id,
};

/// The Squad screen's draw: the head's Team selector (`team_picker`
/// without `All teams`, since the table shows one team) at the player
/// list's place and width, then the title's row where it stands on the
/// other screens — the toggle, `<id> <name>` of the team and the
/// separator under — and the team's filled roster slots in order under
/// it, one row each: the place in the weak colour, then the name with
/// its colour codes drawn.
pub(super) fn show(ui: &mut egui::Ui, view: &mut SaveView) {
    let top = ui.cursor().min;
    // The selector stands where the list's own combo stands: at the
    // pane's left edge `LIST_TOP_MARGIN` down, inside the list pane's
    // span (`LIST_WIDTH` and its right margin), which the title follows.
    let strip = egui::style::ScrollStyle::solid().allocated_width();
    let selector_rect = egui::Rect::from_min_max(
        top + egui::vec2(0.0, f32::from(LIST_TOP_MARGIN)),
        egui::pos2(
            top.x + LIST_WIDTH + f32::from(LIST_RIGHT_MARGIN),
            ui.max_rect().max.y,
        ),
    );
    let mut selector_ui = ui.new_child(egui::UiBuilder::new().max_rect(selector_rect));
    player_list::team_picker(&mut selector_ui, view, LIST_WIDTH - strip, false);
    let selector_bottom = selector_ui.min_rect().max.y;
    // The team the table shows (the draft's `selTeam`): the picked team,
    // or — `All` left standing, as the empty-category fallback leaves it
    // — the selected row's, else the save's first cup team.
    let team_id = match view.team {
        TeamChoice::Team(id) => Some(id),
        TeamChoice::All => selected_team_id(view).or_else(|| {
            view.session
                .as_ref()
                .and_then(|session| cup_teams(session.file()).next().map(|team| team.id))
        }),
    };
    // No team to name (a save with no cup team): the selector alone.
    let Some(team_id) = team_id else {
        return;
    };
    let Some(name) = view
        .session
        .as_ref()
        .and_then(|session| session.file().team(team_id))
        .map(|team| team.name.clone())
    else {
        return;
    };
    // The title's row where the detail pane's own stands: `TITLE_MARGIN`
    // under the panes' top, from the selector column's right edge to the
    // pane's content edge (its scroll bar's strip off).
    let right = ui.max_rect().max.x
        + f32::from(egui::Frame::central_panel(ui.style()).inner_margin.right)
        - PANE_BAR_MARGIN
        - strip;
    let mut title_ui = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(
        egui::pos2(selector_rect.max.x, top.y + f32::from(TITLE_MARGIN)),
        egui::pos2(right, ui.max_rect().max.y),
    )));
    info_strip::view_title(&mut title_ui, view, team_id, &name);
    // The head is as tall as its taller column: the table starts under it.
    ui.advance_cursor_after_rect(egui::Rect::from_min_max(
        top,
        egui::pos2(
            ui.max_rect().max.x,
            selector_bottom.max(title_ui.min_rect().max.y),
        ),
    ));
    // The roster's filled slots in order, one row each (the draft's
    // `fz0` number cell and `squadNameCell`): the place in the weak
    // colour, then the name's colour codes drawn as the list draws them.
    let Some(session) = view.session.as_ref() else {
        return;
    };
    let rows = selection::rows(
        session.file(),
        &TeamChoice::Team(team_id),
        "",
        TeamCategory::All,
    );
    let font = egui::TextStyle::Body.resolve(ui.style());
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for row in &rows {
                ui.horizontal(|ui| {
                    ui.weak(player_list::roster_place(row.slot));
                    let mut name = egui::text::LayoutJob::default();
                    match session.file().player(row.player_id) {
                        Some(player) => append_name(&mut name, &player.name, &font),
                        None => name.append("?", 0.0, plain_format(font.clone())),
                    }
                    ui.label(name);
                });
            }
        });
}
