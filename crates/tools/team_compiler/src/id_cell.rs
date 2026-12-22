//! The grid's ID cell typed into: a team the teams list lacks is given the ID the member
//! types, written to the teams list on Enter. An entry that is no team ID, or an ID another
//! team holds, leaves a note in the cell's tooltip instead; the second asks, in the row's
//! place, whether to take the ID from that team.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use anyhow::Context as _;
use export_grid::{GridButton, IdCell, Row, RowBody, RowMessage, Tone};
use teams_list::{TeamId, TeamName, TeamsList};

use crate::messages::Code;

/// The labels of the question's buttons, left to right.
const QUESTION_BUTTONS: [&str; 2] = [YES, "No"];
/// Yes's label among the question's buttons.
pub(crate) const YES: &str = "Yes";

/// What the last Enter in a row's ID cell left there, until the member types an ID that is
/// written (the draft's `S.ids`, less the typed text, which the grid keeps).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Note {
    /// The text is not a number from 701 to 920.
    NotAnId,
    /// The write failed, the list on disk unchanged (`teams_list_read_only`).
    ReadOnly,
    /// `holder` has `id` in the teams list: the row asks whether to give it to its team.
    InUse { id: TeamId, holder: TeamName },
}

impl Note {
    /// The cell's tooltip while the note stands.
    fn text(&self) -> String {
        match self {
            Note::NotAnId => format!(
                "A team ID is a number from {} to {}",
                TeamId::MIN,
                TeamId::MAX
            ),
            Note::ReadOnly => format!(
                "{}: the data folder is not writable, so the teams list was not changed",
                Code::TeamsListReadOnly.as_str()
            ),
            Note::InUse { id, holder } => format!("{} is in use by {holder}", id.get()),
        }
    }
}

/// The tooltip of the ID cell of `team`, a team the teams list lacks, before any Enter.
pub(crate) fn unknown_team_tooltip(team: &TeamName) -> String {
    format!(
        "{}: {team} is not on the teams list. Type its ID ({}-{}) and press Enter to add it",
        Code::TeamNameUnknown.as_str(),
        TeamId::MIN,
        TeamId::MAX
    )
}

/// What an Enter in an ID cell asks for, by what the member typed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Not all digits, or a number outside 701-920.
    NotAnId,
    /// An ID `holder` has in the teams list: the row asks first.
    InUse { id: TeamId, holder: TeamName },
    /// An ID no team has: it is written.
    Free(TeamId),
}

/// The verdict on `text`, typed into an ID cell, against the teams list as the file at `path`
/// holds it now. `checked`, the list the grid's last check read, may be older: another row can
/// have been given the ID since.
///
/// `checked` stands in when the file gives no list. That hides nothing: an entry that is no
/// team ID is refused whatever the list, and for any other, [`test_write`] or [`write`] then
/// fails on the same file, which leaves the read-only note.
pub(crate) fn judge(text: &str, path: Option<&Path>, checked: &TeamsList) -> Verdict {
    match read_list(path) {
        Ok((_, list)) => verdict(text, &list),
        Err(error) => {
            log::debug!("an ID is judged against the last check's teams list: {error:#}");
            verdict(text, checked)
        }
    }
}

/// The verdict on `text`, typed into an ID cell, against `list`.
fn verdict(text: &str, list: &TeamsList) -> Verdict {
    // `u16::from_str` also takes a leading `+`, which is no team ID.
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let Some(id) = digits
        .then(|| text.parse::<u16>().ok())
        .flatten()
        .and_then(|number| TeamId::new(number).ok())
    else {
        return Verdict::NotAnId;
    };
    match list.name_of(id) {
        Some(holder) => Verdict::InUse {
            id,
            holder: holder.clone(),
        },
        None => Verdict::Free(id),
    }
}

/// The teams list `judge`, `write` and `test_write` work on, read from `path`: `path` itself and
/// the parsed list, the bundled list when the file is missing. An error for no `path`,
/// a file that cannot be read, or one that is no teams list.
fn read_list(path: Option<&Path>) -> anyhow::Result<(&Path, TeamsList)> {
    let path = path.context("there is no data folder to write the teams list in")?;
    let parsed = match fs::read_to_string(path) {
        Ok(text) => TeamsList::parse(&text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            TeamsList::parse(TeamsList::UPSTREAM)
        }
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", path.display()));
        }
    };
    let list = parsed.with_context(|| format!("{} is no teams list", path.display()))?;
    Ok((path, list))
}

