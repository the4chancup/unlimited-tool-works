//! The settings framework: one TOML file holding the common settings under `[common]` and one
//! table per tool under its id (`[compiler]`). Loading fills missing common keys with their
//! defaults; each tool's `default_settings()` is merged into its table the same way, which is what
//! carries settings across versions without a migration step.
//!
//! Saving is the caller's policy: this module writes the file and reports failure; the shell
//! keeps the in-memory settings and raises the `settings_save_failed` condition.

mod common;
#[cfg(not(target_arch = "wasm32"))]
mod location;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) use common::pes_folder_pattern;
pub use common::{CommonSettings, Theme, WindowPlace};
#[cfg(not(target_arch = "wasm32"))]
pub use location::{SETTINGS_FILE_NAME, resolve_data_dir, settings_file_writable, user_config_dir};
use log::debug;
use toml::{Table, Value};
use toml_edit::{DocumentMut, Item as EditItem, Table as EditTable};

/// The key of the common section; no tool may use it as its id.
pub const COMMON_KEY: &str = "common";

/// Everything the settings file holds.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// The `[common]` section.
    pub common: CommonSettings,
    /// One table per tool, keyed by tool id, exactly as read (unknown keys included).
    tools: BTreeMap<String, Table>,
    /// The session's values, `to_table()`'s form, as of the last `parse` or successful
    /// `save`: what a save tells the session's own changes from the file's. `None` for
    /// settings that came from no file (`Settings::default()`).
    baseline: Option<Table>,
    /// The text a fresh write starts from (`with_template`): the bundled settings file, so a
    /// written file carries its comments. `None` writes the bare values.
    template: Option<&'static str>,
}

impl PartialEq for Settings {
    // `baseline` is bookkeeping for `save`, not part of what the settings hold: a
    // settings loaded from a file equals one built to the same values.
    fn eq(&self, other: &Self) -> bool {
        self.common == other.common && self.tools == other.tools && self.template == other.template
    }
}

