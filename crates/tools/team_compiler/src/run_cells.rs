//! The run's outcomes over the grid's cells: what each cell and the team label show
//! once the run's tasks on them end, kept until the next compile starts. `RunLog`
//! feeds it the run's events; the tool's tick places them through the check's
//! layouts, and the grid's rows are drawn with them over the check's.

use std::collections::BTreeMap;
use std::path::PathBuf;

use export_grid::{CellState, KitIcon, Outline, Position, Row, RowBody};
use kit_config::KitSlot;
use studio_core::{Disposition, ExportId, FolderStatus, Message, PipelineEvent, Scope};
use vtree::ScopePath;

use crate::bins::KitMenu;
use crate::bins::kit_configs::warns_of_installed_kit;
use crate::check::live::rows::{
    KIT_COLUMNS, Layout, PLAYER_COLUMNS, Target, kit_icon, outline, scope_target, target,
};
use crate::view::skipped;

/// The run's state per cell of the grid's rows.
#[derive(Default)]
pub(crate) struct RunCells {
    /// Every export the run started, by its id: the row's key, which its
    /// `ExportStarted`'s `display_name` gave. An export not here is one the run
    /// never started, and its events are dropped; a started export's are placed
    /// once a check's layouts name its row (`place`, `place_again`).
    exports: BTreeMap<ExportId, String>,
    /// The run's state per row key.
    rows: BTreeMap<String, RowRun>,
    /// Every event the run sent that a cell can show, in the order they came. The check
    /// after the run places them all again at each of its steps (`place_again`), without the
    /// findings that it makes too. The events go
    ///
    /// - once that check has ended (`check_ended`); a check that is refused or replaced
    ///   leaves them to the next one;
    /// - when the next compile starts, or the run ends having written nothing (`reset`).
    events: Vec<Kept>,
    /// How many of `events`, from the first, have been applied to `rows`; `place` applies
    /// the others.
    placed: usize,
    /// `Complete`'s files written; `None` until it comes.
    files_written: Option<usize>,
    /// What the `UniColor.bin` the run wrote holds of each export's kits, by the export's row
    /// key; empty until `Complete`.
    kit_menus: BTreeMap<String, BTreeMap<KitSlot, KitMenu>>,
    /// Bumped on each change to `rows` or `kit_menus`, for the outcome rows' rebuild.
    version: u64,
}

/// One event of the run, kept for the steps of the check after it.
struct Kept {
    event: PipelineEvent,
    /// A finding with this mark is one the check makes too: the validation's, which the run
    /// sends before its `ExportsValidated`, or a Warning on an installed kit config, which it
    /// sends as it writes the bins.
    checked_too: bool,
}

/// One row's run state: its cells' and its label's.
#[derive(Default)]
struct RowRun {
    /// The export's `ExportProcessed` came: its label may show its outcome.
    processed: bool,
    /// The run dropped the export whole, so its row takes nothing of the run's. Nothing of
    /// the export was written, and the check gives the row each finding the run made of it:
    /// both come from the same validation. A row's button or an ID typed into it settles such
    /// a finding without a compile, and the run's own would stay on the row until the next one.
    dropped: bool,
    /// The label's own tasks and findings.
    label: CellRun,
    /// Each cell's run state by place.
    cells: BTreeMap<CellPlace, CellRun>,
}

/// The cell of a row a run's task or finding lands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CellPlace {
    /// Player `slot`'s cell.
    Player(u8),
    /// The portraits' cell.
    Portraits,
    /// Kit `slot`'s cell.
    Kit(KitSlot),
    /// The team label.
    Label,
}

/// One cell's run state.
#[derive(Default)]
struct CellRun {
    /// Tasks started whose outcome has not come: the cell is in flight while there is one.
    in_flight: usize,
    /// Those of them whose worker is done.
    awaiting_write: usize,
    /// The egui time (`ui.ctx().input(|i| i.time)`, seconds) at which a frame first found
    /// a worker on the cell ([`RunCells::stamp`]); `None` until then, and once the cell leaves
    /// flight. Another task that starts while the cell is in flight leaves the time as it is,
    /// so that the cell's bar does not start again.
    processing_since: Option<f64>,
    /// The worst outcome of the tasks that ended; `None` before one does.
    outcome: Option<TaskOutcome>,
    /// The run's findings placed in the cell, after the check's. Those that the check makes too
    /// go at the step of the check after the run that has read the export (`place_again`).
    messages: Vec<Message>,
}

