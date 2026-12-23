//! The legend bar above the grid (the draft's `.tc-legend-bar`): what each cell colour means,
//! folding to its title.

use egui::{Rect, RichText, Sense, TextStyle, pos2, vec2};

use studio_core::theme::palette;

use crate::cells::{CellState, Outline, SizeKind, look, paint, size_thresholds};

/// One state the legend names: a swatch in its colours, then its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegendEntry {
    /// The swatch's state.
    pub state: CellState,
    /// The swatch's ring.
    pub outline: Option<Outline>,
    /// The state's name; a `\n` breaks it in two lines.
    pub name: &'static str,
}

/// What the legend shows beside its title.
#[derive(Debug, Clone, Copy)]
pub enum LegendContent<'a> {
    /// The states' columns, `columns` of entries each.
    States(&'a [&'a [LegendEntry]]),
    /// The Sizes colouring's thresholds, one column per kind and a swatch for a
    /// cell not measured yet.
    Sizes,
}

/// A swatch's side.
const SWATCH: f32 = 14.0;
/// The space between a swatch and its name.
const SWATCH_GAP: f32 = 4.0;
/// The space between the legend's two rows, and between its columns.
const ROW_GAP: f32 = 4.0;
const COLUMN_GAP: f32 = 16.0;
/// The legend's title's size, larger than its names.
const TITLE_SIZE: f32 = 14.0;

/// The legend bar: its title, then what `content` names (the states' columns, or the
/// Sizes thresholds), `controls` drawn right-aligned at the bar's right end, folded or
/// not, and a line under the bar. A click on the title or its chevron folds the legend
/// to its title, or opens it again; the fold lasts the session. `id_salt` keeps the fold
/// apart from another legend's. `controls`' widgets are placed right to left, the first
/// added rightmost.
pub fn legend(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    content: LegendContent<'_>,
    controls: impl FnOnce(&mut egui::Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut shut = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let bar = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let tip = if shut {
                    "Show the legend"
                } else {
                    "Hide the legend"
                };
                let chevron = if shut { "▸" } else { "▾" };
                let chevron = ui
                    .add(studio_core::widgets::frameless(egui::Button::new(chevron)))
                    .on_hover_text(tip);
                let title = RichText::new("Legend").size(TITLE_SIZE).weak();
                let title = ui
                    .add(egui::Label::new(title).sense(Sense::click()))
                    .on_hover_text(tip);
                if chevron.clicked() || title.clicked() {
                    shut = !shut;
                }
                if !shut {
                    ui.add_space(COLUMN_GAP - 2.0);
                    match content {
                        LegendContent::States(columns) => entries(ui, id, columns),
                        LegendContent::Sizes => sizes(ui, id),
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), controls);
            });
        });
    ui.data_mut(|data| data.insert_temp(id, shut));
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter()
        .hline(ui.max_rect().x_range(), bar.response.rect.bottom(), stroke);
}

/// The legend's columns, left to right.
fn entries(ui: &mut egui::Ui, id: egui::Id, columns: &[&[LegendEntry]]) {
    let font = TextStyle::Body.resolve(ui.style());
    let colour = ui.visuals().weak_text_color();
    let row = ui.text_style_height(&TextStyle::Body).max(SWATCH);
    for (index, column) in columns.iter().enumerate() {
        if index > 0 {
            ui.add_space(COLUMN_GAP - 2.0);
        }
        let names: Vec<_> = column
            .iter()
            .map(|entry| {
                ui.painter()
                    .layout_no_wrap(entry.name.to_owned(), font.clone(), colour)
            })
            .collect();
        let width = names
            .iter()
            .map(|name| SWATCH + SWATCH_GAP + name.size().x)
            .fold(0.0, f32::max);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 2.0 * row + ROW_GAP), Sense::hover());
        for (place, (entry, name)) in column.iter().zip(names).enumerate() {
            let centre = if column.len() == 1 {
                rect.center().y
            } else {
                rect.top() + row / 2.0 + (row + ROW_GAP) * place as f32
            };
            let swatch = Rect::from_min_size(
                pos2(rect.left(), centre - SWATCH / 2.0),
                vec2(SWATCH, SWATCH),
            );
            let look = look(entry.state, entry.outline, ui.visuals());
            paint(ui.painter(), &look, swatch);
            let at = pos2(swatch.right() + SWATCH_GAP, centre - name.size().y / 2.0);
            let text = Rect::from_min_size(at, name.size());
            ui.painter().galley(at, name, colour);
            let response = ui.interact(text, id.with((index, place)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, entry.name));
        }
    }
}

