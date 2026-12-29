//! The team file panel (the draft's `interchangePanel`): an `egui::Window`
//! whose first row exports the team selected in the editor as a Team TOML
//! or a Texport, through a Save dialog that refuses the open save itself,
//! and whose rest imports a team file onto that team, the file
//! deciding the format: a Team TOML, a squad (`.4ccs`) or tactics (`.4cct`)
//! file, or a Texport. The member picks which of the sections the file
//! holds load (stats, aesthetics, gameplan), reads what the import will
//! not write as written (one heading per note code saying what happened,
//! the catalog's text its tooltip, the notes grouped by key in words with
//! their players) and, for a
//! squad file, who gets which record. The staged import is the file applied
//! to copies of the target team and its players, recomputed when the save
//! changes (an edit, an undo, another save opened), the target or the
//! choices, so Apply writes what the panel shows, as one undoable edit; an
//! import that would change nothing disables Apply and says so. A
//! file that cannot be read is refused alone, in the command line's words;
//! a refusal of the chosen sections' keys is drawn under the choices, which
//! stay drawn, since unticking that section is how the member imports the
//! rest. Under the aesthetics lock the aesthetics section is never written.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::anyhow;
use pes_savefile::EditFile;
use pes_savefile::file::fresh_salt;
use pes_savefile::interchange::legacy::{read_squad, read_tactics};
use pes_savefile::interchange::team_toml::labels::{card_name, instruction, stat_name};
use pes_savefile::interchange::team_toml::{ImportNote, TeamToml, TeamTomlError};
use pes_savefile::interchange::texport::Texport;
use pes_savefile::model::names::display_name;
use pes_savefile::model::{PlayerEntry, TeamEntry};
use pes_savefile::schema::texport::texport_writes;
use pes_version::PesVersion;
use studio_core::widgets::{add_enabled, add_enabled_ui, checkbox, collapsing_header};
use studio_core::{Notice, NoticeKind, Recorder};
use team_widgets::names::append_name;
use team_widgets::tactics::{
    ATTACK_DEFENCE_LABEL, AUTO_LINEUP_LABEL, FLUID_LABEL, SWITCH_PRESETS_LABEL, instruction_label,
};

use crate::messages::{TOOL_ID, import_note, when_and_effect};
use crate::session::Session;
use crate::session::import_sections::{Sections, keep_sections};
use crate::session::journal;
use crate::session::tactics_ops::keep_unread_targets;
use crate::view::appearance::OWNERSHIP_TIP;
use crate::view::comparator;
use crate::view::{
    Panel, Refusal, SaveView, aatf_check, refuse_save_being_read, selected_team_id,
    surrender_focus, terms,
};

/// The panel's Pick dialog: the open save's version to the picked path
/// (`rfd` in the window, a stub in the tests).
pub(crate) type InterchangeDialog = Box<dyn FnMut(PesVersion) -> Option<PathBuf>>;

/// The Pick dialog's two filters, in the order the dialog lists them. The
/// dialog opens on the first, so on PES 2015 to 2017, whose Texports
/// (`TEXPORT00000000`) have no extension, "All files" comes first, or
/// "Team files" would hide the Texport. No pattern can match a file
/// without an extension instead: Windows' dialog matches nothing with
/// `*.`, and `rfd`'s filters take extensions only.
fn pick_filters(version: PesVersion) -> [(&'static str, &'static [&'static str]); 2] {
    let team_files: (&str, &[&str]) = ("Team files", &["toml", "4ccs", "4cct", "ted"]);
    let all_files: (&str, &[&str]) = ("All files", &["*"]);
    match version {
        PesVersion::Pes15 | PesVersion::Pes16 | PesVersion::Pes17 => [all_files, team_files],
        PesVersion::Pes18 | PesVersion::Pes19 | PesVersion::Pes20 | PesVersion::Pes21 => {
            [team_files, all_files]
        }
    }
}

/// The `rfd` Pick dialog, its filters in `pick_filters`' order.
#[cfg(not(test))]
pub(super) fn default_interchange_dialog() -> InterchangeDialog {
    Box::new(|version| {
        let mut dialog = rfd::FileDialog::new();
        for (name, extensions) in pick_filters(version) {
            dialog = dialog.add_filter(name, extensions);
        }
        dialog.pick_file()
    })
}

/// `default_interchange_dialog` under `cargo test`: a test reaching a real
/// file dialog panics; tests stub `view.interchange_dialog`.
#[cfg(test)]
pub(super) fn default_interchange_dialog() -> InterchangeDialog {
    Box::new(|_| panic!("a test reached a real file dialog: stub interchange_dialog"))
}

/// The export row's Save dialog: the format written and the suggested
/// path (the open save's folder and the file's name) to the picked path.
pub(super) type ExportDialog = Box<dyn FnMut(Export, &Path) -> Option<PathBuf>>;

/// The `rfd` Save dialog for the export row, filtered on the format's
/// extension where the suggested name has one.
#[cfg(not(test))]
pub(super) fn default_export_dialog() -> ExportDialog {
    Box::new(|export, suggested| {
        let mut dialog = rfd::FileDialog::new();
        if let Some(extension) = export.filter(suggested) {
            dialog = dialog.add_filter(export.name(), &[extension]);
        }
        if let Some(folder) = suggested.parent() {
            dialog = dialog.set_directory(folder);
        }
        if let Some(name) = suggested.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        dialog.save_file()
    })
}

/// `default_export_dialog` under `cargo test`: a test reaching a real file
/// dialog panics; tests stub `view.team_export_dialog`.
#[cfg(test)]
pub(super) fn default_export_dialog() -> ExportDialog {
    Box::new(|_, _| panic!("a test reached a real file dialog: stub team_export_dialog"))
}

/// The file the export row writes of the selected team.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Export {
    /// The command line's `export-toml` text.
    TeamToml,
    /// A Texport of the save's version, which PES 2017 to 2021 import
    /// from Edit mode.
    Texport,
}

impl Export {
    /// The format's name: the Save dialog's filter, and the refusal of the
    /// open save.
    pub(super) fn name(self) -> &'static str {
        match self {
            Export::TeamToml => "Team TOML",
            Export::Texport => "Texport",
        }
    }

    /// The extension the Save dialog filters on.
    pub(super) fn extension(self) -> &'static str {
        match self {
            Export::TeamToml => "toml",
            Export::Texport => "ted",
        }
    }

    /// The extension the Save dialog filters on for the `suggested` path,
    /// none where its name has no extension (a PES 2015 to 2017 Texport):
    /// the dialog adds the filter's extension to a name typed without one,
    /// and the game's Import Team finds no `TEXPORT00000000.ted`.
    pub(super) fn filter(self, suggested: &Path) -> Option<&'static str> {
        suggested.extension().map(|_| self.extension())
    }

    /// The notice's detail after `<file> written` (the draft's notices):
    /// what the file is, for the member wondering what he holds.
    fn detail(self, team_id: u32, version: PesVersion) -> String {
        match self {
            Export::TeamToml => format!(" (team {team_id} as a Team TOML)"),
            Export::Texport => format!(" (team {team_id} as a {version} Texport)"),
        }
    }

    /// The suggested file name for `team` of a `version` save at `save`:
    /// a Team TOML's `<name>.toml`, the team's display name less its
    /// slashes (`/f/` gives `f.toml`; a name in another script stays),
    /// a name left empty or holding a character a file name cannot hold
    /// (`\ / : * ? " < > |`) giving way to the short name and that one,
    /// failing the same, to the id; a Texport's `<short name>.ted` (the
    /// id when the short name is empty) on PES 2018 to 2021, and on 2015
    /// to 2017 the name the game's Import Team reads from the save's
    /// folder, `TEXPORT` and the
    /// first eight-digit hexadecimal number from `00000000` that the folder
    /// has no file of (upper case, `0000000A` after `00000009`, as the game
    /// counts), so the dialog opens on a name that writes over nothing.
    fn file_name(self, team: &TeamEntry, version: PesVersion, save: &Path) -> String {
        /// A file name's test: no character a name cannot hold.
        fn fits(name: &str) -> bool {
            !name.is_empty() && !name.chars().any(|c| "\\/:*?\"<>|".contains(c))
        }
        match self {
            Export::TeamToml => {
                let name = display_name(&team.name).replace('/', "");
                let name = name.trim();
                let file = if fits(name) {
                    name.to_owned()
                } else if fits(&team.short_name) {
                    team.short_name.clone()
                } else {
                    team.id.to_string()
                };
                format!("{file}.toml")
            }
            Export::Texport => match version {
                PesVersion::Pes15 | PesVersion::Pes16 | PesVersion::Pes17 => (0..=u32::MAX)
                    .map(|number| format!("TEXPORT{number:08X}"))
                    .find(|name| !save.with_file_name(name).exists())
                    .expect("a folder holds fewer files than eight hex digits count"),
                PesVersion::Pes18 | PesVersion::Pes19 | PesVersion::Pes20 | PesVersion::Pes21
                    if team.short_name.is_empty() =>
                {
                    format!("{}.ted", team.id)
                }
                PesVersion::Pes18 | PesVersion::Pes19 | PesVersion::Pes20 | PesVersion::Pes21 => {
                    format!("{}.ted", team.short_name)
                }
            },
        }
    }
}