/// Gives `team` the ID `id` in the teams list at `path` ([`TeamsList::assign`]): the list
/// is read from there (the bundled list when the file is missing), then written back whole,
/// replacing the file. Any failure leaves the file as it was: no `path` (a relative
/// setting with no data folder), a file that cannot be read or is no teams list, a write
/// the folder refuses.
pub(crate) fn write(path: Option<&Path>, id: TeamId, team: TeamName) -> anyhow::Result<()> {
    let (path, mut list) = read_list(path)?;
    list.assign(id, team);
    crate::paths::replace_file(path, list.write().as_bytes())
}

/// Whether the folder holding the teams list at `path` will take a file: everything `write`
/// checks short of changing the list on disk — `read_list`, then an empty file at
/// [`crate::paths::temporary_beside`]'s path written and removed. It never creates the list
/// nor changes its bytes, and removes its file whether the write succeeds or fails. A
/// removal that fails leaves the file: its error is the one returned after a write that
/// succeeded, and is only logged after a write that failed. `enter_id`
/// runs it before asking anything, so a write the folder will refuse is found before the
/// member is asked to reassign an ID.
pub(crate) fn test_write(path: Option<&Path>) -> anyhow::Result<()> {
    let (path, _) = read_list(path)?;
    let temporary = crate::paths::temporary_beside(path);
    if let Err(error) = fs::write(&temporary, b"") {
        if let Err(removal) = fs::remove_file(&temporary) {
            log::debug!("{}: kept: {removal}", temporary.display());
        }
        return Err(error).with_context(|| format!("cannot write {}", temporary.display()));
    }
    fs::remove_file(&temporary).with_context(|| format!("cannot remove {}", temporary.display()))
}

/// The ID cells' notes, by row key, and the rows the grid draws while a note stands: the
/// check's rows, a noted row's ID cell with its note as its tooltip, and the question in
/// place of the cells of a row that asks.
#[derive(Default)]
pub(crate) struct IdNotes {
    notes: BTreeMap<String, Note>,
    /// `None` while no note stands: the grid draws the check's rows as they are.
    shown: Option<Vec<Row>>,
    /// Bumped on each remake of `shown`, for the outcome rows' rebuild.
    version: u64,
}

impl IdNotes {
    /// The rows the grid draws: `checked`, the last check's, with the notes shown.
    pub(crate) fn rows<'a>(&'a self, checked: &'a [Row]) -> &'a [Row] {
        self.shown.as_deref().unwrap_or(checked)
    }

    /// How many times `shown` has been remade.
    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    /// The note of the row keyed `row`, if one stands.
    pub(crate) fn get(&self, row: &str) -> Option<&Note> {
        self.notes.get(row)
    }

    /// Makes `note` the row's (`None` takes its note away), over `checked`.
    pub(crate) fn set(&mut self, row: &str, note: Option<Note>, checked: &[Row]) {
        match note {
            Some(note) => self.notes.insert(row.to_owned(), note),
            None => self.notes.remove(row),
        };
        self.show(checked);
    }

    /// A step of a check replaced the rows with `checked`: a note stays on a row whose cell is
    /// still typed into, and goes with the others.
    pub(crate) fn rows_replaced(&mut self, checked: &[Row]) {
        self.notes
            .retain(|key, _| checked.iter().any(|row| row.key == *key && typed_into(row)));
        self.show(checked);
    }

    /// Remakes `shown` from `checked`: a copy only while a note stands, made when the notes
    /// or the rows change, never on a frame.
    fn show(&mut self, checked: &[Row]) {
        self.version += 1;
        self.shown = (!self.notes.is_empty()).then(|| {
            checked
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    if let Some(note) = self.notes.get(&row.key) {
                        noted(&mut row, note);
                    }
                    row
                })
                .collect()
        });
    }

    /// The settings the rows were checked with changed: a question asked under them is
    /// stale, so every `InUse` note goes, the other notes stay, and `shown` is remade over
    /// `checked`. The typed text stays in the field (egui's memory is untouched).
    pub(crate) fn close_questions(&mut self, checked: &[Row]) {
        self.notes
            .retain(|_, note| !matches!(note, Note::InUse { .. }));
        self.show(checked);
    }
}

