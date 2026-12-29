//! The Tactics editor's copy and swap menu operations. A preset copy or
//! swap moves the whole `TacticsPreset`, man marking included, since the
//! game's own copy preset is how a match's man marking gets into a team. A
//! formation copy or swap moves the whole `Formation` within the shown
//! preset. The starting eleven is never touched. Each is one sealed undo entry: a
//! clone of the team, edited and passed to `edit_entries`, as `team_ops`
//! does for players. A paste, the import panel and a team's row put back go
//! through `keep_unread_targets` too. egui-free, so the operations are
//! testable without a frame.

use pes_savefile::model::TeamEntry;
use pes_savefile::model::tactics::{AdvancedInstruction, TacticsPreset};
use pes_version::PesVersion;
use team_widgets::tactics::has_target;

use crate::session::Session;

/// Gives each instruction of `team` that has no target the target byte
/// that `opened`, the team as the file held it when opened or last saved,
/// has there, matched by preset, side and index, where that one had none
/// either. The game reads nothing from the byte then and leaves 0 or 255
/// there, so the byte of another preset, team or file, brought by a copy,
/// a swap, a paste or an import, or left behind by an instruction put back
/// alone, would be a change no row can show.
pub(crate) fn keep_unread_targets(version: PesVersion, opened: &TeamEntry, team: &mut TeamEntry) {
    let opened = opened.tactics.presets.iter().flat_map(instructions);
    let held = team.tactics.presets.iter_mut().flat_map(instructions_mut);
    for (entry, opened) in held.zip(opened) {
        if !has_target(version, entry.instruction) && !has_target(version, opened.instruction) {
            entry.player = opened.player;
        }
    }
}

impl Session {
    /// Writes `team`, whose presets were edited, as one sealed undo entry,
    /// the bytes no instruction reads left as the file has them
    /// (`keep_unread_targets`).
    pub(super) fn edit_presets(&mut self, mut team: TeamEntry) {
        let opened = self
            .baseline_team(team.id)
            .expect("the session kept a baseline of every team");
        keep_unread_targets(self.version(), opened, &mut team);
        self.edit_entries(Vec::new(), vec![team]);
    }

    /// Copies preset `from` onto `to` of `team_id`'s tactics (the editor's
    /// "Copy preset N to M" menu).
    pub(crate) fn copy_preset(&mut self, team_id: u32, from: usize, to: usize) {
        let Some(mut team) = self.file.team(team_id).cloned() else {
            return;
        };
        team.tactics.presets[to] = team.tactics.presets[from].clone();
        self.edit_presets(team);
    }

    /// Swaps presets `a` and `b` of `team_id`'s tactics (the editor's
    /// "Swap presets N and M" menu).
    pub(crate) fn swap_presets(&mut self, team_id: u32, a: usize, b: usize) {
        let Some(mut team) = self.file.team(team_id).cloned() else {
            return;
        };
        team.tactics.presets.swap(a, b);
        self.edit_presets(team);
    }

    /// Copies formation `from` onto `to` inside `team_id`'s preset
    /// `preset` (the editor's "Copy <formation> to <formation>" menu).
    pub(crate) fn copy_formation(&mut self, team_id: u32, preset: usize, from: usize, to: usize) {
        let Some(mut team) = self.file.team(team_id).cloned() else {
            return;
        };
        team.tactics.presets[preset].formations[to] =
            team.tactics.presets[preset].formations[from].clone();
        self.edit_entries(Vec::new(), vec![team]);
    }

    /// Swaps formations `a` and `b` inside `team_id`'s preset `preset`
    /// (the editor's "Swap <formation> and <formation>" menu).
    pub(crate) fn swap_formations(&mut self, team_id: u32, preset: usize, a: usize, b: usize) {
        let Some(mut team) = self.file.team(team_id).cloned() else {
            return;
        };
        team.tactics.presets[preset].formations.swap(a, b);
        self.edit_entries(Vec::new(), vec![team]);
    }
}

/// `preset`'s advanced instructions, the attack's then the defence's; none
/// on a version without them.
fn instructions(preset: &TacticsPreset) -> impl Iterator<Item = &AdvancedInstruction> {
    [&preset.attack_instructions, &preset.defence_instructions]
        .into_iter()
        .flatten()
        .flatten()
}

/// `instructions`, to edit, in the same order.
fn instructions_mut(preset: &mut TacticsPreset) -> impl Iterator<Item = &mut AdvancedInstruction> {
    [
        &mut preset.attack_instructions,
        &mut preset.defence_instructions,
    ]
    .into_iter()
    .flatten()
    .flatten()
}