/// Why the settings file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The file exists but could not be read.
    #[error("cannot read the settings file")]
    Io(#[from] io::Error),
    /// The file is not valid TOML, or a section has the wrong shape.
    #[error("cannot understand the settings file")]
    Parse(#[from] toml::de::Error),
    /// A top-level key other than `common` is not a table (`foo = 1` at the root).
    #[error("settings key `{0}` is not a section")]
    NotASection(String),
}

impl Settings {
    /// Reads the settings file. A missing file is not an error: it yields the defaults, and the
    /// first save creates it.
    pub fn load(path: &Path) -> Result<Settings, SettingsError> {
        match fs::read_to_string(path) {
            Ok(text) => Settings::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(error) => Err(error.into()),
        }
    }

    /// Parses settings-file text.
    pub fn parse(text: &str) -> Result<Settings, SettingsError> {
        let mut root: Table = toml::from_str(text)?;
        let common = match root.remove(COMMON_KEY) {
            Some(value) => value.try_into()?,
            None => CommonSettings::default(),
        };
        let mut tools = BTreeMap::new();
        for (key, value) in root {
            match value {
                Value::Table(table) => {
                    tools.insert(key, table);
                }
                _ => return Err(SettingsError::NotASection(key)),
            }
        }
        let mut settings = Settings {
            common,
            tools,
            baseline: None,
            template: None,
        };
        // `to_table` fails only on a `common` value TOML cannot write, which `save`
        // reports before `baseline` is ever read; `None` just writes the whole state.
        settings.baseline = settings.to_table().ok();
        Ok(settings)
    }

    /// Sets the text a fresh write of `save` starts from: the bundled settings file, so the
    /// written file carries its comments, the session's values replacing the template's own.
    /// A file that exists and parses is edited in place, template or not.
    pub fn with_template(mut self, text: &'static str) -> Settings {
        self.template = Some(text);
        self
    }

    /// Writes the settings file atomically: to a sibling `<path>.<pid>-<n>.tmp`, then renamed
    /// over `path`, so a failure mid-write never leaves a truncated file behind, and two saves
    /// at once (two Studio processes, the GUI open while `quick_compile.bat` starts another; or
    /// two threads of one) never share a temporary file. An existing file is edited in place:
    /// comments, blank lines and key order written by hand survive.
    ///
    /// A save writes only what this session changed since it last read the file or last
    /// wrote it (`baseline`), not the session's whole state: two windows open at once each
    /// hold their own copy, and a save of the whole copy puts back every value the other
    /// window changed meanwhile. So a `desired` value that still equals `baseline`'s is no
    /// change of the session's, and the file's own value stands, its absence included; one
    /// that differs is the session's change and is written, its absence included. With no
    /// baseline, or a file missing or not TOML, the session's whole state is written.
    ///
    /// After a successful write `baseline` becomes the session's own values (`desired`), not
    /// the file's: a value another window changed still differs from the session's copy, and
    /// remembering the file's value would have the next save write the session's stale copy
    /// back over it. After a failed write `baseline` stays as it was, so the next save still
    /// writes the change.
    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        static SAVE_COUNTER: AtomicU64 = AtomicU64::new(0);
        let desired = self.to_table().map_err(io::Error::other)?;
        // A file with nothing to keep is written fresh: none yet, one that is not text, or one that
        // is not TOML (broken by hand since the session loaded it). The fresh text is the
        // `template`'s edited to the session's values when one is set and its own edit reads back —
        // the file then carries its comments — and the values alone otherwise. The session's values
        // win there as they win over any hand edit made while the GUI runs, and a folder that
        // cannot be written fails the write below, whatever the read said. So is a file whose edit
        // would not read back as the settings: a shape the in-place edit cannot carry would come
        // out as text `load` refuses and the next start could not open.
        let fresh = |why: &str| -> io::Result<String> {
            let regenerated = toml::to_string_pretty(&desired).map_err(io::Error::other)?;
            let written = regenerated
                .parse::<DocumentMut>()
                .expect("`toml`'s own output is valid TOML");
            Ok(
                match self.template.and_then(|template| {
                    fresh_from_template(template, &desired, written.as_table())
                }) {
                    Some(edited) => {
                        debug!("{}: written fresh from the template, {why}", path.display());
                        edited
                    }
                    None => {
                        debug!("{}: written fresh, {why}", path.display());
                        regenerated
                    }
                },
            )
        };
        let text = match fs::read_to_string(path) {
            Ok(existing) => match (existing.parse::<DocumentMut>(), toml::from_str(&existing)) {
                (Ok(mut document), Ok(held)) => {
                    // What the save leaves behind: with a baseline, the file's own values
                    // with this session's changes laid over them; the session's whole
                    // state otherwise.
                    let target = match self.baseline.as_ref() {
                        Some(baseline) => {
                            let mut target = merge_desired(&held, baseline, &desired);
                            drop_stale_folder_keys(&mut target, baseline, &desired);
                            target
                        }
                        None => desired.clone(),
                    };
                    let regenerated = toml::to_string_pretty(&target).map_err(io::Error::other)?;
                    let written = regenerated
                        .parse::<DocumentMut>()
                        .expect("`toml`'s own output is valid TOML");
                    apply_desired(document.as_table_mut(), &held, written.as_table(), &target);
                    reads_back(document.to_string(), &target).unwrap_or_else(|| {
                        debug!(
                            "{}: written fresh, the edit did not read back",
                            path.display()
                        );
                        regenerated
                    })
                }
                _ => fresh("not TOML")?,
            },
            Err(error) => fresh(&format!("not edited: {error}"))?,
        };
        let mut temp_name = path.file_name().unwrap_or_default().to_owned();
        let sequence = SAVE_COUNTER.fetch_add(1, Ordering::Relaxed);
        temp_name.push(format!(".{}-{sequence}.tmp", std::process::id()));
        let temp = path.with_file_name(temp_name);
        let write_and_swap = || -> io::Result<()> {
            fs::write(&temp, text)?;
            fs::rename(&temp, path)
        };
        if let Err(error) = write_and_swap() {
            // Best effort: the original error is the one to report.
            if let Err(cleanup_error) = fs::remove_file(&temp) {
                debug!(
                    "{}: the leftover temporary file was not removed: {cleanup_error}",
                    temp.display()
                );
            }
            return Err(error);
        }
        self.baseline = Some(desired);
        Ok(())
    }

    /// The file's values: `[common]` first, then one table per tool in id order.
    pub(crate) fn to_table(&self) -> Result<Table, toml::ser::Error> {
        let mut root = Table::new();
        root.insert(COMMON_KEY.to_owned(), Value::try_from(&self.common)?);
        for (id, table) in &self.tools {
            root.insert(id.clone(), Value::Table(table.clone()));
        }
        Ok(root)
    }

    /// A tool's section, if the file had one.
    pub fn tool(&self, tool_id: &str) -> Option<&Table> {
        self.tools.get(tool_id)
    }

    /// Replaces a tool's section.
    ///
    /// # Panics
    /// If `tool_id` is the reserved `common` key: tool ids are compile-time constants, so this is
    /// a programming error, not a runtime condition.
    pub fn set_tool(&mut self, tool_id: &str, table: Table) {
        assert_reserved_free(tool_id);
        self.tools.insert(tool_id.to_owned(), table);
    }

    /// Fills a tool's section with every default it lacks, recursing into nested tables. Values
    /// already present are kept, including ones no default names.
    ///
    /// A default is no change of the session's (`save`), so `baseline` is filled the same
    /// way: were it not, every window would write its defaults for the keys the file
    /// lacks, over a value another window had just set for one of them.
    ///
    /// # Panics
    /// If `tool_id` is the reserved `common` key (see [`Settings::set_tool`]).
    pub fn merge_defaults(&mut self, tool_id: &str, defaults: &Table) {
        assert_reserved_free(tool_id);
        let table = self.tools.entry(tool_id.to_owned()).or_default();
        merge_missing(table, defaults);
        if let Some(baseline) = &mut self.baseline {
            let remembered = baseline
                .entry(tool_id.to_owned())
                .or_insert_with(|| Value::Table(Table::new()));
            if let Value::Table(remembered) = remembered {
                merge_missing(remembered, defaults);
            }
        }
    }
}

