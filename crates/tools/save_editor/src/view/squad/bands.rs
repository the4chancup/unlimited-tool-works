//! Where the Squad table's parts stand on the screen, and what is painted
//! over the scrolled cells at those places: the heading and frozen bands,
//! the frozen cells' selection and the lines.

use std::ops::Range;

use egui::Rangef;
use studio_core::theme::palette;

use super::grid::{FROZEN, FROZEN_WIDTHS, GROUP_HEIGHT, Placed, ROW_HEIGHT, paint_selection};
use super::keys::Picked;

/// A frozen column.
#[derive(Clone, Copy)]
pub(super) enum Frozen {
    /// The place in the roster, `#`.
    Number,
    /// The player's name.
    Name,
    /// The registered position.
    Pos,
}

/// Where the table's parts stand on the screen, at the offset the scroll
/// area drew its cells at. Those cells do not go through it: they are placed
/// inside that area, from its content's own top left.
pub(super) struct Bands {
    /// The part of the screen the table shows in: its frame less the scroll
    /// bars.
    pub(super) inner: egui::Rect,
    /// How far the content is scrolled under `inner`.
    pub(super) offset: egui::Vec2,
    /// The two heading rows' height.
    pub(super) heading_height: f32,
    /// The whole table's size, the frozen columns' span and the heading
    /// rows' included.
    content: egui::Vec2,
}

impl Bands {
    /// The places once the scroll area has drawn: `inner` is its view,
    /// `content_min` where it put its content's top left and `content` that
    /// content's size. The offset comes from the two corners, not from the
    /// area's own: egui moves the content by whole pixels, so bands drawn at
    /// an offset with a fraction would shift against the cells while the
    /// table scrolls.
    pub(super) fn new(
        inner: egui::Rect,
        content_min: egui::Pos2,
        heading_height: f32,
        content: egui::Vec2,
    ) -> Self {
        Self {
            inner,
            offset: inner.min - content_min,
            heading_height,
            content,
        }
    }

    /// The two heading rows, the corner over the frozen columns included.
    pub(super) fn head_band(&self) -> egui::Rect {
        self.inner
            .with_max_y(self.inner.min.y + self.heading_height)
    }

    /// The column headings' row, under the groups', from top to bottom.
    pub(super) fn head_row(&self) -> Rangef {
        Rangef::new(self.inner.min.y + GROUP_HEIGHT, self.head_band().max.y)
    }

    /// The frozen columns under the headings, down to the frame's bottom.
    pub(super) fn frozen_band(&self) -> egui::Rect {
        egui::Rect::from_min_max(
            egui::pos2(self.inner.min.x, self.head_band().max.y),
            egui::pos2(self.frozen_right(), self.inner.max.y),
        )
    }

    /// The frozen columns' right edge.
    pub(super) fn frozen_right(&self) -> f32 {
        self.inner.min.x + FROZEN
    }

    /// The last column's right edge, where the table ends when the frame is
    /// wider.
    pub(super) fn columns_right(&self) -> f32 {
        self.x(self.content.x).min(self.inner.max.x)
    }

    /// The last row's bottom, or the frame's when the rows go on below it.
    pub(super) fn rows_bottom(&self) -> f32 {
        (self.inner.min.y + self.content.y - self.offset.y).min(self.inner.max.y)
    }

    /// The screen's x of `x` in content coordinates.
    pub(super) fn x(&self, x: f32) -> f32 {
        self.inner.min.x + x - self.offset.x
    }

    /// The top of the row `index` of the table's order, under the headings
    /// when it is scrolled there.
    fn row_top(&self, index: usize) -> f32 {
        self.inner.min.y + self.heading_height + index as f32 * ROW_HEIGHT - self.offset.y
    }

    /// The row `index`, from top to bottom.
    pub(super) fn row(&self, index: usize) -> Rangef {
        let top = self.row_top(index);
        Rangef::new(top, top + ROW_HEIGHT)
    }

    /// The part in view of the row `index`'s frozen cells; not positive when
    /// none is.
    pub(super) fn frozen_row(&self, index: usize) -> egui::Rect {
        let band = self.frozen_band();
        egui::Rect::from_x_y_ranges(band.x_range(), self.row(index)).intersect(band)
    }

