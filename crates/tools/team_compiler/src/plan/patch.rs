//! The `aesthetics_patch.toml` planning decides (`spec/team_compiler/pipeline.md` "6. Post-processing"):
//! each compiled team export's players' looks at their resolved values, their boots and
//! gloves IDs as `export_rows` resolves them, and a `write_names` export's names.
//! `patch_names` is the names rule `check` reports and `compile` builds with, restated from
//! the export alone the way `item_rows::conflicting_id_keys` is.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::ops::Range;

use aesthetics_export::FpcDirective;
use pes_savefile::interchange::aesthetics_patch::{PatchPlayer, PatchTeam};
use pes_savefile::settings_toml::{AppearanceSettings, NameField, NameSetting, PlayerSettings};
use pes_version::PesVersion;
use vtree::ScopePath;

use super::item_rows::{ItemRow, ItemTable, RowPlayer};

/// What the names rule gives of one player folder: the names the patch writes and the facts
/// its findings read.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct PatchNames {
    /// The player's `name` write; `None` when the file gives none or the field refuses it.
    pub(crate) name: Option<String>,
    /// The player's `shirt_name` write, like `name`.
    pub(crate) shirt_name: Option<String>,
    /// Each key whose text the version's field refused (`settings_name_invalid`, the key its
    /// context), `name` then `shirt_name`.
    pub(crate) invalid: Vec<&'static str>,
    /// The folder gives `name` or `shirt_name` and more than one player maps it
    /// (`settings_toml_name_shared`), whether or not a check then drops one.
    pub(crate) shared: bool,
}

/// The names rule (`spec/aesthetics_export/settings_toml.md` "Name-writing rules"), for a kept
/// player folder of a `write_names` team export. `mapped` is how many players
/// the roster maps it to, `player_name` its folder's name part. `name = true` resolves to
/// `player_name`, `name` or `shirt_name` as a string is written as is, each resolved text
/// checked as `PlayerSettings::apply` checks it (`NameField::check`), a refused one dropped and
/// its key in `invalid`. An export without the marker resolves nothing and reports nothing,
/// whatever the file says; a folder with no `settings.toml` (`settings` `None`, or the
/// defaults when the file was refused or the folder holds only an `ingame_face.toml`) resolves
/// nothing either.
pub(crate) fn patch_names(
    settings: Option<&PlayerSettings>,
    player_name: &str,
    mapped: usize,
    write_names: bool,
    version: PesVersion,
) -> PatchNames {
    let mut names = PatchNames::default();
    let Some(settings) = settings.filter(|_| write_names) else {
        return names;
    };
    names.shared = mapped > 1 && (settings.name.is_some() || settings.shirt_name.is_some());
    let name = settings.name.as_ref().map(|setting| match setting {
        NameSetting::FromFolder => player_name.to_owned(),
        NameSetting::Explicit(name) => name.clone(),
    });
    names.name = checked(NameField::Name, name, version, &mut names.invalid);
    names.shirt_name = checked(
        NameField::ShirtName,
        settings.shirt_name.clone(),
        version,
        &mut names.invalid,
    );
    names
}

/// `text` when the version's field takes it (`field.check`); `None` else, the key noted in
/// `invalid`.
fn checked(
    field: NameField,
    text: Option<String>,
    version: PesVersion,
    invalid: &mut Vec<&'static str>,
) -> Option<String> {
    let text = text?;
    match field.check(&text, version) {
        Ok(()) => Some(text),
        Err(_) => {
            invalid.push(field.key());
            None
        }
    }
}