/// The Sizes legend's kinds, in column order, each with the name its column shows.
const SIZE_KINDS: [(SizeKind, &str); 4] = [
    (SizeKind::Player, "Player"),
    (SizeKind::Portraits, "Portraits"),
    (SizeKind::Kit, "Kit"),
    (SizeKind::Export, "Export"),
];

/// The Sizes legend: a column per kind, its name on the first row and its three
/// threshold swatches on the second, then a column of one Unchecked swatch for a
/// cell not measured yet, centred over both rows.
fn sizes(ui: &mut egui::Ui, id: egui::Id) {
    let colours = palette(ui.visuals());
    let fills = [
        colours.grid_size_small,
        colours.grid_size_middle,
        colours.grid_size_large,
    ];
    let font = TextStyle::Body.resolve(ui.style());
    let weak = ui.visuals().weak_text_color();
    for (index, (kind, name)) in SIZE_KINDS.iter().enumerate() {
        if index > 0 {
            ui.add_space(COLUMN_GAP - 2.0);
        }
        size_column(
            ui,
            id.with(("kind", index)),
            *kind,
            name,
            fills,
            &font,
            weak,
        );
    }
    ui.add_space(COLUMN_GAP - 2.0);
    let unmeasured: &[LegendEntry] = &[LegendEntry {
        state: CellState::Unchecked,
        outline: None,
        name: "Not measured yet",
    }];
    entries(ui, id, &[unmeasured]);
}