/// Every section chosen: the choices as the panel starts.
const ALL_SECTIONS: Sections = Sections {
    stats: true,
    aesthetics: true,
    gameplan: true,
};

/// The panel's state on `SaveView` (`view.interchange`): the picked file,
/// the section choices, the staged import and the save state Apply left.
pub(super) struct Interchange {
    /// The last picked file, `None` before a pick.
    picked: Option<Picked>,
    /// The member's section choices, all on at first and kept for the
    /// panel's life (never a setting). The aesthetics lock masks the
    /// aesthetics choice without changing it.
    sections: Sections,
    /// The picked file staged onto the target and the key it was staged
    /// for; `Err` is a squad file that does not read against the target.
    staged: Option<(StageKey, Result<Staged, String>)>,
    /// `Session::revision` right after Apply's edit, and the team applied
    /// onto: the Applied line stands while the save is still in it,
    /// unsaved, that team is the target, and the chosen sections would
    /// change nothing more.
    applied: Option<(u64, u32)>,
    /// Whether the picked file's refusal is already in the journal: a
    /// refusal records once per pick, not once per refresh.
    refusal_recorded: bool,
}

/// The format the picked file is read as, from its name.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Format {
    /// `.toml`: a Team TOML.
    TeamToml,
    /// `.4ccs`: a squad file.
    Squad,
    /// `.4cct`: a tactics file.
    Tactics,
    /// Any other name: a Texport (`.ted`, or PES 2015 to 2017's
    /// extension-less `TEXPORT00000000`).
    Texport,
}

impl Format {
    /// The format `path`'s extension names.
    fn of(path: &Path) -> Format {
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
        match extension.as_deref() {
            Some("toml") => Format::TeamToml,
            Some("4ccs") => Format::Squad,
            Some("4cct") => Format::Tactics,
            _ => Format::Texport,
        }
    }

    /// The intro line's opening words.
    fn label(self) -> &'static str {
        match self {
            Format::TeamToml => "A Team TOML",
            Format::Squad => "A legacy squad file (.4ccs)",
            Format::Tactics => "A legacy tactics file (.4cct)",
            Format::Texport => "A Texport",
        }
    }
}

/// The picked file: its path, its format and what reading it gave.
struct Picked {
    /// The file the member picked.
    path: PathBuf,
    /// The format its name names.
    format: Format,
    /// The file read, or the refusal (`<file name>: <error>`).
    read: Result<Read, String>,
}

/// A picked file as read.
enum Read {
    /// A Team TOML, a tactics file or a Texport: its document, read once
    /// at the pick.
    Document(Box<TeamToml>),
    /// A squad file's bytes, shared with the kept input: its records land
    /// on the target's rostered players, so it is read again whenever the
    /// target or the save changes.
    Squad(Arc<[u8]>),
}

/// What a staged import was computed for: any change of it stages again.
#[derive(Debug, Clone, Copy, PartialEq)]
struct StageKey {
    /// `Session::revision`, which never repeats, across opens included.
    revision: u64,
    /// Whether the save holds unsaved changes: a Save keeps the revision and
    /// changes the team as last saved, which the import reads (`stage`).
    unsaved: bool,
    /// The target team's id.
    team: u32,
    /// The member's choices.
    sections: Sections,
    /// Whether the aesthetics lock is on.
    locked: bool,
}

/// The picked file against the target.
struct Staged {
    /// The document's `pes_version` (`None`: it names none).
    version: Option<PesVersion>,
    /// The sections the document holds keys of.
    held: Sections,
    /// A squad file's records against the players they land on, in roster
    /// order; empty for the other formats.
    pairing: Vec<Pairing>,
    /// The chosen sections applied, or the lib's refusal of them.
    import: Result<Import, String>,
}

/// One squad record and the rostered player it lands on.
struct Pairing {
    /// The roster slot, 1-based.
    slot: u8,
    /// The record's name, colour codes dropped.
    record: String,
    /// The rostered player's shirt number.
    number: u16,
    /// The rostered player's name as stored, colour codes included.
    name: String,
}

/// The chosen sections applied to copies of the target: what Apply writes
/// and what it does not.
pub(super) struct Import {
    /// The target team as the import leaves it.
    pub(super) team: TeamEntry,
    /// The target's rostered players as the import leaves them.
    pub(super) players: Vec<PlayerEntry>,
    /// Whether the import leaves the team or one of its players other than
    /// the save holds them: compared once, when staged, not every frame.
    pub(super) changes: bool,
    /// The notes grouped by code and, for a key's notes, its path, in
    /// first-seen order; every empty slot's note is one group.
    pub(super) notes: Vec<NoteGroup>,
}

/// The notes sharing a code and, for a key's notes, a path, every player's
/// slot counted as one path; an empty slot's notes share their code alone.
pub(super) struct NoteGroup {
    /// `<code> <path>`, a player's slot written `*`; an empty slot's group
    /// is `<code>` alone.
    key: String,
    /// The note's kind, which fixes the headings' order and owns each group.
    pub(super) kind: NoteKind,
    /// The catalog's `when` and `effect` for the code, as one line: the
    /// heading's tooltip.
    text: String,
    /// The key in words (`Manager ID`, `Tight Possession`), or `Empty
    /// roster slot`.
    subject: String,
    /// One per note, in the order the import gave them.
    pub(super) notes: Vec<NoteRow>,
}

/// One note of a group, as the group's list draws it.
pub(super) struct NoteRow {
    /// The roster slot the note is about (1-based, as the file's
    /// `players.NN` spells it); `None` for a team or tactics key.
    place: Option<u8>,
    /// The target team's player at that slot as stored, colour codes
    /// included; `None` when the slot holds no player.
    name: Option<String>,
    /// What the note carries: an instruction's or a playing style's name, a changed value's
    /// `19 → 0`, a shortened name's `→ ` and the name as the game shows it;
    /// empty when it carries nothing.
    detail: String,
}

/// What a click in the window asks for, done after the window is drawn.
enum Action {
    /// `Team TOML…` or `Texport…`.
    Export(Export),
    /// `Pick…`.
    Pick,
    /// `Apply`.
    Apply,
    /// `Select the team with this file's ID` under the `Import into`
    /// line: the team the picked file was exported from, by id.
    SelectTeam(u32),
}

impl Interchange {
    /// No file picked, every section chosen.
    pub(super) fn new() -> Interchange {
        Interchange {
            picked: None,
            sections: ALL_SECTIONS,
            staged: None,
            applied: None,
            refusal_recorded: false,
        }
    }