impl CellRun {
    /// Whether a worker is on one of the cell's tasks: its sweep bar shows while one is.
    fn worked_on(&self) -> bool {
        self.in_flight > self.awaiting_write
    }
}

/// How a task ended, worst last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TaskOutcome {
    Done,
    DoneWithWarning,
    DoneWithErrors,
    Error,
}

/// A cell's outcome as its row's label counts it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Done,
    Warning,
    Error,
}

/// What a `FolderStatus` does to its cell's run state.
enum Step {
    /// A task started.
    Start,
    /// A task's worker is done with it, its outcome still to come.
    Worked,
    /// A task ended with this outcome.
    End(TaskOutcome),
}

/// The cells `target` names, as places.
fn places(target: Target) -> Vec<CellPlace> {
    match target {
        Target::Players(slots) => slots.into_iter().map(CellPlace::Player).collect(),
        Target::Portraits => vec![CellPlace::Portraits],
        Target::Kit(slot) => vec![CellPlace::Kit(slot)],
        Target::Label => vec![CellPlace::Label],
    }
}

impl RunCells {
    /// `export_id` entered the run as the row keyed `row_key`.
    pub(crate) fn export_started(&mut self, export_id: ExportId, row_key: &str) {
        self.exports.insert(export_id, row_key.to_owned());
    }

    /// `event`, one of the run's a cell can show, kept in `events` for `place`.
    pub(crate) fn queue(&mut self, event: PipelineEvent) {
        let checked_too =
            matches!(&event, PipelineEvent::Message(message) if warns_of_installed_kit(message));
        self.events.push(Kept { event, checked_too });
    }

    /// The run has validated every export (`ExportsValidated`): the events kept so far are the
    /// validation's.
    pub(crate) fn exports_validated(&mut self) {
        for kept in &mut self.events {
            kept.checked_too = true;
        }
    }

    /// Drops every outcome, keeping `version` rising: a counter set back to 0 could meet
    /// the value the shown rows were built from, and the old outcomes would stay drawn.
    pub(crate) fn reset(&mut self) {
        *self = RunCells {
            version: self.version + 1,
            ..RunCells::default()
        };
    }

    /// `Complete`'s files written, and `written_menus`, the kits' menu icons and colors the run
    /// wrote, by export.
    pub(crate) fn complete(
        &mut self,
        files_written: usize,
        written_menus: BTreeMap<ExportId, BTreeMap<KitSlot, KitMenu>>,
    ) {
        self.files_written = Some(files_written);
        self.kit_menus = written_menus
            .into_iter()
            .filter_map(|(export_id, menus)| Some((self.exports.get(&export_id)?.clone(), menus)))
            .collect();
        self.version += 1;
    }

    /// Whether the run that ended keeps its outcomes: it sent a `Complete` that
    /// wrote files. One that wrote nothing — cancelled, or stopped by a failure —
    /// leaves none, since a done cell would say its files were written.
    pub(crate) fn keeps_outcomes(&self) -> bool {
        self.files_written.is_some_and(|written| written > 0)
    }

    /// How many changes `rows` and `kit_menus` have seen: the count the outcome rows rebuild on.
    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    /// Stamps `now`, the egui time, on every cell a worker is on not stamped yet: the time its
    /// sweep bar's phase counts from. `version` moves only when a cell was stamped, so a
    /// frame with nothing new rebuilds no row. The label is not stamped: nothing draws a
    /// bar on it.
    pub(crate) fn stamp(&mut self, now: f64) {
        let mut stamped = false;
        for row in self.rows.values_mut() {
            for cell in row.cells.values_mut() {
                if cell.worked_on() && cell.processing_since.is_none() {
                    cell.processing_since = Some(now);
                    stamped = true;
                }
            }
        }
        if stamped {
            self.version += 1;
        }
    }

    /// Applies the events not placed yet through `layouts`, the grid's row layouts by
    /// row key, for the cells to change while the run goes. An event of an export with
    /// no layout there changes nothing until `place_again`.
    pub(crate) fn place(&mut self, layouts: &BTreeMap<String, Layout>) {
        let events = std::mem::take(&mut self.events);
        for kept in &events[self.placed..] {
            self.apply(&kept.event, layouts);
        }
        self.placed = events.len();
        self.events = events;
    }