/// A `[[teams]]` block of the run's `aesthetics_patch.toml` as planning decides it: the
/// team itself, with each player's boots and gloves IDs provisional, beside what `settle`
/// decides it by: the export's item rows the IDs came from, each player's own tasks and which
/// of them is his face, and the players with `fpc_on`.
pub(crate) struct PlannedPatchTeam {
    /// The patch's `[[teams]]` entry: each `boots_id`/`gloves_id` the one `rows` gives,
    /// a task-gated row's included though the task commits only later.
    pub(crate) team: PatchTeam,
    /// The export's item rows the entries' ID keys were read from (`patch_team`): `settle`
    /// removes an ID whose row's task the writer did not commit.
    pub(crate) rows: Vec<ItemRow>,
    /// The manifest positions of the tasks of each player's own folder, by player id: its
    /// face, boots, gloves and textures, a shared folder's combined with them included. Empty
    /// for a folder that plans none. A portrait is not among them, since it is no part of his
    /// look, nor is the package of a shared folder compiled on its own, which serves other
    /// players too.
    pub(crate) own_tasks: BTreeMap<u32, Range<usize>>,
    /// Which of `own_tasks` is each player's face, by player id; a player whose folder plans
    /// none has no entry.
    pub(crate) face_tasks: BTreeMap<u32, usize>,
    /// The ids of the players with `fpc_on`, whose look hides their body for the one their
    /// models bring, in the face, the boots or the gloves.
    pub(crate) fpc_on: BTreeSet<u32>,
}

impl PlannedPatchTeam {
    /// `entry`, the team's player in slot `slot`, as the batches in `committed` leave it. An ID
    /// whose row does not count (`ItemRow::counts`) is removed, so the save keeps his current
    /// one. `None` when that leaves him nothing to write (`holds_nothing`), when his own folder
    /// planned tasks and none committed, and when he has `fpc_on` and his face's task did not
    /// commit or one of his rows does not count. In the last two cases his look could hide his
    /// body for a model that was not written, and the game would then show him without one. His
    /// textures' task needs no rule: when it fails, the writer commits nothing of his folder.
    fn settled(
        &self,
        slot: u8,
        mut entry: PatchPlayer,
        committed: &BTreeSet<usize>,
    ) -> Option<PatchPlayer> {
        let player_id = self.team.id * 100 + u32::from(slot);
        let nothing_written = self.own_tasks.get(&player_id).is_some_and(|tasks| {
            !tasks.is_empty() && tasks.clone().all(|task| !committed.contains(&task))
        });
        let face_not_written = self
            .face_tasks
            .get(&player_id)
            .is_some_and(|task| !committed.contains(task));
        let body_not_written = self.fpc_on.contains(&player_id)
            && (face_not_written
                || self
                    .rows
                    .iter()
                    .any(|row| row.player_id == player_id && !row.counts(committed)));
        if nothing_written || body_not_written {
            return None;
        }
        for table in ItemTable::ALL {
            let key = match table {
                ItemTable::Boots => &mut entry.boots_id,
                ItemTable::Gloves => &mut entry.gloves_id,
            };
            if let Some(row) = self
                .rows
                .iter()
                .find(|row| row.table == table && row.player_id == player_id)
                && !row.counts(committed)
            {
                *key = None;
            }
        }
        (!holds_nothing(&entry)).then_some(entry)
    }
}

/// The look a compile for `version` writes for the players of a folder with `settings`: every key
/// at its value there, or at the template's default (each of them, with no `settings`). `None` when
/// one of the folder's settings files was `refused`: the save keeps their whole look.
pub(crate) fn written_look(
    settings: Option<&PlayerSettings>,
    refused: bool,
    version: PesVersion,
) -> Option<AppearanceSettings> {
    if refused {
        return None;
    }
    let look = settings.map_or_else(AppearanceSettings::default, |s| s.appearance.clone());
    Some(look.resolved(version))
}

