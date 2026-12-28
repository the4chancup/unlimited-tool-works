//! The Apply aesthetics patch panel (the draft's `patchPanel`): an
//! `egui::Window` that opens the `aesthetics_patch.toml` a Compiler
//! run wrote and lists every value it would change in the open save in the
//! unsaved-changes table's columns (Item, Old value, New value, in the
//! views' terms), an Item's click selecting the player. The preview is the
//! open save as it stands against the patch applied to a copy of it,
//! recomputed when the save changes (an edit once it has settled, an undo,
//! another save opened), so Apply writes what the table shows, as one
//! undoable edit. A file that cannot be read, parsed or applied to this
//! save is refused in the command line's words, the save untouched; each
//! team or player of the patch the save lacks is a warning line.

use std::path::{Path, PathBuf};

use pes_savefile::EditFile;
use pes_savefile::interchange::aesthetics_patch::{AestheticsPatch, PatchError, PatchSkip};
use pes_savefile::model::PlayerEntry;
use pes_savefile::model::names::display_name;
use pes_savefile::ops::compare::compare_players;
use pes_savefile::schema::schema_for;
use pes_savefile::settings_toml::SettingsError;
use studio_core::widgets::add_enabled;
use team_widgets::violations::{SWITCH_TOOLTIP, SelectedPlayer};

use crate::messages::TOOL_ID;
use crate::session::journal;
use crate::view::comparator::{self, OpenSaveDialog, Place};
use crate::view::interchange::under_room;
use crate::view::{Panel, SaveView, aatf_check, edit_settled, prompt, surrender_focus, terms};

/// The Open patch dialog: `rfd` on `.toml` files.
#[cfg(not(test))]
pub(super) fn default_patch_dialog() -> OpenSaveDialog {
    Box::new(|| {
        rfd::FileDialog::new()
            .add_filter("Aesthetics patch", &["toml"])
            .pick_file()
    })
}

/// `default_patch_dialog` under `cargo test`: a test reaching a real file
/// dialog panics; tests stub `view.patch_dialog`.
#[cfg(test)]
pub(super) fn default_patch_dialog() -> OpenSaveDialog {
    Box::new(|| panic!("a test reached a real file dialog: stub patch_dialog"))
}

/// The patch file as read: the parsed patch, or the refusal's text.
type Loaded = Result<AestheticsPatch, String>;

/// The panel's state on `SaveView` (`view.patch`): the opened patch, its
/// preview and the save revision Apply left.
pub(super) struct Patch {
    /// The last opened file: its path and `Loaded`, or what refused it
    /// (`cannot read the file (…)`, a parse error).
    loaded: Option<(PathBuf, Loaded)>,
    /// The loaded patch against the open save and the save's
    /// `Session::revision` it was computed for; `apply`'s refusal is its
    /// `Err`. A revision is never drawn twice, across opens too, so it
    /// alone tells an edit, an undo or another save opened.
    preview: Option<(u64, Result<Preview, PatchError>)>,
    /// The save's revision right after Apply's edit: the Applied line
    /// stands while the save is still at it, unsaved.
    applied: Option<u64>,
    /// Whether the loaded file's refusal is already in the journal: a
    /// refusal records once per pick, not once per preview.
    refusal_recorded: bool,
    /// Whether the loaded file's list has yet to be drawn: it is drawn at
    /// its top then, since the list's scroll area would open it at the
    /// place the last file's was left at.
    list_undrawn: bool,
}

/// What the patch would change in the open save.
struct Preview {
    /// The summary line after the file's name, what the patch writes: one
    /// team by its players' places (`team 739 /o/, players 01, 09`), several
    /// by their counts (`52 teams, 1183 players`), since a whole cup's
    /// patch names every player of some fifty teams. Empty when the save
    /// holds none of its players.
    teams: String,
    /// Whether the patch writes at least one player of this save: with
    /// none, the warning lines are the whole preview.
    writes: bool,
    /// One warning line per team or player the save lacks, the summary's
    /// order.
    skips: Vec<String>,
    /// The table's rows: one per changed value, a player's together.
    rows: Vec<PatchRow>,
    /// The table's measured geometry, filled on its first frame.
    layout: prompt::TableLayout,
    /// The changed players as the patch leaves them: what Apply writes.
    patched: Vec<PlayerEntry>,
}

