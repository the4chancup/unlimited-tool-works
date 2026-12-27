//! Ctrl+C, Ctrl+V and the Edit menu's Copy and Paste. The Squad screen's
//! act on its table's cells: `copy`, `paste`, `can_copy`, `has_target` and
//! `tooltips` hand them to `squad::clipboard`, and the rest of this module
//! is the other screens'.
//!
//! On those (the draft's `clipCopy`/`clipPaste`), Ctrl+C reads
//! `copy_target` (`target`, but none for a player row under a group)
//! and Ctrl+V writes `target` — the selected row (which Up and Down
//! move without a click; under a group a player row stands for every
//! selected player) or, while its team's row stays selected, what the
//! last press on a Tactics selector named: the shown preset or the
//! shown formation.
//!
//! The copy is text on the system clipboard, so it pastes into another
//! Save editor window, or into the same window after another save was
//! opened. The text is a Team TOML document holding only what was copied,
//! under two comment lines: the first names the copy for a person, the
//! second its kind for the paste. Team TOML rather than the records'
//! bytes, because the two windows may hold saves of different PES
//! versions: the document names its version, and its import converts the
//! values. Ctrl+V reads the text the window is handed (it hears Ctrl+V
//! only as a paste of the system clipboard's text) and writes it as the
//! import panel's Apply does, as one sealed undo entry. Text that is no
//! such document, or a copy of another kind than the target's, changes
//! nothing.

use std::collections::BTreeMap;

use pes_savefile::EditFile;
use pes_savefile::interchange::team_toml::TeamToml;
use pes_savefile::model::PlayerEntry;
use pes_savefile::model::names::display_name;
use pes_version::PesVersion;
use studio_core::{Notice, NoticeKind};
use team_widgets::pitch::FORMATIONS;

use crate::session::Session;
use crate::session::import_sections::{Sections, keep_sections};
use crate::view::interchange::{NoteGroup, NoteKind, stage};
use crate::view::menus::ONE_PLAYER_TIP;
use crate::view::multi_aatf;
use crate::view::{
    SaveView, Selection, group_on, selected_members, selected_player, selected_team_id, squad,
};

/// The Tactics selector the last press named for Ctrl+C and Ctrl+V
/// (the draft's `clickKind`), its team's id with it; `None` means the
/// selected row. `SaveView::show` clears a `Some` whose team is no
/// longer the selected row at the frame's end, so a selector's target
/// lives only while its team's row stays selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClickKind {
    /// The Tactics view's preset selector.
    Preset(u32),
    /// The Tactics view's formation selector.
    Formation(u32),
}

impl ClickKind {
    /// The team the selector was pressed on.
    pub(super) fn team_id(self) -> u32 {
        match self {
            ClickKind::Preset(team_id) | ClickKind::Formation(team_id) => team_id,
        }
    }
}

/// Whether a primary press happened over `response`'s rect this frame:
/// what the draft's `pointerdown` on a row or a selector means, where
/// `clicked()` waits for the release inside the widget and never fires
/// on a disabled one — the locked formation selector's press would set
/// no kind at all. `contains_pointer` is geometric, so it reports a
/// press on a disabled choice too.
pub(super) fn pressed(ui: &egui::Ui, response: &egui::Response) -> bool {
    response.contains_pointer() && ui.input(|input| input.pointer.primary_pressed())
}

/// The Gameplan section alone chosen: what a team row's copy keeps and
/// a team row's paste writes, as the import panel's Gameplan choice. A
/// preset or formation paste writes this section too, its document
/// holding one preset or one formation of it.
const GAMEPLAN: Sections = Sections {
    stats: false,
    aesthetics: false,
    gameplan: true,
};

/// The Stats section alone chosen: what a player row's copy keeps and
/// its paste writes, the fields Copy stats moves.
const STATS: Sections = Sections {
    stats: true,
    aesthetics: false,
    gameplan: false,
};

/// The start of the clipboard text's first line, which names the copy.
const NAMING_LINE: &str = "# Unlimited Tool Works: ";

/// The start of the clipboard text's second line, which names its kind.
const KIND_LINE: &str = "# copied: ";

