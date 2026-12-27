//! The formation pictures: one PNG of a team's formations, a row per
//! preset and a column per formation, which organizers check a team's
//! shapes with and share (the draft's `formationsPicture`).
//!
//! The Team menu's dialog that writes one is `dialog`; the Savefile menu's
//! dialog that writes one per team of a range is `range`.
//!
//! A picture is painted in an egui context of its own that is never
//! shown, by the Tactics view's own pitch painter (`pitch::still_pitch`),
//! and `epaint_raster` fills the triangles epaint tessellates the frame into.
//! A second painter drawing straight into an image would have to be kept
//! in step with the view's by hand, one shape kind at a time.

mod dialog;
mod range;

use std::path::Path;

use image::RgbaImage;
use pes_savefile::EditFile;
use pes_savefile::model::TeamEntry;
use pes_savefile::model::names::display_name;
use pes_savefile::model::tactics::{Formation, FormationSlot, TacticsPreset};
use pes_version::PesVersion;
use team_widgets::names::{append_name, fill_plain};
use team_widgets::pitch::{self, FORMATIONS, PITCH};
use team_widgets::tactics::{SettingsLine, TacticsView, automatic_pairs, preset_settings};

use crate::view::portraits::{self, GameReads};
use crate::view::tactics;

pub(crate) use dialog::{PictureDialog, dialog};
pub(crate) use range::{RangeDialog, range_dialog};

/// The empty room around the picture's content.
const MARGIN: f32 = 16.0;
/// The row labels' column, left of the grid.
const LABEL_WIDTH: f32 = 96.0;
/// The gap between two cells, across and down.
const GAP: f32 = 12.0;
/// The title's line.
const TITLE_HEIGHT: f32 = 30.0;
/// The column heads' line, over a grid of three columns.
const HEAD_HEIGHT: f32 = 22.0;
/// The team name's size in the title.
const TITLE_SIZE: f32 = 18.0;
/// Every other text's size, the body text's.
const TEXT_SIZE: f32 = 12.5;
/// A row label's first line's centre, below the row's top.
const LABEL_TOP: f32 = 10.0;
/// The step from a row label's line to the next.
const LINE: f32 = 15.0;
/// The gap between the team's name and its id in the title.
const ID_GAP: f32 = 8.0;
/// The opacity of a formation drawn though its preset does not field it,
/// so it reads as unused rather than as part of a fluid set.
const HIDDEN_OPACITY: f32 = 0.6;
/// The settings column's width, right of the grid: the widest fixed
/// value, Attacking Full-Backs, fits at `VALUE_X` with a few points to
/// spare, and a longer target's name is cut.
const SETTINGS_WIDTH: f32 = 240.0;
/// A value's x in the settings column, from the column's left.
const VALUE_X: f32 = 120.0;
/// The Automatic settings line's room under the grid.
const FOOT_HEIGHT: f32 = 30.0;
/// How far the Automatic settings line sits below the middle of its room
/// (the draft's nudge), so it does not crowd the pitches above it.
const FOOT_NUDGE: f32 = 4.0;
/// The room after the Automatic settings heading and after each pair.
const PAIR_GAP: f32 = 16.0;
/// The room between an Automatic setting's label and its value.
const PAIR_LABEL_GAP: f32 = 6.0;

/// What a picture draws besides the formations.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PictureOptions {
    /// The starters' portraits over their badges.
    pub(crate) portraits: bool,
    /// The turf in flat bands, without its grain, which PNG cannot
    /// compress: a smaller file.
    pub(crate) flat: bool,
    /// Each preset's settings in a column right of its row, and the
    /// team's Automatic settings on a line under the grid.
    pub(crate) settings: bool,
}

/// The team a picture is of, and where its markers' medals and portraits
/// come from.
pub(crate) struct PictureTeam<'a> {
    /// The open save.
    pub(crate) file: &'a EditFile,
    /// The team, one of `file`'s.
    pub(crate) team: &'a TeamEntry,
    /// The active ruleset, which the badges' medal outlines come from;
    /// `None` draws none.
    pub(crate) rules: Option<&'a aatf::Rules>,
    /// The save's version's PES folder, the source of the portraits and the
    /// pitch; `None` draws placeholder portraits and the painted pitch.
    pub(crate) pes_folder: Option<&'a Path>,
}

/// The picture of `team`'s formations, drawn in `visuals` (the theme in
/// use, whose panel colour is its background). `reads` is the run's, one
/// picture's or a range's.
pub(crate) fn formations_picture(
    team: &PictureTeam<'_>,
    visuals: &egui::Visuals,
    options: PictureOptions,
    reads: &mut GameReads,
) -> RgbaImage {
    paint(team, visuals, options, reads).0
}

/// The picture's file name, `picture_name` and its ending (`f.png` for /f/).
/// A picture with the settings is named as one without: a member needs one
/// kind of picture, so the new kind replaces the old in the folder.
pub(crate) fn picture_file_name(team_id: u32, raw_name: &str) -> String {
    format!("{}.png", picture_name(team_id, raw_name))
}

/// The picture's file name without its ending: the team's display name less
/// the characters a file name cannot hold, or `team_id` when nothing is left
/// of it.
fn picture_name(team_id: u32, raw_name: &str) -> String {
    let name: String = display_name(raw_name)
        .chars()
        .filter(|c| !r#"\/:*?"<>|"#.contains(*c))
        .collect();
    let name = name.trim();
    if name.is_empty() {
        team_id.to_string()
    } else {
        name.to_owned()
    }
}

/// The formations a preset's row draws, by index into its three: the
/// ones it fields, or all three when Fluid formation is off and one of
/// the other two has a shape of its own (`same_shape`), since a team can
/// hide formations there and switch Fluid formation on in a match.
fn pictured_formations(preset: &TacticsPreset) -> &'static [usize] {
    let [kick_off, others @ ..] = &preset.formations;
    if preset.style.fluid == Some(false) && !others.iter().all(|other| same_shape(other, kick_off))
    {
        &[0, 1, 2]
    } else {
        preset.fielded_formations()
    }
}

/// How far, in stored units on each axis, a spot may stand from
/// Kick-off's and still count as Kick-off's in `same_shape`.
const SHAPE_TOLERANCE: u8 = 3;

/// Whether `formation` has `kick_off`'s shape: its eleven stored spots
/// pair one to one with Kick-off's, each within `SHAPE_TOLERANCE` on both
/// axes, whoever stands on them and whatever position they are labelled
/// with. A shape, not the whole formation, because players trading spots
/// changes no shape, and drawing such a copy would show three of one shape
/// as if the team hid another.
///
/// The pairing backtracks: with a tolerance, the first Kick-off spot in
/// reach of one slot may be the only one in reach of another, so a greedy
/// pick can miss a pairing that exists.
fn same_shape(formation: &Formation, kick_off: &Formation) -> bool {
    /// Pairs `slots` with the Kick-off spots still `free`, undoing a
    /// pick that leaves a later slot without one.
    fn pair(slots: &[FormationSlot], spots: &[FormationSlot; 11], free: &mut [bool; 11]) -> bool {
        let Some((slot, rest)) = slots.split_first() else {
            return true;
        };
        for (index, spot) in spots.iter().enumerate() {
            let near = slot.x.abs_diff(spot.x) <= SHAPE_TOLERANCE
                && slot.y.abs_diff(spot.y) <= SHAPE_TOLERANCE;
            if free[index] && near {
                free[index] = false;
                if pair(rest, spots, free) {
                    return true;
                }
                free[index] = true;
            }
        }
        false
    }
    pair(&formation.players, &kick_off.players, &mut [true; 11])
}

