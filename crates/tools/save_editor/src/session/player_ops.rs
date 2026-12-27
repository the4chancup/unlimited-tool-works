//! The Player menu's operations and the quick actions' `apply_tier`: the
//! four stat operations, the FPC hide/show/toggle and the tier write, each
//! one sealed `edit_players` undo entry, several selected players in that
//! one call, so they undo as one step. egui-free, so the operations are
//! testable without a frame; the lock's part (the FPC items' disabled
//! state) is the view's to apply, not these functions'.

use anyhow::anyhow;
use pes_savefile::model::PlayerEntry;
use pes_savefile::model::names::display_name;

use crate::session::Session;

impl Session {
    /// One "Make <tier>" click in the quick actions: `Rules::apply_tier`
    /// on every member's roster slot's player, all written as one sealed
    /// `edit_players` entry. Each member's own team is read once per call
    /// for him (`Rules::team_reading` on his `team_id`, shared by the
    /// members of one team): a selection made under `Every team` can span
    /// teams. A team that does not view, an empty slot, a failed reading
    /// or a failed `apply_tier` on any member is the error the view's
    /// refusal dialog shows; nobody is written.
    /// With several members the error is headed by the member it met,
    /// "<player> (<team>)", since the rules' error need not name the
    /// player; an empty slot, which has no player to name,
    /// and a one-member call leave the error as it is.
    pub(crate) fn apply_tier(
        &mut self,
        rules: &aatf::Rules,
        members: &[(u32, u8)],
        tier: &str,
    ) -> anyhow::Result<()> {
        self.apply_tier_with(rules, members, tier, |team| Ok(rules.team_reading(team)?))
    }

    /// `apply_tier`'s work with each team's reading made by `read`: one
    /// reading per distinct team, in the members' order of first
    /// appearance, so a group Make over many players of one team reads
    /// its height system once. A `read` error is headed by the member it
    /// is met on, that team's first member, as `apply_tier`'s doc says.
    fn apply_tier_with(
        &mut self,
        rules: &aatf::Rules,
        members: &[(u32, u8)],
        tier: &str,
        mut read: impl FnMut(aatf::TeamView) -> anyhow::Result<aatf::TeamReading>,
    ) -> anyhow::Result<()> {
        let mut readings: Vec<(u32, aatf::TeamReading)> = Vec::new();
        let mut edited = Vec::with_capacity(members.len());
        for &(team_id, slot) in members {
            let index = readings.iter().position(|&(id, _)| id == team_id);
            let reading = match index {
                Some(index) => &readings[index].1,
                None => {
                    let team = aatf::TeamView::new(&self.file, team_id)
                        .map_err(|error| self.member_error(error.into(), team_id, slot, members))?;
                    let reading = read(team)
                        .map_err(|error| self.member_error(error, team_id, slot, members))?;
                    readings.push((team_id, reading));
                    &readings[readings.len() - 1].1
                }
            };
            let entry = self
                .tier_member(rules, reading, team_id, slot, tier)
                .map_err(|error| self.member_error(error, team_id, slot, members))?;
            edited.push(entry);
        }
        self.edit_players(edited);
        Ok(())
    }

    /// `apply_tier_with`'s work on one member: the tier's values written
    /// into a clone of `team_id`/`slot`'s player entry under his team's
    /// `reading`, returned for the caller to collect. The error is the
    /// member's own; the caller heads it with him when the call holds
    /// several.
    fn tier_member(
        &self,
        rules: &aatf::Rules,
        reading: &aatf::TeamReading,
        team_id: u32,
        slot: u8,
        tier: &str,
    ) -> anyhow::Result<PlayerEntry> {
        let player_id = self
            .slot_player(team_id, slot)
            .ok_or_else(|| anyhow!("place {:02} of team {team_id}'s roster is empty", slot + 1))?;
        let player = reading
            .team()
            .player(slot)
            .expect("a filled roster slot views");
        let stored = self.file.player(player_id).expect("a viewed player exists");
        let mut entry = stored.clone();
        rules.apply_tier(reading, player, tier, &mut entry)?;
        // The tier's colour is part of the name, and a name shows in game
        // only with the edited-player flag set. A save can hold the colour
        // with the flag clear, so a tier with a colour sets the flag even
        // where the name does not change.
        let coloured = rules
            .ruleset()
            .tiers
            .iter()
            .any(|held| held.id == tier && held.name_color.is_some());
        if coloured || entry.name != stored.name {
            entry.edit_flags.player = true;
        }
        Ok(entry)
    }

