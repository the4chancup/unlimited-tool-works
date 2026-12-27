//! The window's reads of the listed exports: the rows they give the grid, and
//! what each says of its export's upgrade.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use export_grid::{CellKey, CellState, ExportMap, Row, RowBody};
use studio_core::LogLine;
use teams_list::TeamName;

use crate::grid_rows::{self, ListedExport, ReadRow};

/// The rows a read gives the grid.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RowsRead {
    /// Every row: the read's rows replace the grid's.
    Every,
    /// The rows with these keys, each replaced in its place.
    Only(BTreeSet<String>),
}

/// What a read of listed exports runs with.
struct ReadRequest {
    /// The exports to read, in listing order when they are every one.
    exports: Vec<ListedExport>,
    /// The rows the read of `exports` gives.
    rows: RowsRead,
    /// The Save field's text, the save a team export is read with; `None` to
    /// read it without a save.
    save_text: Option<String>,
    /// The exports folder, `-o`.
    output: PathBuf,
}

/// The read in flight.
struct RunningRead {
    /// Its thread, which ends with the read's rows.
    thread: JoinHandle<Vec<ReadRow>>,
    /// The rows it gives.
    rows: RowsRead,
}

/// What `Reads::poll` found this frame.
pub(crate) enum ReadPoll {
    /// No read ended, or one whose rows are dropped.
    Nothing,
    /// A read ended and its rows are in the grid.
    Rows,
    /// A read's thread panicked: the rows stay, the log gets one Error line.
    Stopped,
}

/// The folder a read export's upgrade writes, and what its row was before the
/// folder held it back.
struct Output {
    /// The folder.
    folder: PathBuf,
    /// Whether the folder existed when it was last looked for.
    exists: bool,
    /// The row and the readiness the read gave, while the grid's row is
    /// [`grid_rows::existing_row`] or [`grid_rows::skipped_row`] in their
    /// place; `None` otherwise.
    as_read: Option<(Row, bool)>,
}

impl Output {
    /// `folder`, not looked for yet.
    fn new(folder: PathBuf) -> Output {
        Output {
            folder,
            exists: false,
            as_read: None,
        }
    }
}

/// The window's reads of the listed exports: a thread has each export read as
/// the upgrade reads it up to the write, a few at once
/// ([`grid_rows::read_rows`]), and the rows it ends with go in the grid. A read
/// is of every export ([`Self::start`], which `Tool::read_every` calls) or of one
/// the member made a pick for ([`Self::read_alone`]). One asked for while
/// another runs starts once that one ends:
/// - a read of every export takes the place of what was queued, and the rows
///   of the read in flight are dropped, since it reads them again;
/// - the picks made meanwhile are read together, and the rows of the read in
///   flight are kept.
#[derive(Default)]
pub(crate) struct Reads {
    /// The rows the grid shows: the last read of every export's, each row read
    /// alone since then in its place, and a message for one that its upgraded
    /// folder holds back ([`Self::look_at_output`]). When there are none at a
    /// start, the listing's take their place until a read ends.
    rows: Vec<Row>,
    /// Each row's map, in the same order, as the read left the row: it is not drawn
    /// while the row is a message.
    maps: Vec<ExportMap>,
    /// Each row's readiness, in the same order: a read writes `rows`, `maps`, `ready`,
    /// `missing` and `outputs` together, never apart.
    ready: Vec<bool>,
    /// Each row's team when the save does not hold it, in the same order.
    missing: Vec<Option<TeamName>>,
    /// What each row's upgrade writes, in the same order; `None` for a row whose
    /// export was not read through.
    outputs: Vec<Option<Output>>,
    /// The read in flight.
    running: Option<RunningRead>,
    /// The read to start once the one in flight ends.
    queued: Option<ReadRequest>,
    /// The Save text, `None` without a save, and the exports folder of the last
    /// start; `None` before the first.
    started_with: Option<(Option<String>, PathBuf)>,
}

impl Reads {
    /// Asks for a read of `exports`, every listed one, into `output` and with
    /// the save `save_text` names, or without one when it is `None`. When the
    /// grid has no rows, before the first read or after a read of no export, the
    /// listing's take their place until a read ends.
    pub(crate) fn start(
        &mut self,
        exports: Vec<ListedExport>,
        save_text: Option<String>,
        output: PathBuf,
    ) {
        if self.rows.is_empty() {
            self.replace_rows(grid_rows::listing_rows(&exports));
        }
        self.started_with = Some((save_text.clone(), output.clone()));
        self.ask(ReadRequest {
            exports,
            rows: RowsRead::Every,
            save_text,
            output,
        });
    }