    /// Reads the file at `path` as its name's format, dropping the last
    /// file's staged import, Applied line and recorded refusal. A file
    /// that reads is a kept input named `picked <path>`; one that cannot
    /// be read or parsed is recorded with its bytes, like a save that
    /// fails to open.
    fn pick(&mut self, path: PathBuf, recorder: &Recorder) {
        let format = Format::of(&path);
        let read =
            read(&path, format, recorder).map_err(|error| format!("{}: {error}", file_name(&path)));
        self.picked = Some(Picked { path, format, read });
        self.staged = None;
        self.applied = None;
        self.refusal_recorded = false;
    }

    /// Stages the picked file onto `team` again when `key` differs from
    /// the one it was staged for: once per change, not every frame. A
    /// refusal is recorded once per pick (`refusal_recorded`), not once
    /// per recompute.
    fn refresh(&mut self, session: &Session, team: &TeamEntry, key: StageKey) {
        let (file, recorder) = (session.file(), session.recorder());
        let Some(Picked {
            path,
            read: Ok(read),
            ..
        }) = &self.picked
        else {
            return;
        };
        if self
            .staged
            .as_ref()
            .is_some_and(|(staged_for, _)| *staged_for == key)
        {
            return;
        }
        let (document, pairing) = match read {
            Read::Document(document) => (Cow::Borrowed(&**document), Vec::new()),
            Read::Squad(bytes) => match read_squad(bytes, team, file.players()) {
                Ok(document) => {
                    let pairing = pairing(file, team, &document);
                    (Cow::Owned(document), pairing)
                }
                Err(error) => {
                    if !self.refusal_recorded {
                        self.refusal_recorded = true;
                        journal::refused(path, recorder, &error);
                    }
                    self.staged = Some((key, Err(format!("{}: {error}", file_name(path)))));
                    return;
                }
            },
        };
        let chosen = Sections {
            aesthetics: key.sections.aesthetics && !key.locked,
            ..key.sections
        };
        let opened = session
            .baseline_team(team.id)
            .expect("the session kept a baseline of every team");
        let staged = Staged {
            version: document.pes_version,
            held: held(&document),
            pairing,
            import: stage(file, team, opened, &document, chosen).map_err(|error| error.to_string()),
        };
        if let Err(error) = &staged.import
            && !self.refusal_recorded
        {
            self.refusal_recorded = true;
            journal::refused(path, recorder, error);
        }
        self.staged = Some((key, Ok(staged)));
    }
}

/// `bytes` as `format`'s document, `None` for `Format::Squad`: a squad
/// file's records are read against the rostered players on each stage
/// instead of once at the pick.
fn parse(format: Format, bytes: &[u8]) -> anyhow::Result<Option<TeamToml>> {
    Ok(match format {
        Format::TeamToml => Some(TeamToml::parse(std::str::from_utf8(bytes)?)?),
        Format::Squad => None,
        Format::Tactics => Some(read_tactics(bytes)?),
        Format::Texport => Some(Texport::from_bytes(bytes, None)?.to_team_toml()?),
    })
}

/// The bytes at `path` read as `format`: a file that reads is a `picked`
/// step with its bytes kept; a refusal is recorded — `could not read` —
/// with the file's bytes kept when the read reached them.
fn read(path: &Path, format: Format, recorder: &Recorder) -> anyhow::Result<Read> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            journal::read_failed(path, recorder, &error, None);
            return Err(error.into());
        }
    };
    match parse(format, &bytes) {
        Ok(Some(document)) => {
            journal::picked(path, recorder, bytes.into());
            Ok(Read::Document(Box::new(document)))
        }
        Ok(None) => {
            let bytes: Arc<[u8]> = bytes.into();
            journal::picked(path, recorder, Arc::clone(&bytes));
            Ok(Read::Squad(bytes))
        }
        Err(error) => {
            journal::read_failed(path, recorder, &error, Some(bytes.into()));
            Err(error)
        }
    }
}

/// `path`'s file name, the whole path when it has none.
pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// The sections `document` holds. A section is held when keeping it alone
/// leaves another document than keeping none. Read from the document, not
/// from the format: a squad file carries tactics only when it has the
/// tactics block, and a Team TOML written by hand may hold any part.
pub(super) fn held(document: &TeamToml) -> Sections {
    let kept = |sections: Sections| {
        let mut kept = document.clone();
        keep_sections(&mut kept, sections);
        kept
    };
    let none = kept(Sections {
        stats: false,
        aesthetics: false,
        gameplan: false,
    });
    let holds = |sections: Sections| kept(sections) != none;
    Sections {
        stats: holds(Sections {
            stats: true,
            aesthetics: false,
            gameplan: false,
        }),
        aesthetics: holds(Sections {
            stats: false,
            aesthetics: true,
            gameplan: false,
        }),
        gameplan: holds(Sections {
            stats: false,
            aesthetics: false,
            gameplan: true,
        }),
    }
}

/// Each player table of a squad file's `document` against the player
/// `team`'s roster holds at its slot.
fn pairing(file: &EditFile, team: &TeamEntry, document: &TeamToml) -> Vec<Pairing> {
    document
        .players
        .iter()
        .map(|(&slot, section)| {
            let entry = team.roster[usize::from(slot - 1)];
            let player = file
                .player(entry.player_id)
                .expect("a squad record lands on a player of the save");
            Pairing {
                slot,
                record: display_name(
                    section
                        .name
                        .as_deref()
                        .expect("a squad record always carries its name"),
                ),
                number: entry.number,
                name: player.name.clone(),
            }
        })
        .collect()
}

/// `document` reduced to `chosen` and applied onto `team` and its rostered
/// players. The import runs on copies, never on the save: the panel shows
/// its notes and refusal before anything is written, and Apply then writes
/// the copies as one undoable edit. `opened` is `team` as the file held it
/// when opened or last saved, whose unread target bytes the import keeps
/// (`keep_unread_targets`), here so that `changes` is what Apply writes.
pub(super) fn stage(
    file: &EditFile,
    team: &TeamEntry,
    opened: &TeamEntry,
    document: &TeamToml,
    chosen: Sections,
) -> Result<Import, TeamTomlError> {
    let mut kept = document.clone();
    keep_sections(&mut kept, chosen);
    let rostered: Vec<PlayerEntry> = file
        .players()
        .iter()
        .filter(|player| {
            player.id != 0 && team.roster.iter().any(|slot| slot.player_id == player.id)
        })
        .cloned()
        .collect();
    let mut imported = team.clone();
    let mut players = rostered.clone();
    let notes = kept.apply(file.version(), &mut imported, &mut players)?;
    keep_unread_targets(file.version(), opened, &mut imported);
    let mut groups: Vec<NoteGroup> = Vec::new();
    for note in &notes {
        let message = import_note(note);
        let key = group_key(&message.code.code, note);
        let row = note_row(file, team, note);
        match groups.iter_mut().find(|group| group.key == key) {
            Some(group) => group.notes.push(row),
            None => {
                let (when, effect) = when_and_effect(&message);
                groups.push(NoteGroup {
                    key,
                    kind: NoteKind::of(note),
                    text: format!("{when} {effect}"),
                    subject: note_subject(file.version(), note),
                    notes: vec![row],
                });
            }
        }
    }
    Ok(Import {
        changes: imported != *team || players != rostered,
        team: imported,
        players,
        notes: groups,
    })
}

/// A note's group: its `code` and its path, `players.NN.` written
/// `players.*.` so one key over every player is one group. An empty slot's
/// note has no path and keys by its code alone, so every empty slot the
/// file names is one group too.
fn group_key(code: &str, note: &ImportNote) -> String {
    let Some(path) = note_path(note) else {
        return code.to_owned();
    };
    let path = match player_key(path) {
        Some((_, key)) => format!("players.*.{key}"),
        None => path.to_owned(),
    };
    format!("{code} {path}")
}