    /// `error` `apply_tier` met on `team`/`slot`'s member, headed by him
    /// ("<player> (<team>)") when `members` holds several, so the refusal
    /// dialog names which of them it was. With one member the error is
    /// returned as it is, and a member with no player to name (an empty
    /// slot, or one the save lacks) gets no head either.
    fn member_error(
        &self,
        error: anyhow::Error,
        team_id: u32,
        slot: u8,
        members: &[(u32, u8)],
    ) -> anyhow::Error {
        if members.len() <= 1 {
            return error;
        }
        let member = self
            .slot_player(team_id, slot)
            .and_then(|player_id| self.file.player(player_id))
            .zip(self.file.team(team_id));
        match member {
            Some((player, team)) => error.context(format!(
                "{} ({})",
                display_name(&player.name),
                display_name(&team.name)
            )),
            None => error,
        }
    }

    /// Every ability stat the version has becomes `value` on each of
    /// `players`, all written as one sealed `edit_players` entry (the
    /// dialog's Set all stats: `set_ability` over the 25, a `None` one
    /// stays `None`). Weak foot, form and injury are not ability stats
    /// and stay; no edit flag is set, as the player view's own fields
    /// set none.
    pub(crate) fn set_all_stats(&mut self, players: &[u32], value: u8) {
        let edited: Vec<PlayerEntry> = players
            .iter()
            .filter_map(|&player_id| self.file.player(player_id).cloned())
            .map(|mut edited| {
                for index in 0..edited.stats.abilities().len() {
                    edited.stats.set_ability(index, value);
                }
                edited
            })
            .collect();
        self.edit_players(edited);
    }

    /// Every ability stat the version has becomes each member's own
    /// `value + by` clamped to 40 to 99, all written as one sealed
    /// `edit_players` entry (the dialog's Bump all stats; `by` is read
    /// whole, so a -10 bumps by -10). The same not-an-ability list and
    /// no-flag rule as `set_all_stats`.
    pub(crate) fn bump_stats(&mut self, players: &[u32], by: i8) {
        let edited: Vec<PlayerEntry> = players
            .iter()
            .filter_map(|&player_id| self.file.player(player_id).cloned())
            .map(|mut edited| {
                for (index, value) in edited.stats.abilities().iter().enumerate() {
                    if let Some(value) = value {
                        let bumped = i32::from(*value) + i32::from(by);
                        edited.stats.set_ability(
                            index,
                            u8::try_from(bumped.clamp(40, 99)).expect("in 40 to 99"),
                        );
                    }
                }
                edited
            })
            .collect();
        self.edit_players(edited);
    }

    /// Copy stats from `source_id` onto `dest_id` (the dialog's Copy
    /// stats): the field set the parity row lists, and nothing else —
    /// names, nationality, age, every motion, the free kick's with them,
    /// the star rating and playing attitude, the motion and appearance
    /// flags and every appearance field stay `dest`'s
    /// (`copy_stat_fields`). Picking the same player is a no-op
    /// (`edit_players` skips an unchanged record).
    pub(crate) fn copy_stats(&mut self, dest_id: u32, source_id: u32) {
        let (Some(source), Some(dest)) = (self.file.player(source_id), self.file.player(dest_id))
        else {
            return;
        };
        let mut edited = dest.clone();
        copy_stat_fields(source, &mut edited);
        self.edit_players(vec![edited]);
    }