#[cfg(test)]
mod tests {
    use pes_savefile::EditFile;
    use pes_savefile::model::instruction::Instruction;
    use pes_savefile::model::tactics::AdvancedInstruction;
    use pes_savefile::ops::compare::TeamDiff;
    use pes_savefile::schema::fields::{InstructionPart, TacticsField};
    use pes_savefile::schema::instruction;
    use pes_version::PesVersion;
    use studio_core::Recorder;

    use crate::session::PutBack;
    use crate::test_support;

    use super::*;

    /// Writes `version`'s fixture save under the test's scratch folder and
    /// opens it as a `Session`.
    fn open(version: PesVersion, test: &str) -> Session {
        let dir = test_support::scratch(test);
        let path = dir.join("EDIT00000000");
        std::fs::write(&path, pes_savefile::fixture_save(version)).unwrap();
        Session::open(&path, Recorder::default()).unwrap()
    }

    // A preset copy moves the whole preset, man marking included (the game's
    // own copy preset is how a match's man marking gets into a team); the
    // starting eleven is the team's and stays.
    #[test]
    fn a_preset_copy_moves_the_whole_preset_man_marking_included() {
        let mut session = open(PesVersion::Pes21, "tac_copy_preset");
        // Non-255 man-marking bytes on the source, so the copy is not the
        // fixture's default.
        session.file.team_mut(701).unwrap().tactics.presets[0].man_marking = [3; 11];
        let starting_before = session.file().team(701).unwrap().tactics.starting_eleven;
        let source = session.file().team(701).unwrap().tactics.presets[0].clone();
        assert!(
            source.man_marking.iter().all(|&slot| slot == 3),
            "premise: the source carries man marking"
        );
        assert_ne!(
            session.file().team(701).unwrap().tactics.presets[1],
            source,
            "premise: preset 2 differs before the copy"
        );

        session.copy_preset(701, 0, 1);

        let team = session.file().team(701).unwrap();
        assert_eq!(
            team.tactics.presets[1], source,
            "preset 2 equals preset 1 as it was"
        );
        assert_eq!(
            team.tactics.presets[0], source,
            "preset 1 is the copy's source"
        );
        assert_eq!(
            team.tactics.presets[1].man_marking, [3; 11],
            "man marking rides along"
        );
        assert_eq!(
            team.tactics.starting_eleven, starting_before,
            "the starting eleven is untouched"
        );
        assert_ne!(team.tactics.presets[2], source, "preset 3 is untouched");

        // One undo entry for the whole operation.
        assert!(session.undo());
        assert!(!session.can_undo(), "the copy was one entry");
        assert_ne!(
            session.file().team(701).unwrap().tactics.presets[1],
            source,
            "the undo restores preset 2"
        );
    }