/// The `[[teams]]` block the compiled player folders `players` of one team export give the
/// patch: `id` the team's, `name` its teams-list name (`/co/`), one `[teams.players.NN]` per
/// player a folder maps — `NN` his player id's slot — `appearance` his joined settings
/// resolved to `version` (the template's defaults when the folder has none), his star rating 0
/// when `loses_star_rating`, which reads `shows_kit`, says so, `name`/`shirt_name`
/// the names rule's (`write_names` the export's marker), `base_copy_id` his folder's `.copy`
/// link's, and `boots_id`/`gloves_id` his `rows`' provisionally, two players of one folder
/// holding different ones when their slots' rows differ. A folder with a refused settings file
/// (`settings_refused`) gives no look: his entry holds no `[appearance]` and none of the
/// IDs his settings would resolve — the taskless rows' authored stock ID and marker or
/// coverage default — the save keeping his whole look and his IDs, while an ID his
/// folder's models or links get still lands; left with nothing at all — no look, no
/// names, no IDs — he gets no entry
/// (one holding only IDs is kept, `settle` deciding them later).
/// `None` when `players` holds no player with an entry: a patch with no player is no patch,
/// and the export gets no `[[teams]]` entry.
pub(super) fn patch_team(
    players: &[RowPlayer],
    rows: &[ItemRow],
    team_id: u16,
    team_name: &str,
    write_names: bool,
    version: PesVersion,
    shows_kit: &BTreeSet<ScopePath>,
) -> Option<PatchTeam> {
    let mut patch_players = BTreeMap::new();
    for player in players {
        let mut appearance =
            written_look(player.settings.as_ref(), player.settings_refused, version);
        if loses_star_rating(player, shows_kit)
            && let Some(look) = &mut appearance
        {
            // `None` before PES 19, which stores no star rating.
            look.presentation.star = look.presentation.star.map(|_| 0);
        }
        let names = patch_names(
            player.settings.as_ref(),
            &player.player_name,
            player.player_ids.len(),
            write_names,
            version,
        );
        for player_id in &player.player_ids {
            let mut entry = PatchPlayer {
                name: names.name.clone(),
                shirt_name: names.shirt_name.clone(),
                boots_id: None,
                gloves_id: None,
                base_copy_id: player.base_copy,
                appearance: appearance.clone(),
            };
            for table in ItemTable::ALL {
                if let Some(row) = rows
                    .iter()
                    .find(|row| row.table == table && row.player_id == *player_id)
                {
                    // A refused settings file holds the IDs his settings would resolve
                    // back with his whole look — the authored stock ID and the marker or
                    // coverage default — so the save keeps his; an ID his folder's
                    // models or links get still lands.
                    if player.settings_refused && row.task.is_none() {
                        continue;
                    }
                    let id = u16::try_from(row.id).expect("a boots or gloves ID fits 14 bits");
                    match table {
                        ItemTable::Boots => entry.boots_id = Some(id),
                        ItemTable::Gloves => entry.gloves_id = Some(id),
                    }
                }
            }
            if holds_nothing(&entry) {
                continue;
            }
            patch_players.insert(
                u8::try_from(player_id % 100).expect("a roster slot is under 100"),
                entry,
            );
        }
    }
    if patch_players.is_empty() {
        return None;
    }
    Some(PatchTeam {
        id: u32::from(team_id),
        name: team_name.to_owned(),
        players: patch_players,
    })
}

/// Whether `player`'s star rating is written as 0, which makes the pre-match screen, where members
/// look at a kit, more likely to feature a teammate who shows it: he can lose it
/// ([`can_lose_star_rating`]), and neither his folder nor a shared folder he links is among
/// `shows_kit`, the model folders showing the kit.
fn loses_star_rating(player: &RowPlayer, shows_kit: &BTreeSet<ScopePath>) -> bool {
    can_lose_star_rating(player.fpc, player.base_copy, player.settings.as_ref())
        && !iter::once(&player.path)
            .chain(&player.linked)
            .any(|folder| shows_kit.contains(folder))
}

/// Whether a player's star rating is written as 0 when his models show no kit: his body is hidden
/// (`fpc_on`), and his `settings.toml` does not keep the rating
/// (`PlayerSettings::star_rating_kept`). A player with a `.copy` link (`base_copy`) keeps his: he
/// wears the face of the player he copies, who can be the game's own or another export's, so
/// whether it shows the kit is not known.
pub(crate) fn can_lose_star_rating(
    fpc: Option<FpcDirective>,
    base_copy: Option<u32>,
    settings: Option<&PlayerSettings>,
) -> bool {
    let kept = settings.is_some_and(|settings| settings.star_rating_kept);
    fpc == Some(FpcDirective::On) && base_copy.is_none() && !kept
}