    /// Rebuilds `rows` from every event through `layouts`, the row layouts as a step of
    /// the check after the run leaves them. An export copied in, or a player folder
    /// added or given another slot, between the last check and the compile has its cell
    /// only once the step that reads its export has come, so the events are kept for the
    /// steps after this one. With no event kept, as at the steps of a later check, `rows`
    /// stays as it is.
    ///
    /// The findings on an export in `read`, the paths of the exports that the step has read, are
    /// dropped for good when the check makes them too ([`Kept::checked_too`]): it gives them as
    /// long as they hold, and the run's would stay on the cell once the member has mended the
    /// file. The findings that only a compile can make stay.
    pub(crate) fn place_again(&mut self, layouts: &BTreeMap<String, Layout>, read: &[PathBuf]) {
        if self.events.is_empty() {
            return;
        }
        self.rows.clear();
        let mut events = std::mem::take(&mut self.events);
        events.retain(|kept| !(kept.checked_too && self.made_again(&kept.event, read)));
        for kept in &events {
            self.apply(&kept.event, layouts);
        }
        self.placed = events.len();
        self.events = events;
        self.version += 1;
    }

    /// Whether `event` is a finding on an export in `read`, whose file name is its row's key. One
    /// that drops the export is never said to be: it marks the row ([`RowRun::dropped`]), which
    /// shows none of the run's findings then.
    fn made_again(&self, event: &PipelineEvent, read: &[PathBuf]) -> bool {
        let PipelineEvent::Message(message) = event else {
            return false;
        };
        let key = message
            .scope
            .export_id()
            .and_then(|export_id| self.exports.get(&export_id));
        message.disposition != Disposition::DropExport
            && key.is_some_and(|key| {
                read.iter()
                    .any(|path| path.file_name().is_some_and(|name| name == key.as_str()))
            })
    }

    /// The check after the run has ended: no step is left to place the events again for, so they
    /// go, and `rows` keeps what they came to.
    pub(crate) fn check_ended(&mut self) {
        self.events.clear();
        self.placed = 0;
    }

    /// `event`, one of the run's a cell can show, applied through `layouts`: a
    /// task's state or a finding to its cell, an export's processed mark to its row.
    fn apply(&mut self, event: &PipelineEvent, layouts: &BTreeMap<String, Layout>) {
        match event {
            PipelineEvent::FolderStatus {
                export_id,
                path,
                status,
            } => self.folder_status(layouts, *export_id, path, *status),
            PipelineEvent::Message(message) => self.finding(layouts, message),
            PipelineEvent::ExportProcessed { export_id } => self.processed(*export_id),
            _ => {}
        }
    }

    /// `status`, a task's new state on `path` of the export `export_id`, placed
    /// through `layouts`; nothing changes when they have no layout for its export.
    fn folder_status(
        &mut self,
        layouts: &BTreeMap<String, Layout>,
        export_id: ExportId,
        path: &ScopePath,
        status: FolderStatus,
    ) {
        let step = match status {
            FolderStatus::Processing => Step::Start,
            FolderStatus::AwaitingWrite => Step::Worked,
            FolderStatus::Done => Step::End(TaskOutcome::Done),
            FolderStatus::DoneWithWarning => Step::End(TaskOutcome::DoneWithWarning),
            FolderStatus::DoneWithErrors => Step::End(TaskOutcome::DoneWithErrors),
            FolderStatus::Error => Step::End(TaskOutcome::Error),
            // The check's states: a run never sends them.
            FolderStatus::Unchecked
            | FolderStatus::Checking
            | FolderStatus::PartialOk
            | FolderStatus::FullOk
            | FolderStatus::Warning
            | FolderStatus::PartialError => return,
        };
        let Some(key) = self.exports.get(&export_id).cloned() else {
            return;
        };
        let Some(layout) = layouts.get(&key) else {
            return;
        };
        let row = self.rows.entry(key).or_default();
        for place in places(target(path, layout)) {
            let cell = match place {
                CellPlace::Label => &mut row.label,
                place => row.cells.entry(place).or_default(),
            };
            match step {
                Step::Start => cell.in_flight += 1,
                Step::Worked => cell.awaiting_write += 1,
                Step::End(outcome) => {
                    cell.in_flight = cell.in_flight.saturating_sub(1);
                    cell.awaiting_write = cell.awaiting_write.saturating_sub(1);
                    if cell.in_flight == 0 {
                        cell.processing_since = None;
                    }
                    cell.outcome = Some(cell.outcome.map_or(outcome, |worst| worst.max(outcome)));
                }
            }
        }
        self.version += 1;
    }