/// `template` edited toward `desired` through `apply_desired` (`written` is `desired` written
/// fresh): the text a fresh write starts from, or `None` when `template` is not TOML or its
/// edit would not read back.
fn fresh_from_template(template: &str, desired: &Table, written: &EditTable) -> Option<String> {
    let (Ok(mut document), Ok(held)) = (
        template.parse::<DocumentMut>(),
        toml::from_str::<Table>(template),
    ) else {
        return None;
    };
    apply_desired(document.as_table_mut(), &held, written, desired);
    reads_back(document.to_string(), desired)
}

/// `edited` when it reads back as `values`, what its edit meant to leave; `None` for text
/// that is not TOML or that holds other values, which the caller then writes another way.
/// The in-place edit is trusted only as far as this check: a file that came out wrong
/// costs the next start, a file written fresh costs its comments.
fn reads_back(edited: String, values: &Table) -> Option<String> {
    match toml::from_str::<Table>(&edited) {
        Ok(read_back) if read_back == *values => Some(edited),
        _ => None,
    }
}

/// Brings `document` (the file as written, whose values are `held`) to the settings' values
/// `desired`, whose freshly written form is `written`, touching only what differs. The values
/// are compared as `toml` values, not as `toml_edit` items, whose decor is part of them: a
/// table both sides hold is recursed into; a value `held` already equals is left alone, so its
/// line stays byte for byte; any other is copied from `written`; a key `desired` lacks is
/// removed, and one the file lacks lands at the end of its table.
fn apply_desired(document: &mut EditTable, held: &Table, written: &EditTable, desired: &Table) {
    for key in held.keys().filter(|key| !desired.contains_key(*key)) {
        document.remove(key);
    }
    for (key, wanted) in desired {
        let fresh = written
            .get(key)
            .expect("`written` is `desired` written out, so it holds every key");
        match (held.get(key), wanted, document.get_mut(key)) {
            (Some(Value::Table(held)), Value::Table(wanted), Some(EditItem::Table(current))) => {
                let fresh = fresh.as_table().expect("a table is written as a table");
                apply_desired(current, held, fresh, wanted);
            }
            (Some(held), _, Some(_)) if held == wanted => {}
            // Replaced through the slot, not `insert`: `insert` resets an existing key's
            // decor, which holds the comment above it. The old value's own decor (its trailing
            // comment) moves onto the new value, and the comment above the key follows to
            // where the new kind writes it (`keep_leading_decor`).
            (_, _, Some(slot)) => {
                let header = match slot {
                    EditItem::Table(table) => Some(table.decor().clone()),
                    EditItem::ArrayOfTables(tables) => {
                        tables.iter().next().map(|table| table.decor().clone())
                    }
                    _ => None,
                };
                let decor = slot.as_value().map(|value| value.decor().clone());
                *slot = fresh.clone();
                if let (Some(decor), Some(value)) = (decor, slot.as_value_mut()) {
                    *value.decor_mut() = decor;
                }
                keep_leading_decor(document, key, header);
            }
            (_, _, None) => {
                let mut fresh = fresh.clone();
                place_tables(&mut fresh, header_position(document));
                document.insert(key, fresh);
            }
        }
    }
}

