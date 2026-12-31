//! `compile_record.toml`, kept in the output folder: for each save that a compile wrote, what the
//! compiles left there of the players they wrote. The next compile that writes the save finds in
//! it which values somebody changed since, so that `savefile_edits_overwritten` can name the
//! players whose changes it writes over.
//!
//! The record is a map from a save's path to the text of an `aesthetics_patch.toml`. The values
//! to remember are the ones a patch writes (names, boots and gloves IDs, looks), so the patch's
//! format holds them all, and its parser is the only check they need.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use pes_savefile::EditFile;
use pes_savefile::interchange::aesthetics_patch::{AestheticsPatch, PatchPlayer, PatchTeam};
use pes_savefile::settings_toml::SettingsError;
use pes_version::PesVersion;

use crate::paths::replace_file;

/// The record's name in the output folder.
pub(crate) const FILE_NAME: &str = "compile_record.toml";

/// The first line of the record.
const HEADER: &str = "# compile_record.toml, written by the Compiler: what its compiles left in each save, for the next one to tell what was changed since. It needs no editing.\n";

/// The text of an `aesthetics_patch.toml` by the path of the save it is of.
type Record = BTreeMap<String, String>;

/// Takes the save at `save_path` into the record of `output_folder`, after `patch` was applied
/// to it and the save written: `before` is the save as it was loaded, `after` the same save as
/// written, and `written` the ids of the players the patch wrote. Returns the players who lost an
/// edit ([`loses_an_edit`]), by id, each with the name he had in `before`.
///
/// Only the entries of `written` change, as [`entry_after`] says.
///
/// The save is written already, so nothing here fails the run: records that cannot be read count
/// as none and are replaced, and a failed write is only logged.
pub(crate) fn update(
    output_folder: &Path,
    save_path: &Path,
    patch: &AestheticsPatch,
    written: &[u32],
    before: &EditFile,
    after: &EditFile,
) -> BTreeMap<u32, String> {
    let path = output_folder.join(FILE_NAME);
    let save = save_path.display().to_string();
    let record = read(&path).unwrap_or_else(|error| {
        log::warn!("{}: read as empty: {error:#}", path.display());
        Record::new()
    });
    let mut teams = recorded_teams(&record, &save, patch.pes_version).unwrap_or_else(|error| {
        log::warn!("{}: {save}: read as empty: {error:#}", path.display());
        Vec::new()
    });
    let mut lost = BTreeMap::new();
    for team in &patch.teams {
        let players = players_of(&mut teams, team);
        for (slot, entry) in &team.players {
            let id = team.id * 100 + u32::from(*slot);
            if !written.contains(&id) {
                continue;
            }
            let (before, after) = match (held(before, id), held(after, id)) {
                (Ok(before), Ok(after)) => (before, after),
                (Err(error), _) | (_, Err(error)) => {
                    log::warn!("{}: player {id} not recorded: {error}", path.display());
                    continue;
                }
            };
            let recorded = players.get(slot);
            if recorded
                .is_some_and(|recorded| loses_an_edit(recorded, &before, &after, patch.pes_version))
            {
                lost.insert(id, before.name.clone().unwrap_or_default());
            }
            if let Some(entry) = entry_after(entry, recorded, &before, after) {
                players.insert(*slot, entry);
            }
        }
    }
    let entry = AestheticsPatch {
        pes_version: patch.pes_version,
        tool_version: patch.tool_version.clone(),
        allocation_scheme_version: patch.allocation_scheme_version,
        cpks: Vec::new(),
        compiled: patch.compiled,
        teams,
    };
    if let Err(error) = write(&path, record, save, &entry) {
        log::warn!("{}: not written: {error:#}", path.display());
    }
    lost
}

/// What the record of `output_folder` holds of the save at `save_path`, a save of `version`: its
/// teams, none when there is no record or it holds nothing of that save.
pub(crate) fn teams_of(
    output_folder: &Path,
    save_path: &Path,
    version: PesVersion,
) -> anyhow::Result<Vec<PatchTeam>> {
    let record = read(&output_folder.join(FILE_NAME))?;
    recorded_teams(&record, &save_path.display().to_string(), version)
}