    /// The frozen `column` between two heights.
    pub(super) fn frozen(&self, column: Frozen, y: Rangef) -> egui::Rect {
        let [number, name, pos] = FROZEN_WIDTHS;
        let (x, width) = match column {
            Frozen::Number => (0.0, number),
            Frozen::Name => (number, name),
            Frozen::Pos => (FROZEN - pos, pos),
        };
        let left = self.inner.min.x + x;
        egui::Rect::from_x_y_ranges(left..=left + width, y)
    }

    /// The content point under the screen's `pos`.
    pub(super) fn content_point(&self, pos: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            pos.x - self.inner.min.x + self.offset.x,
            pos.y - self.inner.min.y + self.offset.y,
        )
    }
}

/// The sorted column's fill, halfway from `extreme` to `faint`: the draft's
/// `#161616`.
pub(super) fn sort_tint(visuals: &egui::Visuals) -> egui::Color32 {
    visuals
        .extreme_bg_color
        .lerp_to_gamma(palette(visuals).faint_fill, 0.5)
}

/// The bands over the scrolled cells (the draft's sticky cells' own
/// backgrounds): the heading rows' panel fill, the frozen columns' cell
/// fill — the corner is part of the heading band's.
pub(super) fn paint_bands(ui: &egui::Ui, bands: &Bands) {
    ui.painter().rect_filled(
        bands.head_band().with_max_x(bands.columns_right()),
        0.0,
        ui.visuals().panel_fill,
    );
    ui.painter()
        .rect_filled(bands.frozen_band(), 0.0, ui.visuals().extreme_bg_color);
}

/// Pos's body tint when it is the sorted column, under its cells' own
/// fills and the selection's wash as the scrollable tint is.
pub(super) fn paint_pos_tint(ui: &egui::Ui, bands: &Bands) {
    let rows = Rangef::new(bands.head_band().max.y, bands.rows_bottom());
    ui.painter().rect_filled(
        bands.frozen(Frozen::Pos, rows),
        0.0,
        sort_tint(ui.visuals()),
    );
}

/// The frozen cells' selection paint: a group row's # and Name filled, the
/// Pos cell washed or edged when column 0 is its selected or active one.
/// Painted under the grid lines and the frozen text, and cut at the frozen
/// band: a border of the cell's own part in view would run along the cut.
pub(super) fn paint_frozen_selection(
    ui: &mut egui::Ui,
    bands: &Bands,
    shown_rows: Range<usize>,
    picked: &Picked,
) {
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(bands.frozen_band()));
    ui.shrink_clip_rect(bands.frozen_band());
    for index in shown_rows {
        if !bands.frozen_row(index).is_positive() {
            continue;
        }
        let row = bands.row(index);
        let row_picked = picked
            .rows
            .as_ref()
            .is_some_and(|rows| rows.contains(&index));
        if row_picked {
            let fill = ui.visuals().selection.bg_fill;
            for column in [Frozen::Number, Frozen::Name] {
                ui.painter()
                    .rect_filled(bands.frozen(column, row), 0.0, fill);
            }
        }
        paint_selection(
            &ui,
            bands.frozen(Frozen::Pos, row),
            picked.cells.contains(&(index, 0)),
            picked.active == Some((index, 0)),
        );
    }
}