/// The slot's text and the key after it in a `players.NN.` path (`07` and
/// `stats.speed` for `players.07.stats.speed`); `None` for any other path.
fn player_key(path: &str) -> Option<(&str, &str)> {
    path.strip_prefix("players.")?.split_once('.')
}

/// The key path `note` is about; `None` for an empty slot's note, which
/// names a roster slot and no key.
fn note_path(note: &ImportNote) -> Option<&str> {
    match note {
        ImportNote::NotInThisVersion { path }
        | ImportNote::NotEncodable { path, .. }
        | ImportNote::Capped { path, .. }
        | ImportNote::TextCropped { path, .. } => Some(path),
        ImportNote::EmptySlot { .. } => None,
    }
}

/// `note`'s row: the place its `players.NN.` path or empty slot names,
/// `team`'s player at that place, and what the note carries.
fn note_row(file: &EditFile, team: &TeamEntry, note: &ImportNote) -> NoteRow {
    let (place, detail) = match note {
        ImportNote::NotInThisVersion { path } => (path_place(path), String::new()),
        ImportNote::NotEncodable { path, label } => (
            path_place(path),
            instruction(label)
                .map_or_else(|| card_name(label), |i| instruction_label(i).to_owned()),
        ),
        ImportNote::Capped { path, from, to } => (
            path_place(path),
            format!("{} \u{2192} {}", note_value(from), note_value(to)),
        ),
        ImportNote::EmptySlot { slot } => (Some(*slot), String::new()),
        // The name the player gets, read beside the name he has.
        ImportNote::TextCropped { path, cropped } => (
            path_place(path),
            format!("\u{2192} {}", display_name(cropped)),
        ),
    };
    let name = place
        .and_then(|place| team.roster.get(usize::from(place).checked_sub(1)?))
        .and_then(|slot| file.player(slot.player_id))
        .map(|player| player.name.clone());
    NoteRow {
        place,
        name,
        detail,
    }
}

/// The place a `players.NN.` path names; `None` for a team or tactics key.
fn path_place(path: &str) -> Option<u8> {
    let (place, _) = player_key(path)?;
    place.parse().ok()
}