/// `teams` settled against the batches the writer committed (`committed`, the manifest
/// positions): each player's entry as `PlannedPatchTeam::settled` leaves it, a team left with
/// no player dropped. Called once every batch's outcome is known, before the patch is written.
pub(crate) fn settle(teams: Vec<PlannedPatchTeam>, committed: &BTreeSet<usize>) -> Vec<PatchTeam> {
    teams
        .into_iter()
        .filter_map(|mut planned| {
            let players = std::mem::take(&mut planned.team.players);
            planned.team.players = players
                .into_iter()
                .filter_map(|(slot, entry)| Some((slot, planned.settled(slot, entry, committed)?)))
                .collect();
            (!planned.team.players.is_empty()).then_some(planned.team)
        })
        .collect()
}

/// Whether `teams`' patch still holds an entry once settled against `committed`:
/// `settle`'s own rule, asked without settling, the writer's
/// `finish_team` reading it to decide whether the run writes a CPK for the patch at
/// all — a patch is the run's work as an override is, so one holding an entry forces
/// the CPK and one that settles to nothing forces none.
pub(crate) fn settles_to_anything(teams: &[PlannedPatchTeam], committed: &BTreeSet<usize>) -> bool {
    teams.iter().any(|planned| {
        let players = &planned.team.players;
        players
            .iter()
            .any(|(slot, entry)| planned.settled(*slot, entry.clone(), committed).is_some())
    })
}

