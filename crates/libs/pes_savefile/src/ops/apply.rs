//! Applying a comparator row to a player or team entry: the replayed side
//! of the rows `ops::compare` produces, and, reversed, the old value put
//! back; `apply_*` writes a row only when the entry holds its old value,
//! `overwrite_*` whatever it holds.

use crate::codec::CodecError;
use crate::model::player::PlayerEntry;
use crate::model::team::TeamEntry;
use crate::ops::compare::{PlayerDiff, TeamDiff};
use crate::ops::fingerprint::face_hash;
use crate::schema::fields::PlayerText;

/// A comparator row could not be applied to the entry.
#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    /// The entry does not hold the row's old value: the model changed
    /// unrecorded, or the row belongs to another entry.
    #[error("holds {holds}")]
    Stale {
        /// What the entry holds, spelled as the journal's line spells the
        /// value (the number, the text, the run's fingerprint).
        holds: String,
    },
    /// The row's field could not be read or written on the entry.
    #[error(transparent)]
    Codec(#[from] CodecError),
}

/// Applies `row` to `entry`: the row's old value must be what the entry
/// holds (`Stale` naming what it holds, the entry untouched, otherwise),
/// then the entry takes the row's new one.
pub fn apply_player(entry: &mut PlayerEntry, row: &PlayerDiff) -> Result<(), ApplyError> {
    player_row(entry, row, true)
}

/// `apply_player` without the old-value check: the row's new value is set
/// whatever the entry holds — the write of a save the game rewrote under
/// the editor, where the entry's held value need not be the row's old.
pub fn overwrite_player(entry: &mut PlayerEntry, row: &PlayerDiff) -> Result<(), ApplyError> {
    player_row(entry, row, false)
}

/// `apply_player`'s and `overwrite_player`'s one body: `check_old` is the
/// row's old-value check or its absence.
fn player_row(
    entry: &mut PlayerEntry,
    row: &PlayerDiff,
    check_old: bool,
) -> Result<(), ApplyError> {
    match row {
        PlayerDiff::Field { field, old, new } => {
            if check_old {
                let held = entry.get(*field)?;
                if held != *old {
                    return Err(ApplyError::Stale {
                        holds: held.to_string(),
                    });
                }
            }
            entry.set(*field, *new)?;
        }
        PlayerDiff::Text { text, old, new } => {
            let held = match text {
                PlayerText::Name => &mut entry.name,
                PlayerText::ShirtName => &mut entry.shirt_name,
            };
            if check_old && *held != *old {
                return Err(ApplyError::Stale {
                    holds: held.clone(),
                });
            }
            *held = new.clone();
        }
        PlayerDiff::Face { field, old, new } => {
            if check_old {
                let held = entry.appearance.ingame_face.get(*field)?;
                if held != *old {
                    return Err(ApplyError::Stale {
                        holds: held.to_string(),
                    });
                }
            }
            entry.appearance.ingame_face.set(*field, *new)?;
        }
        PlayerDiff::FaceRun {
            old_bits, new_bits, ..
        } => {
            if check_old {
                let face = &entry.appearance.ingame_face;
                if face.unused() != *old_bits {
                    return Err(ApplyError::Stale {
                        holds: face_hash(face).to_string(),
                    });
                }
            }
            entry.appearance.ingame_face.set_unused(new_bits)?;
        }
    }
    Ok(())
}

/// `apply_player`'s twin for a team row: the row's old value must be what
/// the team holds (`Stale` naming what it holds, the team untouched,
/// otherwise), then the team takes the row's new one.
pub fn apply_team(entry: &mut TeamEntry, row: &TeamDiff) -> Result<(), ApplyError> {
    team_row(entry, row, true)
}

/// `apply_team` without the old-value check, as `overwrite_player` is
/// `apply_player`'s.
pub fn overwrite_team(entry: &mut TeamEntry, row: &TeamDiff) -> Result<(), ApplyError> {
    team_row(entry, row, false)
}