    /// Swap stats between `first_id` and `second_id` (the dialog's Swap
    /// stats): `copy_stat_fields`' set traded both ways, the free-kick
    /// motion staying each player's, the whole swap one sealed undo entry.
    pub(crate) fn swap_stats(&mut self, first_id: u32, second_id: u32) {
        let (Some(first), Some(second)) = (self.file.player(first_id), self.file.player(second_id))
        else {
            return;
        };
        let mut first_after = first.clone();
        let mut second_after = second.clone();
        copy_stat_fields(second, &mut first_after);
        copy_stat_fields(first, &mut second_after);
        self.edit_players(vec![first_after, second_after]);
    }

    /// Hide default body or Show default body on `player_id` (the Appearance
    /// section's buttons
    /// and the Player menu's FPC entry): `kind`'s preset applied
    /// through `ops::fpc::apply` with the record's own IDs substituted in
    /// (`preset_for`), one sealed undo entry. `ids` is the settings' hide
    /// IDs. The strip settings the preset does not set are not cleared —
    /// they are the interference findings' to report. No edit flag is set.
    pub(crate) fn apply_fpc(&mut self, player_id: u32, kind: fpc::Preset, ids: fpc::HideIds) {
        let version = self.version();
        let Some(mut edited) = self.file.player(player_id).cloned() else {
            return;
        };
        let appearance = preset_for(&edited, kind, ids);
        // The presets here write no custom skin, and a loaded player's
        // face run holds the fields `apply` writes through.
        pes_savefile::ops::fpc::apply(&mut edited, &appearance, version)
            .expect("a loaded player's face run holds the strip fields");
        self.edit_players(vec![edited]);
    }

    /// Whether `is_fpc_player` reads `player_id`'s default body as hidden under
    /// `ids`: what Ctrl+I branches on and the Player menu's entry is labeled by.
    /// `None` for an id no player record carries.
    pub(crate) fn body_hidden(&self, player_id: u32, ids: fpc::HideIds) -> Option<bool> {
        self.file.player(player_id).map(|player| {
            pes_savefile::ops::fpc::is_fpc_player(player, ids)
                .expect("a loaded player's face run holds the skin field")
        })
    }

    /// Ctrl+I's toggle: Show default body on a player `is_fpc_player` reads as
    /// hidden, Hide default body on any other, under `ids`.
    pub(crate) fn toggle_fpc(&mut self, player_id: u32, ids: fpc::HideIds) {
        let Some(hidden) = self.body_hidden(player_id, ids) else {
            return;
        };
        self.apply_fpc(
            player_id,
            if hidden {
                fpc::Preset::Unhide
            } else {
                fpc::Preset::Hide
            },
            ids,
        );
    }
}

/// The field set Copy and Swap stats move (the parity row's field set):
/// height, weight, `stats` but the star rating and playing attitude
/// (aesthetics: they change no play), `positions` and `skills`, and the
/// seven gameplay edit flags. Everything else — name, shirt name,
/// nationality, age, every motion, the free kick's with them, the edited-
/// player flag with the names it gates, the motion and base-copy flags,
/// every appearance field — stays `dest`'s.
fn copy_stat_fields(source: &PlayerEntry, dest: &mut PlayerEntry) {
    dest.basic.height = source.basic.height;
    dest.basic.weight = source.basic.weight;
    // Star and playing attitude sit inside `stats` but are the export's
    // presentation keys: the target keeps his own.
    let (star, playing_attitude) = (dest.stats.star, dest.stats.playing_attitude);
    dest.stats = source.stats.clone();
    dest.stats.star = star;
    dest.stats.playing_attitude = playing_attitude;
    dest.positions = source.positions.clone();
    dest.skills = source.skills.clone();
    dest.edit_flags.basic_settings = source.edit_flags.basic_settings;
    dest.edit_flags.registered_position = source.edit_flags.registered_position;
    dest.edit_flags.playable_positions = source.edit_flags.playable_positions;
    dest.edit_flags.abilities = source.edit_flags.abilities;
    dest.edit_flags.skills = source.edit_flags.skills;
    dest.edit_flags.playing_style = source.edit_flags.playing_style;
    dest.edit_flags.com_styles = source.edit_flags.com_styles;
}