/// One row of the preview's table.
struct PatchRow {
    /// The row as the changes table draws it: the player's name, the
    /// field's label, the two values.
    cells: prompt::ChangeRow,
    /// The player the Item cell's click selects (`None`: no roster holds
    /// him).
    select: Option<SelectedPlayer>,
}

/// What a click in the window asks for, done after the window is drawn.
enum Action {
    /// `Open patch…`.
    Open,
    /// `Apply`.
    Apply,
    /// An Item cell clicked: its player.
    Select(SelectedPlayer),
}

impl Patch {
    /// No patch opened.
    pub(super) fn new() -> Patch {
        Patch {
            loaded: None,
            preview: None,
            applied: None,
            refusal_recorded: false,
            list_undrawn: false,
        }
    }

    /// Reads and parses the file at `path`, dropping the last patch's
    /// preview and Applied line. A file that cannot be read or parsed is
    /// recorded with its bytes, like a save that fails to open.
    pub(super) fn load(&mut self, path: PathBuf, recorder: &studio_core::Recorder) {
        let loaded = match std::fs::read_to_string(&path) {
            Ok(text) => match AestheticsPatch::parse(&text) {
                Ok(patch) => {
                    journal::picked(&path, recorder, text.into_bytes().into());
                    Ok(patch)
                }
                Err(error) => {
                    journal::read_failed(&path, recorder, &error, Some(text.into_bytes().into()));
                    Err(error.to_string())
                }
            },
            Err(error) => {
                journal::read_failed(&path, recorder, &error, None);
                Err(format!("cannot read the file ({error})"))
            }
        };
        self.loaded = Some((path, loaded));
        self.preview = None;
        self.applied = None;
        self.refusal_recorded = false;
        self.list_undrawn = true;
    }

    /// Reads the last opened file again as the panel opens, since another
    /// compile may have written it meanwhile. Before the first file it does
    /// nothing.
    pub(super) fn read_again(&mut self, recorder: &studio_core::Recorder) {
        if let Some((path, _)) = &self.loaded {
            self.load(path.clone(), recorder);
        }
    }

    /// Recomputes the preview when the open save is no longer at the
    /// revision it was computed for: once per change, not every frame.
    /// A refusal is recorded once per loaded file (`refusal_recorded`),
    /// not once per recompute.
    fn refresh(&mut self, file: &EditFile, revision: u64, recorder: &studio_core::Recorder) {
        let Some((path, Ok(patch))) = &self.loaded else {
            return;
        };
        if self
            .preview
            .as_ref()
            .is_some_and(|(computed, _)| *computed == revision)
        {
            return;
        }
        let result = preview(file, patch);
        if let Err(error) = &result
            && !self.refusal_recorded
        {
            self.refusal_recorded = true;
            journal::refused(path, recorder, error);
        }
        self.preview = Some((revision, result));
    }
}