/// `team`'s picture painted off screen at one pixel per point and filled
/// into pixels, with the shapes its frame painted (the tests read its
/// texts off them).
fn paint(
    team: &PictureTeam<'_>,
    visuals: &egui::Visuals,
    options: PictureOptions,
    reads: &mut GameReads,
) -> (RgbaImage, Vec<egui::epaint::ClippedShape>) {
    let file = team.file;
    let version = file.version();
    let presets = &team.team.tactics.presets;
    let rows = presets.each_ref().map(pictured_formations);
    // One column when every row draws Kick-off alone: a lone "Kick-off"
    // head would name a switch the team never makes.
    let columns = if rows.iter().all(|formations| formations.len() == 1) {
        1
    } else {
        FORMATIONS.len()
    };
    let head = if columns > 1 { HEAD_HEIGHT } else { 0.0 };
    let grid_width = columns as f32 * PITCH.x + (columns - 1) as f32 * GAP;
    let grid_height = rows.len() as f32 * PITCH.y + (rows.len() - 1) as f32 * GAP;
    let (settings_width, foot) = if options.settings {
        (GAP + SETTINGS_WIDTH, FOOT_HEIGHT)
    } else {
        (0.0, 0.0)
    };
    let size = egui::vec2(
        2.0 * MARGIN + LABEL_WIDTH + grid_width + settings_width,
        2.0 * MARGIN + TITLE_HEIGHT + head + grid_height + foot,
    );

    let ctx = egui::Context::default();
    studio_core::theme::install(&ctx);
    ctx.set_visuals(visuals.clone());
    // The handles keep the textures alive until the frame is rasterized.
    // A flat picture has no use for the game's pitch, which has its grain.
    let turf = (!options.flat)
        .then(|| portraits::read_pitch(team.pes_folder, version, reads))
        .flatten()
        .map(|image| ctx.load_texture("game pitch", image, egui::TextureOptions::LINEAR));
    let portraits = if options.portraits {
        starter_portraits(&ctx, team, reads)
    } else {
        vec![None; team.team.roster.len()]
    };
    let medals = team.rules.map(|rules| {
        let view = tactics::medal_team_view(file, team.team.id);
        tactics::slot_medals(rules, view.as_ref(), team.team.roster.len())
    });
    // No Live AATF crosses: most teams of a range have no check held, and
    // a team's picture reads the same whichever dialog wrote it.
    let fielded = vec![Vec::new(); team.team.roster.len()];
    let slots = tactics::roster_slots(file, team.team);
    let roster = tactics::roster_rows(
        &slots,
        portraits
            .iter()
            .map(|portrait| portrait.as_ref().map(egui::TextureHandle::id))
            .collect(),
        medals.as_deref(),
        &fielded,
    );

    // The input sets no screen: egui's default, 10,000 points a side, holds
    // every picture, and `rasterize` cuts the image at `size`.
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let painter = ui.painter();
        let visuals = ui.visuals();
        let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        painter.rect_filled(whole, 0.0, visuals.panel_fill);
        paint_title(painter, size.x, team.team, version);
        let grid = egui::pos2(MARGIN + LABEL_WIDTH, MARGIN + TITLE_HEIGHT + head);
        let cell = |row: usize, column: usize| {
            egui::Rect::from_min_size(
                grid + egui::vec2(column as f32, row as f32) * (PITCH + egui::Vec2::splat(GAP)),
                PITCH,
            )
        };
        let text = egui::FontId::proportional(TEXT_SIZE);
        if columns > 1 {
            for (column, name) in FORMATIONS.iter().enumerate() {
                painter.text(
                    egui::pos2(cell(0, column).center().x, grid.y - HEAD_HEIGHT / 2.0),
                    egui::Align2::CENTER_CENTER,
                    *name,
                    text.clone(),
                    visuals.strong_text_color(),
                );
            }
        }
        for (row, (preset, formations)) in presets.iter().zip(rows).enumerate() {
            let label = egui::pos2(MARGIN, cell(row, 0).top() + LABEL_TOP);
            painter.text(
                label,
                egui::Align2::LEFT_CENTER,
                format!("Preset {}", row + 1),
                text.clone(),
                visuals.strong_text_color(),
            );
            // PES 2015 has no switch, so no line.
            if let Some(fluid) = preset.style.fluid {
                painter.text(
                    label + egui::vec2(0.0, LINE),
                    egui::Align2::LEFT_CENTER,
                    if fluid { "Fluid On" } else { "Fluid Off" },
                    text.clone(),
                    visuals.text_color(),
                );
            }
            for (column, &formation) in formations.iter().enumerate() {
                let mut painter = painter.clone();
                if column > 0 && preset.style.fluid != Some(true) {
                    painter.multiply_opacity(HIDDEN_OPACITY);
                }
                let mut view = TacticsView::default();
                view.preset = row;
                view.formation = formation;
                view.portraits = options.portraits;
                view.turf = turf.as_ref().map(egui::TextureHandle::id);
                pitch::still_pitch(
                    &painter,
                    cell(row, column),
                    version,
                    &team.team.tactics,
                    &view,
                    &roster,
                    options.flat,
                );
            }
            if options.settings {
                let lines = preset_settings(version, &team.team.tactics, row, &roster);
                paint_settings(
                    painter,
                    egui::pos2(grid.x + grid_width + GAP, label.y),
                    &lines,
                );
            }
        }
        if options.settings {
            paint_automatic(
                painter,
                grid.y + grid_height + FOOT_HEIGHT / 2.0 + FOOT_NUDGE,
                &automatic_pairs(&team.team.tactics),
            );
        }
    });
    let shapes = output.shapes.clone();
    let primitives = ctx.tessellate(output.shapes, 1.0);
    let image = epaint_raster::rasterize(
        size.x as u32,
        size.y as u32,
        &primitives,
        &mut output.textures_delta,
    );
    (image, shapes)
}

/// The title: `team`'s name in its colour codes' colours (the strong text
/// colour where it has none), its id after it and `version` at the
/// picture's right, `width` wide. A folder of pictures from several saves
/// would otherwise not say which game each came from.
fn paint_title(painter: &egui::Painter, width: f32, team: &TeamEntry, version: PesVersion) {
    let visuals = &painter.ctx().global_style().visuals;
    let centre = MARGIN + TITLE_HEIGHT / 2.0;
    let mut job = egui::text::LayoutJob::default();
    append_name(
        &mut job,
        &team.name,
        &egui::FontId::proportional(TITLE_SIZE),
    );
    fill_plain(&mut job, visuals.strong_text_color());
    let galley = painter.layout_job(job);
    let name_end = MARGIN + galley.size().x;
    painter.galley(
        egui::pos2(MARGIN, centre - galley.size().y / 2.0),
        galley,
        visuals.strong_text_color(),
    );
    let text = egui::FontId::proportional(TEXT_SIZE);
    painter.text(
        egui::pos2(name_end + ID_GAP, centre),
        egui::Align2::LEFT_CENTER,
        team.id.to_string(),
        text.clone(),
        visuals.text_color(),
    );
    painter.text(
        egui::pos2(width - MARGIN, centre),
        egui::Align2::RIGHT_CENTER,
        version.to_string(),
        text,
        visuals.text_color(),
    );
}

/// A preset's settings column (the draft's `presetLines` as
/// `formationsPicture` lists them): its first line's left centre at
/// `start`, each line `LINE` below the one before and a gap half that. A
/// heading is strong, a setting's label in the text colour with its value
/// at `VALUE_X`, a target at `VALUE_X` after `↳`.
fn paint_settings(painter: &egui::Painter, start: egui::Pos2, lines: &[SettingsLine]) {
    let visuals = &painter.ctx().global_style().visuals;
    let text = egui::FontId::proportional(TEXT_SIZE);
    let mut y = start.y;
    for line in lines {
        let at = egui::pos2(start.x, y);
        let value_at = egui::pos2(start.x + VALUE_X, y);
        y += match line {
            SettingsLine::Heading(heading) => {
                painter.text(
                    at,
                    egui::Align2::LEFT_CENTER,
                    *heading,
                    text.clone(),
                    visuals.strong_text_color(),
                );
                LINE
            }
            SettingsLine::Setting { label, value } => {
                painter.text(
                    at,
                    egui::Align2::LEFT_CENTER,
                    label,
                    text.clone(),
                    visuals.text_color(),
                );
                paint_value(painter, value_at, value.clone());
                LINE
            }
            SettingsLine::Target(name) => {
                paint_value(painter, value_at, format!("\u{21B3} {name}"));
                LINE
            }
            SettingsLine::Gap => LINE / 2.0,
        };
    }
}

