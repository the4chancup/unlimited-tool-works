//! An export's map: a box per folder or file of the old export on the left, a box per
//! folder or file of the upgraded one on the right, and a line from each old box to every
//! place it goes. Each box stands for cells of the export's [`Row`](crate::Row), so its
//! state, its window and its pin are theirs.

use crate::detail::Place;

/// What a box holds and a line carries, which gives its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapKind {
    /// A player's or a referee's folder.
    Players,
    /// A boots or gloves folder.
    Items,
    /// The kits' files.
    Kits,
    /// The team's own files: the Note, the portraits, the logo.
    TeamFiles,
    /// What the upgrade leaves out.
    LeftOut,
}

/// A folder or file of an export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapBox {
    /// Its path in the export.
    pub text: String,
    /// The weak text at the box's right end: what the folder is made of, or who uses it.
    pub note: Option<String>,
    /// What it holds.
    pub kind: MapKind,
    /// The cells it stands for, one at least.
    pub cells: Vec<Place>,
    /// It is the last of its section: more room follows it than any other box.
    pub ends_section: bool,
}

/// A line from an old box to an upgraded one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapLine {
    /// Its old box, by its place in [`ExportMap::old`].
    pub from: usize,
    /// Its upgraded box, by its place in [`ExportMap::upgraded`].
    pub to: usize,
    /// What it carries.
    pub kind: MapKind,
    /// The old box is only read for what the upgraded one says, and none of its files goes
    /// there: the line is dashed.
    pub information: bool,
}

/// One export's boxes, each side's from the top down, and the lines between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMap {
    /// The old export's path, as the head of its block shows it. The upgraded one's is the
    /// `To` of the row's label ([`Cell::to`](crate::Cell::to)).
    pub old_name: String,
    /// The old export's boxes; none until the export has been read.
    pub old: Vec<MapBox>,
    /// The upgraded export's boxes.
    pub upgraded: Vec<MapBox>,
    /// The lines.
    pub lines: Vec<MapLine>,
}