/// `patch` against `file`: `apply` on a copy, then each written player's
/// differences, old against new, one table row each, the item his name
/// in `file` (colour codes dropped). A player whose values the save
/// already holds has no rows and is left out. `Err` is `apply`'s refusal
/// (another version, another allocation scheme, a value a field cannot
/// hold).
fn preview(file: &EditFile, patch: &AestheticsPatch) -> Result<Preview, PatchError> {
    let mut copy = file.clone();
    let summary = patch.apply(&mut copy)?;
    let version = file.version();
    let schema = schema_for(version);
    let roster = comparator::roster_of(file);
    let mut rows = Vec::new();
    let mut patched = Vec::new();
    for &id in &summary.applied_players {
        let old = file
            .player(id)
            .expect("apply wrote a player the save holds");
        let new = copy
            .player(id)
            .expect("apply wrote a player the save holds");
        let diffs = compare_players(old, new, schema).map_err(SettingsError::from)?;
        if diffs.is_empty() {
            continue;
        }
        let item = display_name(&old.name);
        let select = roster.get(&id).copied().map(Place::select);
        for diff in &diffs {
            rows.push(PatchRow {
                cells: prompt::ChangeRow {
                    item: item.clone(),
                    term: terms::row_term(version, diff),
                },
                select,
            });
        }
        patched.push(new.clone());
    }
    let team_name = |id: u32| {
        patch
            .teams
            .iter()
            .find(|team| team.id == id)
            .map(|team| team.name.as_str())
            .expect("a summary's team is one of the patch's")
    };
    let players = &summary.applied_players;
    // A cup player's id is his team's id × 100 + his slot. A team none of
    // whose players the save holds is not written.
    let written: Vec<u32> = summary
        .applied_teams
        .iter()
        .copied()
        .filter(|team| players.iter().any(|player| player / 100 == *team))
        .collect();
    let noun = if players.len() == 1 {
        "player"
    } else {
        "players"
    };
    let teams = match written[..] {
        [] => String::new(),
        [team] => {
            let places: Vec<String> = players
                .iter()
                .map(|player| format!("{:02}", player % 100))
                .collect();
            format!(
                "team {team} {}, {noun} {}",
                team_name(team),
                places.join(", ")
            )
        }
        _ => format!("{} teams, {} {noun}", written.len(), players.len()),
    };
    let skips = summary
        .skipped
        .iter()
        .map(|skip| match *skip {
            PatchSkip::TeamNotInSave { team } => format!(
                "Team {team} {} is not in this save: its players are skipped.",
                team_name(team)
            ),
            PatchSkip::PlayerNotInSave { player } => {
                format!("Player {player} is not in this save: skipped.")
            }
        })
        .collect();
    Ok(Preview {
        teams,
        writes: !players.is_empty(),
        skips,
        rows,
        layout: prompt::TableLayout::default(),
        patched,
    })
}

/// The window for one frame, while it is the open panel and a save is open:
/// the buttons, the refusal or the summary, then the list. Once the edit has
/// settled (`edit_settled`) the preview is brought to the save's revision
/// before anything is drawn; while a drag or a text edit is in flight the
/// held one stays drawn, and Apply recomputes it before it writes.
pub(crate) fn show(ui: &mut egui::Ui, view: &mut SaveView) {
    let SaveView {
        panel,
        patch,
        session,
        team,
        team_category,
        filter,
        selected,
        group,
        reveal_selected,
        tactics,
        patch_dialog,
        focused,
        ..
    } = view;
    if *panel != Some(Panel::Patch) {
        return;
    }
    let Some(session) = session.as_mut() else {
        return;
    };
    let revision = session.revision();
    // The Applied line says the changes stay unsaved, so a Save ends it
    // as an edit does: it is keyed on the revision only while unsaved.
    let unsaved = session.is_dirty().then_some(revision);
    // A preview is a save clone, the patch applied and a comparison per
    // player: recomputed on every frame of a slider drag or of typing, it
    // would slow the edit down, so it waits for the gesture's end.
    let (_, end) = edit_settled(ui, *focused);
    if end.settled() {
        patch.refresh(session.file(), revision, session.recorder());
    }
    let mut open = true;
    let window = comparator::panel_window(
        ui,
        "Apply aesthetics patch",
        "save_editor_patch",
        comparator::PANEL_WIDTH,
    )
    .open(&mut open);
    let action =
        studio_core::widgets::show_window(ui.ctx(), window, |ui| contents(ui, patch, unsaved))
            .and_then(|response| response.inner)
            .flatten();
    if !open {
        *panel = None;
    }
    match action {
        Some(Action::Open) => {
            surrender_focus(ui);
            if let Some(path) = patch_dialog() {
                patch.load(path, session.recorder());
            }
        }
        Some(Action::Apply) => {
            // A preview held through a gesture is the save before it:
            // its players written back would undo the edit, so a stale
            // one is recomputed against the save as it stands first.
            patch.refresh(session.file(), revision, session.recorder());
            if let Some((_, Ok(preview))) = &patch.preview {
                // The patch file is a kept input since the pick, named
                // beside the field lines `edit_players` records.
                if let Some((path, Ok(_))) = &patch.loaded {
                    session.recorder().step(
                        TOOL_ID,
                        format!("applied the aesthetics patch {}", path.display()),
                    );
                }
                session.edit_players(preview.patched.clone());
                patch.applied = Some(session.revision());
            }
        }
        Some(Action::Select(player)) => {
            // A row drawn before another save opened can name a team that
            // save lacks: its click does nothing.
            let Some(entry) = session.file().team(player.team_id) else {
                return;
            };
            *reveal_selected = Some(aatf_check::select_player(
                player,
                &mut aatf_check::ListPick {
                    selected,
                    group,
                    team,
                    team_category,
                    filter,
                },
                &entry.tactics,
                tactics,
            ));
        }
        None => {}
    }
}