/// One kind's column of the Sizes legend: `name` at the left of the first row, and on the
/// second a swatch in each of `fills` followed by its threshold (`10`, `20`, `32 MB`).
fn size_column(
    ui: &mut egui::Ui,
    id: egui::Id,
    kind: SizeKind,
    name: &str,
    fills: [egui::Color32; 3],
    font: &egui::FontId,
    weak: egui::Color32,
) {
    let row = ui.text_style_height(&TextStyle::Body).max(SWATCH);
    let (name_galley, galleys, thresholds_width) = {
        let painter = ui.painter();
        let name_galley = painter.layout_no_wrap(name.to_owned(), font.clone(), weak);
        let thresholds = size_thresholds(kind);
        let labels = [
            thresholds[0].to_string(),
            thresholds[1].to_string(),
            format!("{} MB", thresholds[2]),
        ];
        let galleys: Vec<_> = labels
            .iter()
            .map(|label| painter.layout_no_wrap(label.clone(), font.clone(), weak))
            .collect();
        let thresholds_width = 3.0 * SWATCH
            + galleys.iter().map(|galley| galley.size().x).sum::<f32>()
            + 5.0 * SWATCH_GAP;
        (name_galley, galleys, thresholds_width)
    };
    let width = name_galley.size().x.max(thresholds_width);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 2.0 * row + ROW_GAP), Sense::hover());
    let painter = ui.painter();
    let name_at = pos2(
        rect.left(),
        rect.top() + row / 2.0 - name_galley.size().y / 2.0,
    );
    let name_rect = Rect::from_min_size(name_at, name_galley.size());
    painter.galley(name_at, name_galley, weak);
    ui.interact(name_rect, id.with("name"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    let centre = rect.bottom() - row / 2.0;
    let mut x = rect.left();
    for (fill, galley) in fills.iter().zip(&galleys) {
        let swatch = Rect::from_min_size(pos2(x, centre - SWATCH / 2.0), vec2(SWATCH, SWATCH));
        painter.rect_filled(swatch, crate::cells::RADIUS, *fill);
        x += SWATCH + SWATCH_GAP;
        let at = pos2(x, centre - galley.size().y / 2.0);
        painter.galley(at, galley.clone(), weak);
        x += galley.size().x;
        x += SWATCH_GAP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Headless, press, release, text_shape};

    /// The Export upgrader's pairs: two columns of two states.
    const COLUMNS: [&[LegendEntry]; 2] = [
        &[
            LegendEntry {
                state: CellState::Unchecked,
                outline: None,
                name: "Unchecked",
            },
            LegendEntry {
                state: CellState::Checking,
                outline: None,
                name: "Checking",
            },
        ],
        &[LegendEntry {
            state: CellState::FullOk,
            outline: Some(Outline::Warning),
            name: "Warning",
        }],
    ];

    // The drafts' frameless button: lit under the pointer alone.
    #[test]
    fn the_legend_s_chevron_lights_up_under_the_pointer() {
        let mut window = Headless::new();
        let mut bar = |events| {
            window.frame(events, |ui| {
                legend(ui, "legend", LegendContent::States(&COLUMNS), |_| {})
            })
        };
        let at = bar(Vec::new()).one("▾").center();
        let hover = crate::testing::dark().widgets.hovered.weak_bg_fill;
        let lit = |drawn: &crate::testing::Drawn| {
            drawn
                .shapes
                .iter()
                .filter_map(|shape| match shape {
                    egui::Shape::Rect(rect) if rect.fill == hover => {
                        Some((rect.rect.contains(at), rect.stroke.is_empty()))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(lit(&bar(Vec::new())).is_empty(), "unlit at rest");
        for _ in 0..2 {
            bar(vec![egui::Event::PointerMoved(at)]);
        }
        assert_eq!(lit(&bar(Vec::new())), [(true, true)], "lit, with no edge");
    }

    #[test]
    fn the_legend_names_its_states_and_folds_to_its_title_and_back() {
        let mut window = Headless::new();
        let mut bar = |events| {
            window.frame(events, |ui| {
                legend(ui, "legend", LegendContent::States(&COLUMNS), |_| {})
            })
        };
        let drawn = bar(Vec::new());
        let (unchecked, checking) = (drawn.one("Unchecked"), drawn.one("Checking"));
        assert!(
            checking.top() > unchecked.bottom(),
            "a pair, one over the other"
        );
        let warning = drawn.one("Warning");
        assert!(warning.left() > unchecked.right(), "the next column");
        let middle = (unchecked.top() + checking.bottom()) / 2.0;
        assert!(
            (warning.center().y - middle).abs() < 1.0,
            "alone, centred over both rows"
        );
        // Folded, a legend's entries go and come back, whichever it shows.
        for (content, names) in [
            (LegendContent::States(&COLUMNS), ["Unchecked"].as_slice()),
            (
                LegendContent::Sizes,
                ["Player", "Not measured yet"].as_slice(),
            ),
        ] {
            let mut window = Headless::new();
            let mut bar = |events| window.frame(events, |ui| legend(ui, "legend", content, |_| {}));
            let drawn = bar(Vec::new());
            let chevron = drawn.one("▾").center();
            bar(press(chevron));
            bar(release(chevron));
            let folded = bar(Vec::new());
            for &name in names {
                assert!(folded.all(name).is_empty(), "{name} folded away");
            }
            let title = folded.one("Legend").center();
            bar(press(title));
            bar(release(title));
            let drawn = bar(Vec::new());
            for &name in names {
                drawn.one(name);
            }
        }
    }

    /// One frame of the legend bar showing `content`, with no controls.
    fn legend_drawn(content: LegendContent<'_>) -> crate::testing::Drawn {
        Headless::new().frame(Vec::new(), |ui| legend(ui, "legend", content, |_| {}))
    }

    /// The one swatch painted in `fill` (the swatches are no nodes, they are painted rects).
    fn swatch(drawn: &crate::testing::Drawn, fill: egui::Color32) -> Rect {
        drawn
            .shapes
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Rect(p) if p.fill == fill && p.rect.size() == vec2(14.0, 14.0) => {
                    Some(p.rect)
                }
                _ => None,
            })
            .expect("a swatch in the fill")
    }

    /// The frame's painted text runs, in paint order.
    fn text_runs(drawn: &crate::testing::Drawn) -> Vec<&egui::epaint::TextShape> {
        drawn
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(run) => Some(run),
                _ => None,
            })
            .collect()
    }

    /// The frame's 14 by 14 filled rects, in paint order, with their fills.
    fn swatches(drawn: &crate::testing::Drawn) -> Vec<(Rect, egui::Color32)> {
        drawn
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(p) if p.rect.size() == vec2(14.0, 14.0) => Some((p.rect, p.fill)),
                _ => None,
            })
            .collect()
    }

    /// A painted text run's bounds: `pos` is the galley's top-left corner.
    fn text_rect(run: &egui::epaint::TextShape) -> Rect {
        Rect::from_min_size(run.pos, run.galley.size())
    }

    // A swatch is 14 by 14 and vertically centred on its name, the name 4 right of it
    // (the draft's .tc-legend .tc-cell and span.k gap); a column stands 16 right of the
    // previous one (the draft's column gap, a 14 space plus the layout's 2 spacing).
    #[test]
    fn the_legend_lays_swatches_names_and_columns_out_as_the_draft() {
        let drawn = legend_drawn(LegendContent::States(&COLUMNS));
        let visuals = crate::testing::dark();
        let unchecked = swatch(&drawn, look(CellState::Unchecked, None, &visuals).fill);
        let checking = swatch(&drawn, look(CellState::Checking, None, &visuals).fill);
        let warning = swatch(
            &drawn,
            look(CellState::FullOk, Some(Outline::Warning), &visuals).fill,
        );
        assert_eq!(unchecked.size(), vec2(14.0, 14.0));
        // The frame's 3 margin, then the swatch centred on its 14.65625-high row:
        // 3 + 7.328125 - the swatch's 7 half. The second a row and the 4 gap down.
        assert_eq!(unchecked.top(), 3.328125);
        assert_eq!(checking.top(), 21.984375);
        // The frame's 8 margin, the ▾ button, its glyph padded 4 each side, and the title
        // (8 + 10.78125 + 2 + 46.9375), and the 16 column gap.
        assert_eq!(unchecked.left(), 91.71875);
        // The first column right after the title's 16 gap.
        let title = drawn.all("Legend")[0];
        assert_eq!(unchecked.left(), title.right() + 16.0);
        // A name 4 right of its swatch, centred on it.
        let name = drawn.one("Unchecked");
        assert_eq!(name.left(), unchecked.right() + 4.0);
        assert_eq!(name.center().y, unchecked.center().y);
        assert_eq!(
            drawn.one("Checking").center().y,
            checking.center().y,
            "the second row's pair"
        );
        // The next column 16 right of the first's widest name ("Unchecked" here).
        assert_eq!(warning.left(), name.right() + 16.0);
        assert_eq!(
            drawn.one("Warning").center().y,
            warning.center().y,
            "a lone entry centred over both rows"
        );
    }

    #[test]
    fn a_line_runs_under_the_bar_across_the_legends_width() {
        let drawn = legend_drawn(LegendContent::States(&COLUMNS));
        let stroke = crate::testing::dark().widgets.noninteractive.bg_stroke;
        let lines: Vec<[egui::Pos2; 2]> = crate::testing::lines(&drawn, stroke)
            .into_iter()
            .filter(|[from, to]| from.y == to.y)
            .collect();
        assert_eq!(lines.len(), 1, "one line under the bar: {lines:?}");
        let [from, to] = lines[0];
        assert_eq!((from.x, to.x), (0.0, 1280.0), "across the legend's width");
        // Under the entries: 3 margin, their two rows and gap (33.3125), 3 more: 39.3125.
        assert_eq!(from.y, 39.3125, "at the bar's bottom");
    }

    // A name's node is no proof it is painted: the name is a text run beside its swatch.
    #[test]
    fn each_entrys_name_is_painted_beside_its_swatch() {
        let drawn = legend_drawn(LegendContent::States(&COLUMNS));
        let visuals = crate::testing::dark();
        for (fill, name) in [
            (look(CellState::Unchecked, None, &visuals).fill, "Unchecked"),
            (look(CellState::Checking, None, &visuals).fill, "Checking"),
            (
                look(CellState::FullOk, Some(Outline::Warning), &visuals).fill,
                "Warning",
            ),
        ] {
            let swatch = swatch(&drawn, fill);
            let at = text_shape(&drawn, name).pos;
            assert!(at.x > swatch.right(), "{name}'s run right of its swatch");
        }
    }

    // A member reads the Sizes legend as the draft lays it out: each kind's name on
    // the first row, its three threshold swatches and numbers on the second, the
    // columns 16 apart.
    #[test]
    fn the_sizes_legend_lays_each_kinds_column_out_as_the_draft() {
        let drawn = legend_drawn(LegendContent::Sizes);
        let runs = text_runs(&drawn);
        let title = runs
            .iter()
            .position(|run| run.galley.text() == "Legend")
            .expect("the legend's title is painted");
        let runs = &runs[title + 1..];
        let texts: Vec<_> = runs.iter().map(|run| run.galley.text()).collect();
        assert_eq!(
            texts,
            [
                "Player",
                "10",
                "20",
                "32 MB",
                "Portraits",
                "1",
                "2",
                "4 MB",
                "Kit",
                "6",
                "10",
                "16 MB",
                "Export",
                "150",
                "300",
                "500 MB",
                "Not measured yet",
            ]
        );
        let swatches = swatches(&drawn);
        assert_eq!(
            swatches.len(),
            13,
            "twelve threshold swatches and the unmeasured one"
        );
        let visuals = crate::testing::dark();
        let colours = studio_core::theme::palette(&visuals);
        let fills = [
            colours.grid_size_small,
            colours.grid_size_middle,
            colours.grid_size_large,
        ];
        for column in 0..SIZE_KINDS.len() {
            for row in 0..3 {
                let (rect, fill) = swatches[column * 3 + row];
                assert_eq!(fill, fills[row], "column {column} threshold {row}");
                assert_eq!(rect.center().y, 28.984375, "the second row's swatch");
                let label = text_rect(runs[column * 4 + 1 + row]);
                assert_eq!(label.center().y, 28.984375, "the second row's number");
                assert_eq!(
                    label.left(),
                    rect.right() + 4.0,
                    "a number 4 right of its swatch"
                );
                if row + 1 < 3 {
                    let next = swatches[column * 3 + row + 1].0;
                    assert_eq!(next.left(), label.right() + 4.0, "the next swatch 4 right");
                }
            }
            let name = text_rect(runs[column * 4]);
            let first = swatches[column * 3].0;
            assert_eq!(name.center().y, 10.328125, "the first row's name");
            assert_eq!(
                name.left(),
                first.left(),
                "the name and first swatch share an edge"
            );
        }
        let title = drawn.one("Legend");
        assert_eq!(
            swatches[0].0.left(),
            title.right() + 16.0,
            "the first column 16 right of the title"
        );
        for column in 1..SIZE_KINDS.len() {
            let name = text_rect(runs[(column - 1) * 4]);
            let last = text_rect(runs[(column - 1) * 4 + 3]);
            assert!(
                name.right() < last.right(),
                "premise: the name ends left of the column's last number"
            );
            assert_eq!(
                swatches[column * 3].0.left(),
                last.right() + 16.0,
                "the next column 16 right of the last number"
            );
        }
    }

    // A member reads the Sizes legend's unmeasured swatch and name centred over both
    // rows, right of the Export column's end.
    #[test]
    fn the_sizes_legend_centres_a_cell_not_measured_over_both_rows() {
        let drawn = legend_drawn(LegendContent::Sizes);
        let visuals = crate::testing::dark();
        let unmeasured = swatch(&drawn, look(CellState::Unchecked, None, &visuals).fill);
        let export_last = text_rect(text_shape(&drawn, "500 MB"));
        assert_eq!(
            unmeasured.left(),
            export_last.right() + 16.0,
            "the unmeasured swatch 16 right of the Export column's last number"
        );
        assert_eq!(unmeasured.center().y, 19.65625, "centred over both rows");
        let name = text_rect(text_shape(&drawn, "Not measured yet"));
        assert_eq!(
            name.left(),
            unmeasured.right() + 4.0,
            "the name 4 right of its swatch"
        );
        assert_eq!(
            name.center().y,
            unmeasured.center().y,
            "the name centred on its swatch"
        );
        // Its node covers the name's text alone, as every other name's does.
        let node = drawn.one("Not measured yet");
        assert_eq!(node, name, "the node is the name's own bounds");
    }

    // A screen reader announces every legend name once, as enabled.
    #[test]
    fn every_name_in_either_legend_reads_as_enabled() {
        let states = legend_drawn(LegendContent::States(&COLUMNS));
        let sizes = legend_drawn(LegendContent::Sizes);
        for (drawn, names) in [
            (&states, ["Unchecked", "Checking", "Warning"].as_slice()),
            (
                &sizes,
                ["Player", "Portraits", "Kit", "Export", "Not measured yet"].as_slice(),
            ),
        ] {
            for &name in names {
                let nodes: Vec<_> = drawn
                    .nodes
                    .iter()
                    .filter(|node| {
                        node.role() != egui::accesskit::Role::TextRun
                            && (node.label() == Some(name) || node.value() == Some(name))
                    })
                    .collect();
                assert_eq!(nodes.len(), 1, "one node reads {name:?}");
                assert_eq!(
                    nodes[0].role(),
                    egui::accesskit::Role::Label,
                    "{name:?} reads as a label"
                );
                assert!(!nodes[0].is_disabled(), "{name:?} reads disabled");
            }
        }
    }

    /// Two controls added in order to a legend showing `content`: the first added
    /// right of the second, both at the bar's right end whether the legend is open
    /// or folded, and each centred on the open bar's rows.
    fn controls_at_the_right_end(content: LegendContent<'_>) {
        let mut window = Headless::new();
        let mut bar = |events| {
            window.frame(events, |ui| {
                legend(ui, "legend", content, |ui| {
                    ui.label("CTL-A");
                    ui.label("CTL-B");
                })
            })
        };
        let drawn = bar(Vec::new());
        let (first, second) = (drawn.one("CTL-A"), drawn.one("CTL-B"));
        assert!(
            (first.right() - 1272.0).abs() < 2.0,
            "the first added at the bar's right end: {first:?}"
        );
        assert!(
            first.left() > second.right(),
            "the first added right of the second: {first:?} vs {second:?}"
        );
        // The rows' centre is what a lone entry is centred on: the States
        // legend's Warning, the Sizes legend's unmeasured name.
        let lone = match content {
            LegendContent::States(_) => "Warning",
            LegendContent::Sizes => "Not measured yet",
        };
        let centre = drawn.one(lone).center().y;
        for control in [first, second] {
            assert!(
                (control.center().y - centre).abs() < 0.01,
                "centred on the rows: {control:?} vs {centre}"
            );
        }
        let chevron = drawn.one("▾").center();
        bar(press(chevron));
        bar(release(chevron));
        let folded = bar(Vec::new());
        folded.one("▸");
        for (was, now) in [(first, folded.one("CTL-A")), (second, folded.one("CTL-B"))] {
            assert_eq!(
                (now.left(), now.right()),
                (was.left(), was.right()),
                "the controls keep their place at the right end when the legend folds"
            );
        }
    }

    // The controls stand at the bar's right end whether the legend is open or folded to
    // its title, as the draft's `.tc-modes` does, whichever the legend shows.
    #[test]
    fn the_legends_controls_stay_at_the_right_end_open_and_folded() {
        controls_at_the_right_end(LegendContent::States(&COLUMNS));
        controls_at_the_right_end(LegendContent::Sizes);
    }
}
