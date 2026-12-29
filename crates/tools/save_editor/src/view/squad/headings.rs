//! The Squad table's column headings: their cells, their instant tooltips
//! and the click that sorts the table.

use crate::view::info_strip;

use super::bands::{Bands, Frozen};
use super::columns::{self, Group};
use super::grid::{CELL_PAD, GROUP_HEIGHT, Placed};
use super::sort::{Sort, SortBy};

/// An upward heading's text's bottom over the row's bottom (the draft's
/// `.sqheads th` 4px bottom padding plus the line box's 4px under it,
/// and the 10 points every heading keeps for the sort's triangle, so a
/// click moves nothing).
pub(super) const HEADING_UP_PAD: f32 = 18.0;
/// An across heading's text's bottom over the row's bottom: the same
/// 10 points of room for the triangle.
const HEADING_ACROSS_PAD: f32 = 15.0;

/// A column heading's cell (the draft's `.sqheads th`): one response over
/// the whole cell carrying the heading's Label node — its value `text`,
/// its bounds the cell. `sorts` is the full name of the column a click
/// sorts by, `None` for a heading that sorts nothing. Under the pointer
/// the first kind takes the strong colour and shows the name as its
/// tooltip, and the second stays as it is. Both take clicks and drags,
/// which would otherwise select the text of a cell scrolled under them.
/// `up` paints the text reading upwards, the draft's `.rot`, so a long
/// heading does not widen its column: the turn is -90° about the
/// galley's top-left `pos`, mapping the galley's x onto -y, so the text
/// starts `HEADING_UP_PAD` over the cell's bottom and its line height is
/// centred across the cell. Across, `centred` centres the text on the
/// cell or leaves it `CELL_PAD` from the cell's left edge (`Name`),
/// its bottom `HEADING_ACROSS_PAD` over the cell's bottom.
fn heading(
    ui: &egui::Ui,
    id: egui::Id,
    cell: egui::Rect,
    text: &str,
    up: bool,
    centred: bool,
    sorts: Option<&str>,
) -> egui::Response {
    let response = ui.interact(cell, id, egui::Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    // Shown while hovered, not through `on_hover_text`: a member scanning
    // for a column cannot wait for egui's tooltip delay (the draft's
    // `quickTip`), and egui reads that delay from the context's style,
    // which no ui can change for its own widgets alone. `for_widget` is
    // `on_hover_text`'s own tooltip without that check;
    // `show_tooltip_text` would open a bare popup, not a tooltip.
    let hovered = sorts.filter(|_| response.hovered());
    if let Some(tooltip) = hovered {
        let mut tip = egui::containers::Tooltip::for_widget(&response);
        // The `Cards held` heading alone reads across from the left of a wide
        // cell. Under a narrow one the tooltip covers no other heading.
        if !up && !centred {
            tip = tip.at_pointer().gap(12.0);
        }
        tip.show(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(tooltip);
        });
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = if hovered.is_some() {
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
enum HeadingDir {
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
fn sortable_heading(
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

/// The corner headings (the draft's `.sqheads` `fz` ths): `#` and `Pos`
/// centred in their cells, `Name` at its padding.
pub(super) fn corner_headings(ui: &egui::Ui, bands: &Bands, sort: &mut Option<Sort>) {
    let row = bands.head_row();
    heading(
        ui,
        ui.scope_id().with(("squad frozen heading", 0)),
        bands.frozen(Frozen::Number, row),
        "#",
        false,
        true,
        None,
    );
    heading(
        ui,
        ui.scope_id().with(("squad frozen heading", 1)),
        bands.frozen(Frozen::Name, row),
        info_strip::NAME_LABEL,
        false,
        false,
        None,
    );
    sortable_heading(
        ui,
        ui.scope_id().with(("squad frozen heading", 2)),
        bands.frozen(Frozen::Pos, row),
        ("Pos", "Registered position"),
        HeadingDir::Centred,
        SortBy::Position,
        sort,
    );
}

/// The scrollable columns' headings and the group row's labels, in a
/// child clipped to right of the frozen columns. `runs` is
/// [`group_runs`](super::grid::group_runs)' answer for `placed`.
pub(super) fn column_headings(
    ui: &mut egui::Ui,
    bands: &Bands,
    placed: &[Placed],
    runs: &[(usize, usize)],
    sort: &mut Option<Sort>,
) {
    let inner = bands.inner;
    let head_band = bands.head_band();
    let head_row = bands.head_row();
    let frozen_right = bands.frozen_right();
    let mut head_ui = ui.new_child(egui::UiBuilder::new().max_rect(head_band));
    head_ui.shrink_clip_rect(head_band.with_min_x(frozen_right));
    let body = egui::TextStyle::Body.resolve(ui.style());
    for &(first, last) in runs {
        let left = bands.x(placed[first].x);
        let right = bands.x(placed[last].x + placed[last].w);
        let title = placed[first].column.group.title();
        let title_w = ui
            .painter()
            .layout_no_wrap(title.to_owned(), body.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x;
        // The name sticks beside the frozen columns while its group is
        // partly in view (the draft's `.gname`), and cannot leave its
        // columns' span.
        let x = (left + CELL_PAD)
            .max(frozen_right + CELL_PAD)
            .min(right - CELL_PAD - title_w);
        if x + title_w > frozen_right && x < inner.max.x {
            let rect = egui::Rect::from_min_size(
                egui::pos2(x, inner.min.y),
                egui::vec2(title_w, GROUP_HEIGHT),
            );
            // An id of the group's own: counted from the first group drawn, it
            // would change on a scroll (the cells' ids in `grid.rs` say the cost).
            let name_id = head_ui
                .scope_id()
                .with(("squad group name", placed[first].column.group.key()));
            let name_scope = egui::UiBuilder::new().scope_id(name_id).max_rect(rect);
            head_ui.new_child(name_scope).put(
                rect,
                egui::Label::new(
                    egui::RichText::new(title).color(ui.visuals().strong_text_color()),
                )
                .wrap_mode(egui::TextWrapMode::Extend),
            );
        }
        if matches!(placed[first].column.group, Group::Held) {
            // The cards-held run's one heading, `Cards held`, across the
            // run's part in view — its text at the left, beside the
            // frozen columns while the run is partly scrolled, its
            // triangle centred over that part.
            let vis_left = left.max(frozen_right);
            let vis_right = right.min(inner.max.x);
            if vis_right > vis_left {
                sortable_heading(
                    &head_ui,
                    head_ui.scope_id().with(("squad held heading", first)),
                    egui::Rect::from_x_y_ranges(vis_left..=vis_right, head_row),
                    (columns::HELD_HEADING, columns::HELD_HEADING),
                    HeadingDir::Left,
                    SortBy::Held,
                    sort,
                );
            }
            continue;
        }
        for (at, placed) in placed[first..=last].iter().enumerate() {
            if !placed.in_view(bands.offset.x, inner.width()) {
                continue;
            }
            let x = bands.x(placed.x);
            // A position's heading is its code, read across; every other
            // column's reads upwards (the draft's `.rot`).
            sortable_heading(
                &head_ui,
                head_ui
                    .scope_id()
                    .with(("squad column heading", first + at)),
                egui::Rect::from_x_y_ranges(x..=x + placed.w, head_row),
                (&placed.column.heading, &placed.column.name),
                if placed.column.reads_up() {
                    HeadingDir::Up
                } else {
                    HeadingDir::Centred
                },
                placed.column.sort_by(),
                sort,
            );
        }
    }
}