/// What `save` holds of the player `id`, one of those the patch wrote there.
fn held(save: &EditFile, id: u32) -> Result<PatchPlayer, SettingsError> {
    PatchPlayer::from_player(save.player(id).expect("the patch wrote him in this save"))
}

/// What the record holds of a player once `patch`, his entry in the patch, was applied. Values
/// that the patch wrote are recorded as `after` has them. The others stay as `recorded` earlier,
/// so that an edit this compile left alone is still found by the one that writes over it.
///
/// Players with no earlier entry are recorded whole from `after`. When their look was not
/// written they get no entry: a save can hold values past a key's range, which the record's
/// format refuses.
fn entry_after(
    patch: &PatchPlayer,
    recorded: Option<&PatchPlayer>,
    before: &PatchPlayer,
    after: PatchPlayer,
) -> Option<PatchPlayer> {
    let Some(recorded) = recorded else {
        return patch.appearance.is_some().then_some(after);
    };
    Some(PatchPlayer {
        name: value_after(&patch.name, &recorded.name, &before.name, after.name),
        shirt_name: value_after(
            &patch.shirt_name,
            &recorded.shirt_name,
            &before.shirt_name,
            after.shirt_name,
        ),
        boots_id: value_after(
            &patch.boots_id,
            &recorded.boots_id,
            &before.boots_id,
            after.boots_id,
        ),
        gloves_id: value_after(
            &patch.gloves_id,
            &recorded.gloves_id,
            &before.gloves_id,
            after.gloves_id,
        ),
        base_copy_id: None,
        appearance: value_after(
            &patch.appearance,
            &recorded.appearance,
            &before.appearance,
            after.appearance,
        ),
    })
}

/// One value of [`entry_after`]. The patch can write one that its entry lacks: a base copy puts
/// a plain pair in place of boots ID 0.
fn value_after<T: Clone + PartialEq>(
    patch: &Option<T>,
    recorded: &Option<T>,
    before: &Option<T>,
    after: Option<T>,
) -> Option<T> {
    if patch.is_some() || *before != after {
        after
    } else {
        recorded.clone()
    }
}

/// Whether a key edited since the record, its value in `before` not being `recorded`'s, has
/// another value again in `after`.
fn loses_an_edit(
    recorded: &PatchPlayer,
    before: &PatchPlayer,
    after: &PatchPlayer,
    version: PesVersion,
) -> bool {
    let overwritten = before.differing_keys(after, version);
    before
        .differing_keys(recorded, version)
        .iter()
        .any(|key| overwritten.contains(key))
}

/// The players that `teams` holds of `team`, which is added with none when it is not there.
fn players_of<'a>(
    teams: &'a mut Vec<PatchTeam>,
    team: &PatchTeam,
) -> &'a mut BTreeMap<u8, PatchPlayer> {
    let at = teams
        .iter()
        .position(|recorded| recorded.id == team.id)
        .unwrap_or_else(|| {
            teams.push(PatchTeam {
                id: team.id,
                name: team.name.clone(),
                players: BTreeMap::new(),
            });
            teams.len() - 1
        });
    &mut teams[at].players
}

/// The record at `path`, empty when there is no file.
fn read(path: &Path) -> anyhow::Result<Record> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(toml::from_str(&text)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Record::new()),
        Err(error) => Err(error.into()),
    }
}

/// The teams of `record`'s entry for `save`: none when it has no entry, or one of another PES
/// version, whose save was at this path before.
fn recorded_teams(
    record: &Record,
    save: &str,
    version: PesVersion,
) -> anyhow::Result<Vec<PatchTeam>> {
    let Some(text) = record.get(save) else {
        return Ok(Vec::new());
    };
    let entry = AestheticsPatch::parse(text)?;
    Ok(if entry.pes_version == version {
        entry.teams
    } else {
        Vec::new()
    })
}