    /// A PES 21 session on team 701, its presets 1 and 2 alike but for
    /// their instructions: `source` and `target`, each `[[attack 1, attack
    /// 2], [defence 1, defence 2]]` as an instruction and its target byte.
    fn open_with_instructions(
        test: &str,
        source: [[(Instruction, u8); 2]; 2],
        target: [[(Instruction, u8); 2]; 2],
    ) -> Session {
        let path = test_support::scratch(test).join("EDIT00000000");
        let mut file = EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21))
            .expect("the fixture reads");
        let tactics = &mut file.team_mut(701).expect("team 701").tactics;
        tactics.presets[1] = tactics.presets[0].clone();
        for (preset, [attack, defence]) in [(0, source), (1, target)] {
            let preset = &mut tactics.presets[preset];
            preset.attack_instructions = Some(attack.map(entry));
            preset.defence_instructions = Some(defence.map(entry));
        }
        file.save(&path).expect("the save writes");
        Session::open(&path, Recorder::default()).expect("the save opens")
    }

    /// An instruction and its target byte as PES 21 stores them.
    fn entry((inst, player): (Instruction, u8)) -> AdvancedInstruction {
        AdvancedInstruction {
            instruction: instruction::encode(PesVersion::Pes21, inst).expect("PES 21 stores it"),
            player,
        }
    }

    /// Preset 2's first Defence instruction.
    fn defence_1(session: &mut Session) -> &mut AdvancedInstruction {
        let preset = &mut session.file.team_mut(701).unwrap().tactics.presets[1];
        &mut preset.defence_instructions.as_mut().unwrap()[0]
    }

    // Two instructions that have no target can hold different bytes there,
    // which the game does not read and no row can show. A copy and a swap
    // both leave each entry the byte the file has there, matched by preset,
    // side and index, so nothing is left unsaved.
    #[test]
    fn a_target_byte_that_the_game_does_not_read_is_no_change() {
        let off = |player| (Instruction::Off, player);
        let source = [[off(0), off(255)], [off(255), off(0)]];
        let target = [[off(255), off(0)], [off(0), off(255)]];
        type Bring = fn(&mut Session, u32, usize, usize);
        for (way, bring) in [
            ("copy", Session::copy_preset as Bring),
            ("swap", Session::swap_presets),
        ] {
            let test = format!("tac_no_target_{way}");
            let mut session = open_with_instructions(&test, source, target);
            bring(&mut session, 701, 0, 1);
            assert!(!session.is_dirty(), "the {way} changed nothing");
            assert!(session.unsaved_changes().unwrap().teams.is_empty());
        }
    }

    // An instruction with a target brings it, and one without over one that
    // had it is a change of both. Between two that have none, the
    // instruction alone changes. One picked and copied over again leaves
    // the byte as opened, whether that was 255 or 0, and whatever byte the
    // picked one held.
    #[test]
    fn a_copy_lists_a_target_only_where_an_instruction_has_one() {
        use Instruction::{CounterTarget, Gegenpress, Off, TightMarking};
        for (test, copied, opened, picked, expected, listed) in [
            ("tac_brings", (CounterTarget, 5), (Off, 0), None, 5, 2),
            ("tac_opponent", (TightMarking, 5), (Off, 0), None, 5, 2),
            ("tac_clears", (Off, 0), (CounterTarget, 5), None, 0, 2),
            ("tac_neither", (Gegenpress, 255), (Off, 0), None, 0, 1),
            (
                "tac_as_opened",
                (Off, 0),
                (Off, 255),
                Some((CounterTarget, 5)),
                255,
                0,
            ),
            (
                "tac_as_opened_0",
                (Off, 255),
                (Off, 0),
                Some((CounterTarget, 5)),
                0,
                0,
            ),
            (
                "tac_as_opened_not_picked",
                (Off, 255),
                (Off, 0),
                Some((Gegenpress, 255)),
                0,
                0,
            ),
        ] {
            let rest = (Off, 0);
            let mut session = open_with_instructions(
                test,
                [[rest; 2], [copied, rest]],
                [[rest; 2], [opened, rest]],
            );
            if let Some(picked) = picked {
                *defence_1(&mut session) = entry(picked);
            }
            session.copy_preset(701, 0, 1);
            assert_eq!(
                *defence_1(&mut session),
                entry((copied.0, expected)),
                "{test}"
            );
            let rows: usize = session
                .unsaved_changes()
                .unwrap()
                .teams
                .iter()
                .map(|(_, diffs)| diffs.len())
                .sum();
            assert_eq!(rows, listed, "{test}: the rows listed");
        }
    }

    // A target picked with its instruction is two rows of the unsaved
    // changes. The instruction's row put back alone gives back the byte as
    // opened too, so no row is left that reads the same on both sides.
    #[test]
    fn an_instructions_row_put_back_alone_takes_the_target_byte_with_it() {
        for (test, opened) in [("tac_put_back_0", 0), ("tac_put_back_255", 255)] {
            let rest = (Instruction::Off, 0);
            let off = (Instruction::Off, opened);
            let picked = (Instruction::CounterTarget, 5);
            let mut session =
                open_with_instructions(test, [[rest; 2]; 2], [[rest; 2], [off, rest]]);
            let mut team = session.file().team(701).unwrap().clone();
            team.tactics.presets[1]
                .defence_instructions
                .as_mut()
                .unwrap()[0] = entry(picked);
            session.edit_team(1, team);
            let mut teams = session.unsaved_changes().unwrap().teams;
            let (_, mut diffs) = teams.pop().expect("premise: the team differs");
            assert_eq!(diffs.len(), 2, "premise: the instruction and its target");
            diffs.retain(|diff| {
                matches!(
                    diff,
                    TeamDiff::Tactics {
                        field: TacticsField::Instruction {
                            part: InstructionPart::Instruction,
                            ..
                        },
                        ..
                    }
                )
            });
            assert_eq!(diffs.len(), 1, "premise: the instruction's row");

            session.put_back(&PutBack::Team { id: 701, diffs }).unwrap();
            assert_eq!(*defence_1(&mut session), entry(off), "{test}");
            assert!(!session.is_dirty(), "{test}: no row is left");

            assert!(session.undo());
            assert_eq!(
                *defence_1(&mut session),
                entry(picked),
                "{test}: one Undo brings both back"
            );
        }
    }

    // A preset swap trades the whole presets.
    #[test]
    fn a_preset_swap_trades_the_whole_presets() {
        let mut session = open(PesVersion::Pes21, "tac_swap_preset");
        // Distinct sliders per preset (the fixture's three are the same
        // placeholder), so a swap is a real change, not a no-op.
        for (preset, value) in [(0, 7), (1, 5), (2, 1)] {
            session.file.team_mut(701).unwrap().tactics.presets[preset]
                .sliders
                .support_range = value;
        }
        let [one, two, three] = session.file().team(701).unwrap().tactics.presets.clone();
        assert_ne!(one, three, "premise: the two presets differ");

        session.swap_presets(701, 0, 2);

        let presets = &session.file().team(701).unwrap().tactics.presets;
        assert_eq!(presets[0], three, "preset 3 took preset 1's place");
        assert_eq!(presets[2], one, "preset 1 took preset 3's");
        assert_eq!(presets[1], two, "preset 2 is untouched");

        assert!(session.undo());
        assert!(!session.can_undo(), "the swap was one entry");
        assert_eq!(
            session.file().team(701).unwrap().tactics.presets[0],
            one,
            "the undo restores preset 1"
        );
    }

    // A swap or copy of a preset or formation onto itself writes nothing (no
    // undo entry, no unsaved flag): `edit_entries` skips an unchanged team.
    #[test]
    fn a_self_swap_or_copy_writes_nothing() {
        let mut session = open(PesVersion::Pes21, "tac_swap_noop");
        session.swap_presets(701, 1, 1);
        session.swap_formations(701, 0, 2, 2);
        session.copy_preset(701, 0, 0);
        session.copy_formation(701, 0, 1, 1);
        // A copy whose contents are already equal pushes nothing either
        // (the fixture's three presets are the same placeholder).
        session.copy_preset(701, 0, 1);
        assert!(!session.can_undo(), "nothing pushed");
        assert!(!session.is_dirty(), "and nothing marked");
    }

    // A formation copy or swap moves the whole `Formation` inside the
    // shown preset: the other presets and the starting eleven stay.
    #[test]
    fn a_formation_swap_moves_one_preset_formations_only() {
        let mut session = open(PesVersion::Pes21, "tac_swap_formation");
        // Distinct coordinates per formation (the fixture's three are the
        // same placeholder), so the swap and copy are real changes.
        {
            let tactics = &mut session.file.team_mut(701).unwrap().tactics;
            for (formation, x) in [(0, 10), (1, 20), (2, 30)] {
                for (preset, y) in [(0, 40), (1, 42), (2, 44)] {
                    tactics.presets[preset].formations[formation].players[0].x = x;
                    tactics.presets[preset].formations[formation].players[0].y = y;
                }
            }
        }
        let presets_before = session.file().team(701).unwrap().tactics.presets.clone();
        let starting_before = session.file().team(701).unwrap().tactics.starting_eleven;
        let [kick_off, in_possession, out_of_possession] = presets_before[1].formations.clone();
        assert_ne!(kick_off, in_possession, "premise: the formations differ");

        session.swap_formations(701, 1, 0, 1);

        let team = session.file().team(701).unwrap();
        let formations = &team.tactics.presets[1].formations;
        assert_eq!(
            formations[0], in_possession,
            "in-possession took kick-off's place"
        );
        assert_eq!(formations[1], kick_off, "kick-off took in-possession's");
        assert_eq!(formations[2], out_of_possession, "out-of-possession stays");
        assert_eq!(
            team.tactics.presets[0], presets_before[0],
            "preset 1 untouched"
        );
        assert_eq!(
            team.tactics.presets[2], presets_before[2],
            "preset 3 untouched"
        );
        assert_eq!(
            team.tactics.starting_eleven, starting_before,
            "the starting eleven is untouched"
        );

        assert!(session.undo());
        assert!(!session.can_undo(), "the swap was one entry");

        // The copy half: formation 2 onto formation 0 of preset 0.
        let source = session.file().team(701).unwrap().tactics.presets[0].formations[2].clone();
        session.copy_formation(701, 0, 2, 0);
        let formations = &session.file().team(701).unwrap().tactics.presets[0].formations;
        assert_eq!(
            formations[0], source,
            "formation 1 took formation 3's contents"
        );
        assert_eq!(
            formations[1], presets_before[0].formations[1],
            "formation 2 stays"
        );
        assert!(session.undo());
        assert!(!session.can_undo(), "the copy was one entry");
    }
}