/// The position a header written under `document` takes: the enclosing table's own
/// position, so a `[key]`/`[[key]]` header renders inside its section; at the root,
/// which has none, one past the largest position any of its tables carries, so a new
/// section renders last. The tables cloned out of `written` carry `written`'s own
/// ordering, which is not the file's.
fn header_position(document: &EditTable) -> isize {
    match document.position() {
        Some(position) => position,
        None => {
            document
                .iter()
                .filter_map(|(_, item)| deepest_position(item))
                .max()
                .unwrap_or_default()
                + 1
        }
    }
}

/// The largest position `item`'s tables carry, `None` when it has none.
fn deepest_position(item: &EditItem) -> Option<isize> {
    match item {
        EditItem::Table(table) => deepest_in(table),
        EditItem::ArrayOfTables(tables) => tables.iter().filter_map(deepest_in).max(),
        _ => None,
    }
}

/// The largest position `table` and the tables under it carry, `None` when it has none.
fn deepest_in(table: &EditTable) -> Option<isize> {
    table
        .position()
        .into_iter()
        .chain(table.iter().filter_map(|(_, item)| deepest_position(item)))
        .max()
}

/// Gives every table `item` holds the `position` that orders where its header renders:
/// `item`'s own and each table nested under it, at any depth (a no-op for a value), so
/// a section inserted whole keeps its `[[key]]` tables beside its own header.
fn place_tables(item: &mut EditItem, position: isize) {
    match item {
        EditItem::Table(table) => place_in(table, position),
        EditItem::ArrayOfTables(tables) => {
            for table in tables.iter_mut() {
                place_in(table, position);
            }
        }
        _ => {}
    }
}

/// Sets `position` on `table` and every table nested under it.
fn place_in(table: &mut EditTable, position: isize) {
    table.set_position(position);
    for (_, item) in table.iter_mut() {
        place_tables(item, position);
    }
}

/// The comment above a key sits on the key itself for a `key = value` line and on the
/// (first) table's decor for a `[key]`/`[[key]]` header. A slot whose item changed kind
/// moves it over: left on the key it would land inside the header's brackets
/// (`[[# comment\nkey]]`), which is not TOML a save may write. `header` is the decor the
/// replaced item's own header carried, when it was a table kind. The new item's tables
/// take `header_position(document)` too, so a section's headers stay inside it and a root
/// inline section renders last, not where `written` put them.
fn keep_leading_decor(document: &mut EditTable, key: &str, header: Option<toml_edit::Decor>) {
    let position = header_position(document);
    let Some((mut leaf, slot)) = document.iter_mut().find(|(leaf, _)| leaf.get() == key) else {
        return;
    };
    place_tables(slot, position);
    let header_slot = match slot {
        EditItem::Table(table) => Some(table.decor_mut()),
        EditItem::ArrayOfTables(tables) => tables.get_mut(0).map(|table| table.decor_mut()),
        _ => None,
    };
    match (header_slot, header) {
        // A `key = value` became a header: the key's decor moves above the brackets and
        // is cleared off the key, which a header renders inside them.
        (Some(decor), None) => {
            if let Some(prefix) = leaf.leaf_decor().prefix().cloned() {
                decor.set_prefix(prefix);
            }
            leaf.leaf_decor_mut().clear();
        }
        // A header replaced by a fresh header keeps its own decor.
        (Some(decor), Some(header)) => *decor = header,
        // A header became a `key = value`: its decor's comment moves back above the key,
        // and the key gets the ` = ` spacing a `key = value` line carries.
        (None, Some(header)) => {
            if let Some(prefix) = header.prefix() {
                leaf.leaf_decor_mut().set_prefix(prefix.clone());
            }
            leaf.leaf_decor_mut().set_suffix(" ");
        }
        (None, None) => {}
    }
}