/// What a copy holds, as its text's second line names it: a paste writes
/// only onto a target of the same kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A player's stats.
    Stats,
    /// A team's Gameplan.
    Gameplan,
    /// One tactics preset.
    Preset,
    /// One formation.
    Formation,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Stats, Kind::Gameplan, Kind::Preset, Kind::Formation];

    /// The word the kind line spells.
    fn label(self) -> &'static str {
        match self {
            Kind::Stats => "stats",
            Kind::Gameplan => "gameplan",
            Kind::Preset => "preset",
            Kind::Formation => "formation",
        }
    }
}

/// What `copy_target` reads for Ctrl+C and Ctrl+V writes, resolved
/// now: the selected row's stats or Gameplan — under a group a player
/// row's stats stand for every selected player's — or the shown preset
/// or formation on the selected team.
enum Target {
    /// The selected player's team id and roster slot (counting from 0).
    Player(u32, u8),
    /// The selected team row's id.
    Team(u32),
    /// The shown preset on the selected row's team.
    Preset(u32),
    /// The shown formation on the selected row's team.
    Formation(u32),
}

impl Target {
    /// The team the target belongs to.
    fn team_id(&self) -> u32 {
        match *self {
            Target::Player(team_id, _)
            | Target::Team(team_id)
            | Target::Preset(team_id)
            | Target::Formation(team_id) => team_id,
        }
    }

    /// The kind of copy the target takes and gives.
    fn kind(&self) -> Kind {
        match self {
            Target::Player(..) => Kind::Stats,
            Target::Team(_) => Kind::Gameplan,
            Target::Preset(_) => Kind::Preset,
            Target::Formation(_) => Kind::Formation,
        }
    }
}

/// The target `copy_target` starts from and the open save's Ctrl+V
/// writes: the selected row, which the arrows and page keys move
/// without a press; or, while `click_kind` holds the selector a press
/// named, the shown preset or formation on the selected team — the
/// selector's team is then the selected row, `show` having cleared it
/// the frame the selection left. `None` with nothing selected.
fn target(view: &SaveView) -> Option<Target> {
    match view.click_kind {
        Some(ClickKind::Preset(_)) => selected_team_id(view).map(Target::Preset),
        Some(ClickKind::Formation(_)) => selected_team_id(view).map(Target::Formation),
        None => match view.selected? {
            Selection::Player(..) => {
                selected_player(view).map(|(team_id, slot, _)| Target::Player(team_id, slot))
            }
            Selection::Team(team_id) => Some(Target::Team(team_id)),
        },
    }
}

/// The target Ctrl+C reads: `target`'s, except `None` for a player row
/// while a group is on — the group's players hold their own stats, so
/// no one copy stands for them.
fn copy_target(view: &SaveView) -> Option<Target> {
    match target(view)? {
        Target::Player(..) if group_on(view.selected, &view.group) => None,
        target => Some(target),
    }
}

/// The Tactics view's shown preset and formation, each clamped to the
/// three a team holds: what a preset or formation target copies or
/// writes.
fn shown(view: &SaveView) -> (usize, usize) {
    (view.tactics.preset.min(2), view.tactics.formation.min(2))
}

/// `target`'s display name: the player's for a player row, the team's
/// for the other kinds. `None` when the target names nothing the save
/// holds.
fn name(file: &EditFile, target: &Target) -> Option<String> {
    let team = file.team(target.team_id())?;
    match *target {
        Target::Player(_, slot) => {
            let player = file.player(team.roster.get(usize::from(slot))?.player_id)?;
            Some(display_name(&player.name))
        }
        Target::Team(_) | Target::Preset(_) | Target::Formation(_) => {
            Some(display_name(&team.name))
        }
    }
}

/// The words naming a copy of `target`, `shown` the (preset, formation)
/// the Tactics view shows: `SURNAME's stats`, `/3/'s Gameplan`,
/// `/3/'s preset 2`, `/3/'s preset 2 Kick-off formation`. A copy's
/// notice, its clipboard text's first line and a paste onto the target
/// all name it with these.
fn words(file: &EditFile, target: &Target, shown: (usize, usize)) -> Option<String> {
    let name = name(file, target)?;
    let (preset, formation) = shown;
    Some(match target.kind() {
        Kind::Stats => format!("{name}'s stats"),
        Kind::Gameplan => format!("{name}'s Gameplan"),
        Kind::Preset => format!("{name}'s preset {}", preset + 1),
        Kind::Formation => format!(
            "{name}'s preset {} {} formation",
            preset + 1,
            FORMATIONS[formation]
        ),
    })
}