/// Whether `entry` holds a key to write: a player the patch gives nothing
/// gets no `[teams.players.NN]` entry.
fn holds_nothing(entry: &PatchPlayer) -> bool {
    entry.name.is_none()
        && entry.shirt_name.is_none()
        && entry.boots_id.is_none()
        && entry.gloves_id.is_none()
        && entry.base_copy_id.is_none()
        && entry.appearance.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `RowPlayer` of one folder mapped to `id` alone: `settings` its joined
    /// files (default when not parsed), `settings_refused` whether one was
    /// refused.
    fn row_player(id: u32, settings_refused: bool) -> RowPlayer {
        RowPlayer {
            path: vtree::ScopePath::new(format!("Players/{id}").as_str()).unwrap(),
            player_ids: vec![id],
            linked: Vec::new(),
            fpc: None,
            base_copy: None,
            player_name: "A".to_owned(),
            settings: Some(PlayerSettings::default()),
            settings_refused,
        }
    }

    /// A `PatchPlayer` holding the resolved default look alone.
    fn default_entry() -> PatchPlayer {
        PatchPlayer {
            name: None,
            shirt_name: None,
            boots_id: None,
            gloves_id: None,
            base_copy_id: None,
            appearance: Some(AppearanceSettings::default().resolved(PesVersion::Pes21)),
        }
    }

    /// An `ItemRow` of `table` for `player_id` taking `id`, gated on `task` (`Some`),
    /// or unconditional (`None`).
    fn row(table: ItemTable, player_id: u32, id: u32, task: Option<usize>) -> ItemRow {
        ItemRow {
            table,
            player_id,
            id,
            task,
        }
    }

    /// A player the patch gives nothing — a refused settings file and no
    /// names or IDs for him — gets no `[teams.players.NN]` entry; one the
    /// patch has something for keeps his.
    #[test]
    fn a_player_left_with_nothing_to_write_gets_no_entry() {
        // His settings file was refused and nothing else of his is to be
        // written: no entry, and no `[[teams]]` block when he is the team.
        assert_eq!(
            patch_team(
                &[row_player(71403, true)],
                &[],
                714,
                "/co/",
                false,
                PesVersion::Pes21,
                &BTreeSet::new(),
            ),
            None,
            "no player with an entry, no team block"
        );
        // Beside a kept player, the refused folder is the one missing.
        let kept = row_player(71405, false);
        let team = patch_team(
            &[row_player(71403, true), kept],
            &[],
            714,
            "/co/",
            false,
            PesVersion::Pes21,
            &BTreeSet::new(),
        )
        .expect("a team block");
        assert!(
            !team.players.contains_key(&3),
            "no entry for a refused file"
        );
        assert!(
            team.players[&5].appearance.is_some(),
            "the kept player's resolved look"
        );
    }

    /// Each player a folder is for gets the copy its link names, beside his look or, the
    /// folder's settings file refused, alone.
    #[test]
    fn a_folder_s_copy_link_goes_into_each_of_its_players_entries() {
        for refused in [false, true] {
            let mut player = row_player(71405, refused);
            player.player_ids = vec![71405, 71408];
            player.base_copy = Some(7511);
            let team = patch_team(
                &[player],
                &[],
                714,
                "/co/",
                false,
                PesVersion::Pes21,
                &BTreeSet::new(),
            )
            .expect("the copy alone keeps his entry");
            let entry = PatchPlayer {
                base_copy_id: Some(7511),
                appearance: default_entry().appearance.filter(|_| !refused),
                ..default_entry()
            };
            assert_eq!(
                team.players,
                BTreeMap::from([(5, entry.clone()), (8, entry)]),
                "refused: {refused}"
            );
        }
    }

    /// Each player id's entry gets the IDs of his rows provisionally, the task-gated
    /// ones included: a folder two slots map gives each entry its own slot's row's ID,
    /// and an entry holding only an ID is kept for `settle` to decide.
    #[test]
    fn an_entry_holds_his_rows_ids_provisionally() {
        let mut player = row_player(71405, false);
        player.player_ids = vec![71405, 71408];
        let rows = [
            row(ItemTable::Boots, 71405, 625, Some(1)),
            row(ItemTable::Boots, 71408, 628, Some(1)),
            row(ItemTable::Gloves, 71405, 630, Some(2)),
            row(ItemTable::Gloves, 71408, 630, Some(2)),
        ];
        let shows_kit = BTreeSet::new();
        let team = patch_team(
            &[player],
            &rows,
            714,
            "/co/",
            false,
            PesVersion::Pes21,
            &shows_kit,
        )
        .expect("a team block");
        assert_eq!(team.players[&5].boots_id, Some(625));
        assert_eq!(team.players[&5].gloves_id, Some(630));
        assert_eq!(team.players[&8].boots_id, Some(628));
        assert_eq!(team.players[&8].gloves_id, Some(630));

        // A refused settings file takes his look and the IDs his settings would resolve;
        // a task-gated boots row's ID still lands and alone makes an entry.
        let refused = row_player(71407, true);
        let rows = [
            row(ItemTable::Boots, 71407, 627, Some(1)),
            row(ItemTable::Gloves, 71407, 0, None),
        ];
        let team = patch_team(
            &[refused],
            &rows,
            714,
            "/co/",
            false,
            PesVersion::Pes21,
            &shows_kit,
        )
        .expect("the ID alone keeps his entry");
        let entry = &team.players[&7];
        assert_eq!(entry.boots_id, Some(627), "the task-gated row's ID lands");
        assert_eq!(entry.gloves_id, None, "a taskless row's does not");
        assert_eq!(entry.appearance, None);
    }

    /// The star rating of an `fpc_on` player with no model and a rating of 7.
    #[test]
    fn a_player_showing_no_kit_gets_star_0_where_the_version_stores_one() {
        for (version, refused, base_copy, star) in [
            (PesVersion::Pes21, false, None, Some(Some(0))),
            (PesVersion::Pes19, false, None, Some(Some(0))),
            (PesVersion::Pes18, false, None, Some(None)),
            (PesVersion::Pes21, true, None, None),
            // The player he copies may show it.
            (PesVersion::Pes21, false, Some(7511), Some(Some(7))),
        ] {
            let mut player = row_player(71405, refused);
            player.fpc = Some(FpcDirective::On);
            player.base_copy = base_copy;
            let settings = player.settings.as_mut().expect("row_player gives him some");
            settings.appearance.presentation.star = Some(7);
            // An ID of his own keeps the entry of a refused file.
            let rows = [row(ItemTable::Boots, 71405, 625, Some(1))];
            let shows_kit = BTreeSet::new();
            let team = patch_team(&[player], &rows, 714, "/co/", false, version, &shows_kit)
                .expect("a team block");
            assert_eq!(
                team.players[&5]
                    .appearance
                    .as_ref()
                    .map(|look| look.presentation.star),
                star,
                "{version:?}, refused: {refused}, copies: {base_copy:?}"
            );
        }
    }

    /// `settle`: an ID whose row's task committed stays, one whose did not is removed —
    /// a taskless row's unconditionally; an entry left with nothing to write is dropped,
    /// then a team left with no player.
    #[test]
    fn settle_drops_uncommitted_ids_then_empty_entries_and_teams() {
        let mut committed_entry = default_entry();
        committed_entry.boots_id = Some(625);
        let mut failed_entry = default_entry();
        failed_entry.boots_id = Some(626);
        failed_entry.gloves_id = Some(630);
        let id_only = PatchPlayer {
            name: None,
            shirt_name: None,
            boots_id: Some(627),
            gloves_id: None,
            base_copy_id: None,
            appearance: None,
        };
        let taskless = PatchPlayer {
            boots_id: Some(12),
            ..id_only.clone()
        };
        let teams = vec![
            PlannedPatchTeam {
                team: PatchTeam {
                    id: 714,
                    name: "/co/".to_owned(),
                    players: BTreeMap::from([
                        (5, committed_entry.clone()),
                        (6, failed_entry),
                        (7, id_only.clone()),
                        (8, taskless.clone()),
                    ]),
                },
                rows: vec![
                    row(ItemTable::Boots, 71405, 625, Some(1)),
                    row(ItemTable::Boots, 71406, 626, Some(2)),
                    row(ItemTable::Gloves, 71406, 630, Some(2)),
                    row(ItemTable::Boots, 71407, 627, Some(2)),
                    row(ItemTable::Boots, 71408, 12, None),
                ],
                own_tasks: BTreeMap::new(),
                face_tasks: BTreeMap::new(),
                fpc_on: BTreeSet::new(),
            },
            // Its one player left with nothing: no `[[teams]]` block for it either.
            PlannedPatchTeam {
                team: PatchTeam {
                    id: 792,
                    name: "/egg/".to_owned(),
                    players: BTreeMap::from([(3, id_only)]),
                },
                rows: vec![row(ItemTable::Boots, 79203, 627, Some(2))],
                own_tasks: BTreeMap::new(),
                face_tasks: BTreeMap::new(),
                fpc_on: BTreeSet::new(),
            },
        ];

        let settled = settle(teams, &BTreeSet::from([1]));

        let [team] = settled.as_slice() else {
            panic!("the team with a kept entry alone survives: {settled:?}")
        };
        assert_eq!(team.id, 714);
        assert_eq!(team.players[&5].boots_id, Some(625), "committed");
        assert_eq!(team.players[&6].boots_id, None, "uncommitted");
        assert_eq!(team.players[&6].gloves_id, None, "uncommitted");
        assert!(team.players[&6].appearance.is_some(), "his look stays");
        assert!(
            !team.players.contains_key(&7),
            "the ID his failed task gave was his entry's whole write"
        );
        assert_eq!(
            team.players[&8].boots_id,
            Some(12),
            "a taskless row's ID stays"
        );
    }

    /// `settles_to_anything` answers as `settle` does, without settling: false
    /// for a team whose one entry holds only a task-gated `boots_id` whose task
    /// did not commit, true when it committed, and true for an entry holding an
    /// `[appearance]` whatever committed.
    #[test]
    fn settles_to_anything_decides_whether_the_patch_still_holds_an_entry() {
        let gated = PatchPlayer {
            name: None,
            shirt_name: None,
            boots_id: Some(627),
            gloves_id: None,
            base_copy_id: None,
            appearance: None,
        };
        let team = |entry: PatchPlayer| PlannedPatchTeam {
            team: PatchTeam {
                id: 714,
                name: "/co/".to_owned(),
                players: BTreeMap::from([(5, entry)]),
            },
            rows: vec![row(ItemTable::Boots, 71405, 627, Some(2))],
            own_tasks: BTreeMap::new(),
            face_tasks: BTreeMap::new(),
            fpc_on: BTreeSet::new(),
        };

        assert!(
            !settles_to_anything(&[team(gated.clone())], &BTreeSet::from([1])),
            "the ID his uncommitted task gave was his entry's whole write"
        );
        assert!(
            settles_to_anything(&[team(gated)], &BTreeSet::from([2])),
            "the committed task's ID keeps the entry"
        );
        // An `[appearance]` is no task's to drop: the entry survives even with
        // no batch committed.
        let mut with_look = default_entry();
        with_look.boots_id = Some(627);
        assert!(settles_to_anything(&[team(with_look)], &BTreeSet::new()));
    }

    /// Asserts that `planned`, whose one player is in slot 05, settled against `committed`
    /// leaves him the entry `expected`, or no patch when `None`, `settles_to_anything` agreeing.
    fn assert_settled(
        planned: PlannedPatchTeam,
        committed: &[usize],
        expected: Option<PatchPlayer>,
    ) {
        let case = format!(
            "tasks {:?}, fpc_on {:?}, committed {committed:?}",
            planned.own_tasks, planned.fpc_on
        );
        let committed = BTreeSet::from_iter(committed.iter().copied());
        let teams = [planned];
        assert_eq!(
            settles_to_anything(&teams, &committed),
            expected.is_some(),
            "{case}"
        );
        let settled: Vec<_> = settle(teams.into(), &committed)
            .into_iter()
            .map(|team| team.players)
            .collect();
        let expected = expected.map(|entry| BTreeMap::from([(5, entry)]));
        assert_eq!(settled, Vec::from_iter(expected), "{case}");
    }

    #[test]
    fn a_player_none_of_whose_own_tasks_committed_leaves_the_patch_whole() {
        // His boots ID is a linked shared folder's, whose task 7 always commits.
        let entry = PatchPlayer {
            name: Some("A".to_owned()),
            boots_id: Some(644),
            base_copy_id: Some(7511),
            ..default_entry()
        };
        for (own_tasks, committed, stays) in [
            (3..5, [2, 5, 7].as_slice(), false),
            (3..5, &[3, 7], true),
            (3..5, &[4, 7], true),
            (3..5, &[3, 4, 7], true),
            (3..3, &[7], true),
        ] {
            let planned = PlannedPatchTeam {
                team: PatchTeam {
                    id: 714,
                    name: "/co/".to_owned(),
                    players: BTreeMap::from([(5, entry.clone())]),
                },
                rows: vec![row(ItemTable::Boots, 71405, 644, Some(7))],
                own_tasks: BTreeMap::from([(71405, own_tasks)]),
                face_tasks: BTreeMap::new(),
                fpc_on: BTreeSet::new(),
            };
            assert_settled(planned, committed, stays.then(|| entry.clone()));
        }
    }

    #[test]
    fn a_player_with_fpc_on_leaves_the_patch_when_his_face_boots_or_gloves_did_not_commit() {
        let entry = PatchPlayer {
            boots_id: Some(625),
            gloves_id: Some(630),
            ..default_entry()
        };
        // His face is task 3, his boots 4, his gloves 5 and his textures 6; task 9 is the gloves
        // of a shared folder he links.
        for (fpc_on, face, gloves, failed, leaves) in [
            (true, Some(3), 5, None, false),
            (true, Some(3), 5, Some(3), true),
            (true, Some(3), 5, Some(4), true),
            (true, Some(3), 5, Some(5), true),
            (true, Some(3), 5, Some(6), false),
            (true, Some(3), 9, Some(9), true),
            (true, None, 5, None, false),
            (false, Some(3), 5, Some(3), false),
            (false, Some(3), 5, Some(4), false),
            (false, Some(3), 5, Some(5), false),
            (false, Some(3), 5, Some(6), false),
        ] {
            let planned = PlannedPatchTeam {
                team: PatchTeam {
                    id: 714,
                    name: "/co/".to_owned(),
                    players: BTreeMap::from([(5, entry.clone())]),
                },
                rows: vec![
                    row(ItemTable::Boots, 71405, 625, Some(4)),
                    row(ItemTable::Gloves, 71405, 630, Some(gloves)),
                ],
                own_tasks: BTreeMap::from([(71405, 3..7)]),
                face_tasks: face.map(|task| (71405, task)).into_iter().collect(),
                fpc_on: fpc_on.then_some(71405).into_iter().collect(),
            };
            let committed: Vec<usize> = [3, 4, 5, 6, 9]
                .into_iter()
                .filter(|task| Some(*task) != failed)
                .collect();
            let settled = PatchPlayer {
                boots_id: entry.boots_id.filter(|_| failed != Some(4)),
                gloves_id: entry.gloves_id.filter(|_| failed != Some(gloves)),
                ..entry.clone()
            };
            assert_settled(planned, &committed, (!leaves).then_some(settled));
        }
    }

    /// `patch_names` over one folder's settings, `mapped` players, `write_names` as given.
    fn names(settings: &PlayerSettings, mapped: usize, write_names: bool) -> PatchNames {
        patch_names(
            Some(settings),
            "Snuffy",
            mapped,
            write_names,
            PesVersion::Pes21,
        )
    }

    #[test]
    fn an_export_without_the_marker_resolves_and_reports_nothing() {
        let settings = PlayerSettings::parse("name = \"X\"\nshirt_name = \"Y\"\n").unwrap();
        assert_eq!(names(&settings, 2, false), PatchNames::default());
    }

    #[test]
    fn name_true_resolves_to_the_folder_name_and_explicit_as_written() {
        let settings = PlayerSettings::parse("name = true\n").unwrap();
        let resolved = names(&settings, 1, true);
        assert_eq!(resolved.name.as_deref(), Some("Snuffy"));
        let settings = PlayerSettings::parse("name = \"Ace\"\n").unwrap();
        assert_eq!(names(&settings, 1, true).name.as_deref(), Some("Ace"));
    }

    #[test]
    fn a_name_the_field_refuses_is_dropped_with_its_key() {
        let long = format!("name = \"{}\"\nshirt_name = \"Ā\"\n", "a".repeat(70));
        let settings = PlayerSettings::parse(&long).unwrap();
        let resolved = names(&settings, 1, true);
        assert_eq!(resolved.name, None);
        assert_eq!(resolved.shirt_name, None);
        assert_eq!(resolved.invalid, ["name", "shirt_name"]);
    }

    #[test]
    fn a_folder_mapped_to_several_giving_a_name_is_shared_checked_or_not() {
        let settings = PlayerSettings::parse("name = \"Shared\"\n").unwrap();
        assert!(names(&settings, 2, true).shared);
        assert!(!names(&settings, 1, true).shared);
        // The check drops the name; the folder still gave it for two players.
        let settings = PlayerSettings::parse(&format!("name = \"{}\"\n", "a".repeat(70))).unwrap();
        let resolved = names(&settings, 2, true);
        assert!(resolved.shared);
        assert_eq!(resolved.invalid, ["name"]);
        // No name key at all: nothing shared.
        let settings =
            PlayerSettings::parse("[appearance.motion]\nhunching_dribbling = 2\n").unwrap();
        assert!(!names(&settings, 2, true).shared);
    }
}
