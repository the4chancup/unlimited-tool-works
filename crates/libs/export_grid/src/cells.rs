//! A grid cell: what it shows, and the colours that paint it — its state's, or its
//! size's in the Sizes colouring (the draft's `COLOURS`, `OUTLINES`, `labelColour` and
//! `sizeFill`).

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, ColorImage};
use studio_core::Message;
use studio_core::theme::{Palette, palette};

/// What a cell's fill says about its folder or file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    /// Not checked yet: the theme's field colour, the darkest fill in the dark theme and white in
    /// the light one.
    Unchecked,
    /// Being checked: the strong text colour, the panel's inverse.
    Checking,
    /// Checked from an archive's listing, its contents not read: blue.
    PartialOk,
    /// Checked through its files: purple.
    FullOk,
    /// Compiled: green.
    Done,
    /// Compiled with warnings: amber.
    DoneWithWarnings,
    /// Compiled with errors: red.
    DoneWithErrors,
    /// Its export will not compile: no fill, a dashed red edge and red text.
    Blocked,
}

/// The ring that the worst finding of a cell draws inside it, over its fill: a check's or a run's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outline {
    /// A Warning: amber.
    Warning,
    /// An Error: red.
    Error,
}

/// Which kind of cell a size belongs to: each has its own thresholds in the
/// Sizes colouring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeKind {
    /// A player cell: his folder plus the shared folders he links to.
    Player,
    /// The portraits cell.
    Portraits,
    /// A kit cell: its folder plus what it takes from `all/`.
    Kit,
    /// The team label: the whole export.
    Export,
}

/// A cell's size on disk and in video memory, measured by the tool's check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSize {
    /// Which kind of cell it is, picking the thresholds it is coloured by.
    pub kind: SizeKind,
    /// Its size in bytes.
    pub disk: u64,
    /// Its size in the game's video memory, in bytes; `None` for a cell the
    /// check did not measure in that unit.
    pub vram: Option<u64>,
}

impl CellSize {
    /// The cell's size in `unit`, `None` where it was not measured in it.
    pub fn bytes(self, unit: Unit) -> Option<u64> {
        match unit {
            Unit::Disk => Some(self.disk),
            Unit::Vram => self.vram,
        }
    }
}

/// What a cell's window says of its size beside the totals ([`CellSize`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SizeDetail {
    /// How many textures its size in video memory counts as DXT5 without knowing.
    pub assumed_dxt5: usize,
    /// The shared folders its size takes in.
    pub shared: Vec<NamedSize>,
    /// The largest files in it or, for a team label, the largest players, largest first.
    pub largest: Vec<NamedSize>,
}

/// A file or a folder with its size on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSize {
    /// The name its line shows.
    pub name: String,
    /// Its size on disk, in bytes.
    pub disk: u64,
}

/// The unit a cell's size is measured in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Unit {
    /// The files' size on disk.
    #[default]
    Disk,
    /// The textures' and models' size in the game's video memory, and any other file's size
    /// on disk.
    Vram,
}

/// What the grid's cells are coloured by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Colouring {
    /// Each cell's check and compile state (the default).
    #[default]
    Status,
    /// Each cell's size in the painting's unit against its kind's thresholds, green to red. A
    /// cell's detail window then gives its sizes too.
    Sizes,
}

/// Which rows a check in flight is reading.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Checking<'a> {
    /// No check is in flight.
    #[default]
    NoRow,
    /// Every row.
    EveryRow,
    /// The rows with these keys ([`crate::Row::key`]). The set is empty while the tool does
    /// not know yet which rows its check reads.
    Rows(&'a BTreeSet<String>),
}

impl Checking<'_> {
    /// Whether the row keyed `row` is among them.
    pub(crate) fn reads(self, row: &str) -> bool {
        match self {
            Checking::NoRow => false,
            Checking::EveryRow => true,
            Checking::Rows(keys) => keys.contains(row),
        }
    }
}