/// `target`'s name for the paste notice's `onto` and the Edit menu's
/// Paste hover: under a group the members' count (`3 players`), else a
/// row's bare name (the player's, the team's) or a selector target's own
/// `words`. `None` when the target names nothing the save holds.
fn onto(view: &SaveView, target: &Target, shown: (usize, usize)) -> Option<String> {
    let file = view.session.as_ref()?.file();
    match target {
        Target::Player(..) if group_on(view.selected, &view.group) => {
            Some(multi_aatf::counted(selected_members(view).len(), "player"))
        }
        Target::Player(..) | Target::Team(_) => name(file, target),
        Target::Preset(_) | Target::Formation(_) => words(file, target, shown),
    }
}

/// Ctrl+C: the copy `copy_target` resolves, as its text on the system
/// clipboard, with the success notice naming the copy; on Squad, the active
/// cell's ([`squad::clipboard::copy`]).
pub(super) fn copy(ctx: &egui::Context, view: &mut SaveView) {
    if view.squad {
        return squad::clipboard::copy(ctx, view);
    }
    let Some(target) = copy_target(view) else {
        return;
    };
    let Some(session) = view.session.as_ref() else {
        return;
    };
    let shown = shown(view);
    let Some((named, document)) = copied(session.file(), &target, shown) else {
        return;
    };
    let text = match document.to_toml() {
        Ok(text) => text,
        Err(error) => {
            log::debug!("the copy of {named} could not be written: {error}");
            return;
        }
    };
    ctx.copy_text(format!(
        "{NAMING_LINE}{named}\n{KIND_LINE}{}\n{text}",
        target.kind().label()
    ));
    view.notice = Some(Notice {
        text: format!("{named} copied."),
        kind: NoticeKind::Success,
        action: None,
    });
}

/// The copy of `target` in `file`, `shown` the (preset, formation) the
/// Tactics view shows: the words naming it and the document holding it
/// alone. A player's stats are his `[players.NN]` table's Stats keys; a
/// Gameplan is the `[tactics]` table; a preset is `[tactics.preset_1]`
/// and a formation `[tactics.preset_1.formation_1]`, whichever was shown,
/// since the paste goes onto the one shown there. `None` when the target
/// names nothing the save holds, or when the Team TOML export refuses the
/// team (a stored byte outside its version's list, such as a playing
/// style or an instruction): then nothing is copied, and the refusal is
/// logged, not shown.
fn copied(file: &EditFile, target: &Target, shown: (usize, usize)) -> Option<(String, TeamToml)> {
    let team = file.team(target.team_id())?;
    // Only a stats copy keeps a player table. The other kinds export the
    // team without its players, so a player whose record the export
    // refuses does not stop his team's tactics from being copied.
    let players: Vec<&PlayerEntry> = match target {
        Target::Player(..) => file.players().iter().collect(),
        Target::Team(_) | Target::Preset(_) | Target::Formation(_) => Vec::new(),
    };
    let mut exported = match TeamToml::from_team(file.version(), team, &players) {
        Ok(document) => document,
        Err(error) => {
            log::debug!("team {}'s copy could not be written: {error}", team.id);
            return None;
        }
    };
    let named = words(file, target, shown)?;
    let (preset, formation) = shown;
    let mut document = TeamToml {
        pes_version: exported.pes_version,
        ..TeamToml::default()
    };
    match *target {
        Target::Player(_, slot) => {
            keep_sections(&mut exported, STATS);
            // `[players.NN]` counts the roster slots from 1.
            let key = slot + 1;
            document.players = BTreeMap::from([(key, exported.players.remove(&key)?)]);
        }
        Target::Team(_) => {
            document = exported;
            keep_sections(&mut document, GAMEPLAN);
        }
        Target::Preset(_) => {
            document.tactics.presets[0] = exported.tactics.presets[preset];
        }
        Target::Formation(_) => {
            document.tactics.presets[0].formations[0] =
                exported.tactics.presets[preset].formations[formation];
        }
    };
    Some((named, document))
}