/// `kind`'s preset for `player`, his own IDs kept, since a full body model
/// may use its own boots or gloves: a preset's boots or gloves ID is
/// written only where the record holds 0 or `ids`'s hide ID, so hiding
/// turns 0 into the hide ID and keeps 627, showing turns the hide ID into
/// 0 and keeps 627. The per-player and the team operations both apply
/// this.
pub(crate) fn preset_for(
    player: &PlayerEntry,
    kind: fpc::Preset,
    ids: fpc::HideIds,
) -> fpc::Appearance {
    let mut appearance = fpc::preset(kind, ids);
    appearance.boots_id = preset_id(player.appearance.boots_id, ids.boots(), appearance.boots_id);
    appearance.gloves_id = preset_id(
        player.appearance.gloves_id,
        ids.gloves(),
        appearance.gloves_id,
    );
    appearance
}

/// The value a preset ID slot takes on a record holding `own`: the
/// preset's where `own` is 0 or the hide preset's `hide_id`, `own`
/// otherwise (a model's own ID is kept).
fn preset_id(own: u32, hide_id: u16, preset: u32) -> u32 {
    if own == 0 || own == u32::from(hide_id) {
        preset
    } else {
        own
    }
}

#[cfg(test)]
mod tests {
    use pes_version::PesVersion;
    use studio_core::Recorder;

    use super::*;

    /// Writes `version`'s fixture save under the test's scratch folder and
    /// opens it as a `Session`.
    fn open(version: PesVersion, test: &str) -> Session {
        let dir = crate::test_support::scratch(test);
        let path = dir.join("EDIT00000000");
        std::fs::write(&path, pes_savefile::fixture_save(version)).unwrap();
        Session::open(&path, Recorder::default()).unwrap()
    }

    // A preset's ID lands only where the record holds 0 or the hide ID;
    // any other stays (a model's own ID).
    #[test]
    fn a_preset_keeps_a_models_own_ids() {
        let ids = fpc::HideIds::CONVENTION;
        let mut player = PlayerEntry::default();
        player.appearance.boots_id = 0;
        player.appearance.gloves_id = 0;
        let hide = preset_for(&player, fpc::Preset::Hide, ids);
        assert_eq!(hide.boots_id, 55);
        assert_eq!(hide.gloves_id, 11);

        player.appearance.boots_id = 627;
        player.appearance.gloves_id = 21;
        let hide = preset_for(&player, fpc::Preset::Hide, ids);
        assert_eq!(hide.boots_id, 627, "the model's own boots ID stays");
        assert_eq!(hide.gloves_id, 21, "the model's own gloves ID stays");
        let show = preset_for(&player, fpc::Preset::Unhide, ids);
        assert_eq!(show.boots_id, 627);
        assert_eq!(show.gloves_id, 21);

        player.appearance.boots_id = 55;
        player.appearance.gloves_id = 11;
        let show = preset_for(&player, fpc::Preset::Unhide, ids);
        assert_eq!(show.boots_id, 0, "the hide ID shows as 0");
        assert_eq!(show.gloves_id, 0);
        let hide = preset_for(&player, fpc::Preset::Hide, ids);
        assert_eq!(hide.boots_id, 55);
        assert_eq!(hide.gloves_id, 11);
    }

    // A stored ID past the other versions' 14 bits is still a model's own:
    // kept whole, as 627 is.
    #[test]
    fn a_preset_keeps_a_stored_id_past_u16() {
        let mut player = PlayerEntry::default();
        player.appearance.boots_id = 627;
        player.appearance.gloves_id = 70_000;
        let hide = preset_for(&player, fpc::Preset::Hide, fpc::HideIds::CONVENTION);
        let expected = fpc::Appearance {
            boots_id: 627,
            gloves_id: 70_000,
            ..fpc::preset(fpc::Preset::Hide, fpc::HideIds::CONVENTION)
        };
        assert_eq!(
            hide, expected,
            "the model's own IDs, the rest the hide preset's"
        );
    }