/// How the grid paints its cells, and what is in flight while it does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Painting<'a> {
    /// The rows being checked. In Status, their cells holding no run's outcome take the
    /// Checking colours (`shown`); in Sizes, those cells keep their sizes' colours. In both,
    /// their ID cells take the Checking colours and offer no field, and their buttons that
    /// wait ([`crate::GridButton::waits`]) and their choices ([`crate::Row::choice`]) are
    /// greyed. A row that is off keeps its grey through all of it ([`crate::Row::off`]).
    pub checking: Checking<'a>,
    /// A run of the tool's is in flight: every row's buttons that wait, and its choice, are
    /// greyed.
    pub running: bool,
    /// What the cells are coloured by.
    pub colouring: Colouring,
    /// The unit a size is measured in when `colouring` is [`Colouring::Sizes`].
    pub unit: Unit,
}

/// How much room a cell takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    /// One square position.
    Square,
    /// A wide cell, for a count or a word (`23/23`, `Note`): one column of a group of wide
    /// columns, or two columns of a group of square ones.
    Wide,
}

/// The size a cell's text is drawn at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSize {
    /// The cells' usual size.
    Usual,
    /// A word cell's smaller size (the draft's `word`).
    Word,
    /// A worn boots or gloves ID's smallest size (the draft's `id4`).
    Id,
}

/// A kit's menu icon as its cell shows it: the icon's pattern drawn in the kit's two menu
/// colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KitIcon {
    /// The icon's number, 0 to 23 (`color_tools::icon` draws each).
    pub number: u8,
    /// The kit's two menu colours, first then second.
    pub colors: [Color32; 2],
}

/// One cell: its text, its state, its ring, the findings it stands for, and the folder its
/// detail window names and opens.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// What the cell shows: a slot number, a kit's name, a count or a word.
    pub text: String,
    /// What its fill says.
    pub state: CellState,
    /// The ring of its worst Warning or Error; `None` without one.
    pub outline: Option<Outline>,
    /// The findings the cell stands for, in the order the tool found them.
    pub messages: Vec<Message>,
    /// How much room it takes.
    pub width: Width,
    /// Where the cell's files are, as its detail window prints it above the state: a
    /// folder inside the export (`Players/05 - Bob`), or the export's own name for its label.
    pub place: String,
    /// The detail window's title for this cell; `None` takes the grid's own: the team,
    /// then the cell's text or its column group's title.
    pub title: Option<String>,
    /// The old paths the cell is read from, each a line under the window's `From`, some with
    /// a remark after the path; empty draws no `From`.
    pub from: Vec<String>,
    /// The line under the window's `To`, which says where the cell's files go, or that they
    /// go nowhere; `None` draws no `To`.
    pub to: Option<String>,
    /// The window's own paragraphs between `To` and the findings, each wrapped on
    /// its own.
    pub notes: Vec<String>,
    /// What the file manager opens for this cell; `None` for a cell with no one folder to
    /// open.
    pub open: Option<Open>,
    /// The pictures its detail window shows in the box at its top.
    pub top: TopBox,
    /// A kit cell's menu icon once its colours are known; `None` on every other cell.
    pub kit_icon: Option<KitIcon>,
    /// The size its text is drawn at.
    pub text_size: TextSize,
    /// The egui time (`ui.ctx().input(|i| i.time)`, seconds) at which a frame first found the
    /// cell being worked on; `None` for a cell nothing works on, which draws no sweep bar.
    pub processing_since: Option<f64>,
    /// The cell's size on disk and in video memory, which the Sizes colouring paints
    /// in the painting's unit; `None` for a cell never measured.
    pub size: Option<CellSize>,
    /// What its detail window says of `size` in the Sizes colouring.
    pub size_detail: SizeDetail,
    /// What it shows is the run's, whether or not the check had it too: a task of its folder
    /// failed, the run found something in it, or the run left it unwritten. A check after the
    /// run draws it as it is. A done state needs no such mark.
    pub from_run: bool,
}

impl Cell {
    /// A square cell showing `text` in `state`, with no ring, no finding, no folder and
    /// nothing in its window's top box.
    pub fn new(text: impl Into<String>, state: CellState) -> Cell {
        Cell {
            text: text.into(),
            state,
            outline: None,
            messages: Vec::new(),
            width: Width::Square,
            place: String::new(),
            title: None,
            from: Vec::new(),
            to: None,
            notes: Vec::new(),
            open: None,
            top: TopBox::Empty,
            kit_icon: None,
            text_size: TextSize::Usual,
            processing_since: None,
            size: None,
            size_detail: SizeDetail::default(),
            from_run: false,
        }
    }
}