/// Whether Ctrl+C on the target now copies something: `copy_target`
/// resolves and `copied` builds its document (the export refuses a
/// stats copy whose team holds a record it cannot write); on Squad,
/// whether the active cell has a text
/// ([`squad::clipboard::can_copy`]). The Edit menu's Copy is enabled on
/// this answer alone, so the menu's state and the key cannot disagree.
pub(super) fn can_copy(view: &SaveView) -> bool {
    if view.squad {
        return squad::clipboard::can_copy(view);
    }
    let Some(target) = copy_target(view) else {
        return false;
    };
    let Some(session) = view.session.as_ref() else {
        return false;
    };
    let shown = shown(view);
    copied(session.file(), &target, shown).is_some()
}

/// Whether the Edit menu's Paste is enabled: a target resolves, or on
/// Squad a cell is selected ([`squad::clipboard::has_target`]). What
/// the clipboard holds is unknown until the window is asked for it, so
/// the target is all the entry's state can read.
pub(super) fn has_target(view: &SaveView) -> bool {
    if view.squad {
        return squad::clipboard::has_target(view);
    }
    target(view).is_some()
}

/// The Edit menu's hover texts for the target `target` resolves now:
/// Copy's `Copies <the copy's words>`, or why it copies nothing under a
/// group ([`copy_target`]), and Paste's `Pastes the copied <kind> onto
/// <the target>`, the kind the one the target takes (the clipboard's own
/// is unknown until asked for). `None` with no target, or one naming
/// nothing the save holds. On Squad they name the cells
/// ([`squad::clipboard::tooltips`]).
pub(super) fn tooltips(view: &SaveView) -> Option<(String, String)> {
    if view.squad {
        return squad::clipboard::tooltips(view);
    }
    let target = target(view)?;
    let session = view.session.as_ref()?;
    let file = session.file();
    let shown = shown(view);
    let copy = match copy_target(view) {
        Some(target) => format!("Copies {}", words(file, &target, shown)?),
        None => ONE_PLAYER_TIP.to_owned(),
    };
    let what = match target.kind() {
        Kind::Stats => "stats",
        Kind::Gameplan => "Gameplan",
        Kind::Preset => "preset",
        Kind::Formation => "formation",
    };
    let paste = format!(
        "Pastes the copied {what} onto {}",
        onto(view, &target, shown)?
    );
    Some((copy, paste))
}

/// Ctrl+V with `text` the system clipboard's: a copy of the target's kind
/// written onto the target `target` resolves now, as one sealed undo
/// entry, with the success notice naming the copy and where it landed.
/// Under a group a stats copy lands on every member: one document per
/// team the group reaches, still the one entry. Any other text changes
/// nothing. On Squad any text is written into the selected cells that take
/// it ([`squad::clipboard::paste`]).
pub(super) fn paste(view: &mut SaveView, text: &str) {
    if view.squad {
        return squad::clipboard::paste(view, text);
    }
    let Some(target) = target(view) else {
        return;
    };
    let Some((kind, named, document)) = read(text) else {
        log::debug!("the pasted text is no copy of the Save editor's");
        return;
    };
    if kind != target.kind() {
        log::debug!(
            "a {} copy is not pasted onto a {} target",
            kind.label(),
            target.kind().label()
        );
        return;
    }
    let shown = shown(view);
    let Some(onto) = onto(view, &target, shown) else {
        return;
    };
    let pes_version = document.pes_version;
    let (preset, formation) = shown;
    let (documents, sections) = match target {
        Target::Player(_, slot) => {
            // The copy's one player table, moved onto the target's slot —
            // under a group onto every member's, one document per team.
            let mut tables = document.players.into_values();
            let (Some(table), None) = (tables.next(), tables.next()) else {
                log::debug!("the pasted stats copy holds no single player");
                return;
            };
            if group_on(view.selected, &view.group) {
                let mut by_team: BTreeMap<u32, TeamToml> = BTreeMap::new();
                for &(team_id, slot, _) in selected_members(view) {
                    by_team
                        .entry(team_id)
                        .or_insert_with(|| TeamToml {
                            pes_version,
                            ..TeamToml::default()
                        })
                        .players
                        .insert(slot + 1, table.clone());
                }
                (by_team.into_iter().collect(), STATS)
            } else {
                let placed = TeamToml {
                    pes_version,
                    players: BTreeMap::from([(slot + 1, table)]),
                    ..TeamToml::default()
                };
                (vec![(target.team_id(), placed)], STATS)
            }
        }
        Target::Team(_) => (vec![(target.team_id(), document)], GAMEPLAN),
        Target::Preset(_) => {
            let mut placed = TeamToml {
                pes_version,
                ..TeamToml::default()
            };
            placed.tactics.presets[preset] = document.tactics.presets[0];
            (vec![(target.team_id(), placed)], GAMEPLAN)
        }
        Target::Formation(_) => {
            let mut placed = TeamToml {
                pes_version,
                ..TeamToml::default()
            };
            placed.tactics.presets[preset].formations[formation] =
                document.tactics.presets[0].formations[0];
            (vec![(target.team_id(), placed)], GAMEPLAN)
        }
    };
    let Some(session) = view.session.as_mut() else {
        return;
    };
    let Some(notes) = import(session, &documents, sections) else {
        return;
    };
    view.notice = Some(Notice {
        text: format!(
            "{named} pasted onto {onto}{}",
            notes_tail(&notes, session.version())
        ),
        kind: NoticeKind::Success,
        action: None,
    });
}