    /// `message`, a run's finding, added to the messages of the cells its scope
    /// places in, after the check's; one that drops the export whole marks its row so
    /// ([`RowRun::dropped`]). Nothing changes when `layouts` has no layout for its export.
    fn finding(&mut self, layouts: &BTreeMap<String, Layout>, message: &Message) {
        let Some(export_id) = message.scope.export_id() else {
            return;
        };
        let Some(key) = self.exports.get(&export_id).cloned() else {
            return;
        };
        let Some(layout) = layouts.get(&key) else {
            return;
        };
        let aimed = places(scope_target(&message.scope, layout));
        let row = self.rows.entry(key).or_default();
        row.dropped |= message.disposition == Disposition::DropExport;
        for place in aimed {
            match place {
                CellPlace::Label => row.label.messages.push(message.clone()),
                place => row
                    .cells
                    .entry(place)
                    .or_default()
                    .messages
                    .push(message.clone()),
            }
        }
        self.version += 1;
    }

    /// The export `export_id` left the run: its label may show its outcome.
    fn processed(&mut self, export_id: ExportId) {
        let Some(key) = self.exports.get(&export_id).cloned() else {
            return;
        };
        self.rows.entry(key).or_default().processed = true;
        self.version += 1;
    }
}

/// `rows` with the run's outcomes over them: each cell the run reached shows its
/// tasks' worst ended outcome once none is in flight, the label its export's once
/// `ExportProcessed` came, and a run's finding joins its cell's messages after the
/// check's, raising its cell's or the label's ring and never lowering one. Once the run has
/// written its files, a kit's cell shows the menu icon [`shown_icon`] picks. The lines Copy
/// messages copies are made again with the run's findings among them. An export the run
/// dropped whole keeps the check's row ([`RowRun::dropped`]), and so does one that `rows` say the
/// next compile skips ([`skipped`]): a check after the run can find its team's second export, and
/// a green cell would hide that neither compiles.
pub(crate) fn with_outcomes(rows: &[Row], cells: &RunCells) -> Vec<Row> {
    rows.iter()
        .map(|row| {
            let run = cells.rows.get(&row.key);
            let Some(run) = run.filter(|run| !run.dropped && !skipped(row)) else {
                return row.clone();
            };
            let mut row = row.clone();
            let mut worst = None;
            let mut any_outcome = run.label.outcome.is_some();
            if let RowBody::Lines(lines) = &mut row.body {
                for (line_index, line) in lines.iter_mut().enumerate() {
                    for (group_index, group) in line.groups.iter_mut().enumerate() {
                        for (index, position) in group.iter_mut().enumerate() {
                            let Position::Cell(cell) = position else {
                                continue;
                            };
                            let Some(place) = cell_place(line_index, group_index, index) else {
                                continue;
                            };
                            let run_cell = run.cells.get(&place);
                            if let CellPlace::Kit(slot) = place
                                && cells.keeps_outcomes()
                            {
                                let menus = cells.kit_menus.get(&row.key);
                                cell.kit_icon = shown_icon(
                                    cell.kit_icon,
                                    run_cell.and_then(|run| run.outcome),
                                    menus.and_then(|menus| menus.get(&slot)).map(kit_icon),
                                );
                            }
                            cell.processing_since = run_cell
                                .filter(|run| run.worked_on())
                                .and_then(|run| run.processing_since);
                            any_outcome |= run_cell.is_some_and(|run| run.outcome.is_some());
                            if let Some(run_cell) = run_cell {
                                cell.outline =
                                    worse_outline(cell.outline, findings_ring(&run_cell.messages));
                                extend_findings(&mut cell.messages, &run_cell.messages);
                            }
                            let (state, outline, level) = look(cell.state, cell.outline, run_cell);
                            cell.state = state;
                            cell.outline = outline;
                            cell.from_run = outline.is_some()
                                && run_cell.is_some_and(|run| {
                                    run.outcome == Some(TaskOutcome::Error)
                                        || findings_ring(&run.messages).is_some()
                                });
                            if let Some(level) = level {
                                worst = Some(worst.map_or(level, |worst: Level| worst.max(level)));
                            }
                        }
                    }
                }
            }
            row.label.outline =
                worse_outline(row.label.outline, findings_ring(&run.label.messages));
            row.label.from_run = findings_ring(&run.label.messages).is_some();
            extend_findings(&mut row.label.messages, &run.label.messages);
            let label_level = run
                .label
                .outcome
                .map(level_of)
                .into_iter()
                .chain(ring_of(row.label.outline))
                .max();
            if let Some(level) = label_level {
                worst = Some(worst.map_or(level, |worst: Level| worst.max(level)));
            }
            if run.processed && any_outcome {
                let level = worst.expect("an outcome counts at least Done");
                row.label.state = match level {
                    Level::Done => CellState::Done,
                    Level::Warning => CellState::DoneWithWarnings,
                    Level::Error => CellState::DoneWithErrors,
                };
                row.label.outline = None;
            }
            row.log_lines = export_grid::lines_to_send(&export_grid::row_log_lines(&row).0);
            row
        })
        .collect()
}