/// Writes `record` to `path`, with `entry` in place of the one it has for `save`.
fn write(
    path: &Path,
    mut record: Record,
    save: String,
    entry: &AestheticsPatch,
) -> anyhow::Result<()> {
    record.insert(save, entry.to_toml()?);
    let text = format!("{HEADER}{}", toml::to_string(&record)?);
    replace_file(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pes_savefile::interchange::aesthetics_patch::PatchKey;
    use pes_savefile::model::player::PlayerEntry;
    use pes_savefile::schema::ingame_face::IngameFaceField;
    use pes_savefile::settings_toml::AppearanceSettings;

    use super::*;
    use crate::output::savefile::tests::{empty_patch, messages};
    use crate::output::savefile::{EditMode, Located, SavefileFailure, update as update_save};
    use crate::testing::{ScratchFolder, run_events, scratch};

    /// An output folder with a save in it, whose team /3/ (701) the tests compile. The tests
    /// name its players by their slots: slot 5 is player 70105.
    struct Scene {
        output: ScratchFolder,
        save: PathBuf,
        version: PesVersion,
        /// Whether the compiles find the save by themselves, as `savefile_path = auto` does.
        detected: bool,
    }

    impl Scene {
        /// The scene with `version`'s fixture save.
        fn new(name: &str, version: PesVersion) -> Scene {
            let output = scratch(name);
            let save = output.path().join("EDIT00000000");
            fs::write(&save, pes_savefile::fixture_save(version)).unwrap();
            Scene {
                output,
                save,
                version,
                detected: false,
            }
        }

        /// The savefile step of a compile whose patch holds `players` by slot, and the players
        /// its `savefile_edits_overwritten` lists; `None` when it does not report one.
        fn try_compile(
            &self,
            players: impl IntoIterator<Item = (u8, PatchPlayer)>,
        ) -> (Result<(), SavefileFailure>, Option<String>) {
            let patch = AestheticsPatch {
                pes_version: self.version,
                teams: vec![PatchTeam {
                    id: 701,
                    name: "/3/".to_owned(),
                    players: players.into_iter().collect(),
                }],
                ..empty_patch()
            };
            let located = if self.detected {
                Located::Detected {
                    path: self.save.clone(),
                    candidates: 1,
                }
            } else {
                Located::Configured(self.save.clone())
            };
            let (mut events, rx) = run_events(false);
            let result = update_save(
                &mut events,
                located,
                &[],
                &EditMode::Unsaid,
                self.output.path(),
                &patch,
            );
            let listed = messages(&rx)
                .into_iter()
                .find(|(code, _)| code == "savefile_edits_overwritten")
                .map(|(_, context)| context[0].1.clone());
            (result, listed)
        }

        /// `try_compile`'s list, for a compile that writes the save.
        fn compile(&self, players: impl IntoIterator<Item = (u8, PatchPlayer)>) -> Option<String> {
            let (result, listed) = self.try_compile(players);
            result.unwrap();
            listed
        }

        /// The player in `slot`, as the save's file holds him.
        fn player(&self, slot: u8) -> PlayerEntry {
            let file = EditFile::load(&self.save).unwrap();
            file.player(70100 + u32::from(slot)).unwrap().clone()
        }

        /// Makes `change` to the players in `slots` in the save's file, each of whom it changes.
        fn edit(&self, slots: impl IntoIterator<Item = u8>, change: impl Fn(&mut PlayerEntry)) {
            let mut file = EditFile::load(&self.save).unwrap();
            for slot in slots {
                let player = file.player_mut(70100 + u32::from(slot)).unwrap();
                let before = player.clone();
                change(player);
                assert_ne!(*player, before, "slot {slot}: the premise");
            }
            fs::write(&self.save, file.to_bytes(&[7; 320]).unwrap()).unwrap();
        }

        /// The record's entry for the save.
        fn entry(&self) -> AestheticsPatch {
            let record = read(&self.record_path()).unwrap();
            AestheticsPatch::parse(&record[&self.save.display().to_string()]).unwrap()
        }

        /// The players the entry has, by slot.
        fn recorded(&self) -> BTreeMap<u8, PatchPlayer> {
            self.entry().teams.remove(0).players
        }

        fn record_path(&self) -> PathBuf {
            self.output.path().join(FILE_NAME)
        }
    }

    /// An entry that writes the boots ID 12 alone, as a player whose `settings.toml` was
    /// refused has when his folder holds boots.
    fn boots_alone() -> PatchPlayer {
        PatchPlayer {
            name: None,
            shirt_name: None,
            boots_id: Some(12),
            gloves_id: None,
            base_copy_id: None,
            appearance: None,
        }
    }

    /// `boots_alone` with `version`'s default look, but for the free kick motion 3.
    fn with_look(version: PesVersion) -> PatchPlayer {
        let mut appearance = AppearanceSettings::default().resolved(version);
        appearance.motion.free_kick = Some(2);
        PatchPlayer {
            appearance: Some(appearance),
            ..boots_alone()
        }
    }

    /// `with_look` with names and a gloves ID too, as an export with `write_names` gives.
    fn with_everything(version: PesVersion) -> PatchPlayer {
        PatchPlayer {
            name: Some("Snuffy".to_owned()),
            shirt_name: Some("SNUFFY".to_owned()),
            gloves_id: Some(11),
            ..with_look(version)
        }
    }

    /// `slots`, each with `with_look`'s entry.
    fn looks(slots: impl IntoIterator<Item = u8>) -> Vec<(u8, PatchPlayer)> {
        let entry = |slot| (slot, with_look(PesVersion::Pes21));
        slots.into_iter().map(entry).collect()
    }

    #[test]
    fn what_is_recorded_is_what_the_written_save_holds_on_every_version() {
        for version in PesVersion::ALL {
            let scene = Scene::new(&format!("record_round_trip_{version:?}"), version);
            let unwritten = PatchPlayer::from_player(&scene.player(5)).unwrap();

            assert_eq!(scene.compile([(5, with_everything(version))]), None);

            let written = PatchPlayer::from_player(&scene.player(5)).unwrap();
            assert_ne!(written, unwritten, "{version:?}: the premise");
            assert_eq!(
                scene.recorded(),
                BTreeMap::from([(5, written)]),
                "{version:?}"
            );
        }
    }

    #[test]
    fn a_save_that_auto_found_has_the_entry_it_has_when_the_settings_name_it() {
        let mut scene = Scene::new("record_detected", PesVersion::Pes21);
        scene.detected = true;
        assert_eq!(scene.compile(looks([5])), None);
        scene.edit([5], |player| {
            player.motion.free_kick = 6;
            player.name = "Snuffy".to_owned();
        });
        scene.detected = false;

        assert_eq!(scene.compile(looks([5])).as_deref(), Some("Snuffy (70105)"));
    }

    /// The edit is a celebration past the game's own range, which real saves can hold.
    #[test]
    fn a_player_written_without_a_look_keeps_the_look_recorded_earlier() {
        let scene = Scene::new("record_no_look", PesVersion::Pes21);
        assert_eq!(scene.compile([(5, boots_alone())]), None);
        assert_eq!(scene.recorded(), BTreeMap::new(), "no look, no entry");

        assert_eq!(scene.compile(looks([5])), None);
        let look = scene.recorded()[&5].appearance.clone();
        scene.edit([5], |player| {
            player.motion.goal_celebration_2 = 183;
            player.name = "Snuffy".to_owned();
        });
        let refused = PatchPlayer {
            boots_id: Some(13),
            ..boots_alone()
        };
        assert_eq!(scene.compile([(5, refused)]), None, "the edit is kept");
        let recorded = scene.recorded().remove(&5).unwrap();
        assert_eq!(recorded.appearance, look);
        assert_eq!(recorded.boots_id, Some(13));

        // His file is fixed.
        assert_eq!(scene.compile(looks([5])).as_deref(), Some("Snuffy (70105)"));
    }

    /// The compile between the edit and the one that writes over it leaves the edit in the save,
    /// and must not take it for a value of its own. A value that nobody edited is no edit either,
    /// though the first compile to write it changes it.
    #[test]
    fn an_edit_that_a_compile_leaves_is_reported_by_the_one_that_writes_over_it() {
        let version = PesVersion::Pes21;
        type Edit = fn(&mut PlayerEntry);
        type Leave = fn(&mut PatchPlayer);
        let cases: [(PatchKey, Edit, Leave, &str); 4] = [
            (
                PatchKey::Name,
                |player| player.name = "Pepe".to_owned(),
                |entry| entry.name = None,
                "Pepe (70105)",
            ),
            (
                PatchKey::ShirtName,
                |player| player.shirt_name = "PEPE".to_owned(),
                |entry| entry.shirt_name = None,
                "Snuffy (70105)",
            ),
            (
                PatchKey::BootsId,
                |player| player.appearance.boots_id = 20,
                |entry| entry.boots_id = None,
                "Snuffy (70105)",
            ),
            (
                PatchKey::GlovesId,
                |player| player.appearance.gloves_id = 5,
                |entry| entry.gloves_id = None,
                "Snuffy (70105)",
            ),
        ];
        let everything = || [(5, with_everything(version))];
        for (key, edit, leave, listed) in cases {
            for edited in [true, false] {
                let case = format!("{key:?}_{edited}");
                let scene = Scene::new(&format!("record_left_{case}"), version);
                let own = PatchPlayer::from_player(&scene.player(5)).unwrap();
                assert!(
                    own.differing_keys(&with_everything(version), version)
                        .contains(&key),
                    "{case}: the premise"
                );
                let mut left = with_everything(version);
                leave(&mut left);
                // This compile leaves the value too, so what is recorded of it is the save's own.
                assert_eq!(scene.compile([(5, left.clone())]), None, "{case}: first");
                if edited {
                    scene.edit([5], edit);
                    assert_eq!(scene.compile([(5, left)]), None, "{case}: left");
                }

                assert_eq!(
                    scene.compile(everything()).as_deref(),
                    edited.then_some(listed),
                    "{case}"
                );

                assert_eq!(scene.compile(everything()), None, "{case}: no edit since");
            }
        }
    }

    /// The compile writes the value the save has already, which makes it the export's.
    #[test]
    fn an_edit_that_the_export_holds_too_is_no_edit_from_then_on() {
        let version = PesVersion::Pes21;
        let scene = Scene::new("record_edit_taken", version);
        let holding = |value: u8| {
            let mut entry = with_everything(version);
            entry.name = Some(format!("Snuffy {value}"));
            entry.shirt_name = Some(format!("SNUFFY {value}"));
            entry.gloves_id = Some(u16::from(value));
            entry.appearance.as_mut().unwrap().motion.free_kick = Some(value);
            [(5, entry)]
        };
        assert_eq!(scene.compile(holding(2)), None);
        scene.edit([5], |player| {
            player.name = "Snuffy 6".to_owned();
            player.shirt_name = "SNUFFY 6".to_owned();
            player.motion.free_kick = 6;
            player.appearance.gloves_id = 6;
        });
        assert_eq!(scene.compile(holding(6)), None, "the export has it too");

        assert_eq!(scene.compile(holding(4)), None, "the export's own change");
        assert_eq!(scene.compile(holding(3)), None, "its next one");
    }

    #[test]
    fn an_entry_of_another_version_counts_as_none_and_is_replaced() {
        let mut scene = Scene::new("record_other_version", PesVersion::Pes21);
        assert_eq!(scene.compile(looks([5, 6])), None);
        assert_eq!(scene.entry().pes_version, PesVersion::Pes21);
        scene.version = PesVersion::Pes19;
        fs::write(&scene.save, pes_savefile::fixture_save(scene.version)).unwrap();

        assert_eq!(scene.compile([(5, with_look(scene.version))]), None);

        assert_eq!(scene.entry().pes_version, PesVersion::Pes19);
        assert_eq!(scene.recorded().into_keys().collect::<Vec<_>>(), [5]);
    }

    #[test]
    fn the_boots_a_base_copy_gets_in_place_of_0_are_recorded_and_are_no_edit() {
        let scene = Scene::new("record_plain_boots", PesVersion::Pes17);
        assert_ne!(scene.player(5).appearance.boots_id, 61, "the premise");
        let copy = PatchPlayer {
            boots_id: Some(0),
            base_copy_id: Some(101334),
            ..with_look(scene.version)
        };
        assert_eq!(scene.compile([(5, copy.clone())]), None);
        let recorded = scene.recorded().remove(&5).unwrap();
        assert_eq!(recorded.boots_id, Some(61));
        assert_eq!(recorded.base_copy_id, None);

        assert_eq!(scene.compile([(5, copy)]), None, "no edit since");

        // Without the link his boots become 0, over the 61 that nobody edited.
        let unlinked = PatchPlayer {
            boots_id: Some(0),
            ..with_look(scene.version)
        };
        assert_eq!(scene.compile([(5, unlinked)]), None);
        assert_eq!(scene.player(5).appearance.boots_id, 0);

        // The 61 is written over a 0 that somebody chose, though the entry has no boots ID.
        let copy_alone = || PatchPlayer {
            boots_id: None,
            base_copy_id: Some(101334),
            ..with_look(scene.version)
        };
        assert_eq!(scene.compile([(5, with_look(scene.version))]), None);
        assert_eq!(scene.recorded()[&5].boots_id, Some(12));
        scene.edit([5], |player| player.appearance.boots_id = 0);
        assert!(scene.compile([(5, copy_alone())]).is_some());
        assert_eq!(scene.recorded()[&5].boots_id, Some(61));
        assert_eq!(scene.compile([(5, with_look(scene.version))]), None);
    }

    #[test]
    fn the_jaw_depth_is_an_edit_on_pes_2015_alone() {
        for (version, reported) in [(PesVersion::Pes21, false), (PesVersion::Pes15, true)] {
            let scene = Scene::new(&format!("record_jaw_depth_{version:?}"), version);
            assert_eq!(scene.compile([(5, with_look(version))]), None);
            let depth = |player: &PlayerEntry| {
                let face = &player.appearance.ingame_face;
                face.get(IngameFaceField::Pes15JawDepth).unwrap()
            };
            let written = depth(&scene.player(5));
            scene.edit([5], |player| {
                let face = &mut player.appearance.ingame_face;
                face.set(IngameFaceField::Pes15JawDepth, written - 1)
                    .unwrap();
            });

            let listed = scene.compile([(5, with_look(version))]);

            assert_eq!(listed.is_some(), reported, "{version:?}: {listed:?}");
            assert_eq!(depth(&scene.player(5)), written, "{version:?}");
        }
    }

    #[test]
    fn names_and_ids_are_compared_too_and_only_when_they_are_written_over() {
        let scene = Scene::new("record_names_and_ids", PesVersion::Pes21);
        let everything = || [(5, with_everything(PesVersion::Pes21))];
        assert_eq!(scene.compile(everything()), None);
        type Change = fn(&mut PlayerEntry);
        let changes: [(Change, &str); 8] = [
            (|player| player.name = "Pepe".to_owned(), "Pepe (70105)"),
            (
                |player| player.name = "\u{11}cFF0000FFSnuffy\u{11}d".to_owned(),
                "Snuffy (70105)",
            ),
            (
                |player| player.name = "\u{11}cFF0000FFPepe\u{11}d".to_owned(),
                "Pepe (70105)",
            ),
            (|player| player.name = "\u{11}cFF0000FF".to_owned(), "70105"),
            (|player| player.name = String::new(), "70105"),
            (
                |player| player.shirt_name = "PEPE".to_owned(),
                "Snuffy (70105)",
            ),
            (|player| player.appearance.boots_id = 20, "Snuffy (70105)"),
            (|player| player.appearance.gloves_id = 5, "Snuffy (70105)"),
        ];
        for (at, (change, listed)) in changes.into_iter().enumerate() {
            scene.edit([5], change);
            assert_eq!(
                scene.compile(everything()).as_deref(),
                Some(listed),
                "change {at}"
            );
        }

        // An export without names or a gloves ID leaves the save's, though it changes his look.
        scene.edit([5], |player| {
            player.name = "Pepe".to_owned();
            player.shirt_name = "PEPE".to_owned();
            player.appearance.gloves_id = 5;
        });
        let mut other_look = with_look(PesVersion::Pes21);
        other_look.appearance.as_mut().unwrap().motion.free_kick = Some(4);
        assert_eq!(scene.compile([(5, other_look)]), None);
        assert_eq!(scene.player(5).name, "Pepe");
        assert_eq!(scene.player(5).motion.free_kick, 4);
    }

    #[test]
    fn ten_players_are_named_and_the_rest_counted() {
        let scene = Scene::new("record_ten_players", PesVersion::Pes21);
        assert_eq!(scene.compile(looks(1..=11)), None);
        for (edited, rest) in [(10, ""), (11, " and 1 more")] {
            scene.edit(1..=edited, |player| {
                player.motion.free_kick = 6;
                player.name = format!("Player {}", player.id);
            });
            let named: Vec<String> = (70101..=70110)
                .map(|id| format!("Player {id} ({id})"))
                .collect();

            let listed = scene.compile(looks(1..=11)).unwrap();

            assert_eq!(listed, format!("{}{rest}", named.join(", ")));
        }
    }

    #[test]
    fn a_failed_write_of_the_save_leaves_the_record_and_reports_no_edit() {
        let scene = Scene::new("record_save_not_written", PesVersion::Pes21);
        assert_eq!(scene.compile(looks([5])), None);
        let record = fs::read_to_string(scene.record_path()).unwrap();
        scene.edit([5], |player| player.motion.free_kick = 6);
        // The save's write keeps a `.bak` first, which a folder of the name prevents.
        let backup = scene.save.with_file_name("EDIT00000000.bak");
        fs::remove_file(&backup).unwrap();
        fs::create_dir(&backup).unwrap();

        let (result, listed) = scene.try_compile(looks([5, 6]));

        assert!(result.is_err());
        assert_eq!(listed, None);
        assert_eq!(fs::read_to_string(scene.record_path()).unwrap(), record);
    }

    #[test]
    fn an_entry_that_is_no_patch_is_replaced_and_the_other_saves_stay() {
        let scene = Scene::new("record_unreadable_entry", PesVersion::Pes21);
        let record = format!(
            "'{}' = 'not a patch'\n'another save' = 'its entry'\n",
            scene.save.display()
        );
        fs::write(scene.record_path(), record).unwrap();

        assert_eq!(scene.compile(looks([5])), None);

        assert_eq!(scene.recorded().into_keys().collect::<Vec<_>>(), [5]);
        let record = read(&scene.record_path()).unwrap();
        assert_eq!(record["another save"], "its entry");
    }

    #[test]
    fn a_record_that_is_not_there_is_an_empty_one_and_one_that_cannot_be_read_is_an_error() {
        let scene = Scene::new("record_read", PesVersion::Pes21);
        assert_eq!(read(&scene.record_path()).unwrap(), Record::new());
        fs::create_dir(scene.record_path()).unwrap();
        assert!(read(&scene.record_path()).is_err());
    }

    #[test]
    fn a_record_that_cannot_be_written_leaves_the_compile_as_it_is() {
        let scene = Scene::new("record_not_written", PesVersion::Pes21);
        fs::create_dir(scene.record_path()).unwrap();
        assert_ne!(scene.player(5).motion.free_kick, 2, "the premise");

        assert_eq!(scene.compile(looks([5])), None);

        assert_eq!(scene.player(5).motion.free_kick, 2, "the save is written");
    }

    #[test]
    fn only_the_players_of_the_patch_that_the_save_holds_are_recorded_beside_the_earlier_ones() {
        let scene = Scene::new("record_players_written", PesVersion::Pes21);
        assert_eq!(scene.compile(looks([7])), None);
        // 70106's record renumbered to an id the save lacks.
        let file = EditFile::load(&scene.save).unwrap();
        let free = (1..).find(|id| file.player(*id).is_none()).unwrap();
        scene.edit([6], |player| player.id = free);

        assert_eq!(scene.compile(looks([5, 6])), None);

        assert_eq!(scene.recorded().into_keys().collect::<Vec<_>>(), [5, 7]);
    }
}
