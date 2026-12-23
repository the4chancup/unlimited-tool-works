//! The export grid: a row per export, its label and its ID, then lines of cells at fixed
//! positions, one cell per folder or file, each painted in its state's colour, or its
//! size's in the Sizes colouring. The Compiler draws its check this way and the Export
//! upgrader its run's folders. The grid reads no export and runs no check: a tool maps its
//! own results to [`Row`]s and hands them over, with the [`Columns`] its lines share and the
//! [`LegendEntry`]s of its states. A cell's detail window opens on hover and stays open on a
//! click; the tool keeps its [`Detail`] and carries out what [`show`] returns (a folder to
//! open, the help at a code, an ID typed into a row's ID cell, an option picked in a row's
//! choice, a click on a row's button, on its checkbox or on the button that fixes a finding).
//! A tool whose log lines stand for cells names each by its [`CellKey`] and tells the [`Detail`]
//! which cell the line under the pointer stands for and which the clicked line stands for.
//! [`show_maps`] draws the same rows another way, each as an [`ExportMap`] from its old folders
//! to its upgraded ones, under a [`map_legend`]. A tool whose folder holds nothing to list draws
//! an [`empty_state`] in their place. An export dropped on the window is copied into that folder
//! by the tool's [`ExportsDrop`], and [`drop_outline`] shows where it can be dropped.

mod cells;
mod detail;
mod empty;
#[cfg(not(target_arch = "wasm32"))]
mod exports_drop;
mod grid;
mod legend;
mod rows;
#[cfg(test)]
mod testing;

pub use cells::{
    Cell, CellSize, CellState, Checking, Colouring, KitIcon, NamedSize, Open, Outline, Painting,
    PictureFile, Position, SizeDetail, SizeKind, StateWords, TextSize, TopBox, Unit, Width,
    megabytes, open_in_file_manager,
};
pub use detail::{
    CellKey, Detail, EnteredId, FixClick, GridResponse, Place, RowButton, RowPick, Sources,
    cell_places, lines_to_send, open_folder_button, open_of, row_log_lines,
};
pub use empty::{empty_state, path_label};
#[cfg(not(target_arch = "wasm32"))]
pub use exports_drop::{ExportsDrop, drop_outline};
pub use grid::map::{ExportMap, MapBox, MapKind, MapLine, Maps, map_legend, show_maps};
pub use grid::{clear_typed_id, show, typed_id};
pub use legend::{LegendContent, LegendEntry, legend};
pub use rows::{
    ColumnGroup, Columns, FixButton, GridButton, IdCell, Line, OpenButton, Row, RowBody, RowChoice,
    RowMessage, Tone, WindowLook,
};