/// The lines: every cell's bottom edge in the rows' `faint` (the draft's
/// `border-bottom`), a group's first column's left edge and the frozen
/// columns' right edge in the frame's `stroke`. They are cell borders in
/// the draft: they end at the last row's bottom, not the frame's, when the
/// rows end above it, and none stands past the table's right end. `runs`
/// is [`group_runs`](super::grid::group_runs)' answer.
pub(super) fn paint_lines(
    ui: &egui::Ui,
    bands: &Bands,
    shown_rows: Range<usize>,
    placed: &[Placed],
    runs: &[(usize, usize)],
) {
    let visuals = ui.visuals();
    let faint = egui::Stroke::new(1.0, palette(visuals).faint_fill);
    let edge = visuals.widgets.noninteractive.bg_stroke;
    let inner = bands.inner;
    let across = inner.min.x..=bands.columns_right();
    let rows_bottom = bands.rows_bottom();
    let head_row = bands.head_row();
    ui.painter().hline(across.clone(), head_row.min, faint);
    ui.painter().hline(across.clone(), head_row.max, faint);
    for index in shown_rows {
        let y = bands.row_top(index + 1);
        if y > head_row.max && y <= inner.max.y {
            ui.painter().hline(across.clone(), y, faint);
        }
    }
    for &(first, _) in runs {
        let x = bands.x(placed[first].x);
        if (bands.frozen_right()..bands.columns_right()).contains(&x) {
            ui.painter().vline(x, inner.min.y..=rows_bottom, edge);
        }
    }
    // The frozen columns' right edge, from the column headings' row
    // down: the group row's corner cell carries none.
    ui.painter()
        .vline(bands.frozen_right(), head_row.min..=rows_bottom, edge);
}

#[cfg(test)]
mod tests {
    use egui::{Rangef, Rect, pos2, vec2};

    use super::*;

    /// A table shown from (100, 50) to (500, 250), under headings 60.5 high,
    /// its content `size` large and scrolled 37.5 right and 26.25 down.
    fn scrolled(size: egui::Vec2) -> Bands {
        let inner = Rect::from_min_max(pos2(100.0, 50.0), pos2(500.0, 250.0));
        Bands::new(inner, pos2(62.5, 23.75), 60.5, size)
    }

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    #[test]
    fn the_bands_and_the_frozen_columns_stay_where_the_view_is() {
        let bands = scrolled(vec2(900.0, 1000.0));
        assert_eq!(bands.offset, vec2(37.5, 26.25));
        assert_eq!(bands.head_band(), rect(100.0, 50.0, 500.0, 110.5));
        assert_eq!(bands.head_row(), Rangef::new(68.0, 110.5));
        assert_eq!(bands.frozen_right(), 332.0);
        assert_eq!(bands.frozen_band(), rect(100.0, 110.5, 332.0, 250.0));
        let y = Rangef::new(144.25, 151.0);
        for (column, x0, x1) in [
            (Frozen::Number, 100.0, 130.0),
            (Frozen::Name, 130.0, 288.0),
            (Frozen::Pos, 288.0, 332.0),
        ] {
            assert_eq!(bands.frozen(column, y), rect(x0, 144.25, x1, 151.0));
        }
    }

    #[test]
    fn the_rows_and_the_columns_scroll_under_them() {
        let bands = scrolled(vec2(900.0, 1000.0));
        assert_eq!(bands.x(250.0), 312.5);
        assert_eq!(bands.row_top(0), 84.25);
        assert_eq!(bands.row(3), Rangef::new(144.25, 164.25));
        assert_eq!(
            bands.content_point(pos2(300.0, 200.0)),
            pos2(237.5, 176.25),
            "the content point under a point of the screen"
        );
        // The first row is under the headings, the second partly, and the
        // ninth is cut by the view's bottom, past which the tenth stands.
        assert!(!bands.frozen_row(0).is_positive());
        assert_eq!(bands.frozen_row(1), rect(100.0, 110.5, 332.0, 124.25));
        assert_eq!(bands.frozen_row(3), rect(100.0, 144.25, 332.0, 164.25));
        assert_eq!(bands.frozen_row(8), rect(100.0, 244.25, 332.0, 250.0));
        assert!(!bands.frozen_row(9).is_positive());
    }

    #[test]
    fn the_table_ends_at_its_last_column_and_row_or_at_the_view() {
        for (size, right, bottom) in [
            (vec2(900.0, 1000.0), 500.0, 250.0),
            (vec2(300.0, 200.0), 362.5, 223.75),
            (vec2(300.0, 1000.0), 362.5, 250.0),
            (vec2(900.0, 200.0), 500.0, 223.75),
        ] {
            let bands = scrolled(size);
            assert_eq!(bands.columns_right(), right, "{size:?}");
            assert_eq!(bands.rows_bottom(), bottom, "{size:?}");
        }
    }
}