/// The menu icon of a kit's cell once a run has written its files: `checked`, the check's, or
/// `written`, the one the `UniColor.bin` written holds at the kit's slot.
///
/// - The kit's task failed: `written` alone, since the pair its `colors.txt` lists was not.
/// - It ended otherwise: `checked` first, so a pair listed after the compile shows at once.
/// - The run had no task for the kit: `checked` alone. The kit is dropped, or newer than the
///   compile, and an entry at its slot is not its own.
fn shown_icon(
    checked: Option<KitIcon>,
    outcome: Option<TaskOutcome>,
    written: Option<KitIcon>,
) -> Option<KitIcon> {
    match outcome {
        Some(TaskOutcome::Error) => written,
        Some(TaskOutcome::Done | TaskOutcome::DoneWithWarning | TaskOutcome::DoneWithErrors) => {
            checked.or(written)
        }
        None => checked,
    }
}

/// The place of the cell at `index` of column group `group` on line `line_index`
/// of a row's lines, as `check::live::rows::lines` lays them out; `None` for a column
/// group that is no cell's.
fn cell_place(line_index: usize, group_index: usize, index: usize) -> Option<CellPlace> {
    match group_index {
        0 => Some(CellPlace::Player(
            (line_index * usize::from(PLAYER_COLUMNS) + index + 1) as u8,
        )),
        1 => Some(CellPlace::Portraits),
        2 => KIT_COLUMNS
            .get(index)
            .map(|(slot, _)| CellPlace::Kit(*slot)),
        _ => None,
    }
}

/// The ring the run's findings in `messages` call for, read through the check's own
/// `outline`: the worst severity among them.
fn findings_ring(messages: &[Message]) -> Option<Outline> {
    outline(messages.iter().map(|message| message.severity).max())
}

/// The worse of two rings: an Error over a Warning, either alone, none for none. A ring
/// is never lowered by what is drawn over it.
fn worse_outline(a: Option<Outline>, b: Option<Outline>) -> Option<Outline> {
    match (a, b) {
        (Some(Outline::Error), _) | (_, Some(Outline::Error)) => Some(Outline::Error),
        (Some(Outline::Warning), _) | (_, Some(Outline::Warning)) => Some(Outline::Warning),
        _ => None,
    }
}

/// `run`'s findings appended to `messages`, each skipped when `messages` already
/// holds an equal one — the check's, or an earlier run finding's — but for its
/// scope's export id: the check and the run number exports on their own
/// (`Scope::export_id`), so the same finding would be listed twice.
fn extend_findings(messages: &mut Vec<Message>, run: &[Message]) {
    for message in run {
        if !messages.iter().any(|held| same_finding(held, message)) {
            messages.push(message.clone());
        }
    }
}

/// Whether `a` and `b` are the same finding but for the export id their scopes carry.
fn same_finding(a: &Message, b: &Message) -> bool {
    a.code == b.code
        && a.severity == b.severity
        && a.disposition == b.disposition
        && a.context == b.context
        && same_scope(&a.scope, &b.scope)
}