/// A capped note's value as the views spell it: a TOML string without its
/// quotes and capitalized (`"custom"` reads `Custom`); anything else as it
/// is (`19`).
fn note_value(value: &str) -> String {
    let Some(inner) = value
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
    else {
        return value.to_owned();
    };
    let mut chars = inner.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `note`'s key in words, as the views name it at the save's `version`: a
/// field by its label on its screen or in the changes table, a stat by its
/// name in that game, a skill or COM style by its card name, and a motion,
/// an edit flag and a preset's key with what they belong to. Any other key
/// reads as its last part, whether that is its label on its screen
/// (`Shirt name`) or no screen labels it (`Kit slots`), and an empty slot's
/// note is `Empty roster slot`.
fn note_subject(version: PesVersion, note: &ImportNote) -> String {
    let Some(path) = note_path(note) else {
        return "Empty roster slot".to_owned();
    };
    let key = player_key(path).map_or(path, |(_, key)| key);
    if let Some(look) = terms::look_key(key) {
        return look.name_alone().into_owned();
    }
    let (table, last) = key.rsplit_once('.').unwrap_or(("", key));
    let label = match (table, last) {
        ("stats", _) => return stat_name(version, last),
        ("skills.skills" | "skills.com_styles", _) => return card_name(last),
        ("edit_flags" | "team.edit_flags", _) => return format!("{} edit flag", key_words(last)),
        ("tactics", "switch_preset_tactics") => SWITCH_PRESETS_LABEL,
        ("tactics", "auto_lineup_select") => AUTO_LINEUP_LABEL,
        ("tactics.auto", "attack_defence_levels") => ATTACK_DEFENCE_LABEL,
        _ => return preset_subject(table, last).unwrap_or_else(|| key_words(last)),
    };
    label.to_owned()
}

/// The subject of the key `last` of a preset's `table`
/// (`tactics.preset_1.style`), with the preset it is of: `None` for any
/// other key.
fn preset_subject(table: &str, last: &str) -> Option<String> {
    let (preset, part) = table.strip_prefix("tactics.preset_")?.split_once('.')?;
    let words = match (part, last) {
        ("instructions", "attack") => "attacking instructions".to_owned(),
        ("instructions", "defence") => "defending instructions".to_owned(),
        ("style", "fluid") => FLUID_LABEL.to_lowercase(),
        _ => return None,
    };
    Some(format!("Preset {preset} {words}"))
}

/// A key's part in words: underscores as spaces, `id` as ID and `com` as
/// COM, the first letter a capital (`com_styles` reads `COM styles`).
fn key_words(part: &str) -> String {
    let words = part
        .split('_')
        .map(|word| match word {
            "id" => "ID",
            "com" => "COM",
            word => word,
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => words,
    }
}

/// The window for one frame, while it is the open panel and a save is open.
/// The import is staged to the save's state before anything is drawn, so a
/// frame never draws, nor Apply writes, an import an edit made stale.
pub(crate) fn show(ui: &mut egui::Ui, view: &mut SaveView) {
    if view.panel != Some(Panel::Interchange) {
        return;
    }
    let locked = view.aesthetics_locked();
    let target = selected_team_id(view);
    let SaveView {
        panel,
        session,
        interchange,
        interchange_dialog,
        team_export_dialog,
        refusal,
        notice,
        ..
    } = view;
    let Some(session) = session.as_mut() else {
        return;
    };
    let revision = session.revision();
    // The Applied line says the changes stay unsaved, so a Save ends it
    // as an edit does: it is keyed on the revision only while unsaved.
    let unsaved = session.is_dirty().then_some(revision);
    let file = session.file();
    let version = file.version();
    let target = target.and_then(|id| file.team(id));
    if let Some(team) = target {
        let key = StageKey {
            revision,
            unsaved: unsaved.is_some(),
            team: team.id,
            sections: interchange.sections,
            locked,
        };
        // A choice ticked below stages here next frame: egui repaints
        // after every input frame.
        interchange.refresh(session, team, key);
    }
    let mut open = true;
    let window = comparator::panel_window(
        ui,
        "Team file interchange",
        "save_editor_interchange",
        comparator::PANEL_WIDTH,
    )
    .open(&mut open);
    let action = studio_core::widgets::show_window(ui.ctx(), window, |ui| {
        contents(ui, interchange, file, target, version, locked, unsaved)
    })
    .and_then(|response| response.inner)
    .flatten();
    if !open {
        *panel = None;
    }
    match action {
        Some(Action::Export(export)) => {
            surrender_focus(ui);
            let team = target.expect("the export row is drawn for a selected team");
            let name = export.file_name(team, version, session.path());
            let suggested = session.path().with_file_name(name);
            if let Some(path) = team_export_dialog(export, &suggested) {
                match write_export(session, team.id, export, &path) {
                    Ok(()) => {
                        *notice = Some(Notice {
                            text: format!(
                                "{} written{}",
                                file_name(&path),
                                export.detail(team.id, version)
                            ),
                            kind: NoticeKind::Success,
                            action: None,
                        });
                    }
                    Err(error) => {
                        *refusal = Some(Refusal {
                            title: "Cannot export the team",
                            message: format!("{error:#}"),
                        });
                    }
                }
            }
        }
        Some(Action::Pick) => {
            surrender_focus(ui);
            if let Some(path) = interchange_dialog(version) {
                interchange.pick(path, session.recorder());
            }
        }
        Some(Action::Apply) => {
            if let Some((
                _,
                Ok(Staged {
                    import: Ok(import), ..
                }),
            )) = &interchange.staged
            {
                // The file applied is a kept input since the pick, named
                // with its target beside the field lines `import_entries`
                // records.
                if let Some(picked) = &interchange.picked
                    && picked.read.is_ok()
                {
                    session.recorder().step(
                        TOOL_ID,
                        format!(
                            "applied {} onto team {}",
                            picked.path.display(),
                            import.team.id
                        ),
                    );
                }
                session.import_entries(import.players.clone(), vec![import.team.clone()]);
                interchange.applied = Some((session.revision(), import.team.id));
            }
        }
        Some(Action::SelectTeam(id)) => {
            view.reveal_selected = Some(aatf_check::select_team(
                id,
                &mut aatf_check::ListPick {
                    selected: &mut view.selected,
                    group: &mut view.group,
                    team: &mut view.team,
                    team_category: &mut view.team_category,
                    filter: &mut view.filter,
                },
            ));
        }
        None => {}
    }
}

/// Writes team `id` of the open save as `export` to `path`. A `path` that is
/// the open save itself is refused before anything is written, as the
/// command line refuses its `--out` (`refuse_save_being_read`).
fn write_export(session: &Session, id: u32, export: Export, path: &Path) -> anyhow::Result<()> {
    refuse_save_being_read(
        path,
        session.path(),
        "the open save",
        export.name(),
        session.recorder(),
    )?;
    let bytes = match export {
        Export::TeamToml => session.export_team(id).map(String::into_bytes),
        Export::Texport => texport_bytes(session, id),
    }
    .inspect_err(|error| journal::write_failed(path, session.recorder(), error))?;
    journal::write_and_record(session.recorder(), path, &bytes)
}

/// Team `id` of the open save as a Texport of the save's version: the team
/// and its rostered players in roster order, from the save's own records
/// (the team's, its coach's and each player's) with the open save's
/// entries, unsaved edits included, written over them.
fn texport_bytes(session: &Session, id: u32) -> anyhow::Result<Vec<u8>> {
    let file = session.file();
    let no_team = || anyhow!("the save has no team {id}");
    let team = file.team(id).ok_or_else(no_team)?;
    let records = file.team_records(id).ok_or_else(no_team)?;
    let players = team
        .roster
        .iter()
        .filter(|slot| slot.player_id != 0)
        .map(|slot| {
            let player_id = slot.player_id;
            let missing = || anyhow!("team {id}'s player {player_id} is not in the save");
            let player = file.player(player_id).ok_or_else(missing)?;
            Ok((player, file.player_record(player_id).ok_or_else(missing)?))
        })
        .collect::<anyhow::Result<Vec<(&PlayerEntry, &[u8])>>>()?;
    // The salt gives a PES 2017 Texport's container its file key. Seeded
    // with the team's and its players' ids as well as the clock, two teams
    // exported in one instant still get different keys, as every file the
    // game writes has its own.
    let ids: Vec<u8> = std::iter::once(id)
        .chain(players.iter().map(|(player, _)| player.id))
        .flat_map(u32::to_le_bytes)
        .collect();
    let salt = fresh_salt(&ids);
    let texport = Texport::new(file.version(), team, &records, &players, file.serial())?;
    Ok(texport.to_bytes(&salt)?)
}

/// The window's contents: the export row and a separator, the target and
/// the pick row, then once a file is staged its intro line, a squad file's
/// pairing, the section choices with `Apply` ending their row, the refusal
/// or the notes, then the Applied line or the line saying the team already
/// holds the file. A
/// file that does not read is its refusal alone.
fn contents(
    ui: &mut egui::Ui,
    interchange: &mut Interchange,
    file: &EditFile,
    target: Option<&TeamEntry>,
    version: PesVersion,
    locked: bool,
    unsaved: Option<u64>,
) -> Option<Action> {
    let Some(team) = target else {
        ui.label("Pick a team row to export or import.");
        return None;
    };
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "Export {} ({}) as ",
            display_name(&team.name),
            team.id
        ));
        if ui
            .button("Team TOML\u{2026}")
            .on_hover_text(
                "The team, its tactics and its players with every value: the same file the command line's export-toml writes",
            )
            .clicked()
        {
            action = Some(Action::Export(Export::TeamToml));
        }
        if add_enabled(
            ui,
            texport_writes(version),
            egui::Button::new("Texport\u{2026}"),
        )
        .on_hover_text("A file PES itself can import")
        .on_disabled_hover_text("The editor cannot write a PES 2015 or 2016 Texport")
        .clicked()
        {
            action = Some(Action::Export(Export::Texport));
        }
    });
    ui.separator();
    // One line, as the Comparator's pick row: the label, the file's name
    // truncated to the room the button leaves, the button at the right.
    ui.horizontal_top(|ui| {
        ui.label(format!(
            "Import into {} ({}) ",
            display_name(&team.name),
            team.id
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if ui.button("Pick\u{2026}").clicked() {
                action = Some(Action::Pick);
            }
            match &interchange.picked {
                Some(picked) => {
                    ui.add(
                        egui::Label::new(egui::RichText::new(file_name(&picked.path)).monospace())
                            .truncate()
                            .show_tooltip_when_elided(false),
                    )
                    .on_hover_text(picked.path.display().to_string());
                }
                None => {
                    ui.weak("(none)");
                }
            }
        });
    });
    // The team the picked file was exported from, while the target is
    // another: a document names it (`Read::Document`), a squad file
    // names none. On a row of its own under `Import into`: on the line,
    // a long team name pushed the row past the window's width.
    let own_team = match &interchange.picked {
        Some(Picked {
            read: Ok(Read::Document(document)),
            ..
        }) => document.team.id,
        _ => None,
    };
    if let Some(id) = own_team.filter(|id| *id != team.id) {
        match file.team(id) {
            Some(own) => {
                if ui
                    .button(format!(
                        "Select the team with this file's ID ({id} {})",
                        display_name(&own.name)
                    ))
                    .on_hover_text(
                        "Selects the file's team in the list, so the import goes onto it",
                    )
                    .clicked()
                {
                    action = Some(Action::SelectTeam(id));
                }
            }
            None => {
                add_enabled(
                    ui,
                    false,
                    egui::Button::new(format!("Select the team with this file's ID ({id})")),
                )
                .on_disabled_hover_text(format!("The save has no team {id}"));
            }
        }
    }
    let Some(picked) = &interchange.picked else {
        ui.label("Team TOML, .4ccs, .4cct and Texport files are accepted.");
        return action;
    };
    let error = ui.visuals().error_fg_color;
    if let Err(refusal) = &picked.read {
        ui.colored_label(error, refusal);
        return action;
    }
    let staged = match &interchange.staged {
        Some((_, Ok(staged))) => staged,
        Some((_, Err(refusal))) => {
            ui.colored_label(error, refusal);
            return action;
        }
        None => return action,
    };
    ui.label(intro(picked.format, staged.version, version));
    let held = staged.held;
    let any_chosen = (held.stats && interchange.sections.stats)
        || (held.aesthetics && interchange.sections.aesthetics && !locked)
        || (held.gameplan && interchange.sections.gameplan);
    // The chosen sections would leave the team as it is (its own file, or
    // one applied already): Apply is disabled and says so rather than
    // record an edit that changes nothing.
    let unchanged = any_chosen && matches!(&staged.import, Ok(import) if !import.changes);
    let notes_follow = matches!(&staged.import, Ok(import) if !import.notes.is_empty());
    // The line under the lists, worked out once before the rooms below
    // reserve its height and drawn from this same string at the end.
    let applied = unsaved.is_some_and(|revision| interchange.applied == Some((revision, team.id)));
    // With another section ticked since, not applied yet, the Applied line
    // would read as if that one had been.
    let under = if applied && unchanged {
        Some(format!(
            "Applied {}. The changes stay unsaved until you click Save.",
            file_name(&picked.path)
        ))
    } else if unchanged && notes_follow {
        // The notes name values of the file that the team does not hold.
        Some("The team already holds every value it can take from the chosen sections.".to_owned())
    } else if unchanged {
        Some("The team already holds every value of the chosen sections.".to_owned())
    } else {
        None
    };
    let under_room = under_room(ui, under.as_deref());
    if !staged.pairing.is_empty() {
        ui.label("Who gets which record");
        // Under the pairing: the section choices (Apply ends their row),
        // the notes' heading or a refusal, and the line under them. Notes
        // to come keep half the room.
        let room = room_at_cursor(ui, rows_under(ui, 1, 1) + under_room);
        let share = if notes_follow { room / 2.0 } else { room };
        // Each file has its own scroll place, here and in its notes below,
        // so that another one picked opens at the top.
        ui.push_id(&picked.path, |ui| {
            pairing_rows(ui, &staged.pairing, share.min(LIST_HEIGHT));
        });
    }
    let sections = &mut interchange.sections;
    let apply_enabled = staged.import.is_ok() && any_chosen && !unchanged;
    ui.horizontal_wrapped(|ui| {
        ui.label("Sections ");
        if staged.held.stats {
            checkbox(ui, &mut sections.stats, "Stats");
        }
        if staged.held.aesthetics {
            if locked {
                add_enabled_ui(ui, false, |ui| checkbox(ui, &mut false, "Aesthetics"))
                    .inner
                    .on_disabled_hover_text(OWNERSHIP_TIP);
            } else {
                checkbox(ui, &mut sections.aesthetics, "Aesthetics");
            }
        }
        if staged.held.gameplan {
            checkbox(ui, &mut sections.gameplan, "Gameplan");
        }
        // Apply ends the row at its right edge, after the section boxes.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if add_enabled(ui, apply_enabled, egui::Button::new("Apply")).clicked() {
                action = Some(Action::Apply);
            }
        });
    });
    match &staged.import {
        Err(refusal) => {
            ui.colored_label(error, refusal);
        }
        Ok(import) if !import.notes.is_empty() => {
            // A document naming no version is read as the save's.
            ui.label(format!(
                "Import notes ({} file onto a {version} save)",
                staged.version.unwrap_or(version)
            ));
            // Under the notes: the line under them.
            let room = room_at_cursor(ui, under_room);
            ui.push_id(&picked.path, |ui| {
                notes(ui, &import.notes, version, room.min(LIST_HEIGHT));
            });
        }
        Ok(_) => {}
    }
    if let Some(line) = under {
        ui.label(line);
    }
    action
}