    /// Puts `read`'s rows in the place of the grid's.
    fn replace_rows(&mut self, read: Vec<ReadRow>) {
        self.rows.clear();
        self.maps.clear();
        self.ready.clear();
        self.missing.clear();
        self.outputs.clear();
        for read in read {
            self.maps.push(grid_rows::map_of(&read.row));
            self.rows.push(read.row);
            self.ready.push(read.ready);
            self.missing.push(read.missing);
            self.outputs.push(read.output.map(Output::new));
        }
    }

    /// Looks whether the upgraded folder of the export at `at` in the rows holds
    /// it back: the folder exists, or a ready export above writes it too, and only
    /// one of them can be written. If so its row says that, and is not ready; if
    /// not the row and its readiness are as its read gave them. The rows above
    /// are looked at first. An export that was not read through has no such
    /// folder, and its row stays. Two folders whose names differ in letter case
    /// alone are left to the run.
    pub(crate) fn look_at_output(&mut self, at: usize) {
        let (above, from_here) = self.outputs.split_at_mut(at);
        let Some(output) = &mut from_here[0] else {
            return;
        };
        if let Some((row, ready)) = output.as_read.take() {
            self.rows[at] = row;
            self.ready[at] = ready;
        }
        output.exists = output.folder.exists();
        let writes_it = |(other, &ready): (&Option<Output>, &bool)| {
            let same = |other: &Output| other.folder == output.folder;
            ready && other.as_ref().is_some_and(same)
        };
        let message = if output.exists {
            grid_rows::existing_row(&self.rows[at], &output.folder)
        } else if let Some(first) = above.iter().zip(&self.ready).position(writes_it) {
            grid_rows::skipped_row(&self.rows[at], &self.rows[first].key)
        } else {
            return;
        };
        let row = std::mem::replace(&mut self.rows[at], message);
        let ready = std::mem::replace(&mut self.ready[at], false);
        output.as_read = Some((row, ready));
    }

    /// The places of the rows that say their upgraded folder exists.
    pub(crate) fn existing_outputs(&self) -> Vec<usize> {
        let says_so = |at: &usize| {
            let output = self.outputs[*at].as_ref();
            output.is_some_and(|output| output.exists)
        };
        (0..self.outputs.len()).filter(says_so).collect()
    }

    /// Whether the row keyed `key` is a message in place of its cells, which says
    /// why its export is not upgraded.
    pub(crate) fn is_message(&self, key: &str) -> bool {
        let row = self.rows.iter().find(|row| row.key == key);
        row.is_some_and(|row| matches!(row.body, RowBody::Messages(_)))
    }

    /// The upgraded folder of the export whose row is keyed `key`.
    pub(crate) fn output_of(&self, key: &str) -> Option<&Path> {
        let at = self.rows.iter().position(|row| row.key == key)?;
        let output = self.outputs[at].as_ref()?;
        Some(&output.folder)
    }

    /// The log lines of every row, those [`grid_rows::row_lines`] gives each, in
    /// the rows' order, and the grid cell each acts for.
    pub(crate) fn log_lines(&mut self) -> (Vec<LogLine>, Vec<CellKey>) {
        let mut lines = Vec::new();
        let mut cells = Vec::new();
        for row in &mut self.rows {
            let (row_lines, row_cells) = grid_rows::row_lines(row);
            lines.extend(row_lines);
            cells.extend(row_cells);
        }
        (lines, cells)
    }

    /// Asks for a read of `export` alone, the row keyed `key`, with or without
    /// a save as the last start, and with its exports folder.
    pub(crate) fn read_alone(&mut self, key: String, export: ListedExport) {
        if let Some(queued) = &mut self.queued
            && let RowsRead::Only(keys) = &mut queued.rows
        {
            queued.exports.push(export);
            keys.insert(key);
            return;
        }
        let (save_text, output) = self
            .started_with
            .clone()
            .expect("the grid has rows to pick in only once a read has started");
        self.ask(ReadRequest {
            exports: vec![export],
            rows: RowsRead::Only(BTreeSet::from([key])),
            save_text,
            output,
        });
    }

    /// Starts the read `request` asks for, or queues it in the place of any
    /// other when a read is in flight.
    fn ask(&mut self, request: ReadRequest) {
        if self.running.is_some() {
            self.queued = Some(request);
        } else {
            self.launch(request);
        }
    }