/// The team of `row`, when its ID cell is one the member types into: the row's label, which
/// for such a row is the team's `/xx/` name.
pub(crate) fn team_of(rows: &[Row], row: &str) -> Option<TeamName> {
    let row = rows
        .iter()
        .find(|candidate| candidate.key == row && typed_into(candidate))?;
    TeamName::new(&row.label.text).ok()
}

/// Whether the member types into `row`'s ID cell: a cell missing its ID, with a tooltip.
fn typed_into(row: &Row) -> bool {
    matches!(row.id, Some(IdCell::Missing { tooltip: Some(_) }))
}

/// `row` showing `note`: its ID cell's tooltip the note, and the question after the row's
/// messages — the one message of a row whose cells the question stands in place of — while
/// the ID it names is in use.
fn noted(row: &mut Row, note: &Note) {
    if let Some(IdCell::Missing {
        tooltip: Some(tooltip),
    }) = &mut row.id
    {
        *tooltip = note.text();
    }
    if let Note::InUse { .. } = note {
        let question = RowMessage {
            text: format!("{}; reassign?", note.text()),
            tone: Tone::Warning,
            buttons: QUESTION_BUTTONS
                .iter()
                .map(|&label| GridButton {
                    label,
                    tooltip: None,
                    waits: None,
                })
                .collect(),
        };
        match &mut row.body {
            RowBody::Messages(messages) => messages.push(question),
            RowBody::Lines(_) => row.body = RowBody::Messages(vec![question]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch;

    fn id(number: u16) -> TeamId {
        TeamId::new(number).unwrap()
    }

    fn team(name: &str) -> TeamName {
        TeamName::new(name).unwrap()
    }

    #[test]
    fn an_id_is_all_digits_from_701_to_920_and_one_a_team_holds_is_asked_about() {
        let list = TeamsList::parse("ID\tName\n702\t/a/\n714\t/co/\n").unwrap();
        for (text, expected) in [
            ("700", Verdict::NotAnId),
            ("701", Verdict::Free(id(701))),
            ("920", Verdict::Free(id(920))),
            ("921", Verdict::NotAnId),
            ("7a", Verdict::NotAnId),
            ("+713", Verdict::NotAnId),
            ("", Verdict::NotAnId),
            ("70000", Verdict::NotAnId),
            (
                "702",
                Verdict::InUse {
                    id: id(702),
                    holder: team("a"),
                },
            ),
        ] {
            assert_eq!(verdict(text, &list), expected, "{text:?}");
        }
    }

    /// The tracer's `/egg/` row with `id` as its ID cell.
    fn egg_row(id: IdCell) -> Row {
        Row {
            key: "egg Midcup Tracer".to_owned(),
            label: export_grid::Cell::new("/egg/", export_grid::CellState::Blocked),
            id: Some(id),
            body: RowBody::Lines(Vec::new()),
            actions: Vec::new(),
            off: false,
            log_lines: Vec::new(),
        }
    }

    #[test]
    fn a_note_stays_while_its_row_is_typed_into_and_goes_once_a_check_lists_the_team() {
        let typed_into = [egg_row(IdCell::Missing {
            tooltip: Some(unknown_team_tooltip(&team("egg"))),
        })];
        let mut notes = IdNotes::default();
        let in_use = Note::InUse {
            id: id(702),
            holder: team("a"),
        };
        notes.set("egg Midcup Tracer", Some(in_use.clone()), &typed_into);
        notes.rows_replaced(&typed_into);
        assert_eq!(notes.get("egg Midcup Tracer"), Some(&in_use));
        assert_ne!(notes.rows(&typed_into), typed_into, "the question shows");
        let listed = [egg_row(IdCell::Known("713".to_owned()))];
        notes.rows_replaced(&listed);
        assert_eq!(notes.get("egg Midcup Tracer"), None);
        assert_eq!(notes.rows(&listed), listed);
    }

    #[test]
    fn the_team_written_is_the_rows_own_and_a_listed_row_has_none() {
        let typed_into = || IdCell::Missing {
            tooltip: Some(unknown_team_tooltip(&team("egg"))),
        };
        let other = |key: &str, label: &str, id| Row {
            key: key.to_owned(),
            label: export_grid::Cell::new(label, export_grid::CellState::Blocked),
            ..egg_row(id)
        };
        // `/egg/`'s row, typed into, comes first: a search that took any row typed into
        // would answer it for the others.
        let rows = [
            egg_row(typed_into()),
            other("v Midcup Spring", "/v/", typed_into()),
            other("a Midcup Spring", "/a/", IdCell::Known("702".to_owned())),
        ];
        assert_eq!(team_of(&rows, "v Midcup Spring"), Some(team("v")));
        assert_eq!(team_of(&rows, "a Midcup Spring"), None);
    }

    #[test]
    fn a_written_id_is_in_the_file_with_the_other_rows_kept() {
        let temp = scratch("id_cell_write_lands");
        let path = temp.path().join("teams_list.txt");
        fs::write(&path, "ID\tName\r\n702\t/a/\r\n714\t/co/\r\n").unwrap();
        write(Some(&path), id(713), team("egg")).unwrap();
        let list = TeamsList::parse(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(list.id_of(&team("egg")), Some(id(713)));
        assert_eq!(list.id_of(&team("a")), Some(id(702)));
        assert_eq!(list.id_of(&team("co")), Some(id(714)));
    }

    #[test]
    fn a_missing_file_is_written_from_the_bundled_list_with_the_id() {
        let temp = scratch("id_cell_write_bundled");
        let path = temp.path().join("teams_list.txt");
        let bundled = TeamsList::parse(TeamsList::UPSTREAM).unwrap();
        write(Some(&path), id(772), team("egg")).unwrap();
        let mut expected = bundled;
        expected.assign(id(772), team("egg"));
        assert_eq!(fs::read_to_string(&path).unwrap(), expected.write());
    }

    #[test]
    fn a_folder_that_takes_no_file_fails_the_write_and_no_data_folder_too() {
        let temp = scratch("id_cell_write_refused");
        // A file where the data folder should be: no file goes inside it, on any system.
        let data = temp.path().join("data");
        fs::write(&data, "a file").unwrap();
        let path = data.join("teams_list.txt");
        assert!(write(Some(&path), id(713), team("egg")).is_err());
        assert_eq!(fs::read_to_string(&data).unwrap(), "a file");
        assert!(write(None, id(713), team("egg")).is_err());
    }

    #[test]
    fn a_file_that_is_no_teams_list_fails_the_write_and_keeps_its_bytes() {
        let temp = scratch("id_cell_write_unparseable");
        let path = temp.path().join("teams_list.txt");
        fs::write(&path, "not a teams list").unwrap();
        assert!(write(Some(&path), id(713), team("egg")).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"not a teams list");
    }

    #[test]
    fn a_path_that_is_a_folder_fails_the_write_and_creates_nothing() {
        let temp = scratch("id_cell_write_folder");
        let path = temp.path().join("teams_list.txt");
        fs::create_dir(&path).unwrap();
        let error = write(Some(&path), id(713), team("egg")).unwrap_err();
        assert!(
            format!("{error:#}").contains("cannot read"),
            "the read's own error: {error:#}"
        );
        assert!(
            fs::read_dir(&path).unwrap().next().is_none(),
            "nothing created inside it"
        );
    }

    #[test]
    fn test_write_needs_a_data_folder_and_a_writable_one_stays_empty() {
        assert!(test_write(None).is_err(), "no data folder");
        let temp = scratch("id_cell_test_write_empty");
        let path = temp.path().join("teams_list.txt");
        test_write(Some(&path)).unwrap();
        assert!(
            fs::read_dir(temp.path()).unwrap().next().is_none(),
            "the folder is still empty: no list created, no temporary left"
        );
    }

    #[test]
    fn test_write_refuses_a_folder_where_its_temporary_would_go() {
        let temp = scratch("id_cell_test_write_blocked");
        let path = temp.path().join("teams_list.txt");
        fs::write(&path, "ID\tName\n702\t/a/\n").unwrap();
        // A folder where the temporary file's name would be: no file goes there.
        fs::create_dir(crate::paths::temporary_beside(&path)).unwrap();
        assert!(test_write(Some(&path)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"ID\tName\n702\t/a/\n");
    }

    #[test]
    fn test_write_leaves_a_present_list_untouched_and_refuses_a_non_list() {
        let temp = scratch("id_cell_test_write_list");
        let path = temp.path().join("teams_list.txt");
        fs::write(&path, "ID\tName\n702\t/a/\n").unwrap();
        test_write(Some(&path)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"ID\tName\n702\t/a/\n");
        assert_eq!(
            fs::read_dir(temp.path()).unwrap().count(),
            1,
            "nothing beside the list left"
        );
        fs::write(&path, "not a teams list").unwrap();
        assert!(test_write(Some(&path)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"not a teams list");
    }
}