/// The intro line: the format, and the version the file was written from
/// against the save's.
fn intro(format: Format, from: Option<PesVersion>, save: PesVersion) -> String {
    let label = format.label();
    match from {
        None => format!("{label} naming no PES version, read as a {save} file."),
        Some(from) if from == save => format!("{label} written from a {from} save."),
        Some(from) => {
            format!("{label} written from a {from} save, converted to {save} where it can be.")
        }
    }
}

/// The height the pairing list and the note groups each take at most
/// before they scroll. A shorter screen gives them less: they share the
/// room the screen has above the line under them, so that line stays on
/// the screen however long the file's lists are.
pub(super) const LIST_HEIGHT: f32 = 240.0;

/// The room a list drawn at the cursor may take: down to the screen's
/// bottom, less the window's bottom margin and `under`, the height of what
/// the panel draws under the list. Measured on the screen rather than the
/// window, which only grows to its contents: a window starting short would
/// keep its lists short on a tall screen. A window taller than the room
/// under its top is moved up by egui to fit.
fn room_at_cursor(ui: &egui::Ui, under: f32) -> f32 {
    let bottom =
        ui.ctx().content_rect().bottom() - egui::Frame::window(ui.style()).total_margin().bottom;
    (bottom - ui.cursor().top() - under).max(0.0)
}

/// The height of `widget_rows` rows of widgets and `text_lines` lines of
/// text, each with the spacing above it: the rows the panel draws under a
/// list.
fn rows_under(ui: &egui::Ui, widget_rows: u8, text_lines: u8) -> f32 {
    let spacing = ui.spacing().item_spacing.y;
    f32::from(widget_rows) * (ui.spacing().interact_size.y + spacing)
        + f32::from(text_lines) * (ui.text_style_height(&egui::TextStyle::Body) + spacing)
}

/// The room the line under the lists takes: its laid-out height at the
/// width it is drawn at, plus the spacing above it, `0.0` when no line
/// shows. Measured rather than counted as the one text line `rows_under`
/// reserves: the Applied line wraps on a long file name, and a room sized
/// for one line would leave the window taller than the screen has, which
/// egui answers by moving it up frame after frame.
pub(super) fn under_room(ui: &egui::Ui, line: Option<&str>) -> f32 {
    let Some(line) = line else {
        return 0.0;
    };
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter()
        .layout(
            line.to_owned(),
            font,
            ui.visuals().text_color(),
            ui.available_width(),
        )
        .size()
        .y
        + ui.spacing().item_spacing.y
}

/// A squad file's records, one row each, in a scroll area at most
/// `max_height` tall: the slot (weak), the record's name, then the rostered
/// player's shirt number (weak, monospace) and his name in its colour
/// codes, as the player list draws it.
fn pairing_rows(ui: &mut egui::Ui, rows: &[Pairing], max_height: f32) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    egui::ScrollArea::vertical()
        .id_salt("save_editor_interchange_pairing")
        .max_height(max_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for row in rows {
                ui.horizontal(|ui| {
                    ui.weak(format!("{:02}", row.slot));
                    ui.label(&row.record);
                    ui.weak("\u{2192}");
                    ui.label(
                        egui::RichText::new(row.number.to_string())
                            .monospace()
                            .weak(),
                    );
                    let mut name = egui::text::LayoutJob::default();
                    append_name(&mut name, &row.name, &font);
                    ui.label(name);
                });
            }
        });
}

/// The kind of an import note, one variant per `ImportNote` variant. The
/// declaration order is the headings' order: a whole player skipped first,
/// a value merely changed last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum NoteKind {
    /// A `[players.NN]` whose roster slot is empty.
    EmptySlot,
    /// A key the target's version does not store.
    NotInThisVersion,
    /// A value the target's version cannot store.
    NotEncodable,
    /// A name or shirt name cut to the target field.
    TextCropped,
    /// A value changed to one the target version has.
    Capped,
}

impl NoteKind {
    /// The kind `note` is, by its variant.
    fn of(note: &ImportNote) -> NoteKind {
        match note {
            ImportNote::EmptySlot { .. } => NoteKind::EmptySlot,
            ImportNote::NotInThisVersion { .. } => NoteKind::NotInThisVersion,
            ImportNote::NotEncodable { .. } => NoteKind::NotEncodable,
            ImportNote::TextCropped { .. } => NoteKind::TextCropped,
            ImportNote::Capped { .. } => NoteKind::Capped,
        }
    }
}

/// A note kind's heading: what happened to the groups listed under it, the
/// save's `version` as the "Import notes" line spells it.
pub(super) fn note_heading(kind: NoteKind, version: PesVersion) -> String {
    match kind {
        NoteKind::EmptySlot => "Skipped: the team has no player in these places".to_owned(),
        NoteKind::NotInThisVersion => format!("Left out: {version} has no place for these"),
        NoteKind::NotEncodable => format!("Turned off: {version} lacks these"),
        NoteKind::TextCropped => format!("Shortened to fit {version}"),
        NoteKind::Capped => format!("Changed to fit {version}"),
    }
}

/// The headings `kinds` draw, each kind once, in the kinds' declaration
/// order whatever order `kinds` gives them.
pub(super) fn note_headings(
    kinds: impl IntoIterator<Item = NoteKind>,
    version: PesVersion,
) -> Vec<(NoteKind, String)> {
    let mut kinds: Vec<NoteKind> = kinds.into_iter().collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
        .into_iter()
        .map(|kind| (kind, note_heading(kind, version)))
        .collect()
}