    /// Whether the last start was made with `save_text`, or without a save when
    /// it is `None`, and with `output`.
    pub(crate) fn started_with(&self, save_text: Option<&str>, output: &Path) -> bool {
        self.started_with
            .as_ref()
            .is_some_and(|(save, folder)| save.as_deref() == save_text && folder == output)
    }

    /// Spawns the read `request` asks for.
    fn launch(&mut self, request: ReadRequest) {
        let ReadRequest {
            exports,
            rows,
            save_text,
            output,
        } = request;
        let thread = std::thread::spawn(move || grid_rows::read_rows(exports, save_text, output));
        self.running = Some(RunningRead { thread, rows });
    }

    /// The read in flight's end, polled once a frame. A queued read starts at
    /// once, and when it is of every export the ended one's outcome is dropped.
    /// Otherwise the ended read's rows go in the grid; a panicked thread
    /// reports `Stopped`, the rows kept.
    pub(crate) fn poll(&mut self) -> ReadPoll {
        let ended = |running: &mut RunningRead| running.thread.is_finished();
        let Some(running) = self.running.take_if(ended) else {
            return ReadPoll::Nothing;
        };
        let outcome = running.thread.join();
        if let Some(request) = self.queued.take() {
            let every = request.rows == RowsRead::Every;
            self.launch(request);
            if every {
                return ReadPoll::Nothing;
            }
        }
        let Ok(read) = outcome else {
            return ReadPoll::Stopped;
        };
        match running.rows {
            RowsRead::Every => self.replace_rows(read),
            RowsRead::Only(_) => {
                for read in read {
                    if let Some(at) = self.rows.iter().position(|row| row.key == read.row.key) {
                        self.maps[at] = grid_rows::map_of(&read.row);
                        self.rows[at] = read.row;
                        self.ready[at] = read.ready;
                        self.missing[at] = read.missing;
                        self.outputs[at] = read.output.map(Output::new);
                    }
                }
            }
        }
        ReadPoll::Rows
    }

    /// The rows being read, by the read in flight or the queued one: none when
    /// there is no read.
    pub(crate) fn rows_read(&self) -> RowsRead {
        let running = self.running.as_ref().map(|running| &running.rows);
        let queued = self.queued.as_ref().map(|queued| &queued.rows);
        let mut reading = BTreeSet::new();
        for rows in running.into_iter().chain(queued) {
            match rows {
                RowsRead::Every => return RowsRead::Every,
                RowsRead::Only(keys) => reading.extend(keys.iter().cloned()),
            }
        }
        RowsRead::Only(reading)
    }

    /// Whether a read is in flight, or ended and not yet polled.
    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether the read in flight has ended and is not yet polled, for a test that needs
    /// what it read to be past changing.
    #[cfg(test)]
    pub(crate) fn ended_unpolled(&self) -> bool {
        let running = self.running.as_ref();
        running.is_some_and(|running| running.thread.is_finished())
    }

    /// The rows the grid shows.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Each row's map, in `rows`' order.
    pub(crate) fn maps(&self) -> &[ExportMap] {
        &self.maps
    }

    /// The rows the grid shows, then the row each read gave that a message
    /// stands in place of ([`Self::look_at_output`]).
    pub(crate) fn every_row(&mut self) -> impl Iterator<Item = &mut Row> {
        let outputs = self.outputs.iter_mut().flatten();
        let as_read = outputs.filter_map(|output| output.as_read.as_mut().map(|(row, _)| row));
        self.rows.iter_mut().chain(as_read)
    }

    /// Each row's readiness, in `rows`' order: whether the read left the export
    /// ready to upgrade; never while its upgraded folder holds it back
    /// ([`Self::look_at_output`]).
    pub(crate) fn ready(&self) -> &[bool] {
        &self.ready
    }

    /// Whether an export has not been read: any before the first read ends, and a
    /// team's while there is no save to read it with. One whose row is a message
    /// has been.
    pub(crate) fn any_unread(&self) -> bool {
        let mut rows = self.rows.iter();
        rows.any(|row| row.label.state == CellState::Unchecked)
    }

    /// Whether an export is ready to upgrade, as [`Self::ready`] says it.
    pub(crate) fn any_ready(&self) -> bool {
        self.ready.iter().any(|ready| *ready)
    }

    /// The teams of `rows` the save does not hold, in the rows' order, each
    /// once.
    pub(crate) fn missing_teams(&self) -> Vec<&TeamName> {
        let mut teams = Vec::new();
        for team in self.missing.iter().flatten() {
            if !teams.contains(&team) {
                teams.push(team);
            }
        }
        teams
    }
}