/// Whether `a` and `b` name the same place but for the export id they carry.
fn same_scope(a: &Scope, b: &Scope) -> bool {
    match (a, b) {
        (Scope::Run, Scope::Run) | (Scope::Export { .. }, Scope::Export { .. }) => true,
        (Scope::Folder { path: a, .. }, Scope::Folder { path: b, .. })
        | (Scope::File { path: a, .. }, Scope::File { path: b, .. }) => a == b,
        (
            Scope::RosterEntry {
                file: file_a,
                line: line_a,
                slot: slot_a,
                ..
            },
            Scope::RosterEntry {
                file: file_b,
                line: line_b,
                slot: slot_b,
                ..
            },
        ) => file_a == file_b && line_a == line_b && slot_a == slot_b,
        _ => false,
    }
}

/// `outcome` raised by the cell's ring: a Warning ring to at least done with
/// warnings, an Error ring to at least done with errors.
fn raised(outcome: TaskOutcome, ring: Option<Outline>) -> TaskOutcome {
    let floor = match ring {
        Some(Outline::Warning) => TaskOutcome::DoneWithWarning,
        Some(Outline::Error) => TaskOutcome::DoneWithErrors,
        None => TaskOutcome::Done,
    };
    outcome.max(floor)
}

/// The level a task outcome counts as its row's label sees it.
fn level_of(outcome: TaskOutcome) -> Level {
    match outcome {
        TaskOutcome::Done => Level::Done,
        TaskOutcome::DoneWithWarning => Level::Warning,
        TaskOutcome::DoneWithErrors | TaskOutcome::Error => Level::Error,
    }
}

/// The level a cell's ring counts as its row's label sees it.
fn ring_of(outline: Option<Outline>) -> Option<Level> {
    match outline {
        Some(Outline::Error) => Some(Level::Error),
        Some(Outline::Warning) => Some(Level::Warning),
        None => None,
    }
}

