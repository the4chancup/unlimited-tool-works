//! The Squad table's column headings: their cells, their instant tooltips
//! and the click that sorts the table.

use super::grid::CELL_PAD;
use super::sort::{Sort, SortBy};

/// An upward heading's text's bottom over the row's bottom (the draft's
/// `.sqheads th` 4px bottom padding plus the line box's 4px under it,
/// and the 10 points every heading keeps for the sort's triangle, so a
/// click moves nothing).
pub(super) const HEADING_UP_PAD: f32 = 18.0;
/// An across heading's text's bottom over the row's bottom: the same
/// 10 points of room for the triangle.
pub(super) const HEADING_ACROSS_PAD: f32 = 15.0;

/// A column heading's cell (the draft's `.sqheads th`): one click
/// response over the whole cell carrying the heading's Label node —
/// its value `text`, its bounds the cell — its text in the strong
/// colour while hovered, with `tooltip` shown. `up` paints the text
/// reading upwards, the draft's `.rot`, so the column is only as wide
/// as its values: the turn is -90° about the galley's top-left `pos`,
/// mapping the galley's x onto -y, so the text starts
/// `HEADING_UP_PAD` over the cell's bottom and its line height is
/// centred across the cell. Across, `centred` centres the text on the
/// cell or leaves it `CELL_PAD` from the cell's left edge (`Name`),
/// its bottom `HEADING_ACROSS_PAD` over the cell's bottom.
pub(super) fn heading(
    ui: &egui::Ui,
    id: egui::Id,
    cell: egui::Rect,
    text: &str,
    up: bool,
    centred: bool,
    tooltip: Option<&str>,
) -> egui::Response {
    let response = ui.interact(cell, id, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    // Shown while hovered, not through `on_hover_text`: a member scanning
    // for a column cannot wait for egui's tooltip delay (the draft's
    // `quickTip`), and egui reads that delay from the context's style,
    // which no ui can change for its own widgets alone. `for_widget` is
    // `on_hover_text`'s own tooltip without that check;
    // `show_tooltip_text` would open a bare popup, not a tooltip.
    if let Some(tooltip) = tooltip
        && response.hovered()
    {
        egui::containers::Tooltip::for_widget(&response).show(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(tooltip);
        });
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = if response.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let mesh = galley.mesh_bounds;
    let pos = if up {
        // The visual rect spans `pos.x + mesh.y` across and
        // `pos.y - mesh.x` up: centre the first and start the second
        // `HEADING_UP_PAD` over the bottom.
        egui::pos2(
            cell.center().x - (mesh.min.y + mesh.max.y) / 2.0,
            cell.max.y - HEADING_UP_PAD + mesh.min.x,
        )
    } else {
        egui::pos2(
            if centred {
                cell.center().x - (mesh.min.x + mesh.max.x) / 2.0
            } else {
                // The galley's box, not its glyphs, starts at the
                // padding so the heading lines up with the names
                // below it.
                cell.min.x + CELL_PAD - galley.rect.min.x
            },
            cell.max.y - HEADING_ACROSS_PAD - mesh.max.y,
        )
    };
    let angle = if up {
        -std::f32::consts::FRAC_PI_2
    } else {
        0.0
    };
    ui.painter()
        .add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
    response
}

/// Which way a heading's text reads: upwards for a narrow column, or
/// across its cell centred on it or at its left padding.
#[derive(Clone, Copy)]
pub(super) enum HeadingDir {
    Up,
    Centred,
    Left,
}

impl HeadingDir {
    /// `heading`'s `up` and `centred` pair.
    fn pair(self) -> (bool, bool) {
        match self {
            Self::Up => (true, false),
            Self::Centred => (false, true),
            Self::Left => (false, false),
        }
    }
}

/// A sortable column heading's cell: `heading` with the sorted column's
/// heading-cell fill under it, a pointing hand and the sort's triangle
/// — 8 wide and 5 high, centred across the cell, its centre 9 over the
/// cell's bottom, down for greatest first and up for smallest — and a
/// click that cycles greatest first, smallest first, the roster's
/// order. `name` is the column's full name, its tooltip.
pub(super) fn sortable_heading(
    ui: &egui::Ui,
    id: egui::Id,
    cell: egui::Rect,
    (text, name): (&str, &str),
    dir: HeadingDir,
    by: SortBy,
    sort: &mut Option<Sort>,
) {
    let direction = sort
        .as_ref()
        .filter(|sort| sort.by == by)
        .map(|sort| sort.greatest_first);
    if direction.is_some() {
        let visuals = ui.visuals();
        ui.painter().rect_filled(
            cell,
            0.0,
            visuals
                .panel_fill
                .lerp_to_gamma(visuals.widgets.inactive.bg_fill, 1.0 / 3.0),
        );
    }
    let (up, centred) = dir.pair();
    let response = heading(ui, id, cell, text, up, centred, Some(name))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(greatest_first) = direction {
        let color = if response.hovered() {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let rect = egui::Rect::from_center_size(
            egui::pos2(cell.center().x, cell.max.y - 9.0),
            egui::vec2(8.0, 5.0),
        );
        let rotation = if greatest_first {
            0.0
        } else {
            std::f32::consts::TAU / 2.0
        };
        ui.painter()
            .add(egui::Shape::rotated_triangle(rect, rotation, color));
    }
    if response.clicked() {
        // Greatest first, smallest first, then the roster's order.
        *sort = match direction {
            Some(false) => None,
            first => Some(Sort {
                by,
                greatest_first: first.is_none(),
            }),
        };
    }
}