/// A picture a cell's top box shows: a file of an export, which the tool reads unless it
/// already holds the picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFile {
    /// The export's folder or archive.
    pub export: PathBuf,
    /// The file inside it (an entry, in an archive), `/`-separated as the export's listing
    /// spells it.
    pub path: String,
    /// The picture itself, when the tool already holds it; `None` when it is to be read from
    /// the file.
    pub kept: Option<Arc<ColorImage>>,
}

impl Hash for PictureFile {
    // `kept` is left out: hashing it would read every pixel at each lookup. Equal files still
    // hash alike, as a hash must. Two that differ in `kept` alone share a hash, and `==` tells
    // them apart.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.export.hash(state);
        self.path.hash(state);
    }
}

/// What the box at the top of a cell's detail window holds. A logo `None` reads "No logo"
/// where the logo would be.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum TopBox {
    /// Nothing: the box stays empty.
    #[default]
    Empty,
    /// A kit's main texture, fitted inside the box.
    Picture(PictureFile),
    /// A team's logo, or a referee export's marker, fitted inside the box.
    Logo(Option<PictureFile>),
    /// A player: his portrait in the bottom-left corner, the logo in the bottom-right one.
    Player {
        /// His portrait; `None` leaves the corner empty.
        portrait: Option<PictureFile>,
        /// The export's logo.
        logo: Option<PictureFile>,
    },
    /// The portraits cell: a 6 × 4 grid, the logo in the last tile.
    Portraits {
        /// The players' portraits in slot order; `None` leaves the tile empty.
        portraits: Vec<Option<PictureFile>>,
        /// The export's logo.
        logo: Option<PictureFile>,
    },
}

/// What the file manager opens for a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// This folder.
    Folder(PathBuf),
    /// This file shown in its folder ([`studio_core::files::show_in_folder`]): a cell of
    /// an export packed in an archive, which has no folder of its own on disk.
    Select(PathBuf),
}

/// Opens `open` in the file manager: the folder, or the file shown in its folder. Each tool
/// hands it what a double-click on a cell, or a click on a window's open button, asks for;
/// the Compiler hands it its log line menu's Open folder too.
pub fn open_in_file_manager(open: &Open) {
    match open {
        Open::Folder(folder) => studio_core::files::open_folder(folder),
        Open::Select(file) => studio_core::files::show_in_folder(file),
    }
}

/// The words a detail window gives each cell state and ring, one per name
/// [`state_name`] can return, and an off row's, so a grid's window speaks its tool's
/// language (the Compiler's [`StateWords::CHECK`], the Export upgrader's `Not read yet`
/// family).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateWords {
    /// The `Unchecked` state's word.
    pub unchecked: &'static str,
    /// The `Checking` state's word.
    pub checking: &'static str,
    /// The `PartialOk` state's word with no ring.
    pub partial_ok: &'static str,
    /// The `FullOk` state's word with no ring.
    pub full_ok: &'static str,
    /// The word a Warning ring on `PartialOk` or `FullOk` gives.
    pub warning: &'static str,
    /// The word an Error ring on `PartialOk` or `FullOk` gives.
    pub error: &'static str,
    /// The `Done` state's word.
    pub done: &'static str,
    /// The `DoneWithWarnings` state's word.
    pub done_with_warnings: &'static str,
    /// The `DoneWithErrors` state's word.
    pub done_with_errors: &'static str,
    /// The `Blocked` state's word.
    pub blocked: &'static str,
    /// What a blocked cell's window says before the codes that skip the export; `None` where
    /// the tool gives the cell a note of its own on it.
    pub blocked_by: Option<&'static str>,
    /// The word of every cell of a row that is off ([`crate::Row::off`]), whatever its state.
    pub off: &'static str,
}

impl StateWords {
    /// The Compiler's words.
    pub const CHECK: StateWords = StateWords {
        unchecked: "Unchecked",
        checking: "Checking",
        partial_ok: "Shallow check done (archive)",
        full_ok: "Checked",
        warning: "Warning",
        error: "Error",
        done: "Done",
        done_with_warnings: "Done with warnings",
        done_with_errors: "Done with errors",
        blocked: "Blocked",
        blocked_by: Some("Blocked: this export is skipped"),
        off: "Off: not compiled",
    };
}