/// The notes in a scroll area at most `max_height` tall (the draft's
/// `#ix-warnings`): one heading per note kind, in the kinds' order whatever
/// order the import gave the notes, the heading in the warning colour with
/// the catalog's `when` and `effect` as its tooltip, the kind's groups
/// indented under it. A team key's group is one line in the strong text
/// colour, starting where a players' group's title text starts
/// (`subject_line`); a players' group is a collapsed header `<subject> ·
/// <n> players` over one row per player.
fn notes(ui: &mut egui::Ui, groups: &[NoteGroup], version: PesVersion, max_height: f32) {
    let warn = ui.visuals().warn_fg_color;
    egui::ScrollArea::vertical()
        .id_salt("save_editor_interchange_note_groups")
        .max_height(max_height)
        // The window follows its contents a frame behind, so a scroll area
        // at its foot is offered only the height the window had last frame:
        // taking `max_height` whenever the notes overflow grows the window
        // into the room measured for them.
        .min_scrolled_height(max_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let headings = note_headings(groups.iter().map(|group| group.kind), version);
            for (kind, heading) in headings {
                let of_kind: Vec<&NoteGroup> =
                    groups.iter().filter(|group| group.kind == kind).collect();
                ui.colored_label(warn, heading)
                    .on_hover_text(of_kind[0].text.as_str());
                ui.indent(("save_editor_interchange_notes", kind), |ui| {
                    for group in of_kind {
                        let players = group
                            .notes
                            .iter()
                            .filter(|note| note.place.is_some())
                            .count();
                        if players == 0 {
                            // Where a players' group's title text starts:
                            // the collapsing header's icon width.
                            ui.horizontal(|ui| {
                                ui.add_space(ui.spacing().indent);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(subject_line(group)).strong(),
                                    )
                                    .wrap(),
                                );
                            });
                            continue;
                        }
                        let noun = if players == 1 { "player" } else { "players" };
                        collapsing_header(format!("{} \u{b7} {players} {noun}", group.subject))
                            .id_salt(("save_editor_interchange_notes", group.key.as_str()))
                            .default_open(false)
                            .show(ui, |ui| note_rows(ui, &group.notes));
                    }
                });
            }
        });
}

/// A team key's group's one line: its subject, then its notes' details
/// joined by `, ` (`Preset 1 attacking instructions: Wing-Back`), the
/// subject alone when no note carries one. A tactics key's line is the
/// only place an instruction written off is named.
fn subject_line(group: &NoteGroup) -> String {
    let details: Vec<&str> = group
        .notes
        .iter()
        .map(|note| note.detail.as_str())
        .filter(|detail| !detail.is_empty())
        .collect();
    if details.is_empty() {
        return group.subject.clone();
    }
    format!("{}: {}", group.subject, details.join(", "))
}

