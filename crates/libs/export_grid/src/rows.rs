//! The rows a tool hands the grid, and the columns their lines share.

use crate::cells::{Cell, Position, StateWords, Width};

/// One export's row: its label, its ID, its lines or a message in their place, and its buttons
/// or its choice.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// What names the export, unique in the grid and the same from one check to the next (the
    /// Compiler's: the export's folder or archive name), so a pinned cell stays pinned when the
    /// rows are made again.
    pub key: String,
    /// The row's checkbox, ticked or not, in a grid with that column
    /// ([`Columns::tick_tooltip`]); `None` for a row with no box.
    pub tick: Option<bool>,
    /// The label at the row's left. Its text is the team's name; its state and findings are
    /// the export's own: about the export as a whole, and about what has no cell of its own.
    pub label: Cell,
    /// The ID cell right of the label; `None` in a grid with no ID column.
    pub id: Option<IdCell>,
    /// What stands right of the first vertical line.
    pub body: RowBody,
    /// The buttons in the last column ([`Columns::last_title`]), left to right on the row's
    /// first line: what the member can do about the whole export. Empty in a row that has a
    /// [`Row::choice`], which stands in the same place.
    pub actions: Vec<GridButton>,
    /// The combo in the last column, centred on the height of the row's lines: what the member
    /// chooses for the whole export. `None` in a row that has [`Row::actions`].
    pub choice: Option<RowChoice>,
    /// The export is left out of the tool's run (in the Compiler, a disabled one, or one whose
    /// box is unticked). Its label and cells are drawn flat grey with no ring, dashed edge or
    /// kit icon, in both colourings and while a check runs, and their windows' state line
    /// reads [`StateWords::off`].
    pub off: bool,
    /// The export's findings, one line each, as the tool's log shows them (headed by the
    /// row's label): what the label's Copy messages puts on the clipboard.
    /// When it is empty, the label's window has no Copy messages.
    pub log_lines: Vec<String>,
}

/// An ID cell, and its tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdCell {
    /// The ID, as the cell shows it, read from the teams list; its tooltip says so.
    Known(String),
    /// An empty cell: an export with no ID (the referees', a balls export's).
    Blank {
        /// The cell's tooltip, if it has one.
        tooltip: Option<&'static str>,
    },
    /// `???` on the error red: a team the teams list lacks. A cell with a tooltip is a field
    /// the member types the team's ID into, `???` its hint while it is empty; one without
    /// (an export whose name gives no team to write an ID for) shows `???` alone.
    Missing {
        /// The field's tooltip: how to fill it in, or what the last Enter answered.
        tooltip: Option<String>,
    },
}

/// What stands right of a row's first vertical line.
#[derive(Debug, Clone, PartialEq)]
pub enum RowBody {
    /// One line of cells or more, one under the other; none leaves the row its label, its ID
    /// and its last column.
    Lines(Vec<Line>),
    /// Messages in place of the lines, left to right on the row's line, each in a colour
    /// of its own with its buttons after its text.
    Messages(Vec<RowMessage>),
}

/// One of a row's messages: its text in `tone`, then its buttons, left to right.
#[derive(Debug, Clone, PartialEq)]
pub struct RowMessage {
    /// What the row says.
    pub text: String,
    /// The colour it says it in.
    pub tone: Tone,
    /// The buttons after its text, left to right.
    pub buttons: Vec<GridButton>,
}

/// A button on a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridButton {
    /// Its text, which a click reports ([`crate::GridResponse::row_button`]).
    pub label: &'static str,
    /// What it says on hover, if anything.
    pub tooltip: Option<String>,
    /// Set on a button that changes what its row was read from. It is greyed while its row is
    /// being checked or a run is in flight ([`crate::Painting`]), and this is what it then says
    /// on hover. Until that check ends the row shows things as they were, so a second click
    /// would act on what is gone. `None` for a button that is never greyed.
    pub waits: Option<&'static str>,
}

/// A row's choice between a few options, drawn as a combo. The combo shows `picked` until the
/// tool gives the row another: a pick is only reported ([`crate::GridResponse::picked`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowChoice {
    /// The options' texts, in the order the list shows them.
    pub options: &'static [&'static str],
    /// The option shown, by its place in `options`.
    pub picked: usize,
    /// What the combo says on hover.
    pub tooltip: String,
    /// The option cannot be changed: the combo is always greyed, and `tooltip` says why.
    pub held: bool,
    /// What a combo that is not `held` says instead while its row is being checked or a run is in
    /// flight ([`crate::Painting`]). It is greyed then too.
    pub waits: &'static str,
}

/// The button under a finding in the detail window that fixes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixButton {
    /// Its text.
    pub label: String,
    /// What it says on hover.
    pub tooltip: &'static str,
    /// What it says instead while it is greyed: while its row is being checked or a run is in
    /// flight.
    pub waits: &'static str,
}

/// The colour of a row's message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The warning amber.
    Warning,
    /// The error red.
    Error,
}

/// One line of a row: an optional name in its own column, then its positions, group by
/// group as [`Columns::groups`] lists them.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The line's name (`Face`, `Boots`), drawn when the grid has a line-name column.
    pub name: Option<&'static str>,
    /// Each column group's positions, left to right. A wide cell in a group of square columns
    /// takes two of them.
    pub groups: Vec<Vec<Position>>,
}

/// The columns every line of a grid shares, and their titles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    /// The tooltip of the rows' checkboxes ([`Row::tick`]), which stand in an untitled column
    /// left of the label; `None` for a grid without that column, whatever its rows hold.
    pub tick_tooltip: Option<&'static str>,
    /// The ID column's title; `None` for a grid with no ID column.
    pub id_title: Option<&'static str>,
    /// Whether a column for the lines' names stands between the ID and the first vertical line.
    pub line_names: bool,
    /// The groups of positions between the two vertical lines, left to right, a small gap
    /// between two groups.
    pub groups: &'static [ColumnGroup],
    /// The title of the column right of the second vertical line, which holds each row's
    /// buttons ([`Row::actions`]) or its choice ([`Row::choice`]).
    pub last_title: &'static str,
    /// The empty space under every row, in points.
    pub row_gap: f32,
    /// How the grid's detail windows look and speak.
    pub window: WindowLook,
}

/// Which open a detail window's button offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenButton {
    /// Open folder on the shown cell's own [`Cell::open`], drawn only when the cell has
    /// one.
    CellFolder,
    /// Open the old folder on the row label's [`Cell::open`], whichever cell the window
    /// is on, greyed out when the label has none.
    ExportFolder,
}

/// How a grid's detail windows look and speak, shared by its [`Columns`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowLook {
    /// The words the windows give the cell states and rings.
    pub words: StateWords,
    /// Whether a window allocates and paints its top box; `false` starts the body at the
    /// place line, or at the state line when the cell has no place.
    pub top_box: bool,
    /// Which open the window's button offers.
    pub open_button: OpenButton,
}

/// A group of columns between the vertical lines (`Players`, `Portraits`, `Kits`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnGroup {
    /// The title over the group: left-aligned over square columns, centred over a wide one.
    pub title: &'static str,
    /// How many columns it holds.
    pub columns: usize,
    /// How wide each column is.
    pub width: Width,
}