/// What `run`, the cell's run state, draws over a cell in the check's `state` with
/// `outline`, the check's ring raised by the run's findings: its state and ring, and the
/// level it counts for its row's label (`None`: no outcome and no ring).
/// Tasks in flight keep that look; once none is, the worst ended outcome
/// shows, raised by the ring — an `Error` outcome keeps the check's state
/// under an Error ring. The label counts what the cell shows: the worse of its
/// outcome and its ring.
fn look(
    state: CellState,
    outline: Option<Outline>,
    run: Option<&CellRun>,
) -> (CellState, Option<Outline>, Option<Level>) {
    let outcome = run.and_then(|run| run.outcome);
    let level = outcome
        .map(level_of)
        .into_iter()
        .chain(ring_of(outline))
        .max();
    let in_flight = run.is_some_and(|run| run.in_flight > 0);
    let drawn = match (in_flight, outcome.map(|outcome| raised(outcome, outline))) {
        (false, Some(TaskOutcome::Done)) => (CellState::Done, None),
        (false, Some(TaskOutcome::DoneWithWarning)) => (CellState::DoneWithWarnings, None),
        (false, Some(TaskOutcome::DoneWithErrors)) => (CellState::DoneWithErrors, None),
        (false, Some(TaskOutcome::Error)) => (state, Some(Outline::Error)),
        _ => (state, outline),
    };
    (drawn.0, drawn.1, level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Disposition, MessageCode, Severity};

    use crate::messages::{Code, TOOL_ID, tool_message};

    fn path(text: &str) -> ScopePath {
        ScopePath::new(text).unwrap()
    }

    fn folder_scope(export_id: u64, folder: &str) -> Scope {
        Scope::Folder {
            export_id: ExportId(export_id),
            path: path(folder),
        }
    }

    fn roster_scope(export_id: u64, file: &str, line: usize, slot: Option<u16>) -> Scope {
        Scope::RosterEntry {
            export_id: ExportId(export_id),
            file: path(file),
            line,
            slot,
        }
    }

    /// The finding every pair starts from: `scope` names its place, the rest its fields.
    fn finding(scope: Scope) -> Message {
        Message {
            code: MessageCode {
                tool_id: TOOL_ID,
                code: "model_repacked".into(),
            },
            severity: Severity::Warning,
            disposition: Disposition::Keep,
            scope,
            context: vec![("file".to_owned(), "model.fmdl".to_owned())],
        }
    }

    /// `message` with `change` applied, for a pair that differs in one thing alone.
    fn changed(message: &Message, change: impl FnOnce(&mut Message)) -> Message {
        let mut message = message.clone();
        change(&mut message);
        message
    }

    /// `message` with its scope's export id replaced, every other field kept.
    fn other_export(message: &Message, export_id: u64) -> Message {
        changed(message, |message| {
            let scope = match &message.scope {
                Scope::Run => Scope::Run,
                Scope::Export { .. } => Scope::Export {
                    export_id: ExportId(export_id),
                },
                Scope::Folder { path, .. } => Scope::Folder {
                    export_id: ExportId(export_id),
                    path: path.clone(),
                },
                Scope::File { path, .. } => Scope::File {
                    export_id: ExportId(export_id),
                    path: path.clone(),
                },
                Scope::RosterEntry {
                    file, line, slot, ..
                } => Scope::RosterEntry {
                    export_id: ExportId(export_id),
                    file: file.clone(),
                    line: *line,
                    slot: *slot,
                },
            };
            message.scope = scope;
        })
    }

    #[test]
    fn a_reset_drops_the_outcomes_and_still_moves_the_version_on() {
        let mut cells = RunCells::default();
        cells.export_started(ExportId(1), "co Midcup Map");
        cells.processed(ExportId(1));
        cells.queue(PipelineEvent::FolderStatus {
            export_id: ExportId(1),
            path: path("Players/01 - A"),
            status: FolderStatus::Done,
        });
        let before = cells.version();
        cells.reset();
        assert!(cells.rows.is_empty() && cells.exports.is_empty());
        assert!(
            cells.events.is_empty() && cells.placed == 0,
            "a reset keeping events would place the last run's on the next check"
        );
        assert!(
            cells.version() > before,
            "a version set back could equal the one the shown rows were built from"
        );
    }

    #[test]
    fn placing_again_moves_the_version_on_when_no_event_finds_a_row() {
        let mut cells = RunCells::default();
        cells.export_started(ExportId(1), "co Midcup Map");
        cells.processed(ExportId(1));
        cells.queue(PipelineEvent::FolderStatus {
            export_id: ExportId(1),
            path: path("Players/01 - A"),
            status: FolderStatus::Done,
        });
        let before = cells.version();
        cells.place_again(&BTreeMap::new(), &[]);
        assert!(cells.rows.is_empty());
        assert!(
            cells.version() > before,
            "the rows emptied, so the shown ones must be built again"
        );
    }

    #[test]
    fn a_finding_that_the_check_makes_too_goes_once_its_export_is_read_again() {
        let found = finding(folder_scope(1, "Players/01 - A"));
        let dropping = changed(&found, |message| {
            message.disposition = Disposition::DropExport;
        });
        let read = [
            PathBuf::from("exports/a Midcup Map"),
            PathBuf::from("exports/co Midcup Map"),
        ];
        let [no_config, no_collar, clamped, adjusted] = [
            Code::KitConfigFpcUnpatched,
            Code::KitConfigCollarUnpatched,
            Code::KitConfigVersionClamped,
            Code::KitConfigFpcAdjusted,
        ]
        .map(|code| {
            let export_id = ExportId(1);
            tool_message(code, Scope::Export { export_id }, Disposition::Keep, vec![])
        });
        for (case, made, validated_after, read, left) in [
            ("read", &found, true, &read[..], 0),
            ("another export read", &found, true, &read[..1], 1),
            ("none read", &found, true, &[], 1),
            ("the run's own work", &found, false, &read[..], 1),
            ("dropped whole", &dropping, true, &read[..], 1),
            ("an installed kit", &no_config, false, &read[..], 0),
            ("its collar", &no_collar, false, &read[..], 0),
            ("its values", &clamped, false, &read[..], 0),
            ("not read yet", &no_config, false, &read[..1], 1),
            ("an installed kit changed", &adjusted, false, &read[..], 1),
        ] {
            let mut cells = RunCells::default();
            cells.export_started(ExportId(1), "co Midcup Map");
            if !validated_after {
                cells.exports_validated();
            }
            cells.queue(PipelineEvent::Message(made.clone()));
            if validated_after {
                cells.exports_validated();
            }

            cells.place_again(&BTreeMap::new(), read);
            assert_eq!(cells.events.len(), left, "{case}");
        }
    }

    // Kept past the check after the run, they would be placed again by every later check.
    #[test]
    fn dropped_events_are_placed_no_more() {
        let mut cells = RunCells::default();
        cells.export_started(ExportId(1), "co Midcup Map");
        cells.queue(PipelineEvent::ExportProcessed {
            export_id: ExportId(1),
        });
        cells.place_again(&BTreeMap::new(), &[]);
        let placed = cells.version();
        cells.place(&BTreeMap::new());
        assert_eq!(cells.version(), placed, "`place` finds nothing new");
        cells.place_again(&BTreeMap::new(), &[]);
        assert!(cells.version() > placed, "premise: kept for the next step");
        let placed = cells.version();
        cells.check_ended();
        cells.place_again(&BTreeMap::new(), &[]);
        cells.place(&BTreeMap::new());
        assert_eq!(cells.version(), placed);
        assert!(cells.rows["co Midcup Map"].processed, "its outcome stays");
    }

    #[test]
    fn a_reset_forgets_that_the_run_wrote_files() {
        let mut cells = RunCells::default();
        cells.export_started(ExportId(1), "co Midcup Map");
        cells.processed(ExportId(1));
        cells.complete(3, BTreeMap::new());
        assert!(cells.keeps_outcomes(), "premise: the run wrote files");
        assert!(!cells.rows.is_empty(), "premise: the run reached a row");
        cells.reset();
        assert!(
            !cells.keeps_outcomes(),
            "a reset keeping files_written would keep the next run's outcomes too"
        );
    }

    // A member would see the same problem listed twice, or a different problem missing from a cell's messages.
    #[test]
    fn same_finding_tells_findings_apart_by_every_field_but_the_export_id() {
        let folder = finding(folder_scope(1, "Players/01 - A"));
        let roster = finding(roster_scope(1, "players.txt", 2, Some(3)));
        let export = finding(Scope::Export {
            export_id: ExportId(1),
        });
        let file = finding(Scope::File {
            export_id: ExportId(1),
            path: path("Players/01 - A/model.fmdl"),
        });
        let run = finding(Scope::Run);
        let cases = [
            (
                "code",
                folder.clone(),
                changed(&folder, |message| {
                    message.code.code = "texture_repacked".into();
                }),
                false,
            ),
            (
                "severity",
                folder.clone(),
                changed(&folder, |message| message.severity = Severity::Error),
                false,
            ),
            (
                "disposition",
                folder.clone(),
                changed(&folder, |message| {
                    message.disposition = Disposition::DropFile;
                }),
                false,
            ),
            (
                "context",
                folder.clone(),
                changed(&folder, |message| {
                    message.context = vec![("file".to_owned(), "texture.fmdl".to_owned())];
                }),
                false,
            ),
            (
                "folder path",
                folder.clone(),
                changed(&folder, |message| {
                    message.scope = folder_scope(1, "Players/03 - B");
                }),
                false,
            ),
            (
                "roster line",
                roster.clone(),
                changed(&roster, |message| {
                    message.scope = roster_scope(1, "players.txt", 3, Some(3));
                }),
                false,
            ),
            (
                "roster file",
                roster.clone(),
                changed(&roster, |message| {
                    message.scope = roster_scope(1, "roster.txt", 2, Some(3));
                }),
                false,
            ),
            (
                "roster slot",
                roster.clone(),
                changed(&roster, |message| {
                    message.scope = roster_scope(1, "players.txt", 2, Some(4));
                }),
                false,
            ),
            (
                "file path",
                file.clone(),
                changed(&file, |message| {
                    message.scope = Scope::File {
                        export_id: ExportId(1),
                        path: path("Players/03 - B/model.fmdl"),
                    };
                }),
                false,
            ),
            (
                "folder against file",
                folder.clone(),
                changed(&folder, |message| {
                    message.scope = Scope::File {
                        export_id: ExportId(1),
                        path: path("Players/01 - A"),
                    };
                }),
                false,
            ),
            ("export id", export.clone(), other_export(&export, 2), true),
            ("run scope", run.clone(), other_export(&run, 2), true),
            (
                "folder export id",
                folder.clone(),
                other_export(&folder, 2),
                true,
            ),
            ("file export id", file.clone(), other_export(&file, 2), true),
            (
                "roster export id",
                roster.clone(),
                other_export(&roster, 2),
                true,
            ),
        ];
        for (name, a, b, expected) in cases {
            assert_eq!(same_finding(&a, &b), expected, "{name}");
        }
    }
}