/// The kind, the naming line's words and the document of a clipboard
/// text a copy wrote: its naming line, its kind line, then the Team
/// TOML. `None` for any other text; a document that does not parse is
/// logged.
fn read(text: &str) -> Option<(Kind, String, TeamToml)> {
    let mut lines = text.splitn(3, '\n');
    // `trim_end`: a clipboard may hand the text back with Windows' line
    // endings.
    let named = lines
        .next()?
        .strip_prefix(NAMING_LINE)?
        .trim_end()
        .to_owned();
    let label = lines.next()?.trim_end().strip_prefix(KIND_LINE)?;
    let kind = Kind::ALL.into_iter().find(|kind| kind.label() == label)?;
    match TeamToml::parse(lines.next().unwrap_or_default()) {
        Ok(document) => Some((kind, named, document)),
        Err(error) => {
            log::debug!("the pasted {label} copy does not read: {error}");
            None
        }
    }
}

/// Each `(team id, document)` pair's `sections` staged onto its team as
/// the import panel's Apply stages one, then every stage's players and
/// team written through the one `edit_entries` call — a group paste is
/// one undo step whichever teams it reaches. The staged notes are handed
/// back for the notice's tail. A document from a save of another PES
/// version is converted by the import. A `stage` refusal (a key the
/// version cannot hold, in a document of its own version) writes nothing
/// and is logged, not shown.
fn import(
    session: &mut Session,
    documents: &[(u32, TeamToml)],
    sections: Sections,
) -> Option<Vec<NoteGroup>> {
    let mut players = Vec::new();
    let mut teams = Vec::new();
    let mut notes = Vec::new();
    for (team_id, document) in documents {
        let team = session.file().team(*team_id).cloned()?;
        let opened = session.baseline_team(*team_id)?;
        let import = match stage(session.file(), &team, opened, document, sections) {
            Ok(import) => import,
            Err(error) => {
                log::debug!("the paste onto team {team_id} was refused: {error}");
                return None;
            }
        };
        players.extend(import.players);
        teams.push(import.team);
        notes.extend(import.notes);
    }
    // No gate on the write: an import that changes nothing writes
    // nothing through `edit_entries`, which skips an unchanged entry, so
    // a paste that changes nothing pushes no undo entry.
    session.edit_entries(players, teams);
    Some(notes)
}

/// The paste notice's ending: the full stop alone, or the notes' count
/// when the import left any: `; 3 values PES 2017 does not store were
/// left out.` when every note is a key `version` lacks (`1 value … was
/// left out.`), `; 3 values were left out or changed to fit PES 2017.`
/// with another kind among them, `version` the open save's.
fn notes_tail(notes: &[NoteGroup], version: PesVersion) -> String {
    let count: usize = notes.iter().map(|group| group.notes.len()).sum();
    if count == 0 {
        return ".".to_owned();
    }
    let values = multi_aatf::counted(count, "value");
    let was_were = if count == 1 { "was" } else { "were" };
    let year = version.year();
    let dropped = notes
        .iter()
        .all(|group| group.kind == NoteKind::NotInThisVersion);
    if dropped {
        format!("; {values} PES {year} does not store {was_were} left out.")
    } else {
        format!("; {values} {was_were} left out or changed to fit PES {year}.")
    }
}