/// The name the detail window gives a cell drawn in `state` with `outline`, in
/// `words`' language: a check's ring names its severity, else the state is named
/// as the legend names it.
pub(crate) fn state_name(
    state: CellState,
    outline: Option<Outline>,
    words: StateWords,
) -> &'static str {
    match (state, outline) {
        (CellState::PartialOk | CellState::FullOk, Some(Outline::Error)) => words.error,
        (CellState::PartialOk | CellState::FullOk, Some(Outline::Warning)) => words.warning,
        (CellState::Unchecked, _) => words.unchecked,
        (CellState::Checking, _) => words.checking,
        (CellState::PartialOk, None) => words.partial_ok,
        (CellState::FullOk, None) => words.full_ok,
        (CellState::Done, _) => words.done,
        (CellState::DoneWithWarnings, _) => words.done_with_warnings,
        (CellState::DoneWithErrors, _) => words.done_with_errors,
        (CellState::Blocked, _) => words.blocked,
    }
}

/// One position of a line: empty (a faint square, so the columns stay in step), or a cell.
#[derive(Debug, Clone, PartialEq)]
pub enum Position {
    /// Nothing there: a faint square.
    Empty,
    /// A word cell's place left empty: nothing there, a wide cell's size —
    /// one column of a group of wide columns, two of a group of square ones,
    /// drawn as `Empty` is at a wide cell's width.
    EmptyWide,
    /// A cell, boxed: a cell's pictures make it several times larger than an empty position.
    Cell(Box<Cell>),
}

/// How a cell is painted: its fill, its text's colour, its ring's colour, and whether its
/// edge is dashed (a blocked cell, which has no fill).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) fill: Color32,
    pub(crate) text: Color32,
    pub(crate) ring: Option<Color32>,
    pub(crate) dashed: bool,
}

/// The look of a cell in `state` with `outline`, in `visuals`' theme.
pub(crate) fn look(state: CellState, outline: Option<Outline>, visuals: &egui::Visuals) -> Look {
    let colours = palette(visuals);
    let fill = match state {
        CellState::Unchecked => visuals.extreme_bg_color,
        CellState::Checking => visuals.strong_text_color(),
        CellState::PartialOk => colours.grid_partial_ok,
        CellState::FullOk => colours.grid_full_ok,
        CellState::Done => colours.grid_done,
        CellState::DoneWithWarnings => visuals.warn_fg_color,
        CellState::DoneWithErrors => visuals.error_fg_color,
        CellState::Blocked => {
            return Look {
                fill: Color32::TRANSPARENT,
                text: colours.grid_blocked,
                ring: None,
                dashed: true,
            };
        }
    };
    Look {
        fill,
        text: text_colour(fill, visuals),
        ring: outline.map(|outline| match outline {
            Outline::Warning => visuals.warn_fg_color,
            Outline::Error => visuals.error_fg_color,
        }),
        dashed: false,
    }
}

/// The look of the label and every cell of a row that is off ([`crate::Row::off`]): flat
/// grey, whatever the cell's state, ring and size.
pub(crate) fn off_look(visuals: &egui::Visuals) -> Look {
    let colours = palette(visuals);
    Look {
        fill: colours.grid_off,
        text: colours.grid_off_text,
        ring: None,
        dashed: false,
    }
}

/// The state and ring `cell` is drawn in, in a row that is not off. While its row is being checked
/// (`checking`) it is drawn as Checking, unless it holds a run's outcome (done, with warnings or
/// with errors, or marked [`Cell::from_run`]): a check never undoes a run's outcome, which stays
/// until the tool clears it.
pub(crate) fn shown(cell: &Cell, checking: bool) -> (CellState, Option<Outline>) {
    let outcome = cell.from_run
        || matches!(
            cell.state,
            CellState::Done | CellState::DoneWithWarnings | CellState::DoneWithErrors
        );
    if checking && !outcome {
        (CellState::Checking, None)
    } else {
        (cell.state, cell.outline)
    }
}

/// A megabyte in bytes: the unit the Sizes thresholds are counted in, the one
/// members' file managers show.
const MB: u64 = 1_048_576;