    // The bump's whole-number read and the 40 to 99 clamp, the parts a
    // view test cannot reach without the dialog: each ability's value
    // moves by `by`, a `None` one stays `None`, and the non-ability
    // fields stand.
    #[test]
    fn bump_stats_moves_every_ability_and_no_other_field() {
        let mut session = open(PesVersion::Pes21, "bump_stats");
        session
            .file
            .player_mut(70101)
            .unwrap()
            .stats
            .attacking_prowess = 60;
        let before = session.file().player(70101).unwrap().clone();
        assert_eq!(before.stats.attacking_prowess, 60, "premise");

        session.bump_stats(&[70101], -10);

        let bumped = session.file().player(70101).unwrap();
        assert_eq!(bumped.stats.attacking_prowess, 50, "-10 moves by -10");
        for (index, ability) in bumped.stats.abilities().iter().enumerate() {
            match (ability, before.stats.abilities()[index]) {
                (Some(now), Some(was)) => {
                    assert_eq!(*now, was.saturating_sub(10).max(40), "ability {index}")
                }
                (now, was) => assert_eq!(now, &was, "ability {index} stays absent"),
            }
        }
        assert_eq!(bumped.stats.form, before.stats.form);
        assert_eq!(
            bumped.stats.injury_resistance,
            before.stats.injury_resistance
        );
        assert_eq!(bumped.stats.weak_foot_usage, before.stats.weak_foot_usage);
        assert_eq!(bumped.edit_flags, before.edit_flags, "no edit flag set");
        assert!(session.undo(), "one sealed entry");
        assert_eq!(session.file().player(70101).unwrap(), &before);
    }

    // The quick actions' operation: `apply_tier` writes the tier's values
    // as the lib computes them, as one sealed undo entry.
    #[test]
    fn apply_tier_writes_the_tiers_values_as_one_undoable_edit() {
        let mut session = open(PesVersion::Pes21, "apply_tier");
        let before = session.file().player(70101).unwrap().clone();
        let rules = aatf::Rules::official();
        let expected = {
            let reading = rules
                .team_reading(aatf::TeamView::new(session.file(), 701).unwrap())
                .unwrap();
            let player = reading.team().player(0).unwrap();
            let mut entry = before.clone();
            rules
                .apply_tier(&reading, player, "gold", &mut entry)
                .unwrap();
            entry
        };
        assert_ne!(expected, before, "premise: Gold changes him");

        session.apply_tier(&rules, &[(701, 0)], "gold").unwrap();

        assert_eq!(session.file().player(70101).unwrap(), &expected);
        assert!(session.can_undo(), "one sealed entry");
        assert!(session.undo());
        assert_eq!(session.file().player(70101).unwrap(), &before);
    }

    // PES 2019 shows a name only with the edited-player flag set: a tier
    // with a colour sets it whether or not the name had that colour, one
    // without sets it when it takes another tier's colour off the name, and
    // leaves it as it was on a name it does not change.
    #[test]
    fn apply_tier_sets_the_edited_player_flag_with_a_colour_or_a_changed_name() {
        let rules = aatf::builtin("vtl12f").expect("a built-in ruleset");
        for (tier, coloured_before, flag_before, coloured_after, flag) in [
            ("gold", false, false, true, true),
            ("gold", true, false, true, true),
            ("regular", true, false, false, true),
            ("regular", false, false, false, false),
            ("regular", false, true, false, true),
        ] {
            let case = format!("{tier}_{coloured_before}_{flag_before}");
            let mut session = open(PesVersion::Pes19, &format!("apply_tier_flag_{case}"));
            let player = session.file.player_mut(70101).unwrap();
            let plain = player.name.clone();
            let name = |coloured: bool| {
                if coloured {
                    format!("\u{11}ccc9900ff{plain}")
                } else {
                    plain.clone()
                }
            };
            player.name = name(coloured_before);
            player.edit_flags.player = flag_before;
            let before = player.clone();

            session.apply_tier(&rules, &[(701, 0)], tier).unwrap();

            let after = session.file().player(70101).unwrap();
            assert_ne!(after, &before, "premise: {case} changes him");
            assert_eq!(after.name, name(coloured_after), "{case}: the name");
            assert_eq!(after.edit_flags.player, flag, "{case}: the flag");
        }
    }