/// A players' group's rows: the place (weak), the player's name in its
/// color codes as the pairing list draws it (`(empty slot)` when the
/// place holds none), and the note's detail.
fn note_rows(ui: &mut egui::Ui, notes: &[NoteRow]) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    for note in notes {
        let Some(place) = note.place else {
            continue;
        };
        ui.horizontal(|ui| {
            ui.weak(format!("{place:02}"));
            match &note.name {
                Some(name) => {
                    let mut job = egui::text::LayoutJob::default();
                    append_name(&mut job, name, &font);
                    ui.label(job);
                }
                None => {
                    ui.weak("(empty slot)");
                }
            }
            if !note.detail.is_empty() {
                ui.label(&note.detail);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use pes_savefile::interchange::team_toml::{ImportNote, TeamToml};
    use pes_savefile::model::PlayerEntry;
    use pes_savefile::{EditFile, fixture_save};
    use pes_version::PesVersion;

    use super::{ALL_SECTIONS, note_row, note_subject, pick_filters, stage};

    /// The Pick dialog opens on "All files" where a Texport has no
    /// extension (PES 2015 to 2017), on "Team files" where it is a `.ted`.
    #[test]
    fn the_pick_dialog_opens_on_all_files_for_pes_2015_to_2017() {
        for version in PesVersion::ALL {
            let first = match version {
                PesVersion::Pes15 | PesVersion::Pes16 | PesVersion::Pes17 => "All files",
                PesVersion::Pes18 | PesVersion::Pes19 | PesVersion::Pes20 | PesVersion::Pes21 => {
                    "Team files"
                }
            };
            let names = pick_filters(version).map(|(name, _)| name);
            assert_eq!(names[0], first, "{version:?}'s first filter");
            assert_eq!(
                names.iter().filter(|name| **name == "All files").count(),
                1,
                "{version:?} offers All files once"
            );
            assert_eq!(
                names.iter().filter(|name| **name == "Team files").count(),
                1,
                "{version:?} offers Team files once"
            );
        }
    }

    /// One note of each kind onto PES 19's team 701 (`/3/`), whose places
    /// 01 to 23 hold players of distinct names and 24 none: its row's place,
    /// the target's stored name at that place and the detail, and its
    /// subject. The notes are made by hand: an import may never give some.
    #[test]
    fn each_note_kind_reads_its_place_name_detail_and_subject() {
        let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes19)).expect("fixture save");
        let team = file.team(701).expect("team 701");
        assert_eq!(team.roster[23].player_id, 0, "premise: place 24 empty");
        let path = |path: &str| path.to_owned();
        let cases = [
            (
                ImportNote::NotEncodable {
                    path: path("players.03.positions.playing_style"),
                    label: "classic_no_10".to_owned(),
                },
                Some(3),
                Some("3DSMAX HAS STOPPED WORKING"),
                "Classic No. 10",
                "Playing style",
            ),
            (
                ImportNote::Capped {
                    path: path("players.05.appearance.motion.free_kick"),
                    from: "19".to_owned(),
                    to: "15".to_owned(),
                },
                Some(5),
                Some("HOW DO I?"),
                "19 \u{2192} 15",
                "Free kick motion",
            ),
            (
                ImportNote::Capped {
                    path: path("players.06.appearance.skin_color"),
                    from: "\"custom\"".to_owned(),
                    to: "\"light\"".to_owned(),
                },
                Some(6),
                Some("IT'S SHIT"),
                "Custom \u{2192} Light",
                "Skin",
            ),
            (
                ImportNote::TextCropped {
                    path: path("players.07.name"),
                    cropped: "\u{11}cffb50effJIGGLE PHY".to_owned(),
                },
                Some(7),
                Some("JIGGLE PHYSICS"),
                "\u{2192} JIGGLE PHY",
                "Name",
            ),
            (
                ImportNote::EmptySlot { slot: 24 },
                Some(24),
                None,
                "",
                "Empty roster slot",
            ),
            (
                ImportNote::NotInThisVersion {
                    path: path("team.edit_flags.stadium"),
                },
                None,
                None,
                "",
                "Stadium edit flag",
            ),
            (
                ImportNote::NotEncodable {
                    path: path("tactics.preset_1.instructions.attack"),
                    label: "wing_back".to_owned(),
                },
                None,
                None,
                "Wing-Back",
                "Preset 1 attacking instructions",
            ),
            (
                ImportNote::NotEncodable {
                    path: path("tactics.preset_2.instructions.defence"),
                    label: "wing_back".to_owned(),
                },
                None,
                None,
                "Wing-Back",
                "Preset 2 defending instructions",
            ),
            (
                ImportNote::NotInThisVersion {
                    path: path("players.02.skills.skills.gk_long_throw"),
                },
                Some(2),
                Some("UNCANNY VALLEY"),
                "",
                "GK Long Throw",
            ),
            (
                ImportNote::NotInThisVersion {
                    path: path("players.02.skills.com_styles.mazing_run"),
                },
                Some(2),
                Some("UNCANNY VALLEY"),
                "",
                "Mazing Run",
            ),
            (
                ImportNote::NotInThisVersion {
                    path: path("players.04.appearance.presentation.playing_attitude"),
                },
                Some(4),
                Some("MUH MAYA"),
                "",
                "Playing attitude",
            ),
            (
                ImportNote::NotInThisVersion {
                    path: path("players.04.stats.tight_possession"),
                },
                Some(4),
                Some("MUH MAYA"),
                "",
                "Tight Possession",
            ),
        ];
        for (note, place, name, detail, subject) in cases {
            let row = note_row(&file, team, &note);
            assert_eq!(row.place, place, "{note:?}'s place");
            assert_eq!(row.name.as_deref(), name, "{note:?}'s name");
            assert_eq!(row.detail, detail, "{note:?}'s detail");
            assert_eq!(
                note_subject(PesVersion::Pes19, &note),
                subject,
                "{note:?}'s subject"
            );
        }
    }

    /// A note about a player's Form names it as the open save's game does:
    /// Conditioning on PES 2021, Form on PES 2017. The note is made by
    /// hand, since both games store his Form.
    #[test]
    fn a_form_notes_subject_is_the_games_name_for_it() {
        let note = ImportNote::NotInThisVersion {
            path: "players.01.stats.form".to_owned(),
        };
        for (version, subject) in [
            (PesVersion::Pes21, "Conditioning"),
            (PesVersion::Pes17, "Form"),
        ] {
            assert_eq!(note_subject(version, &note), subject, "{version:?}");
        }
    }

    /// The two switches of the game's tactics menu read as the game names
    /// them, not as their keys spell them.
    #[test]
    fn the_tactics_menu_switches_are_noted_by_the_games_names() {
        let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes16)).expect("fixture");
        let team = file.team(701).expect("team 701");
        let document = TeamToml::parse(
            "pes_version = 21\n\n[team]\ncolor_1 = [31, 58, 15]\n\n\
             [tactics]\nswitch_preset_tactics = true\nauto_lineup_select = true\n",
        )
        .expect("the document parses");

        let staged = stage(&file, team, team, &document, ALL_SECTIONS).expect("the import stages");

        let subjects: Vec<&str> = staged
            .notes
            .iter()
            .map(|group| group.subject.as_str())
            .collect();
        // The colour's key already spells the label on the screen.
        assert_eq!(
            subjects,
            ["Color 1", "Switch Preset Tactics", "Auto Lineup Select"]
        );
    }

    /// The names the import notes give the keys whose own words are not the
    /// screens': the changes table's label, a motion's and an edit flag's
    /// with what they belong to, a preset's key with its preset. The notes
    /// are made by hand: an import may never give some.
    #[test]
    fn a_notes_subject_is_the_screens_label_for_the_key() {
        use PesVersion::{Pes16, Pes21};
        for (version, path, subject) in [
            (
                Pes21,
                "players.01.appearance.motion.dribbling",
                "Dribbling motion",
            ),
            (
                Pes16,
                "players.01.appearance.motion.free_kick",
                "Free kick motion",
            ),
            (
                Pes16,
                "players.01.edit_flags.com_styles",
                "COM styles edit flag",
            ),
            (
                Pes16,
                "players.01.appearance.presentation.star_rating",
                "Star rating",
            ),
            (Pes16, "players.01.appearance.hair.length", "Hair length"),
            (
                Pes16,
                "players.01.appearance.face.pes15_nose_angle",
                "Nose angle (PES 2015)",
            ),
            (
                Pes16,
                "tactics.auto.attack_defence_levels",
                "Attack/defence levels",
            ),
            (Pes16, "team.manager_id", "Manager ID"),
            (
                Pes16,
                "tactics.preset_1.style.fluid",
                "Preset 1 fluid formation",
            ),
            (
                Pes16,
                "tactics.preset_3.style.fluid",
                "Preset 3 fluid formation",
            ),
            (
                Pes16,
                "tactics.preset_1.instructions.attack",
                "Preset 1 attacking instructions",
            ),
        ] {
            let note = ImportNote::NotInThisVersion {
                path: path.to_owned(),
            };
            assert_eq!(note_subject(version, &note), subject, "{path}");
        }
    }

    /// `file`'s team 701 with one of its players, as a team file holding all
    /// an import may have to leave out: every skill, and every edit flag set,
    /// since a clear one is left out with no note.
    fn full_document(file: &EditFile) -> TeamToml {
        let players: Vec<&PlayerEntry> = file.players().iter().collect();
        let team = file.team(701).expect("team 701");
        let mut document = TeamToml::from_team(file.version(), team, &players).expect("the export");
        document.players.retain(|slot, _| *slot == 1);
        for player in document.players.values_mut() {
            player.skills.skills = Some([true; 41]);
            player.skills.com_styles = Some([true; 7]);
        }
        let mut in_flags = false;
        let mut text = String::new();
        for line in document.to_toml().expect("the document writes").lines() {
            if line.starts_with('[') {
                in_flags = line.contains("edit_flags");
            }
            if in_flags {
                text.push_str(&line.replacen("= false", "= true", 1));
            } else {
                text.push_str(line);
            }
            text.push('\n');
        }
        TeamToml::parse(&text).expect("the document reads")
    }

    /// Every key one version's team file holds and another version's save
    /// has no place for, between each two versions: each is noted under a
    /// name no other key of that import has, and none by the spelling PES
    /// 2015's own keys have.
    #[test]
    fn every_key_an_import_leaves_out_has_a_name_of_its_own() {
        let files = PesVersion::ALL
            .map(|version| EditFile::from_bytes(&fixture_save(version)).expect("the fixture"));
        let mut wrong = Vec::new();
        let mut noted = 0;
        for source in &files {
            let document = full_document(source);
            for target in &files {
                if source.version() == target.version() {
                    continue;
                }
                let import = format!("{} onto {}", source.version(), target.version());
                let team = target.team(701).expect("team 701");
                let staged =
                    stage(target, team, team, &document, ALL_SECTIONS).expect("the import stages");
                let mut keys: HashMap<&str, &str> = HashMap::new();
                for group in &staged.notes {
                    let (_, key) = group.key.split_once(' ').expect("a key's note");
                    let subject = group.subject.as_str();
                    if subject.to_lowercase().contains("pes15") {
                        wrong.push(format!("{import}: {key} reads {subject:?}"));
                    }
                    if let Some(other) = keys.insert(subject, key)
                        && other != key
                    {
                        wrong.push(format!("{import}: {other} and {key} read {subject:?}"));
                    }
                }
                noted += keys.len();
            }
        }
        assert!(noted > 0, "premise: keys are left out");
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The staged import's players are the target's rostered players and
    /// no one else: the save holds other teams' players, and a record of
    /// id 0 must not pass for one of the target's empty slots.
    #[test]
    fn a_staged_import_holds_the_targets_rostered_players_alone() {
        let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).expect("fixture");
        let team = file.team(701).expect("team 701").clone();
        assert!(
            team.roster.iter().any(|slot| slot.player_id == 0),
            "premise: 701 has an empty slot"
        );
        if !file.players().iter().any(|player| player.id == 0) {
            let outsider = file
                .players_mut()
                .iter_mut()
                .find(|player| team.roster.iter().all(|slot| slot.player_id != player.id))
                .expect("a player of another team");
            outsider.id = 0;
        }
        let mut rostered: Vec<u32> = team
            .roster
            .iter()
            .map(|slot| slot.player_id)
            .filter(|&id| id != 0)
            .collect();
        rostered.sort_unstable();
        assert!(
            file.players().len() > rostered.len() + 1,
            "premise: the save holds other players"
        );
        let players: Vec<&PlayerEntry> = file.players().iter().collect();
        let document = TeamToml::from_team(PesVersion::Pes21, &team, &players).expect("export");

        let staged =
            stage(&file, &team, &team, &document, ALL_SECTIONS).expect("the import stages");
        let mut ids: Vec<u32> = staged.players.iter().map(|player| player.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, rostered, "the target's rostered players alone");
    }
}