/// `apply_team`'s and `overwrite_team`'s one body: `check_old` is the
/// row's old-value check or its absence.
fn team_row(entry: &mut TeamEntry, row: &TeamDiff, check_old: bool) -> Result<(), ApplyError> {
    let stale = |held: u32| ApplyError::Stale {
        holds: held.to_string(),
    };
    match row {
        TeamDiff::Field { field, old, new } => {
            if check_old {
                let held = entry.get(*field)?;
                if held != *old {
                    return Err(stale(held));
                }
            }
            entry.set(*field, *new)?;
        }
        TeamDiff::Text { text, old, new } => {
            let held = entry.text_mut(*text)?;
            if check_old && *held != *old {
                return Err(ApplyError::Stale {
                    holds: held.clone(),
                });
            }
            *held = new.clone();
        }
        TeamDiff::Roster { field, old, new } => {
            if check_old {
                let held = entry.roster_get(*field)?;
                if held != *old {
                    return Err(stale(held));
                }
            }
            entry.roster_set(*field, *new)?;
        }
        TeamDiff::Tactics { field, old, new } => {
            if check_old {
                let held = entry.tactics_get(*field)?;
                if held != *old {
                    return Err(stale(held));
                }
            }
            entry.tactics_set(*field, *new)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use pes_version::PesVersion;

    use super::*;
    use crate::codec::{runs, tactics_runs};
    use crate::model::ingame_face::{IngameFace, in_layout};
    use crate::ops::compare::{compare_players, compare_teams};
    use crate::schema::fields::TeamText;
    use crate::schema::ingame_face::IngameFaceField;
    use crate::schema::schema_for;
    use crate::test_support::{FIXTURES, find_player, open, payload};

    /// The player's entry of the PES 21 fixture and `f`'s edit of it, with
    /// `f`'s single `compare_players` row.
    fn row_of(f: impl Fn(&mut PlayerEntry)) -> (PlayerEntry, PlayerEntry, PlayerDiff) {
        let a = find_player(
            &payload(PesVersion::Pes21),
            schema_for(PesVersion::Pes21),
            70101,
        );
        let mut b = a.clone();
        f(&mut b);
        let rows = crate::ops::compare::compare_players(&a, &b, schema_for(PesVersion::Pes21))
            .expect("compares");
        assert_eq!(rows.len(), 1, "one edit, one row: {rows:?}");
        (a, b, rows.into_iter().next().expect("one row"))
    }

    /// `a` with `row` applied equals `b`, and `b` with the reversed row
    /// equals `a`.
    fn applies(a: &PlayerEntry, row: &PlayerDiff, b: &PlayerEntry) {
        let mut applied = a.clone();
        apply_player(&mut applied, row).expect("the row applies");
        assert!(
            crate::ops::compare::compare_players(&applied, b, schema_for(PesVersion::Pes21))
                .expect("compares")
                .is_empty(),
            "the applied entry equals the after entry"
        );
        let mut back = b.clone();
        apply_player(&mut back, &row.reversed()).expect("the reversed row applies");
        assert_eq!(&back, a, "the reversed row puts the old value back");
    }

    /// Flips a bit of `face` that no field of its layout covers: the first
    /// that `unused` leaves set in an all-set run.
    fn flip_unnamed_bit(face: &mut IngameFace) {
        let mut run = face.bytes().to_vec();
        let unnamed = IngameFace::from_bytes(vec![0xff; run.len()]).unused();
        let (byte, mask) = unnamed
            .iter()
            .enumerate()
            .find(|(_, mask)| **mask != 0)
            .expect("the layout leaves a bit uncovered");
        run[byte] ^= 1 << mask.trailing_zeros();
        *face = IngameFace::from_bytes(run);
    }

    // One edit can change a player's fields, his names, his face and the
    // face's unnamed bits together. The rows of that one comparison apply one
    // after the other, and reversed they put every value back.
    #[test]
    fn all_the_rows_of_one_player_apply_together_both_ways_on_every_version() {
        for version in FIXTURES {
            let schema = schema_for(version);
            let a = open(version).0.players()[0].clone();
            let mut b = a.clone();
            let appearance = schema.appearance.iter().map(|(_, record)| *record);
            for record in std::iter::once(schema.player).chain(appearance) {
                for (field, _, _) in runs(record) {
                    let flipped = a.get(field).expect("stored") ^ 1;
                    b.set(field, flipped).expect("fits");
                    assert_eq!(b.get(field).expect("stored"), flipped, "{version:?}");
                }
            }
            b.name.push('Z');
            b.shirt_name.push('Z');
            let face = &mut b.appearance.ingame_face;
            let layout = face.layout();
            for field in IngameFaceField::ALL {
                if in_layout(field.layout(), layout) {
                    let flipped = face.get(field).expect("covered") ^ 1;
                    face.set(field, flipped).expect("fits");
                }
            }
            flip_unnamed_bit(face);

            let rows = compare_players(&a, &b, schema).expect("compares");
            let mut entry = a.clone();
            for row in &rows {
                apply_player(&mut entry, row)
                    .unwrap_or_else(|error| panic!("{version:?} {row:?}: {error}"));
            }
            assert_eq!(entry, b, "{version:?}: every row applied");
            for row in &rows {
                apply_player(&mut entry, &row.reversed())
                    .unwrap_or_else(|error| panic!("{version:?} {row:?} reversed: {error}"));
            }
            assert_eq!(entry, a, "{version:?}: every row reversed");
        }
    }

    // The same for a team: its record, its texts, its roster and its tactics.
    #[test]
    fn all_the_rows_of_one_team_apply_together_both_ways_on_every_version() {
        for version in FIXTURES {
            let schema = schema_for(version);
            let a = open(version).0.teams()[0].clone();
            let mut b = a.clone();
            for (field, _, _) in runs(schema.team) {
                let flipped = a.get(field).expect("stored") ^ 1;
                b.set(field, flipped).expect("fits");
                assert_eq!(b.get(field).expect("stored"), flipped, "{version:?}");
            }
            for spec in schema.team.texts {
                b.text_mut(spec.text).expect("stored").push('Z');
            }
            for (field, _, _) in runs(schema.roster) {
                let flipped = a.roster_get(field).expect("stored") ^ 1;
                b.roster_set(field, flipped).expect("fits");
                assert_eq!(b.roster_get(field).expect("stored"), flipped, "{version:?}");
            }
            for (field, _, _) in tactics_runs(schema.tactic) {
                let flipped = a.tactics_get(field).expect("stored") ^ 1;
                b.tactics_set(field, flipped).expect("fits");
                assert_eq!(
                    b.tactics_get(field).expect("stored"),
                    flipped,
                    "{version:?}"
                );
            }
            // The two are one team, as in every comparison.
            b.id = a.id;

            let rows = compare_teams(&a, &b, schema).expect("compares");
            let mut entry = a.clone();
            for row in &rows {
                apply_team(&mut entry, row)
                    .unwrap_or_else(|error| panic!("{version:?} {row:?}: {error}"));
            }
            assert_eq!(entry, b, "{version:?}: every row applied");
            for row in &rows {
                apply_team(&mut entry, &row.reversed())
                    .unwrap_or_else(|error| panic!("{version:?} {row:?} reversed: {error}"));
            }
            assert_eq!(entry, a, "{version:?}: every row reversed");
        }
    }

    /// Team 701 of the PES 21 fixture and `f`'s edit of it, with `f`'s
    /// single `compare_teams` row.
    fn team_row_of(f: fn(&mut TeamEntry)) -> (TeamEntry, TeamEntry, TeamDiff) {
        let a = crate::test_support::open(PesVersion::Pes21)
            .0
            .team(701)
            .expect("the fixture holds team 701")
            .clone();
        let mut b = a.clone();
        f(&mut b);
        let rows = crate::ops::compare::compare_teams(&a, &b, schema_for(PesVersion::Pes21))
            .expect("compares");
        assert_eq!(rows.len(), 1, "one edit, one row: {rows:?}");
        (a, b, rows.into_iter().next().expect("one row"))
    }

    // Each kind of team row applies, its reversed row puts the old value
    // back, and a row whose old value the team does not hold is refused
    // with the team untouched.
    #[test]
    fn a_team_row_applies_both_ways_and_a_stale_one_is_refused() {
        // The kind of row, as the cases below name it; the texts are
        // told apart by which `TeamText` the row carries.
        fn kind_of(row: &TeamDiff) -> &'static str {
            match row {
                TeamDiff::Field { .. } => "field",
                TeamDiff::Text {
                    text: TeamText::Name,
                    ..
                } => "text:name",
                TeamDiff::Text {
                    text: TeamText::ShortName,
                    ..
                } => "text:short_name",
                TeamDiff::Text {
                    text: TeamText::Banner(_),
                    ..
                } => "text:banner",
                TeamDiff::Roster { .. } => "roster",
                TeamDiff::Tactics { .. } => "tactics",
            }
        }
        let cases = [
            (
                "field",
                (|team: &mut TeamEntry| team.manager_id = team.manager_id.map(|id| id + 1))
                    as fn(&mut TeamEntry),
            ),
            ("text:name", |team| team.name.push('Z')),
            ("text:short_name", |team| team.short_name.push('Z')),
            ("text:banner", |team| team.banners[2].text.push('Z')),
            ("roster", |team| team.roster[0].number += 1),
            ("tactics", |team| {
                team.tactics.presets[0].sliders.support_range ^= 1;
            }),
        ];
        for (kind, edit) in cases {
            let (a, b, row) = team_row_of(edit);
            assert_eq!(kind_of(&row), kind, "{row:?}");
            if let TeamDiff::Text { text, .. } = &row {
                let (a_other, b_other) = match text {
                    TeamText::Name => (&a.short_name, &b.short_name),
                    TeamText::ShortName | TeamText::Banner(_) => (&a.name, &b.name),
                };
                assert_eq!(
                    a_other, b_other,
                    "{kind}: the edit leaves the other text as it was"
                );
            }
            let mut applied = a.clone();
            apply_team(&mut applied, &row).expect(kind);
            assert_eq!(applied, b, "{kind}: the row applies");
            let mut back = b.clone();
            apply_team(&mut back, &row.reversed()).expect(kind);
            assert_eq!(back, a, "{kind}: the reversed row puts the old value back");
            let mut entry = b.clone();
            let expected = match &row {
                TeamDiff::Field { field, .. } => b.get(*field).expect("get").to_string(),
                TeamDiff::Text { text, .. } => match text {
                    TeamText::Name => b.name.clone(),
                    TeamText::ShortName => b.short_name.clone(),
                    TeamText::Banner(place) => b.banners[usize::from(*place)].text.clone(),
                },
                TeamDiff::Roster { field, .. } => b.roster_get(*field).expect("get").to_string(),
                TeamDiff::Tactics { field, .. } => b.tactics_get(*field).expect("get").to_string(),
            };
            match apply_team(&mut entry, &row) {
                Err(ApplyError::Stale { holds }) => assert_eq!(holds, expected, "{kind}"),
                other => panic!("{kind}: expected Stale, got {other:?}"),
            }
            assert_eq!(entry, b, "{kind}: a stale row changes nothing");
        }
    }

    /// `row` on `b` (whose held value is the row's `new`, not its `old`) is
    /// `Stale` naming `holds` and leaves the entry untouched.
    fn stale(b: &PlayerEntry, row: &PlayerDiff, holds: &str) {
        let mut entry = b.clone();
        match apply_player(&mut entry, row) {
            Err(ApplyError::Stale { holds: held }) => assert_eq!(held, holds),
            other => panic!("expected Stale, got {other:?}"),
        }
        assert_eq!(&entry, b, "a stale row changes nothing");
    }

    #[test]
    fn a_field_row_applies_and_a_stale_one_is_refused() {
        let (a, b, row) = row_of(|p| p.stats.speed = p.stats.speed.wrapping_add(1));
        assert!(matches!(
            row,
            PlayerDiff::Field {
                field: crate::schema::fields::PlayerField::Speed,
                ..
            }
        ));
        applies(&a, &row, &b);
        stale(&b, &row, &b.stats.speed.to_string());
    }

    #[test]
    fn a_text_row_applies_and_a_stale_one_is_refused() {
        for (text, edit, held_of, other_of) in [
            (
                PlayerText::Name,
                (|p: &mut PlayerEntry| p.name.push('Z')) as fn(&mut PlayerEntry),
                (|p: &PlayerEntry| &p.name) as fn(&PlayerEntry) -> &String,
                (|p: &PlayerEntry| &p.shirt_name) as fn(&PlayerEntry) -> &String,
            ),
            (
                PlayerText::ShirtName,
                (|p: &mut PlayerEntry| p.shirt_name.push('Z')) as fn(&mut PlayerEntry),
                (|p: &PlayerEntry| &p.shirt_name) as fn(&PlayerEntry) -> &String,
                (|p: &PlayerEntry| &p.name) as fn(&PlayerEntry) -> &String,
            ),
        ] {
            let (a, b, row) = row_of(edit);
            assert!(
                matches!(row, PlayerDiff::Text { text: named, .. } if named == text),
                "{text:?}: {row:?}"
            );
            assert_eq!(
                other_of(&b),
                other_of(&a),
                "{text:?}: the edit leaves the other text as it was"
            );
            applies(&a, &row, &b);
            stale(&b, &row, held_of(&b));
        }
    }

    #[test]
    fn a_face_row_applies_and_a_stale_one_is_refused() {
        let (a, b, row) = row_of(|p| {
            let nose = p
                .appearance
                .ingame_face
                .get(IngameFaceField::NoseType)
                .expect("covered");
            p.appearance
                .ingame_face
                .set(IngameFaceField::NoseType, nose ^ 1)
                .expect("fits");
        });
        assert!(matches!(row, PlayerDiff::Face { .. }));
        applies(&a, &row, &b);
        let held = b
            .appearance
            .ingame_face
            .get(IngameFaceField::NoseType)
            .expect("covered")
            .to_string();
        stale(&b, &row, &held);
    }

    #[test]
    fn a_face_run_row_applies_and_a_stale_one_is_refused() {
        let (a, b, row) = row_of(|p| flip_unnamed_bit(&mut p.appearance.ingame_face));
        assert!(matches!(row, PlayerDiff::FaceRun { .. }));
        applies(&a, &row, &b);
        stale(&b, &row, &face_hash(&b.appearance.ingame_face).to_string());
    }

    /// `overwrite_player` on `entry`, which holds neither the row's old
    /// value nor (for `third`) its new one: the new value is set and the
    /// entry ends `b`. `apply_player` refuses the same entry as stale —
    /// the premise the overwrite side exists for.
    fn overwrites_player(entry: &mut PlayerEntry, row: &PlayerDiff, b: &PlayerEntry) {
        assert!(
            matches!(
                apply_player(&mut entry.clone(), row),
                Err(ApplyError::Stale { .. })
            ),
            "premise: the entry does not hold the row's old value"
        );
        overwrite_player(entry, row).expect("the row overwrites");
        assert_eq!(entry, b, "the new value is set");
    }

    /// `overwrites_player` for a team row.
    fn overwrites_team(entry: &mut TeamEntry, row: &TeamDiff, b: &TeamEntry) {
        assert!(
            matches!(
                apply_team(&mut entry.clone(), row),
                Err(ApplyError::Stale { .. })
            ),
            "premise: the entry does not hold the row's old value"
        );
        overwrite_team(entry, row).expect("the row overwrites");
        assert_eq!(entry, b, "the new value is set");
    }

    #[test]
    fn an_overwritten_field_row_writes_whatever_the_entry_holds() {
        let (a, b, row) = row_of(|p| p.stats.speed = p.stats.speed.wrapping_add(1));
        // `b` holds the new value, a third entry a value that is neither.
        overwrites_player(&mut b.clone(), &row, &b);
        let mut third = a.clone();
        third.stats.speed = third.stats.speed.wrapping_add(7);
        overwrites_player(&mut third, &row, &b);
    }

    #[test]
    fn an_overwritten_text_row_writes_whatever_the_entry_holds() {
        for (edit, held) in [
            (
                (|p: &mut PlayerEntry| p.name.push('Z')) as fn(&mut PlayerEntry),
                (|p: &mut PlayerEntry| p.name.push('Y')) as fn(&mut PlayerEntry),
            ),
            (
                (|p: &mut PlayerEntry| p.shirt_name.push('Z')) as fn(&mut PlayerEntry),
                (|p: &mut PlayerEntry| p.shirt_name.push('Y')) as fn(&mut PlayerEntry),
            ),
        ] {
            let (a, b, row) = row_of(edit);
            overwrites_player(&mut b.clone(), &row, &b);
            let mut third = a.clone();
            held(&mut third);
            overwrites_player(&mut third, &row, &b);
        }
    }

    #[test]
    fn an_overwritten_face_row_writes_whatever_the_entry_holds() {
        let (a, b, row) = row_of(|p| {
            let nose = p
                .appearance
                .ingame_face
                .get(IngameFaceField::NoseType)
                .expect("covered");
            p.appearance
                .ingame_face
                .set(IngameFaceField::NoseType, nose ^ 1)
                .expect("fits");
        });
        overwrites_player(&mut b.clone(), &row, &b);
        let mut third = a.clone();
        let nose = third
            .appearance
            .ingame_face
            .get(IngameFaceField::NoseType)
            .expect("covered");
        third
            .appearance
            .ingame_face
            .set(IngameFaceField::NoseType, nose ^ 2)
            .expect("fits");
        overwrites_player(&mut third, &row, &b);
    }

    #[test]
    fn an_overwritten_face_run_row_writes_whatever_the_entry_holds() {
        let (a, b, row) = row_of(|p| flip_unnamed_bit(&mut p.appearance.ingame_face));
        let PlayerDiff::FaceRun { new_bits, .. } = &row else {
            panic!("premise: a FaceRun row: {row:?}")
        };
        overwrites_player(&mut b.clone(), &row, &b);
        // A third run: the new bits with the last byte's top bit flipped,
        // a bit no field of the layout covers.
        let mut third = a.clone();
        let mut bits = new_bits.clone();
        let last = bits.len() - 1;
        bits[last] ^= 0x80;
        third
            .appearance
            .ingame_face
            .set_unused(&bits)
            .expect("fits");
        overwrites_player(&mut third, &row, &b);
    }

    #[test]
    fn an_overwritten_team_row_writes_whatever_the_entry_holds() {
        type Edit = fn(&mut TeamEntry);
        let cases: [(Edit, &str); 5] = [
            (
                |team| team.manager_id = team.manager_id.map(|id| id + 1),
                "field",
            ),
            (|team| team.name.push('Z'), "text:name"),
            (|team| team.short_name.push('Z'), "text:short_name"),
            (|team| team.roster[0].number += 1, "roster"),
            (
                |team| team.tactics.presets[0].sliders.support_range ^= 1,
                "tactics",
            ),
        ];
        for (edit, kind) in cases {
            let (a, b, row) = team_row_of(edit);
            overwrites_team(&mut b.clone(), &row, &b);
            // `b` holds the row's new value, not its old one, so
            // `apply_team` would refuse it: the overwrite going through
            // proves the check gone, and `a`'s overwrite below proves
            // the write.
            let mut from_a = a.clone();
            overwrite_team(&mut from_a, &row).expect(kind);
            assert_eq!(&from_a, &b, "{kind}: the new value is set");
        }
    }
}