    // A group Make reads each team once however many members share it:
    // two of team 701's players and one of team 702's are three members
    // and two readings, and each member's entry is the one `apply_tier`
    // gives him alone.
    #[test]
    fn apply_tier_reads_each_team_once_per_call() {
        let mut session = open(PesVersion::Pes21, "apply_tier_team_reads");
        let rules = aatf::Rules::official();
        let members = [(701u32, 0u8), (702, 0), (701, 1)];
        let mut expected = Vec::new();
        for &(team_id, slot) in &members {
            let player_id = session.slot_player(team_id, slot).unwrap();
            let before = session.file().player(player_id).unwrap().clone();
            let reading = rules
                .team_reading(aatf::TeamView::new(session.file(), team_id).unwrap())
                .unwrap();
            let player = reading.team().player(slot).unwrap();
            let mut entry = before.clone();
            rules
                .apply_tier(&reading, player, "gold", &mut entry)
                .unwrap();
            expected.push((player_id, entry));
        }

        let mut reads = 0usize;
        session
            .apply_tier_with(&rules, &members, "gold", |team| {
                reads += 1;
                Ok(rules.team_reading(team)?)
            })
            .unwrap();

        assert_eq!(reads, 2, "one reading per distinct team");
        for (player_id, entry) in expected {
            assert_eq!(session.file().player(player_id).unwrap(), &entry);
        }
    }

    // A team whose reading fails heads the error with the member it was met
    // on, that team's first in the call, and writes nobody. The call reads
    // team 701 first, so a head taken from the call's first member, or the
    // error passed up bare, fails.
    #[test]
    fn a_failed_team_reading_is_headed_by_that_teams_first_member() {
        let mut session = open(PesVersion::Pes21, "apply_tier_reading_fails");
        let members = [(701u32, 0u8), (702, 0), (702, 1)];
        for &(team_id, slot) in &members {
            let id = session.slot_player(team_id, slot).unwrap();
            session.file.player_mut(id).unwrap().name = format!("MEMBER {id}");
        }
        let rules = aatf::Rules::official();
        let first = session.slot_player(701, 0).unwrap();
        let before = session.file().player(first).unwrap().clone();
        let gold = {
            let reading = rules
                .team_reading(aatf::TeamView::new(session.file(), 701).unwrap())
                .unwrap();
            let mut entry = before.clone();
            rules
                .apply_tier(
                    &reading,
                    reading.team().player(0).unwrap(),
                    "gold",
                    &mut entry,
                )
                .unwrap();
            entry
        };
        assert_ne!(gold, before, "premise: Gold would change 701's member");

        let mut reads = 0usize;
        let error = session
            .apply_tier_with(&rules, &members, "gold", |team| {
                reads += 1;
                if reads == 2 {
                    return Err(anyhow!("a staged reading failure"));
                }
                Ok(rules.team_reading(team)?)
            })
            .unwrap_err();

        let met = session.slot_player(702, 0).unwrap();
        let team = display_name(&session.file().team(702).unwrap().name);
        assert_eq!(
            format!("{error:#}"),
            format!("MEMBER {met} ({team}): a staged reading failure")
        );
        assert_eq!(
            session.file().player(first).unwrap(),
            &before,
            "nobody is written"
        );
        assert!(!session.can_undo(), "no undo entry");
    }

    // The error for an empty place numbers it as the player list does.
    #[test]
    fn apply_tier_on_an_empty_place_names_it_as_the_list_does() {
        let mut session = open(PesVersion::Pes21, "apply_tier_empty");
        session.file.team_mut(701).unwrap().roster[3].player_id = 0;
        let rules = aatf::Rules::official();
        let error = session.apply_tier(&rules, &[(701, 3)], "gold").unwrap_err();
        assert_eq!(error.to_string(), "place 04 of team 701's roster is empty");
    }