/// The window's contents: `Open patch…`, beside it `Apply` once a patch
/// previews, then its summary; a refusal in the error colour in place of
/// the rest; the skips and the table in one scroll area, so the buttons
/// stay in view however long the patch is; the weak line an empty table
/// leaves when the patch writes a player of this save.
fn contents(ui: &mut egui::Ui, patch: &mut Patch, unsaved: Option<u64>) -> Option<Action> {
    let mut action = None;
    // The preview, or the refusal's text after the path.
    let shown: Option<(&Path, Result<&mut Preview, String>)> = match &patch.loaded {
        None => None,
        Some((path, Err(error))) => Some((path, Err(error.clone()))),
        Some((path, Ok(_))) => patch.preview.as_mut().map(|(_, preview)| {
            (
                path.as_path(),
                preview.as_mut().map_err(|error| error.to_string()),
            )
        }),
    };
    ui.horizontal(|ui| {
        if ui.button("Open patch\u{2026}").clicked() {
            action = Some(Action::Open);
        }
        if let Some((_, Ok(preview))) = &shown
            && add_enabled(ui, !preview.rows.is_empty(), egui::Button::new("Apply")).clicked()
        {
            action = Some(Action::Apply);
        }
    });
    match shown {
        None => {}
        Some((path, Err(error))) => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("{}: {error}", path.display()),
            );
        }
        Some((path, Ok(preview))) => {
            ui.weak(summary_line(path, preview));
            // A patch writing no player of this save draws no weak line:
            // its warnings say it all.
            let line = (preview.rows.is_empty() && preview.writes).then(|| {
                if unsaved.is_some_and(|revision| patch.applied == Some(revision)) {
                    "Applied. The changes stay unsaved until you click Save."
                } else {
                    "The save already holds every value this patch writes."
                }
            });
            let under = under_room(ui, line);
            if let Some(player) = list(ui, preview, &mut patch.list_undrawn, under) {
                action = Some(Action::Select(player));
            }
            if let Some(line) = line {
                ui.weak(line);
            }
        }
    }
    action
}

/// `<file name>: <teams>`, the file's name alone when no team of the
/// patch is in the save.
fn summary_line(path: &Path, preview: &Preview) -> String {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    if preview.teams.is_empty() {
        name.into_owned()
    } else {
        format!("{name}: {}", preview.teams)
    }
}

/// The skips, then the changes table, in one scroll area; the player whose
/// Item cell was clicked. The area is as tall as its contents, up to the
/// panel's remaining height less `under`, the height of the line below it:
/// a long patch scrolls inside the panel, and a short one leaves no empty
/// room under it (the height not shrunk, the panel grew some 200 points of
/// blank under a five-row patch). A list `undrawn` until now starts at its
/// top.
fn list(
    ui: &mut egui::Ui,
    preview: &mut Preview,
    undrawn: &mut bool,
    under: f32,
) -> Option<SelectedPlayer> {
    if preview.skips.is_empty() && preview.rows.is_empty() {
        return None;
    }
    let tips: Vec<Option<&'static str>> = preview
        .rows
        .iter()
        .map(|row| row.select.map(|_| SWITCH_TOOLTIP))
        .collect();
    let mut area = egui::ScrollArea::both()
        .id_salt("save_editor_patch_rows")
        .auto_shrink([false, true])
        .max_height((ui.available_height() - under).max(0.0));
    if std::mem::take(undrawn) {
        area = area.scroll_offset(egui::Vec2::ZERO);
    }
    area.show(ui, |ui| {
        for skip in &preview.skips {
            ui.colored_label(ui.visuals().warn_fg_color, skip);
        }
        if preview.rows.is_empty() {
            return None;
        }
        prompt::changes_table(
            ui,
            preview.rows.iter().map(|row| &row.cells),
            Some(&tips),
            &mut preview.layout,
        )
        .clicked
    })
    .inner
    .and_then(|index| preview.rows[index].select)
}