/// `bytes` as the Sizes colouring writes a size (`5.2 MB`, `54 MB`, `2.5 GB`): one decimal under
/// 9.95 MB, whole megabytes from there, and gigabytes with one decimal from 1023.5 MB. A size
/// that would round to 0.0 MB is `under 0.1 MB`. A MB is 1,048,576 bytes.
pub fn megabytes(bytes: u64) -> String {
    // Halves round up, where a format precision alone writes 0.25 as 0.2.
    let tenths = |value: f64| (value * 10.0).round() / 10.0;
    let mb = bytes as f64 / MB as f64;
    if mb < 0.05 {
        "under 0.1 MB".to_owned()
    } else if mb < 9.95 {
        format!("{:.1} MB", tenths(mb))
    } else if mb < 1023.5 {
        format!("{} MB", mb.round())
    } else {
        format!("{:.1} GB", tenths(mb / 1024.0))
    }
}

/// The Sizes thresholds in MB, one const per kind: green up to the first,
/// amber at the second, red from the third.
const SIZE_PLAYER: [u64; 3] = [10, 20, 32];
const SIZE_PORTRAITS: [u64; 3] = [1, 2, 4];
const SIZE_KIT: [u64; 3] = [6, 10, 16];
const SIZE_EXPORT: [u64; 3] = [150, 300, 500];

/// `kind`'s three thresholds in MB, in the order the Sizes legend shows them.
pub(crate) fn size_thresholds(kind: SizeKind) -> [u64; 3] {
    match kind {
        SizeKind::Player => SIZE_PLAYER,
        SizeKind::Portraits => SIZE_PORTRAITS,
        SizeKind::Kit => SIZE_KIT,
        SizeKind::Export => SIZE_EXPORT,
    }
}

/// The Sizes fill of `bytes` of `kind`: the small colour at or under the first
/// threshold, the large one at or over the third, and between them a blend on a
/// log scale, amber at the second threshold.
fn size_fill(kind: SizeKind, bytes: u64, palette: &Palette) -> Color32 {
    let [small, middle, large] = size_thresholds(kind);
    let mb = bytes as f64 / MB as f64;
    if mb <= small as f64 {
        return palette.grid_size_small;
    }
    if mb >= large as f64 {
        return palette.grid_size_large;
    }
    let (from, to, t) = if mb < middle as f64 {
        (
            palette.grid_size_small,
            palette.grid_size_middle,
            (mb / small as f64).ln() / (middle as f64 / small as f64).ln(),
        )
    } else {
        (
            palette.grid_size_middle,
            palette.grid_size_large,
            (mb / middle as f64).ln() / (large as f64 / middle as f64).ln(),
        )
    };
    mix(from, to, t)
}