    // Copy and Swap stats move the stats but the presentation fields: the
    // target's star rating and playing attitude stay his own in both.
    #[test]
    fn copy_and_swap_stats_keep_the_targets_star_and_playing_attitude() {
        let mut session = open(PesVersion::Pes21, "copy_presentation");
        let (a, b) = (70101, 70102);
        session.file.player_mut(a).unwrap().stats.star = Some(3);
        session.file.player_mut(a).unwrap().stats.playing_attitude = Some(1);
        session.file.player_mut(a).unwrap().stats.speed = 50;
        session.file.player_mut(b).unwrap().stats.star = Some(7);
        session.file.player_mut(b).unwrap().stats.playing_attitude = Some(3);
        session.file.player_mut(b).unwrap().stats.speed = 60;
        assert_ne!(
            session.file().player(a).unwrap().stats.star,
            session.file().player(b).unwrap().stats.star,
            "premise: the two stars differ"
        );

        session.copy_stats(b, a);
        let dest = session.file().player(b).unwrap();
        assert_eq!(dest.stats.speed, 50, "the stats moved");
        assert_eq!(dest.stats.star, Some(7), "the target's star stays");
        assert_eq!(dest.stats.playing_attitude, Some(3));

        session.file.player_mut(a).unwrap().stats.speed = 70;
        session.file.player_mut(b).unwrap().stats.speed = 80;
        session.swap_stats(a, b);
        let first = session.file().player(a).unwrap();
        let second = session.file().player(b).unwrap();
        assert_eq!(first.stats.speed, 80, "the first took the second's speed");
        assert_eq!(second.stats.speed, 70, "the second took the first's");
        assert_eq!(first.stats.star, Some(3));
        assert_eq!(first.stats.playing_attitude, Some(1));
        assert_eq!(second.stats.star, Some(7));
        assert_eq!(second.stats.playing_attitude, Some(3));
    }

    // The edited-player flag gates the kept name, so Copy and Swap stats
    // leave it the target's: a source's clear flag cannot hide it.
    #[test]
    fn copy_and_swap_stats_leave_the_targets_edited_player_flag() {
        let mut session = open(PesVersion::Pes21, "copy_player_flag");
        let (a, b) = (70101, 70102);
        session.file.player_mut(a).unwrap().edit_flags.player = false;
        session.file.player_mut(a).unwrap().stats.speed = 50;
        session.file.player_mut(b).unwrap().edit_flags.player = true;
        session.file.player_mut(b).unwrap().stats.speed = 60;

        session.copy_stats(b, a);
        let dest = session.file().player(b).unwrap();
        assert_eq!(dest.stats.speed, 50, "the stats moved");
        assert!(dest.edit_flags.player, "the target's flag stays set");

        session.file.player_mut(a).unwrap().stats.speed = 70;
        session.file.player_mut(b).unwrap().stats.speed = 80;
        session.swap_stats(a, b);
        let (first, second) = (
            session.file().player(a).unwrap(),
            session.file().player(b).unwrap(),
        );
        assert_eq!(first.stats.speed, 80, "the first took the second's speed");
        assert_eq!(second.stats.speed, 70, "the second took the first's");
        assert!(!first.edit_flags.player, "the first keeps his clear flag");
        assert!(second.edit_flags.player, "the second keeps his set flag");
    }

    // Set all stats leaves a `None` ability alone on a version that lacks
    // it (PES 16's tight possession and aggression).
    #[test]
    fn set_all_stats_leaves_absent_abilities_absent() {
        let mut session = open(PesVersion::Pes16, "set_all_absent");
        let before = session.file().player(70101).unwrap().clone();
        assert_eq!(
            before.stats.tight_possession, None,
            "premise: PES 16 lacks it"
        );

        session.set_all_stats(&[70101], 75);

        let player = session.file().player(70101).unwrap();
        for (index, ability) in player.stats.abilities().iter().enumerate() {
            if let Some(ability) = ability {
                assert_eq!(*ability, 75, "ability {index}");
            }
        }
        assert_eq!(player.stats.tight_possession, None);
        assert_eq!(player.stats.aggression, None);
        assert_eq!(player.stats.form, before.stats.form);
        assert_eq!(player.edit_flags, before.edit_flags);
    }
}