/// `held` (the file's values now) with the session's changes laid over them: the table a
/// save writes. `baseline` is what the session last read or wrote, `desired` its values
/// now. A `desired` value that still equals `baseline`'s is no change of the session's,
/// so the file's own value stands, its absence included; one that differs is the
/// session's and is written, its absence included. A changed key that is a table recurses,
/// so a change inside one does not take over its other values. A side that lacks the table
/// counts as an empty one there: `[common.pes_folders]` is left out of the file while it
/// is empty, and two windows that each fill a row, or one that empties its only row, must
/// still be merged row by row, not table by table.
fn merge_desired(held: &Table, baseline: &Table, desired: &Table) -> Table {
    let empty = Table::new();
    let mut merged = Table::new();
    let held_alone = held.keys().filter(|key| !desired.contains_key(*key));
    for key in desired.keys().chain(held_alone) {
        let (wanted, base, file) = (desired.get(key), baseline.get(key), held.get(key));
        let value = if wanted == base {
            file.cloned()
        } else if let (Some(wanted_table), Some(base), Some(file)) = (
            table_or_empty(wanted, &empty),
            table_or_empty(base, &empty),
            table_or_empty(file, &empty),
        ) {
            let inner = merge_desired(file, base, wanted_table);
            // A table the session no longer holds is gone once nothing else is in it.
            (wanted.is_some() || !inner.is_empty()).then_some(Value::Table(inner))
        } else {
            wanted.cloned()
        };
        if let Some(value) = value {
            merged.insert(key.clone(), value);
        }
    }
    merged
}

/// `value` as a table for `merge_desired`: an absent one stands for an empty table, and a
/// value that is no table is `None`.
fn table_or_empty<'a>(value: Option<&'a Value>, empty: &'a Table) -> Option<&'a Table> {
    match value {
        None => Some(empty),
        Some(Value::Table(table)) => Some(table),
        Some(_) => None,
    }
}

/// Removes the keys `target`'s `[common.pes_folders]` holds in a spelling the program
/// never writes. A member may write a row under the four-digit year (`2019`) the
/// reader also takes, but the program writes two digits (`19`), and a changed row kept
/// under both spellings reads back with the old one winning: the reader keeps a
/// version's later key in key order. A key drops only when the session changed that
/// version's row, the row under the written key differing between `baseline` and
/// `desired`, its absence in one included; a row the session did not touch stays as
/// the member wrote it.
fn drop_stale_folder_keys(target: &mut Table, baseline: &Table, desired: &Table) {
    fn folders_of(root: &Table) -> Option<&Table> {
        root.get(COMMON_KEY)
            .and_then(Value::as_table)
            .and_then(|section| section.get("pes_folders"))
            .and_then(Value::as_table)
    }
    let empty = Table::new();
    let (before, after) = (
        folders_of(baseline).unwrap_or(&empty),
        folders_of(desired).unwrap_or(&empty),
    );
    let Some(merged) = target
        .get_mut(COMMON_KEY)
        .and_then(Value::as_table_mut)
        .and_then(|section| section.get_mut("pes_folders"))
        .and_then(Value::as_table_mut)
    else {
        return;
    };
    merged.retain(|key, _| match common::written_folder_key(key) {
        Some(written) if written != key => {
            before.get(written.as_str()) == after.get(written.as_str())
        }
        _ => true,
    });
}

fn assert_reserved_free(tool_id: &str) {
    assert_ne!(
        tool_id, COMMON_KEY,
        "`{COMMON_KEY}` is the common section, not a tool id"
    );
}

fn merge_missing(into: &mut Table, defaults: &Table) {
    for (key, default) in defaults {
        match (into.get_mut(key), default) {
            (None, _) => {
                into.insert(key.clone(), default.clone());
            }
            (Some(Value::Table(existing)), Value::Table(nested)) => merge_missing(existing, nested),
            (Some(_), _) => {}
        }
    }
}

#[cfg(test)]
mod tests;