/// `from` blended toward `to` at `t`, each channel rounded as the draft's `mix`.
fn mix(from: Color32, to: Color32, t: f64) -> Color32 {
    let channel = |a: u8, b: u8| (f64::from(a) * (1.0 - t) + f64::from(b) * t).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

/// The look of `cell` in the Sizes colouring, its size measured in `unit`:
/// its size's colour, or the Unchecked look when it was never measured in
/// that unit; no Warning or Error ring and no blocked dashed edge whatever
/// its state.
pub(crate) fn size_look(cell: &Cell, unit: Unit, visuals: &egui::Visuals) -> Look {
    let Some(size) = cell.size else {
        return look(CellState::Unchecked, None, visuals);
    };
    match size.bytes(unit) {
        Some(bytes) => {
            let fill = size_fill(size.kind, bytes, palette(visuals));
            Look {
                fill,
                text: text_colour(fill, visuals),
                ring: None,
                dashed: false,
            }
        }
        None => look(CellState::Unchecked, None, visuals),
    }
}

/// Whether a cell drawn in `state` in the Status colouring shows its kit's menu icon, in a row
/// that is not off: the state part of the draft's `swatch` test, which hides it on an
/// unchecked, checking or blocked cell.
pub(crate) fn shows_icon(state: CellState) -> bool {
    !matches!(
        state,
        CellState::Unchecked | CellState::Checking | CellState::Blocked
    )
}

/// A cell's and a swatch's corner radius.
pub(crate) const RADIUS: f32 = 2.0;
/// The width of a Warning's or an Error's ring, inside the cell's edge.
const RING: f32 = 3.0;
/// A kit swatch's height, and its inset from the cell's left, right and bottom edges
/// (the draft's `.tc-sw`).
const SWATCH_HEIGHT: f32 = 9.0;
const SWATCH_INSET: f32 = 2.0;
/// How far under its top edge a kit cell's label stands while its swatch shows (the
/// draft's `.tc-cell.kit`).
pub(crate) const KIT_LABEL_TOP: f32 = 3.0;
/// A processing cell's sweep bar: its period in seconds, its width as a fraction of the
/// cell's, and its height.
const SWEEP_PERIOD: f64 = 0.9;
const SWEEP_FRACTION: f32 = 0.4;
const SWEEP_HEIGHT: f32 = 2.0;

/// Paints `look` in `rect`: its fill, or a blocked cell's dashed edge, then its ring.
pub(crate) fn paint(painter: &egui::Painter, look: &Look, rect: egui::Rect) {
    paint_fill(painter, look, rect);
    paint_ring(painter, look, rect);
}

/// `look`'s fill in `rect`, or a blocked cell's dashed edge.
pub(crate) fn paint_fill(painter: &egui::Painter, look: &Look, rect: egui::Rect) {
    if look.dashed {
        studio_core::widgets::dashed_rect(painter, rect, egui::Stroke::new(1.0, look.text));
    } else {
        painter.rect_filled(rect, RADIUS, look.fill);
    }
}

/// `look`'s ring in `rect`, inside its edge.
pub(crate) fn paint_ring(painter: &egui::Painter, look: &Look, rect: egui::Rect) {
    if let Some(ring) = look.ring {
        painter.rect_stroke(
            rect,
            RADIUS,
            egui::Stroke::new(RING, ring),
            egui::StrokeKind::Inside,
        );
    }
}

/// Paints `icon`'s pattern in the strip along `rect`'s foot (the draft's `.tc-sw`).
pub(crate) fn paint_swatch(painter: &egui::Painter, icon: KitIcon, rect: egui::Rect) {
    let strip = egui::Rect::from_min_max(
        egui::pos2(
            rect.left() + SWATCH_INSET,
            rect.bottom() - SWATCH_INSET - SWATCH_HEIGHT,
        ),
        egui::pos2(rect.right() - SWATCH_INSET, rect.bottom() - SWATCH_INSET),
    );
    painter.extend(color_tools::icon::pattern_shapes(
        strip,
        icon.number,
        icon.colors,
    ));
}

/// Paints the sweep bar of a cell in flight since `since`, egui seconds, at `now`: a bar
/// `SWEEP_HEIGHT` tall and `SWEEP_FRACTION` of the cell's width, its bottom on the cell's
/// bottom, crossing left to right and out again once every `SWEEP_PERIOD` seconds. Its
/// phase counts from `since`, so cells do not move in step. Clipped to the cell, in the
/// strong text colour.
pub(crate) fn paint_sweep(
    painter: &egui::Painter,
    rect: egui::Rect,
    since: f64,
    now: f64,
    visuals: &egui::Visuals,
) {
    let phase = (((now - since) % SWEEP_PERIOD) / SWEEP_PERIOD) as f32;
    let travel = -SWEEP_FRACTION + (1.0 + SWEEP_FRACTION) * phase;
    let width = rect.width();
    let bar = egui::Rect::from_min_max(
        egui::pos2(rect.left() + travel * width, rect.bottom() - SWEEP_HEIGHT),
        egui::pos2(
            rect.left() + (travel + SWEEP_FRACTION) * width,
            rect.bottom(),
        ),
    );
    painter
        .with_clip_rect(rect)
        .rect_filled(bar, SWEEP_HEIGHT / 2.0, visuals.strong_text_color());
}

/// The text colour on `fill`: a soft dark grey on a light fill, a soft light grey on a dark
/// one, whatever the theme. The threshold is 125, not the usual 140: the error red weighs 130
/// and reads poorly under light text. Every other fill is a theme colour or a Sizes blend
/// between two of them, and a blend weighs between its ends' weights, none near 125.
pub(crate) fn text_colour(fill: Color32, visuals: &egui::Visuals) -> Color32 {
    let colours = palette(visuals);
    let weight =
        0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if weight > 125.0 {
        colours.grid_text_dark
    } else {
        colours.grid_text_light
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Headless, dark, lines};

    #[test]
    fn a_warning_or_an_error_rings_the_checked_fill_and_a_blocked_cell_has_none() {
        let visuals = dark();
        let colours = palette(&visuals);
        for (state, outline, fill, ring) in [
            (CellState::FullOk, None, colours.grid_full_ok, None),
            (
                CellState::FullOk,
                Some(Outline::Warning),
                colours.grid_full_ok,
                Some(visuals.warn_fg_color),
            ),
            (
                CellState::PartialOk,
                Some(Outline::Error),
                colours.grid_partial_ok,
                Some(visuals.error_fg_color),
            ),
            (
                CellState::Blocked,
                Some(Outline::Error),
                Color32::TRANSPARENT,
                None,
            ),
        ] {
            let painted = look(state, outline, &visuals);
            assert_eq!(painted.fill, fill, "{state:?} {outline:?}");
            assert_eq!(painted.ring, ring, "{state:?} {outline:?}");
            assert_eq!(painted.dashed, state == CellState::Blocked);
        }
    }

    #[test]
    fn the_text_is_dark_on_the_light_fills_and_light_on_the_dark_ones() {
        let visuals = dark();
        let colours = palette(&visuals);
        for (state, text) in [
            (CellState::Unchecked, colours.grid_text_light),
            (CellState::Checking, colours.grid_text_dark),
            (CellState::PartialOk, colours.grid_text_light),
            (CellState::FullOk, colours.grid_text_light),
            (CellState::Done, colours.grid_text_light),
            (CellState::DoneWithWarnings, colours.grid_text_dark),
            // The error red weighs 130: over the 125 threshold, so dark.
            (CellState::DoneWithErrors, colours.grid_text_dark),
            (CellState::Blocked, colours.grid_blocked),
        ] {
            assert_eq!(look(state, None, &visuals).text, text, "{state:?}");
        }
    }

    // A blocked cell's edge is dashes, which paint no node: they are looked up in the
    // frame's shapes.
    #[test]
    fn a_blocked_cell_paints_dashes_on_its_edge_and_no_fill() {
        let visuals = dark();
        let look = look(CellState::Blocked, None, &visuals);
        let cell = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(26.0, 26.0));
        let drawn = Headless::new().frame(Vec::new(), |ui| {
            paint_fill(ui.painter(), &look, cell);
        });
        let edge = cell.shrink(0.5);
        let dashes = lines(&drawn, egui::Stroke::new(1.0, look.text));
        assert!(!dashes.is_empty(), "dashes in the look's text colour");
        for points in dashes {
            assert!(
                points[0].x == points[1].x || points[0].y == points[1].y,
                "a dash straight along the edge: {points:?}"
            );
            for point in points {
                assert!(
                    point.y == edge.top()
                        || point.y == edge.bottom()
                        || point.x == edge.left()
                        || point.x == edge.right(),
                    "{point:?} on the cell's edge {edge:?}"
                );
            }
        }
        assert_eq!(drawn.fill_at(cell), None, "a blocked cell has no fill");
    }

    #[test]
    fn size_fill_gives_the_small_colour_to_10_mb_the_large_to_40_and_blends_on_a_log_scale() {
        let visuals = dark();
        let colours = palette(&visuals);
        let mb = 1_048_576;
        assert_eq!(
            size_fill(SizeKind::Player, 10 * mb, colours),
            colours.grid_size_small,
            "10 MB is the first threshold, still green"
        );
        assert_eq!(
            size_fill(SizeKind::Player, 40 * mb, colours),
            colours.grid_size_large,
            "40 MB is over the third threshold, red"
        );
        assert_eq!(
            size_fill(SizeKind::Player, 20 * mb, colours),
            colours.grid_size_middle,
            "20 MB is the second threshold, amber"
        );
        // 25 MB blends amber to red at t = ln(25/20) / ln(32/20) ≈ 0.4748:
        // r = 210·(1−t) + 248·t ≈ 228.0 → 228, g = 153 − 72·t ≈ 118.8 → 119,
        // b = 34 + 39·t ≈ 52.5 → 53. A linear blend gives t ≈ 0.417, two to
        // four units off per channel.
        assert_eq!(
            size_fill(SizeKind::Player, 25 * mb, colours),
            Color32::from_rgb(228, 119, 53)
        );
        // 15 MB blends green to amber at t = ln(15/10) / ln(20/10) ≈ 0.585:
        // r = 63·(1−t) + 210·t ≈ 149.0 → 149, g = 185 − 32·t ≈ 166.3 → 166,
        // b = 80 − 46·t ≈ 53.1 → 53. A linear blend gives t = 0.5, well off.
        assert_eq!(
            size_fill(SizeKind::Player, 15 * mb, colours),
            Color32::from_rgb(149, 166, 53)
        );
        // And the megabyte is 1,048,576 bytes: 10,000,000 bytes is under 10 MiB.
        assert_eq!(
            size_fill(SizeKind::Player, 10_000_000, colours),
            colours.grid_size_small
        );
    }

    // Each bound of the text from both sides, a MB being 1,048,576 bytes: 0.05 MB is 52,428.8
    // bytes, 9.95 MB 10,433,331.2 and 1023.5 MB 1,073,217,536. A half rounds up.
    #[test]
    fn megabytes_changes_its_form_at_each_bound() {
        for (bytes, text) in [
            (0, "under 0.1 MB"),
            (52_428, "under 0.1 MB"),
            (52_429, "0.1 MB"),
            (262_144, "0.3 MB"),
            (1_048_576, "1.0 MB"),
            (10_433_331, "9.9 MB"),
            (10_433_332, "10 MB"),
            (629_145_600, "600 MB"),
            (1_073_217_535, "1023 MB"),
            (1_073_217_536, "1.0 GB"),
            (2_684_354_560, "2.5 GB"),
        ] {
            assert_eq!(megabytes(bytes), text, "{bytes} bytes");
        }
    }

    // In a row being checked, only a run's outcome keeps its look: a done state, or what the
    // run gave; every other cell, blocked or ringed by the check, reads Checking with no ring.
    #[test]
    fn a_check_keeps_only_a_run_s_outcomes_and_draws_the_rest_as_checking() {
        use CellState::{Blocked, Checking, Done, DoneWithErrors, DoneWithWarnings, FullOk};
        let (warning, error) = (Some(Outline::Warning), Some(Outline::Error));
        for (state, outline, from_run, checking, drawn) in [
            (FullOk, warning, false, false, (FullOk, warning)),
            (FullOk, warning, false, true, (Checking, None)),
            (Blocked, None, false, true, (Checking, None)),
            (Done, None, false, true, (Done, None)),
            (
                DoneWithWarnings,
                None,
                false,
                true,
                (DoneWithWarnings, None),
            ),
            (DoneWithErrors, None, false, true, (DoneWithErrors, None)),
            (FullOk, error, true, true, (FullOk, error)),
            (Blocked, None, true, true, (Blocked, None)),
        ] {
            let cell = Cell {
                outline,
                from_run,
                ..Cell::new("01", state)
            };
            assert_eq!(
                shown(&cell, checking),
                drawn,
                "{state:?} with {outline:?}, from the run {from_run}, checking {checking}"
            );
        }
    }

    #[test]
    fn state_name_names_each_state_and_a_ring_names_its_severity_on_the_ok_fills() {
        for (state, outline, name) in [
            (CellState::Unchecked, None, "Unchecked"),
            (CellState::Checking, None, "Checking"),
            (CellState::PartialOk, None, "Shallow check done (archive)"),
            (CellState::FullOk, None, "Checked"),
            (CellState::Done, None, "Done"),
            (CellState::DoneWithWarnings, None, "Done with warnings"),
            (CellState::DoneWithErrors, None, "Done with errors"),
            (CellState::Blocked, None, "Blocked"),
            (CellState::PartialOk, Some(Outline::Warning), "Warning"),
            (CellState::PartialOk, Some(Outline::Error), "Error"),
            (CellState::FullOk, Some(Outline::Warning), "Warning"),
            (CellState::FullOk, Some(Outline::Error), "Error"),
            // An outline changes the name of the two OK states alone.
            (CellState::Done, Some(Outline::Error), "Done"),
            (CellState::Blocked, Some(Outline::Error), "Blocked"),
        ] {
            assert_eq!(
                state_name(state, outline, StateWords::CHECK),
                name,
                "{state:?} {outline:?}"
            );
        }
    }
}