/// A settings value strong, its left centre at `at`, cut with an ellipsis
/// to the column's room right of `VALUE_X`: only a long target's name
/// needs the cut, and widening every picture for the few would leave the
/// rest with empty room on the right.
fn paint_value(painter: &egui::Painter, at: egui::Pos2, value: String) {
    let strong = painter.ctx().global_style().visuals.strong_text_color();
    let mut job = egui::text::LayoutJob::simple_singleline(
        value,
        egui::FontId::proportional(TEXT_SIZE),
        strong,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(SETTINGS_WIDTH - VALUE_X);
    let galley = painter.layout_job(job);
    painter.galley(at - egui::vec2(0.0, galley.size().y / 2.0), galley, strong);
}

/// The team's Automatic settings on one line centred at `centre_y`, from
/// the picture's margin: "Automatic settings" strong, then each pair's
/// label in the text colour and its value strong. No preset owns them,
/// so they stand under the grid rather than beside a row.
fn paint_automatic(painter: &egui::Painter, centre_y: f32, pairs: &[(&str, String)]) {
    let visuals = &painter.ctx().global_style().visuals;
    let text = egui::FontId::proportional(TEXT_SIZE);
    let mut x = MARGIN;
    let mut put = |words: &str, colour: egui::Color32, after: f32| {
        let rect = painter.text(
            egui::pos2(x, centre_y),
            egui::Align2::LEFT_CENTER,
            words,
            text.clone(),
            colour,
        );
        x = rect.right() + after;
    };
    put("Automatic settings", visuals.strong_text_color(), PAIR_GAP);
    for (label, value) in pairs {
        put(label, visuals.text_color(), PAIR_LABEL_GAP);
        put(value, visuals.strong_text_color(), PAIR_GAP);
    }
}

/// The portraits of `team`'s starters loaded into `ctx`, one handle per
/// roster slot: a starter's own portrait, or the placeholder the view
/// would draw where the game holds none (the install's own
/// `player-dummy.png` when it serves one, the bundled drawing else);
/// `None` off the eleven, whose markers the picture does not draw.
fn starter_portraits(
    ctx: &egui::Context,
    team: &PictureTeam<'_>,
    reads: &mut GameReads,
) -> Vec<Option<egui::TextureHandle>> {
    let version = team.file.version();
    let starters = &team.team.tactics.starting_eleven;
    let ids: Vec<Option<u32>> = tactics::roster_player_ids(team.file, team.team)
        .into_iter()
        .enumerate()
        .map(|(slot, id)| {
            id.filter(|_| starters.iter().any(|&starter| usize::from(starter) == slot))
        })
        .collect();
    let images = portraits::read_images(team.pes_folder, version, &ids, reads);
    // The install's own player-dummy.png where it holds one, the version's
    // bundled drawing where it does not.
    let dummy = ctx.load_texture(
        "placeholder portrait",
        images
            .placeholder
            .unwrap_or_else(|| portraits::placeholder_image(version)),
        egui::TextureOptions::LINEAR,
    );
    ids.iter()
        .zip(images.portraits)
        .map(|(id, image)| {
            let id = (*id)?;
            Some(match image {
                Some(image) => ctx.load_texture(
                    format!("portrait {id}"),
                    image,
                    egui::TextureOptions::LINEAR,
                ),
                None => dummy.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use egui::epaint::{ClippedShape, Shape};
    use egui::{Color32, Pos2};
    use pes_savefile::fixture_save;
    use pes_savefile::interchange::team_toml::labels::POSITIONS;

    use super::*;

    /// The PES 2021 fixture's /f/, whose three presets have Fluid
    /// formation off and their other two formations copies of Kick-off.
    const KICK_OFF_ALONE: u32 = 718;
    /// The PES 2021 fixture's /2hug/, whose three presets have Fluid
    /// formation on.
    const FLUID: u32 = 783;
    /// The PES 2021 fixture's /gbpen/: presets 1 and 3 have Fluid
    /// formation off, their other two formations holding Kick-off's spots
    /// with players traded; preset 2 has it on.
    const TRADED: u32 = 798;
    /// The PES 2021 fixture's /nepgen/: preset 1 has Fluid formation on,
    /// preset 2 has it off with a formation of a shape of its own, preset
    /// 3 has it off with two of Kick-off's shape.
    const HIDDEN: u32 = 813;
    /// The PES 2021 fixture's /trick/: preset 2's Attack 1 is Anchoring,
    /// its target set to a player whose name is wider than the settings
    /// column's room for a value.
    const TARGETED: u32 = 826;

    /// `version`'s fixture save.
    fn save(version: PesVersion) -> EditFile {
        EditFile::from_bytes(&fixture_save(version)).expect("the fixture save opens")
    }

    /// The window's `theme`, as `theme::install` sets it.
    fn themed(theme: egui::Theme) -> egui::Visuals {
        let ctx = egui::Context::default();
        studio_core::theme::install(&ctx);
        ctx.style_of(theme).visuals.clone()
    }

    /// The window's dark theme.
    fn dark() -> egui::Visuals {
        themed(egui::Theme::Dark)
    }

    /// `team` of `file` with no ruleset and no PES folder.
    fn bare<'a>(file: &'a EditFile, team: &'a TeamEntry) -> PictureTeam<'a> {
        PictureTeam {
            file,
            team,
            rules: None,
            pes_folder: None,
        }
    }

    /// No portraits, the turf `flat` or grained.
    fn without_portraits(flat: bool) -> PictureOptions {
        PictureOptions {
            portraits: false,
            flat,
            settings: false,
        }
    }

    /// `team`'s picture from `file` in the dark theme, with no ruleset
    /// and no portraits.
    fn picture(file: &EditFile, team: &TeamEntry, flat: bool) -> (RgbaImage, Vec<ClippedShape>) {
        paint(
            &bare(file, team),
            &dark(),
            without_portraits(flat),
            &mut GameReads::default(),
        )
    }

    /// `picture` with each preset's settings beside its row, the turf
    /// grained.
    fn settings_picture(file: &EditFile, team: &TeamEntry) -> (RgbaImage, Vec<ClippedShape>) {
        let options = PictureOptions {
            settings: true,
            ..without_portraits(false)
        };
        paint(
            &bare(file, team),
            &dark(),
            options,
            &mut GameReads::default(),
        )
    }

    /// A text the frame painted, as a member sees it.
    #[derive(Debug)]
    struct Placed {
        /// Its left edge.
        left: f32,
        /// Its right edge.
        right: f32,
        /// Its middle, the y it was placed at.
        centre: f32,
        /// What its glyphs read, an ellipsis ending a cut one.
        shown: String,
        /// Its first run's colour.
        colour: Color32,
    }

    /// The texts the frame painted in `area`, in paint order. A text whose
    /// start its clip hides is left out: a marker's long name starts past
    /// its pitch's edge, clipped to its badge.
    fn texts_in(shapes: &[ClippedShape], area: egui::Rect) -> Vec<Placed> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(text) => {
                    let placed = Placed {
                        left: text.pos.x,
                        right: text.pos.x + text.galley.size().x,
                        centre: text.pos.y + text.galley.size().y / 2.0,
                        shown: text.galley.rows.iter().map(|row| row.text()).collect(),
                        colour: text.galley.job.sections[0].format.color,
                    };
                    let start = egui::pos2(placed.left, placed.centre);
                    (clipped.clip_rect.contains(start) && area.contains(start)).then_some(placed)
                }
                _ => None,
            })
            .collect()
    }

    /// `text`'s width at the picture's text size, in the window's fonts.
    fn text_width(text: &str) -> f32 {
        let ctx = egui::Context::default();
        studio_core::theme::install(&ctx);
        let mut width = 0.0;
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            width = ui
                .painter()
                .layout_no_wrap(
                    text.to_owned(),
                    egui::FontId::proportional(TEXT_SIZE),
                    Color32::WHITE,
                )
                .size()
                .x;
        });
        output.drop_without_applying_deltas();
        width
    }

    /// The top-left corner of a picture's grid, under its column heads
    /// when it has them.
    fn grid(heads: bool) -> Pos2 {
        let head = if heads { HEAD_HEIGHT } else { 0.0 };
        egui::pos2(MARGIN + LABEL_WIDTH, MARGIN + TITLE_HEIGHT + head)
    }

    /// The pixel rect of the cell of `row` and `column` in a grid at
    /// `grid`.
    fn cell(grid: Pos2, row: u32, column: u32) -> egui::Rect {
        let step = PITCH + egui::Vec2::splat(GAP);
        egui::Rect::from_min_size(
            grid + egui::vec2(column as f32 * step.x, row as f32 * step.y),
            PITCH,
        )
    }

    /// The texts the frame painted outside the grid at `grid` (the title,
    /// the column heads and the row labels), in paint order, each with
    /// its first run's colour.
    fn chrome_texts(shapes: &[ClippedShape], grid: Pos2) -> Vec<(String, Color32)> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.pos.x < grid.x || text.pos.y < grid.y => Some((
                    text.galley.text().to_owned(),
                    text.galley.job.sections[0].format.color,
                )),
                _ => None,
            })
            .collect()
    }

    /// Asserts where a picture `width` wide places the texts outside its
    /// grid, whose top is at `grid_top`: the title's `name`, `id` and
    /// version on one line, the column heads over the cells when the
    /// picture `has_heads`, and each row's label over its `fluid` line.
    /// Returns how wide the name is.
    fn assert_places(
        shapes: &[ClippedShape],
        (width, grid_top, has_heads): (f32, f32, bool),
        [name, id, fluid]: [&str; 3],
    ) -> f32 {
        let texts: Vec<Placed> = texts_in(shapes, egui::Rect::EVERYTHING)
            .into_iter()
            .filter(|text| text.left < 112.0 || text.centre < grid_top)
            .collect();
        let text = |shown: &str, from: f32| {
            texts
                .iter()
                .find(|text| text.shown == shown && text.centre >= from)
                .unwrap_or_else(|| panic!("no text {shown:?} from {from}: {texts:?}"))
        };
        let at = |what: &str, got: (f32, f32), expected: (f32, f32)| {
            assert!(
                (got.0 - expected.0).abs() <= 0.1 && (got.1 - expected.1).abs() <= 0.1,
                "{what} at {got:?}, {expected:?} expected"
            );
        };
        let title = text(name, 0.0);
        at("the name's left", (title.left, title.centre), (16.0, 31.0));
        let id = text(id, 0.0);
        at(
            "the id's left",
            (id.left, id.centre),
            (title.right + 8.0, 31.0),
        );
        let version = text("PES 2021", 0.0);
        at(
            "the version's right",
            (version.right, version.centre),
            (width - 16.0, 31.0),
        );
        if has_heads {
            for (head, x) in FORMATIONS.iter().zip([272.0, 604.0, 936.0]) {
                let head = text(head, 0.0);
                let middle = (head.left + head.right) / 2.0;
                at("a column head's middle", (middle, head.centre), (x, 57.0));
            }
        }
        for row in 0..3 {
            let top = grid_top + 396.0 * row as f32;
            let label = text(&format!("Preset {}", row + 1), 0.0);
            at(
                "a row label's left",
                (label.left, label.centre),
                (16.0, top + 10.0),
            );
            let line = text(fluid, top);
            at(
                "a Fluid line's left",
                (line.left, line.centre),
                (16.0, top + 25.0),
            );
        }
        title.right - title.left
    }

    /// `version`'s turf texture, `flat` or grained, as the still pitch
    /// loads it: read off a frame of its own.
    fn turf_texture(version: PesVersion, flat: bool) -> egui::ColorImage {
        let file = save(version);
        let team = file.team(KICK_OFF_ALONE).expect("the fixture holds /f/");
        let ctx = egui::Context::default();
        studio_core::theme::install(&ctx);
        let screen = egui::Rect::from_min_size(Pos2::ZERO, PITCH);
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let view = TacticsView::default();
            pitch::still_pitch(
                ui.painter(),
                screen,
                version,
                &team.tactics,
                &view,
                &[],
                flat,
            );
        });
        let turf = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Rect(rect) if rect.fill_texture_id() != egui::TextureId::default() => {
                    Some(rect.fill_texture_id())
                }
                _ => None,
            })
            .expect("the turf, the frame's one textured rect");
        let deltas = output
            .textures_delta
            .set
            .remove(&turf)
            .expect("the turf's delta");
        output.textures_delta.clear();
        let egui::epaint::ImageData::Color(image) = &deltas[0].image;
        (**image).clone()
    }

    /// `texture` drawn over a cell `PITCH` in size and sampled at the
    /// centre of the cell's pixel (`x`, `y`) as the GPU samples it:
    /// between the four nearest texel centres, weighted by distance.
    fn sampled(texture: &egui::ColorImage, x: f32, y: f32) -> [f32; 4] {
        let [width, height] = texture.size;
        let u = (x + 0.5) / PITCH.x * width as f32 - 0.5;
        let v = (y + 0.5) / PITCH.y * height as f32 - 0.5;
        let (left, top) = (u.floor(), v.floor());
        let texel = |x: f32, y: f32| {
            let x = (x.max(0.0) as usize).min(width - 1);
            let y = (y.max(0.0) as usize).min(height - 1);
            texture.pixels[y * width + x].to_array().map(f32::from)
        };
        let (across, down) = (u - left, v - top);
        std::array::from_fn(|channel| {
            let above = texel(left, top)[channel] * (1.0 - across)
                + texel(left + 1.0, top)[channel] * across;
            let below = texel(left, top + 1.0)[channel] * (1.0 - across)
                + texel(left + 1.0, top + 1.0)[channel] * across;
            above * (1.0 - down) + below * down
        })
    }

    /// The pixels of `area` (cell-relative, in the cell at `cell`) whose
    /// centre no shape but the background and the turf reaches: no line,
    /// marker or text, their bounds widened a pixel for the edges' soft
    /// fringe.
    fn bare_turf(shapes: &[ClippedShape], cell: egui::Rect, area: egui::Rect) -> Vec<(u32, u32)> {
        let covers: Vec<egui::Rect> = shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                Shape::Rect(rect) => rect.rect.width() < PITCH.x,
                _ => true,
            })
            .map(|clipped| clipped.shape.visual_bounding_rect().expand(1.0))
            .collect();
        let mut pixels = Vec::new();
        for y in area.top() as u32..area.bottom() as u32 {
            for x in area.left() as u32..area.right() as u32 {
                let centre = cell.min + egui::vec2(x as f32 + 0.5, y as f32 + 0.5);
                if !covers.iter().any(|cover| cover.contains(centre)) {
                    pixels.push((x, y));
                }
            }
        }
        pixels
    }

    /// Asserts `pixel` within 2 of `expected` in every channel.
    fn within_two(pixel: [u8; 4], expected: [f32; 4], what: &str) {
        for (channel, (got, wanted)) in pixel.iter().zip(expected).enumerate() {
            assert!(
                (f32::from(*got) - wanted).abs() <= 2.0,
                "{what}: channel {channel} is {got}, {wanted} expected ({pixel:?})"
            );
        }
    }

    // SE-GUI-87
    #[test]
    fn a_picture_is_a_column_per_fielded_formation_under_its_title() {
        let file = save(PesVersion::Pes21);
        let visuals = dark();
        let (strong, text) = (visuals.strong_text_color(), visuals.text_color());
        let kick_off_alone = file.team(KICK_OFF_ALONE).expect("the fixture holds /f/");
        assert!(
            kick_off_alone.tactics.presets.iter().all(|preset| {
                let [kick_off, others @ ..] = &preset.formations;
                preset.style.fluid == Some(false) && others.iter().all(|other| other == kick_off)
            }),
            "premise: /f/'s presets field Kick-off alone and copy it"
        );
        let (image, shapes) = picture(&file, kick_off_alone, false);
        assert_eq!(
            image.dimensions(),
            (32 + 96 + 320, 32 + 30 + 3 * 384 + 2 * 12),
            "one column"
        );
        let mut expected = vec![
            ("/f/".to_owned(), strong),
            ("718".to_owned(), text),
            ("PES 2021".to_owned(), text),
        ];
        for row in 1..=3 {
            expected.push((format!("Preset {row}"), strong));
            expected.push(("Fluid Off".to_owned(), text));
        }
        assert_eq!(
            chrome_texts(&shapes, grid(false)),
            expected,
            "no column heads"
        );
        let short_name = assert_places(&shapes, (448.0, 46.0, false), ["/f/", "718", "Fluid Off"]);

        let fluid = file.team(FLUID).expect("the fixture holds /2hug/");
        assert!(
            fluid
                .tactics
                .presets
                .iter()
                .all(|preset| preset.style.fluid == Some(true)),
            "premise: /2hug/'s presets are fluid"
        );
        let (image, shapes) = picture(&file, fluid, false);
        assert_eq!(
            image.dimensions(),
            (32 + 96 + 3 * 320 + 2 * 12, 32 + 30 + 22 + 3 * 384 + 2 * 12),
            "three columns, under their heads"
        );
        let mut expected = vec![
            ("/2hug/".to_owned(), strong),
            ("783".to_owned(), text),
            ("PES 2021".to_owned(), text),
        ];
        expected.extend(FORMATIONS.map(|name| (name.to_owned(), strong)));
        for row in 1..=3 {
            expected.push((format!("Preset {row}"), strong));
            expected.push(("Fluid On".to_owned(), text));
        }
        assert_eq!(chrome_texts(&shapes, grid(true)), expected);
        let long_name = assert_places(&shapes, (1112.0, 68.0, true), ["/2hug/", "783", "Fluid On"]);
        assert!(
            long_name > short_name + 10.0,
            "premise: the names differ in width, and the id follows each ({short_name}, \
             {long_name})"
        );

        // A name's colour codes colour the title's runs.
        let mut coded = kick_off_alone.clone();
        coded.name = "/\x11cb7bec5fff\x11d/".to_owned();
        let (_, shapes) = picture(&file, &coded, false);
        let title = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text() == "/f/" => Some(text.galley.clone()),
                _ => None,
            })
            .expect("the title's name");
        let runs: Vec<Color32> = title
            .job
            .sections
            .iter()
            .map(|section| section.format.color)
            .collect();
        assert_eq!(runs, [strong, Color32::from_rgb(0xb7, 0xbe, 0xc5), strong]);
    }

    // SE-GUI-87
    #[test]
    fn a_picture_s_turf_is_the_view_s_and_a_hidden_formation_recedes() {
        let file = save(PesVersion::Pes21);
        let team = file.team(HIDDEN).expect("the fixture holds /nepgen/");
        let [first, second, third] = &team.tactics.presets;
        assert_eq!(first.style.fluid, Some(true), "premise: preset 1 is fluid");
        assert_eq!(second.style.fluid, Some(false), "premise: preset 2 is not");
        assert!(
            !same_shape(&second.formations[2], &second.formations[0]),
            "premise: preset 2's Out-of-possession has a shape of its own"
        );
        assert_eq!(third.style.fluid, Some(false), "premise: preset 3 is not");
        assert!(
            third.formations[1..]
                .iter()
                .all(|other| same_shape(other, &third.formations[0])),
            "premise: preset 3's other two have Kick-off's shape"
        );
        let background = dark().panel_fill.to_array().map(f32::from);
        let grid = grid(true);
        // A patch of each cell clear of the penalty boxes and the halfway
        // line: the markers in it are left out pixel by pixel.
        let patch = egui::Rect::from_min_max(egui::pos2(4.0, 100.0), egui::pos2(316.0, 160.0));
        for flat in [false, true] {
            let turf = turf_texture(PesVersion::Pes21, flat);
            let (image, shapes) = picture(&file, team, flat);
            // Preset 3's row draws Kick-off alone: the room beside it is
            // the background's.
            let empty = cell(grid, 2, 1);
            let panel = dark().panel_fill.to_array();
            for y in empty.top() as u32..empty.bottom() as u32 {
                for x in empty.left() as u32..empty.right() as u32 {
                    assert_eq!(
                        image.get_pixel(x, y).0,
                        panel,
                        "preset 3's In-possession room, flat {flat}, ({x}, {y})"
                    );
                }
            }
            for (row, column, opacity, what) in [
                (0, 0, 1.0, "preset 1's Kick-off"),
                (0, 1, 1.0, "preset 1's fluid In-possession"),
                (1, 0, 1.0, "preset 2's Kick-off"),
                (1, 1, HIDDEN_OPACITY, "preset 2's hidden In-possession"),
                (1, 2, HIDDEN_OPACITY, "preset 2's hidden Out-of-possession"),
            ] {
                let cell = cell(grid, row, column);
                let pixels = bare_turf(&shapes, cell, patch);
                assert!(pixels.len() > 1000, "{what}: {} bare pixels", pixels.len());
                for (x, y) in pixels {
                    let expected: [f32; 4] = std::array::from_fn(|channel| {
                        sampled(&turf, x as f32, y as f32)[channel] * opacity
                            + background[channel] * (1.0 - opacity)
                    });
                    let pixel = image
                        .get_pixel(cell.left() as u32 + x, cell.top() as u32 + y)
                        .0;
                    within_two(pixel, expected, &format!("{what}, flat {flat}, ({x}, {y})"));
                }
            }
        }
    }

    // SE-GUI-110
    #[test]
    fn a_picture_draws_the_install_s_pitch_with_portraits_off() {
        let file = save(PesVersion::Pes21);
        let team = file.team(KICK_OFF_ALONE).expect("the fixture holds /f/");
        let folder = crate::test_support::pes_folder("picture_pitch_pes", &[]);
        crate::test_support::game_pitch(&folder);
        let reads = &mut GameReads::default();
        let pitch = portraits::read_pitch(Some(&folder), PesVersion::Pes21, reads)
            .expect("the install's pitch");
        let picture = PictureTeam {
            pes_folder: Some(&folder),
            ..bare(&file, team)
        };
        // A patch of the first cell clear of the lines and the markers,
        // as `a_picture_s_turf_is_the_view_s` takes it.
        let patch = egui::Rect::from_min_max(egui::pos2(4.0, 100.0), egui::pos2(316.0, 160.0));
        let cell = cell(grid(false), 0, 0);
        let painted = turf_texture(PesVersion::Pes21, true);

        for flat in [false, true] {
            portraits::take_install_reads();
            let (image, shapes) = paint(
                &picture,
                &dark(),
                without_portraits(flat),
                &mut GameReads::default(),
            );
            let read = portraits::take_install_reads();
            assert_eq!(
                read.is_empty(),
                flat,
                "a flat picture reads nothing: {read:?}"
            );
            let pixels = bare_turf(&shapes, cell, patch);
            assert!(pixels.len() > 100, "flat {flat}: bare turf pixels");
            for &(x, y) in pixels.iter().take(40) {
                let pixel = image
                    .get_pixel(cell.left() as u32 + x, cell.top() as u32 + y)
                    .0;
                let turf = if flat { &painted } else { &pitch };
                within_two(
                    pixel,
                    sampled(turf, x as f32, y as f32),
                    &format!("flat {flat}, ({x}, {y})"),
                );
            }
        }
    }

    // SE-GUI-87
    #[test]
    fn a_flat_picture_paints_each_band_one_colour_in_a_smaller_file() {
        let file = save(PesVersion::Pes21);
        let team = file.team(TRADED).expect("the fixture holds /gbpen/");
        let cell = cell(grid(true), 0, 0);
        // Inside PES 2021's second band (34.9 to 69.8), left of the penalty
        // box.
        let band = egui::Rect::from_min_max(egui::pos2(2.0, 38.0), egui::pos2(76.0, 66.0));
        let colours = |image: &RgbaImage, pixels: &[(u32, u32)]| {
            let mut colours: Vec<[u8; 4]> = pixels
                .iter()
                .map(|&(x, y)| {
                    image
                        .get_pixel(cell.left() as u32 + x, cell.top() as u32 + y)
                        .0
                })
                .collect();
            colours.sort_unstable();
            colours.dedup();
            colours
        };
        let png = |flat: bool| {
            let image = formations_picture(
                &bare(&file, team),
                &dark(),
                without_portraits(flat),
                &mut GameReads::default(),
            );
            let mut bytes = std::io::Cursor::new(Vec::new());
            image
                .write_to(&mut bytes, image::ImageFormat::Png)
                .expect("a picture encodes");
            bytes.into_inner().len()
        };
        let (grained, shapes) = picture(&file, team, false);
        let pixels = bare_turf(&shapes, cell, band);
        assert!(pixels.len() > 500, "{} bare pixels", pixels.len());
        assert!(
            colours(&grained, &pixels).len() > 1,
            "premise: the grained band's pixels differ"
        );
        let (flat, shapes) = picture(&file, team, true);
        assert_eq!(bare_turf(&shapes, cell, band), pixels, "the same markers");
        assert_eq!(colours(&flat, &pixels).len(), 1, "one colour");
        let (grained, flat) = (png(false), png(true));
        assert!(
            flat < grained,
            "the flat PNG, {flat} bytes, under {grained}"
        );
    }

    // SE-GUI-87
    #[test]
    fn a_pes_2015_picture_draws_kick_off_alone_with_no_fluid_line() {
        let file = save(PesVersion::Pes15);
        let team = file.team(KICK_OFF_ALONE).expect("the fixture holds /f/");
        let (image, shapes) = picture(&file, team, false);
        assert_eq!(
            image.dimensions(),
            (32 + 96 + 320, 32 + 30 + 3 * 384 + 2 * 12),
            "one column: every row draws Kick-off alone"
        );
        let texts: Vec<String> = chrome_texts(&shapes, grid(false))
            .into_iter()
            .map(|(text, _)| text)
            .collect();
        assert_eq!(
            texts,
            ["/f/", "718", "PES 2015", "Preset 1", "Preset 2", "Preset 3"]
        );
    }

    // SE-GUI-87
    #[test]
    fn a_formation_of_kick_off_s_shape_is_not_drawn() {
        let file = save(PesVersion::Pes21);
        let traded = file.team(TRADED).expect("the fixture holds /gbpen/");
        let [first, _, third] = &traded.tactics.presets;
        for (preset, which) in [(first, "preset 1"), (third, "preset 3")] {
            assert_eq!(
                preset.style.fluid,
                Some(false),
                "premise: {which} is not fluid"
            );
            assert!(
                preset.formations[1..]
                    .iter()
                    .any(|other| *other != preset.formations[0]),
                "premise: {which} holds a formation unequal to Kick-off"
            );
            assert_eq!(pictured_formations(preset), [0], "{which}");
        }
        let [kick_off, in_possession, _] = &first.formations;
        assert!(
            in_possession.players.iter().any(|slot| {
                kick_off.players.iter().any(|spot| {
                    (spot.x, spot.y) == (slot.x, slot.y) && spot.position != slot.position
                })
            }),
            "premise: preset 1 labels one of Kick-off's spots otherwise"
        );

        // One spot moved: 3 across and 3 down keeps the shape, 4 down
        // makes one of its own.
        let amf = in_possession.players[8];
        assert_eq!(
            (POSITIONS[usize::from(amf.position)], amf.x, amf.y),
            ("AMF", 37, 30),
            "premise: slot 8 of preset 1's In-possession"
        );
        for (x, y, expected) in [(40, 27, &[0][..]), (37, 26, &[0, 1, 2][..])] {
            let mut moved = first.clone();
            moved.formations[1].players[8].x = x;
            moved.formations[1].players[8].y = y;
            assert_eq!(pictured_formations(&moved), expected, "AMF at ({x}, {y})");
        }

        // A pairing a greedy pick misses: In-possession's slot 9 stands
        // within 3 of both Kick-off spots 9 and 10, its slot 10 within 3 of
        // spot 9 alone. The greedy pick takes spot 9 for slot 9 and leaves
        // slot 10 none; the backtracking one pairs slot 9 with spot 10.
        let mut crowded = file
            .team(KICK_OFF_ALONE)
            .expect("the fixture holds /f/")
            .tactics
            .presets[0]
            .clone();
        let corner = |x: u8| FormationSlot {
            position: 9,
            x,
            y: 47,
        };
        assert!(
            crowded.formations[0].players[..9]
                .iter()
                .all(|slot| slot.x.abs_diff(92) > 4 || slot.y.abs_diff(47) > 4),
            "premise: no other Kick-off spot near the corner"
        );
        crowded.formations[0].players[9] = corner(92);
        crowded.formations[0].players[10] = corner(90);
        crowded.formations[1] = crowded.formations[0].clone();
        crowded.formations[2] = crowded.formations[0].clone();
        crowded.formations[1].players[10] = corner(94);
        let spots = &crowded.formations[0].players;
        let mut free = [true; 11];
        let greedy_pairs = crowded.formations[1].players.iter().all(|slot| {
            match spots.iter().enumerate().find(|(index, spot)| {
                free[*index]
                    && slot.x.abs_diff(spot.x) <= SHAPE_TOLERANCE
                    && slot.y.abs_diff(spot.y) <= SHAPE_TOLERANCE
            }) {
                Some((index, _)) => {
                    free[index] = false;
                    true
                }
                None => false,
            }
        });
        assert!(
            !greedy_pairs,
            "premise: a greedy pick pairs slot 9 with spot 9 and fails on slot 10"
        );
        assert_eq!(pictured_formations(&crowded), [0]);
    }

    /// The texts of a picture's Automatic settings line: those under the
    /// grid, in its foot's room.
    fn foot_texts(image: &RgbaImage, shapes: &[ClippedShape]) -> Vec<Placed> {
        let (width, height) = (image.width() as f32, image.height() as f32);
        texts_in(
            shapes,
            egui::Rect::from_min_max(
                egui::pos2(0.0, height - MARGIN - FOOT_HEIGHT),
                egui::pos2(width, height),
            ),
        )
    }

    // SE-GUI-88
    #[test]
    fn a_settings_picture_lists_each_preset_s_settings_beside_its_row() {
        let file = save(PesVersion::Pes21);
        let visuals = dark();
        let (strong, text) = (visuals.strong_text_color(), visuals.text_color());
        let team = file.team(TARGETED).expect("the fixture holds /trick/");
        let attack = team.tactics.presets[1]
            .attack_instructions
            .expect("PES 2021 stores instructions")[0];
        let target = file
            .player(team.roster[usize::from(attack.player)].player_id)
            .expect("the target's player");
        let target = display_name(&target.name);
        assert_eq!(
            target, "xXThe Dark Bullet Wandering Oscuro DExitXx",
            "premise: preset 2's Attack 1 targets him"
        );
        let room = SETTINGS_WIDTH - VALUE_X;
        assert!(
            text_width(&format!("\u{21B3} {target}")) > room,
            "premise: his name is wider than a value's room"
        );
        assert!(
            text_width("Attacking Full-Backs") < room,
            "the widest fixed value fits uncut"
        );

        let (plain, _) = picture(&file, team, false);
        let (image, shapes) = settings_picture(&file, team);
        assert_eq!(
            image.dimensions(),
            (plain.width() + 12 + 240, plain.height() + 30),
            "the column's gap and width, the foot's height"
        );

        // Each row's column starts level with its Preset label.
        let column = plain.width() as f32 - MARGIN + GAP;
        let in_row = |row: u32| {
            let cell = cell(grid(true), row, 0);
            let area = egui::Rect::from_min_max(
                egui::pos2(column, cell.top()),
                egui::pos2(image.width() as f32, cell.bottom()),
            );
            texts_in(&shapes, area)
                .into_iter()
                .map(|placed| {
                    let centre = (placed.centre * 100.0).round() / 100.0;
                    (placed.left, centre, placed.shown, placed.colour)
                })
                .collect::<Vec<_>>()
        };
        for row in 0..3 {
            let top = cell(grid(true), row, 0).top() + LABEL_TOP;
            assert_eq!(
                in_row(row)[0],
                (column, top, "Formation settings".to_owned(), strong),
                "row {row}"
            );
        }
        // Preset 2's, line by line: a gap is half a line.
        let top = cell(grid(true), 1, 0).top() + LABEL_TOP;
        let line =
            |at: f32, x: f32, words: &str, colour| (x, top + at * LINE, words.to_owned(), colour);
        let heading = |at, words| line(at, column, words, strong);
        let setting = |at, label, value| {
            [
                line(at, column, label, text),
                line(at, column + VALUE_X, value, strong),
            ]
        };
        let mut expected = vec![heading(0.0, "Formation settings")];
        for (at, label, value) in [
            (1.0, "Attacking styles", "Counter Attack"),
            (2.0, "Build up", "Short-pass"),
            (3.0, "Attacking area", "Centre"),
            (4.0, "Positioning", "Maintain"),
            (5.0, "Support range", "4"),
            (6.0, "Auto attack level", "Medium"),
            (7.5, "Defensive styles", "Frontline Pressure"),
            (8.5, "Containment area", "Middle"),
            (9.5, "Pressuring", "Conservative"),
            (10.5, "Defensive line", "5"),
            (11.5, "Compactness", "5"),
            (12.5, "Auto defence level", "Medium"),
        ] {
            expected.extend(setting(at, label, value));
        }
        expected.push(heading(14.0, "Advanced instructions"));
        expected.extend(setting(15.0, "Attack 1", "Anchoring"));
        expected.push(line(
            16.0,
            column + VALUE_X,
            "\u{21B3} xXThe Dark Bulle\u{2026}",
            strong,
        ));
        for (at, label) in [(17.0, "Attack 2"), (18.0, "Defence 1"), (19.0, "Defence 2")] {
            expected.extend(setting(at, label, "Unassigned"));
        }
        assert_eq!(in_row(1), expected);
        let cut = texts_in(&shapes, egui::Rect::EVERYTHING)
            .into_iter()
            .find(|placed| placed.shown.starts_with('\u{21B3}'))
            .expect("the target's line");
        assert!(cut.right - cut.left <= room, "{cut:?} fits its room");

        // The Automatic settings under the grid: 16 points after the
        // heading and each value, 6 after a label.
        let foot = foot_texts(&image, &shapes);
        let words: Vec<(&str, Color32)> = foot
            .iter()
            .map(|placed| (placed.shown.as_str(), placed.colour))
            .collect();
        assert_eq!(
            words,
            [
                ("Automatic settings", strong),
                ("Substitution", text),
                ("OFF", strong),
                ("Preset change", text),
                ("Off", strong),
                ("Offside trap", text),
                ("Off", strong),
                ("Attack/defence levels", text),
                ("Off", strong),
            ]
        );
        let bottom = cell(grid(true), 2, 0).bottom();
        assert_eq!(foot[0].left, MARGIN);
        for placed in &foot {
            assert_eq!(
                (placed.centre * 100.0).round() / 100.0,
                bottom + FOOT_HEIGHT / 2.0 + FOOT_NUDGE,
                "{placed:?}"
            );
        }
        for (index, pair) in foot.windows(2).enumerate() {
            let gap = if index % 2 == 0 {
                PAIR_GAP
            } else {
                PAIR_LABEL_GAP
            };
            assert_eq!(pair[1].left, pair[0].right + gap, "{pair:?}");
        }
    }

    // SE-GUI-88
    #[test]
    fn a_pes_2016_settings_picture_has_no_instructions_and_three_automatic_settings() {
        let file = save(PesVersion::Pes16);
        let team = file.team(KICK_OFF_ALONE).expect("the fixture holds /f/");
        let (image, shapes) = settings_picture(&file, team);
        let shown: Vec<String> = texts_in(&shapes, egui::Rect::EVERYTHING)
            .into_iter()
            .map(|placed| placed.shown)
            .collect();
        assert!(
            shown.iter().any(|text| text == "Formation settings"),
            "premise: the column is drawn"
        );
        assert!(!shown.iter().any(|text| text == "Advanced instructions"));
        let foot: Vec<String> = foot_texts(&image, &shapes)
            .into_iter()
            .map(|placed| placed.shown)
            .collect();
        assert_eq!(
            foot,
            [
                "Automatic settings",
                "Substitution",
                "OFF",
                "Preset change",
                "Off",
                "Offside trap",
                "Off"
            ]
        );
    }

    // A starter the CPKs hold no portrait of draws the game's own
    // `player-dummy.png` where the install has one: here the base CPK's
    // (`Data/dt15_x64.cpk` for PES 2021), read back out of the texture the
    // starter's handle carries. The first substitute starts in the first
    // player's place, so the starters are not the roster's first eleven;
    // the players off the eleven have no texture.
    #[test]
    fn a_portraitless_starter_s_picture_draws_the_games_dummy() {
        let file = save(PesVersion::Pes21);
        let mut entry = file
            .team(KICK_OFF_ALONE)
            .expect("the fixture holds /f/")
            .clone();
        assert_eq!(
            entry.tactics.starting_eleven,
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            "premise: the first eleven of the roster start"
        );
        entry.tactics.starting_eleven[0] = 11;
        let entry = &entry;
        let colour = [255, 0, 255, 255];
        let dummy = crate::test_support::dummy_png(colour);
        let folder = crate::test_support::pes_folder("pictures_games_dummy", &[]);
        crate::test_support::base_cpk(
            &folder,
            "dt15_x64.cpk",
            &[(
                "common/render/symbol/blank/player-dummy.png",
                dummy.as_slice(),
            )],
        );
        let team = PictureTeam {
            pes_folder: Some(&folder),
            ..bare(&file, entry)
        };
        assert_ne!(
            portraits::placeholder_image(PesVersion::Pes21).pixels[64 * 128 + 64].to_array(),
            colour,
            "premise: the bundled drawing's centre differs"
        );

        let ctx = egui::Context::default();
        let handles = starter_portraits(&ctx, &team, &mut GameReads::default());
        let ids = tactics::roster_player_ids(&file, entry);
        assert!(
            ids[0].is_some() && ids[12].is_some(),
            "premise: players off the eleven on both sides of it"
        );
        assert_eq!(handles.len(), ids.len(), "a place per roster slot");
        for (slot, handle) in handles.iter().enumerate() {
            assert_eq!(
                handle.is_some(),
                (1..=11).contains(&slot),
                "a texture for the starters alone, slot {slot}"
            );
        }
        let slot = usize::from(entry.tactics.starting_eleven[0]);
        let handle = handles[slot].as_ref().expect("a texture for the starter");
        let mut delta = ctx.tex_manager().write().take_delta();
        let image = {
            let egui::epaint::ImageData::Color(image) = &delta
                .set
                .get(&handle.id())
                .expect("the starter's texture delta")[0]
                .image;
            std::sync::Arc::clone(image)
        };
        delta.clear();
        assert_eq!(image.size, [128, 128]);
        assert_eq!(
            image.pixels[64 * 128 + 64].to_array(),
            colour,
            "the install's dummy, not the bundled drawing"
        );
    }

    // A starter the CPKs hold a portrait of is drawn with it: the picture
    // differs from the one drawn from an install without it at his marker, in
    // every cell, and nowhere else.
    #[test]
    fn a_starter_s_own_portrait_is_drawn_at_his_marker() {
        const FACES: &[u8] = include_bytes!("../../../tests/fixtures/portraits/75823_faces.dds");
        let file = save(PesVersion::Pes21);
        let mut entry = file.team(758).expect("the fixture holds 758").clone();
        let slot = entry
            .roster
            .iter()
            .position(|slot| slot.player_id == 75823)
            .expect("premise: 75823 is on it");
        let slot = u8::try_from(slot).expect("a roster slot");
        assert!(
            !entry.tactics.starting_eleven.contains(&slot),
            "premise: he does not start, so no other marker is his"
        );
        entry.tactics.starting_eleven[0] = slot;
        for preset in &mut entry.tactics.presets {
            preset.style.fluid = Some(true);
            for formation in &preset.formations {
                assert_eq!(formation.players[0].position, 0, "premise: the keeper");
            }
        }
        let options = PictureOptions {
            portraits: true,
            ..without_portraits(true)
        };
        let path = pes_savefile::portrait::portrait_path(PesVersion::Pes21, 75823);
        let entries: &[(&str, &[u8])] = &[(path.as_str(), FACES)];
        let drawn = |test: &str, entries| {
            let folder = crate::test_support::pes_folder(test, &[("4cc_40_faces.cpk", entries)]);
            let team = PictureTeam {
                pes_folder: Some(&folder),
                ..bare(&file, &entry)
            };
            formations_picture(&team, &dark(), options, &mut GameReads::default())
        };
        let own = drawn("pictures_own_portrait", entries);
        let placeholder = drawn("pictures_no_portrait", &[]);
        assert_eq!(own.dimensions(), placeholder.dimensions());

        // The keeper's marker: 50 wide, from 57 above his spot to 20 below.
        let grid = grid(true);
        let mut markers = Vec::new();
        for row in 0..3 {
            for column in 0..3 {
                let spot = cell(grid, row, column).min + egui::vec2(160.0, 358.5);
                markers.push(egui::Rect::from_min_max(
                    spot - egui::vec2(25.0, 57.0),
                    spot + egui::vec2(25.0, 20.0),
                ));
            }
        }
        let mut differing = [0; 9];
        for (x, y, pixel) in own.enumerate_pixels() {
            if pixel != placeholder.get_pixel(x, y) {
                let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                let marker = markers
                    .iter()
                    .position(|marker| marker.contains(at))
                    .unwrap_or_else(|| panic!("a pixel off his markers differs, at {at:?}"));
                differing[marker] += 1;
            }
        }
        assert!(
            differing.iter().all(|&count| count > 500),
            "his portrait in every cell: {differing:?}"
        );
    }

    // A picture has the window's look: on the light theme its ground and its
    // texts are the light theme's, not those of the dark one egui starts on.
    #[test]
    fn a_picture_is_painted_in_the_windows_theme() {
        let file = save(PesVersion::Pes21);
        let team = file.team(KICK_OFF_ALONE).expect("/f/");
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let visuals = themed(theme);
            let (image, shapes) = paint(
                &bare(&file, team),
                &visuals,
                without_portraits(true),
                &mut GameReads::default(),
            );
            assert_eq!(
                image.get_pixel(0, 0).0,
                visuals.panel_fill.to_srgba_unmultiplied(),
                "the ground on {theme:?}"
            );
            let preset = ("Preset 1".to_owned(), visuals.strong_text_color());
            let texts = chrome_texts(&shapes, grid(false));
            assert!(
                texts.contains(&preset),
                "{preset:?} on {theme:?}: {texts:?}"
            );
        }
    }

    #[test]
    fn a_picture_s_file_name_is_the_name_a_file_can_hold() {
        for (raw_name, expected) in [
            ("/f/", "f.png"),
            // No team's name is made of these alone.
            (r#" /\:*?"<>| "#, "718.png"),
        ] {
            assert_eq!(picture_file_name(KICK_OFF_ALONE, raw_name), expected);
        }
    }

    /// The stroked 1.5-point rects painted inside `area` in `colour`.
    fn outlines_in(shapes: &[ClippedShape], area: egui::Rect, colour: Color32) -> usize {
        shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                Shape::Rect(rect) => {
                    rect.stroke.width == 1.5
                        && rect.stroke.color == colour
                        && area.contains_rect(rect.rect)
                }
                _ => false,
            })
            .count()
    }

    // A formation picture's badges carry the active ruleset's medal
    // outlines: PES 2017's team 734 under the official ruleset paints
    // two gold and two silver 1.5-point outlines inside its first pitch
    // — the two of each its starters hold, the split the Tactics
    // view's tests pin as `TEAM_734_MEDALS` — and the same team with
    // no ruleset paints none in either colour.
    #[test]
    fn a_picture_s_badges_outline_in_the_medal_colours() {
        let file = save(PesVersion::Pes17);
        let team = file.team(734).expect("the fixture holds team 734");
        let rules = aatf::Rules::official();
        let ruled = PictureTeam {
            rules: Some(&rules),
            ..bare(&file, team)
        };
        let visuals = dark();
        let palette = studio_core::theme::palette(&visuals);
        let (_, shapes) = paint(
            &ruled,
            &visuals,
            without_portraits(false),
            &mut GameReads::default(),
        );
        // The first pitch's cell, placed as `paint` places the grid.
        let rows = team.tactics.presets.each_ref().map(pictured_formations);
        let columns = if rows.iter().all(|formations| formations.len() == 1) {
            1
        } else {
            FORMATIONS.len()
        };
        let head = if columns > 1 { HEAD_HEIGHT } else { 0.0 };
        let first = cell(
            egui::pos2(MARGIN + LABEL_WIDTH, MARGIN + TITLE_HEIGHT + head),
            0,
            0,
        );
        for (colour, want, medal) in [
            (palette.medal_gold, 2, "gold"),
            (palette.medal_silver, 2, "silver"),
        ] {
            assert_eq!(
                outlines_in(&shapes, first, colour),
                want,
                "the {medal} outlines inside the first pitch"
            );
        }

        let (image, shapes) = paint(
            &bare(&file, team),
            &visuals,
            without_portraits(false),
            &mut GameReads::default(),
        );
        let whole = egui::Rect::from_min_size(
            Pos2::ZERO,
            egui::vec2(image.width() as f32, image.height() as f32),
        );
        for (colour, medal) in [
            (palette.medal_gold, "gold"),
            (palette.medal_silver, "silver"),
        ] {
            assert_eq!(
                outlines_in(&shapes, whole, colour),
                0,
                "no ruleset, no {medal} outline"
            );
        }
    }
}
