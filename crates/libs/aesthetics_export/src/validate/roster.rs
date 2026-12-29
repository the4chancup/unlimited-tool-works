//! The roster's structural rules: assignment validity, numbering without a
//! roster file, and the sanitized slot→folder map
//! (`spec/aesthetics_export/player_folders.md` "Player numbering").

use std::collections::BTreeMap;

use teams_list::TeamId;

use crate::conventions::folder_slot;
use crate::parse::{AestheticsExportDraft, ExportKind, RawRoster};
use crate::slots::{PlayerSlot, RefSlot};
use crate::validate::closest::closest;
use crate::validate::{Disposition, IssueScope, ValidationIssue, issue};

/// An index into `ValidatedAestheticsExport.players`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerIndex(pub usize);

/// The normalized roster: strong slots to indices into the final `players`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedRoster {
    /// A normal team's assignments.
    Team(BTreeMap<PlayerSlot, PlayerIndex>),
    /// A referee export's assignments; several slots may share a folder.
    Referees(BTreeMap<RefSlot, PlayerIndex>),
}

/// The surviving slot→folder assignments, as indices into the draft's
/// `players`, with whichever slot type the export's kind uses.
pub(crate) enum SlotMap {
    /// Team slots.
    Team(BTreeMap<PlayerSlot, usize>),
    /// Referee slots.
    Referees(BTreeMap<RefSlot, usize>),
}

impl SlotMap {
    /// The draft `players` indices a surviving assignment maps.
    pub(crate) fn mapped(&self) -> Vec<usize> {
        match self {
            SlotMap::Team(map) => map.values().copied().collect(),
            SlotMap::Referees(map) => map.values().copied().collect(),
        }
    }

    /// The ids of the players the draft's folder `index` is for, one per slot mapping it.
    /// Empty for a referee export, whose slots are no players, and with no `team`.
    pub(crate) fn player_ids(&self, index: usize, team: Option<TeamId>) -> Vec<u32> {
        let (SlotMap::Team(map), Some(team)) = (self, team) else {
            return Vec::new();
        };
        map.iter()
            .filter(|(_, folder)| **folder == index)
            .map(|(slot, _)| slot.player_id(team))
            .collect()
    }
}

/// Whether `issue` is a finding on the roster that drops the export, whose players are then
/// not all known.
pub(crate) fn roster_drops_export(issue: &ValidationIssue) -> bool {
    issue.disposition == Disposition::DropExport
        && matches!(
            issue.code,
            "players_txt_missing"
                | "players_txt_invalid"
                | "players_txt_slot_duplicate"
                | "source_read_failed"
        )
}

/// A folder name's fold key for lookup.
fn folder_key(name: &str) -> String {
    vtree::fold_name(name)
}

/// The raw slot's strong type by the export kind; `None` when out of range
/// (`u8` range included: a `u16` above 255 is out).
fn slot_in_range(slot: u16, referees: bool) -> Option<u8> {
    let slot = u8::try_from(slot).ok()?;
    let in_range = if referees {
        RefSlot::new(slot).is_some()
    } else {
        PlayerSlot::new(slot).is_some()
    };
    in_range.then_some(slot)
}

/// Validates the roster against the draft's player folders and returns the
/// surviving assignments. With a roster file the lines are authoritative;
/// without one a team's folder names carry the numbers.
pub(crate) fn check(
    draft: &AestheticsExportDraft,
    raw_roster: Option<&RawRoster>,
    parsed_issues: &[ValidationIssue],
    issues: &mut Vec<ValidationIssue>,
) -> SlotMap {
    match raw_roster {
        Some(roster) => with_roster(draft, roster, parsed_issues, issues),
        None => without_roster(draft, issues),
    }
}

/// `players.txt` (or the `refs.txt` alias) rules. Malformed lines keep their
/// own findings; duplicates are found before any folder is looked up.
fn with_roster(
    draft: &AestheticsExportDraft,
    roster: &RawRoster,
    parsed_issues: &[ValidationIssue],
    issues: &mut Vec<ValidationIssue>,
) -> SlotMap {
    let referees = draft.kind() == ExportKind::Referees;
    // The parse already dropped the file: nothing to add (parse emits these
    // two codes only for the roster file).
    if parsed_issues
        .iter()
        .any(|issue| matches!(issue.code, "players_txt_invalid" | "source_read_failed"))
    {
        return empty_map(referees);
    }
    let file = &roster.file;
    let scope = |entry: &crate::parse::RawRosterEntry| IssueScope::RosterEntry {
        file: file.clone(),
        line: entry.line,
        slot: entry.slot,
    };

    // A complete line carries a slot and a folder name; the fold-keyed last
    // segment is the lookup, and naming a folder counts even when the line
    // drops (the folder is "listed").
    let complete: Vec<&crate::parse::RawRosterEntry> = roster
        .entries
        .iter()
        .filter(|entry| entry.slot.is_some() && entry.folder_name.is_some())
        .collect();

    // Duplicate slots are detected first, over in-range complete lines, before
    // any target is looked up; the findings land in line order below.
    let mut claimed: BTreeMap<u16, usize> = BTreeMap::new();
    let mut duplicated = Vec::new();
    for entry in &complete {
        let Some(slot) = entry.slot else { continue };
        if slot_in_range(slot, referees).is_none() {
            continue;
        }
        if claimed.insert(slot, entry.line).is_some() {
            duplicated.push(entry.line);
        }
    }

    // Then each line's own finding, in file order; a fold-keyed name is the
    // folder lookup (vtree already refuses same-fold different-spelling
    // folders, so a fold match is unambiguous).
    let folders: BTreeMap<String, usize> = draft
        .players
        .iter()
        .enumerate()
        .map(|(index, folder)| (folder_key(folder.path.name()), index))
        .collect();
    let mut assignments = BTreeMap::new();
    for entry in &roster.entries {
        let (Some(slot), Some(folder_name)) = (entry.slot, entry.folder_name.as_deref()) else {
            issues.push(issue(
                "players_txt_line_invalid",
                scope(entry),
                vec![],
                Disposition::DropSlot,
            ));
            continue;
        };
        if duplicated.contains(&entry.line) {
            issues.push(issue(
                "players_txt_slot_duplicate",
                scope(entry),
                vec![],
                Disposition::DropExport,
            ));
            continue;
        }
        let Some(slot) = slot_in_range(slot, referees) else {
            issues.push(issue(
                "players_txt_slot_invalid",
                scope(entry),
                vec![],
                Disposition::DropSlot,
            ));
            continue;
        };
        let name_key = vtree::fold_name(folder_name);
        let Some(&index) = folders.get(&name_key) else {
            let mut issue_context = vec![("folder", folder_name.to_owned())];
            let existing = draft.players.iter().map(|folder| folder.path.name());
            if let Some(closest) = closest(folder_name, existing) {
                issue_context.push(("closest", closest));
            }
            issues.push(issue(
                "players_txt_target_missing",
                scope(entry),
                issue_context,
                Disposition::DropSlot,
            ));
            continue;
        };
        assignments.insert(slot, index);
    }

    // A folder no complete line names is unlisted.
    let named: std::collections::BTreeSet<String> = complete
        .iter()
        .filter_map(|entry| entry.folder_name.as_deref())
        .map(vtree::fold_name)
        .collect();
    for folder in &draft.players {
        if !named.contains(&folder_key(folder.path.name())) {
            issues.push(issue(
                "player_unlisted",
                IssueScope::Folder(folder.path.clone()),
                vec![],
                Disposition::DropFolder,
            ));
        }
    }

    // A referee roster needs at least one surviving assignment; an empty team
    // roster is valid (a kit-only export).
    if referees && assignments.is_empty() {
        issues.push(issue(
            "players_txt_invalid",
            IssueScope::File(file.clone()),
            vec![("cause", "no_assignment".to_owned())],
            Disposition::DropExport,
        ));
    }
    into_map(referees, assignments)
}

/// No roster file: a referee export is dropped; a team's folder names carry
/// their numbers, as `folder_slot` reads them.
fn without_roster(draft: &AestheticsExportDraft, issues: &mut Vec<ValidationIssue>) -> SlotMap {
    if draft.kind() == ExportKind::Referees {
        issues.push(issue(
            "players_txt_missing",
            IssueScope::Export,
            vec![],
            Disposition::DropExport,
        ));
        return SlotMap::Referees(BTreeMap::new());
    }
    // Every folder name's head claims a slot; a claim two folders share drops
    // both, an invalid head drops its own.
    let mut claims: BTreeMap<PlayerSlot, Vec<usize>> = BTreeMap::new();
    for (index, folder) in draft.players.iter().enumerate() {
        match folder_slot(folder.path.name()) {
            Some(slot) => claims.entry(slot).or_default().push(index),
            None => issues.push(issue(
                "player_folder_number_invalid",
                IssueScope::Folder(folder.path.clone()),
                vec![],
                Disposition::DropFolder,
            )),
        }
    }
    let mut assignments = BTreeMap::new();
    for (slot, indices) in claims {
        if indices.len() > 1 {
            for &index in &indices {
                // The other claimants, in the export's folder order, never the
                // folder the finding is on.
                let others = indices
                    .iter()
                    .filter(|&&other| other != index)
                    .map(|&other| draft.players[other].path.name().to_owned())
                    .collect::<Vec<_>>()
                    .join(", ");
                issues.push(issue(
                    "player_number_duplicate",
                    IssueScope::Folder(draft.players[index].path.clone()),
                    vec![("others", others)],
                    Disposition::DropFolder,
                ));
            }
            continue;
        }
        assignments.insert(slot, indices[0]);
    }
    SlotMap::Team(assignments)
}

/// The empty assignment map of the export kind's slot type (a roster the parse dropped).
fn empty_map(referees: bool) -> SlotMap {
    if referees {
        SlotMap::Referees(BTreeMap::new())
    } else {
        SlotMap::Team(BTreeMap::new())
    }
}

/// Fold the `u8` keys into their strong slot type (a surviving assignment's
/// slot is always in range).
fn into_map(referees: bool, assignments: BTreeMap<u8, usize>) -> SlotMap {
    if referees {
        SlotMap::Referees(
            assignments
                .into_iter()
                .map(|(slot, index)| {
                    (
                        RefSlot::new(slot).expect("a surviving assignment's slot is in range"),
                        index,
                    )
                })
                .collect(),
        )
    } else {
        SlotMap::Team(
            assignments
                .into_iter()
                .map(|(slot, index)| {
                    (
                        PlayerSlot::new(slot).expect("a surviving assignment's slot is in range"),
                        index,
                    )
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vtree::ScopePath;

    use crate::Disposition;
    use crate::testing::report;
    use crate::validate::{IssueScope, ValidationReport};

    fn scope_folder(path: &str) -> IssueScope {
        IssueScope::Folder(ScopePath::new(path).unwrap())
    }

    fn roster_scope(file: &str, line: usize, slot: Option<u16>) -> IssueScope {
        IssueScope::RosterEntry {
            file: ScopePath::new(file).unwrap(),
            line,
            slot,
        }
    }

    fn issues_of(report: &ValidationReport) -> Vec<(&'static str, IssueScope, Disposition)> {
        report
            .issues
            .iter()
            .map(|issue| (issue.code, issue.scope.clone(), issue.disposition))
            .collect()
    }

    #[test]
    fn numbered_folder_names_map_the_roster() {
        let report = report(
            "egg Midcup",
            &[
                ("Players/03 - A/face_high.fmdl", 10),
                ("Players/15 - B/face_high.fmdl", 10),
            ],
            &[],
            &[],
        );
        assert_eq!(issues_of(&report), vec![]);
        let validated = report.validated.unwrap();
        assert_eq!(validated.players.len(), 2);
        let ValidatedRoster::Team(map) = &validated.roster else {
            panic!("a team export");
        };
        assert_eq!(
            map.keys().copied().map(PlayerSlot::get).collect::<Vec<_>>(),
            vec![3, 15]
        );
    }

    // TC-ROS-02
    #[test]
    fn an_unnumbered_or_out_of_range_folder_name_is_dropped() {
        let report = report(
            "egg Midcup",
            &[],
            &["Players/24 - C", "Players/Snuffy"],
            &[],
        );
        assert_eq!(
            issues_of(&report),
            vec![
                (
                    "player_folder_number_invalid",
                    scope_folder("Players/24 - C"),
                    Disposition::DropFolder,
                ),
                (
                    "player_folder_number_invalid",
                    scope_folder("Players/Snuffy"),
                    Disposition::DropFolder,
                ),
            ]
        );
        let validated = report.validated.unwrap();
        assert!(validated.players.is_empty());
    }

    // TC-ROS-13
    #[test]
    fn a_space_or_no_separator_numbers_and_names_the_folder() {
        let report = report(
            "egg Midcup",
            &[],
            &[
                "Players/15 Snuffy",
                "Players/03 Jean-Pierre",
                "Players/07_Bob",
                "Players/05",
            ],
            &[],
        );
        assert_eq!(
            issues_of(&report),
            vec![(
                "player_folder_number_invalid",
                scope_folder("Players/07_Bob"),
                Disposition::DropFolder,
            )]
        );
        let validated = report.validated.unwrap();
        assert_eq!(validated.players.len(), 3);
        let ValidatedRoster::Team(map) = &validated.roster else {
            panic!("a team export");
        };
        assert_eq!(
            map.keys().copied().map(PlayerSlot::get).collect::<Vec<_>>(),
            vec![3, 5, 15]
        );
        assert_eq!(
            validated.players[map[&PlayerSlot::new(5).unwrap()].0].player_name,
            "05"
        );
        assert_eq!(
            validated.players[map[&PlayerSlot::new(3).unwrap()].0].player_name,
            "Jean-Pierre"
        );
        assert_eq!(
            validated.players[map[&PlayerSlot::new(15).unwrap()].0].player_name,
            "Snuffy"
        );
    }

    // TC-ROS-03
    #[test]
    fn two_folders_claiming_one_slot_are_both_dropped() {
        let report = report(
            "egg Midcup",
            &[],
            &["Players/05 - A", "Players/05 - B"],
            &[],
        );
        assert_eq!(
            issues_of(&report),
            vec![
                (
                    "player_number_duplicate",
                    scope_folder("Players/05 - A"),
                    Disposition::DropFolder,
                ),
                (
                    "player_number_duplicate",
                    scope_folder("Players/05 - B"),
                    Disposition::DropFolder,
                ),
            ]
        );
        let validated = report.validated.unwrap();
        assert!(validated.players.is_empty());
    }

    #[test]
    fn a_duplicate_names_the_other_folders_in_folder_order() {
        let report = report(
            "egg Midcup",
            &[],
            &["Players/05 - A", "Players/05 - B", "Players/5 - C"],
            &[],
        );
        let others = |path: &str| {
            report
                .issues
                .iter()
                .find(|issue| {
                    issue.code == "player_number_duplicate" && issue.scope == scope_folder(path)
                })
                .unwrap()
                .context
                .clone()
        };
        assert_eq!(
            others("Players/05 - A"),
            vec![("others", "05 - B, 5 - C".to_owned())]
        );
        assert_eq!(
            others("Players/05 - B"),
            vec![("others", "05 - A, 5 - C".to_owned())]
        );
        assert_eq!(
            others("Players/5 - C"),
            vec![("others", "05 - A, 05 - B".to_owned())]
        );
    }

    #[test]
    fn a_roster_lists_folders_and_unlisted_ones_drop() {
        let report = report(
            "egg Midcup",
            &[("players.txt", 10)],
            &["Players/Snuffy", "Players/15 - B"],
            &[("players.txt", Ok(b"03 snuffy"))],
        );
        assert_eq!(
            issues_of(&report),
            vec![(
                "player_unlisted",
                scope_folder("Players/15 - B"),
                Disposition::DropFolder,
            )]
        );
        let validated = report.validated.unwrap();
        assert_eq!(validated.players.len(), 1);
        assert_eq!(validated.players[0].player_name, "Snuffy");
        let ValidatedRoster::Team(map) = &validated.roster else {
            panic!("a team export");
        };
        assert_eq!(map[&PlayerSlot::new(3).unwrap()], PlayerIndex(0));
    }

    #[test]
    fn a_roster_listing_names_the_whole_folder() {
        let report = report(
            "egg Midcup",
            &[("players.txt", 10)],
            &["Players/15 Snuffy"],
            &[("players.txt", Ok(b"03 15 Snuffy"))],
        );
        assert_eq!(issues_of(&report), vec![]);
        let validated = report.validated.unwrap();
        assert_eq!(validated.players.len(), 1);
        assert_eq!(validated.players[0].player_name, "15 Snuffy");
        let ValidatedRoster::Team(map) = &validated.roster else {
            panic!("a team export");
        };
        assert_eq!(map[&PlayerSlot::new(3).unwrap()], PlayerIndex(0));
    }

    #[test]
    fn one_folder_can_fill_several_slots() {
        let report = report(
            "egg Midcup",
            &[("players.txt", 20)],
            &["Players/Keeper"],
            &[("players.txt", Ok(b"03 Keeper\n07 Keeper"))],
        );
        assert_eq!(issues_of(&report), vec![]);
        let validated = report.validated.unwrap();
        assert_eq!(validated.players.len(), 1);
        let ValidatedRoster::Team(map) = &validated.roster else {
            panic!("a team export");
        };
        assert_eq!(
            map.keys().copied().map(PlayerSlot::get).collect::<Vec<_>>(),
            vec![3, 7]
        );
        assert_eq!(map[&PlayerSlot::new(3).unwrap()], PlayerIndex(0));
        assert_eq!(map[&PlayerSlot::new(7).unwrap()], PlayerIndex(0));
    }

    #[test]
    fn malformed_lines_drop_but_the_good_lines_stand() {
        let report = report(
            "egg Midcup",
            &[("players.txt", 40)],
            &["Players/A", "Players/B", "Players/C"],
            &[("players.txt", Ok(b"x3 A\n24 B\n05 Nobody\n07 C"))],
        );
        assert_eq!(
            issues_of(&report),
            vec![
                (
                    "players_txt_line_invalid",
                    roster_scope("players.txt", 1, None),
                    Disposition::DropSlot,
                ),
                (
                    "players_txt_slot_invalid",
                    roster_scope("players.txt", 2, Some(24)),
                    Disposition::DropSlot,
                ),
                (
                    "players_txt_target_missing",
                    roster_scope("players.txt", 3, Some(5)),
                    Disposition::DropSlot,
                ),
                (
                    "player_unlisted",
                    scope_folder("Players/A"),
                    Disposition::DropFolder,
                ),
            ]
        );
        let validated = report.validated.unwrap();
        assert_eq!(validated.players.len(), 1);
        let ValidatedRoster::Team(map) = &validated.roster else {
            panic!("a team export");
        };
        assert_eq!(
            map.keys().copied().map(PlayerSlot::get).collect::<Vec<_>>(),
            vec![7]
        );
    }

    // TC-ROS-07
    #[test]
    fn a_duplicate_slot_reports_dup_and_the_first_lines_missing_target() {
        let report = report(
            "egg Midcup",
            &[("players.txt", 30)],
            &["Players/NewName"],
            &[("players.txt", Ok(b"03 OldName\n03 NewName"))],
        );
        assert_eq!(
            issues_of(&report),
            vec![
                (
                    "players_txt_target_missing",
                    roster_scope("players.txt", 1, Some(3)),
                    Disposition::DropSlot,
                ),
                (
                    "players_txt_slot_duplicate",
                    roster_scope("players.txt", 2, Some(3)),
                    Disposition::DropExport,
                ),
            ]
        );
        assert!(report.validated.is_none());
    }

    #[test]
    fn a_missing_target_names_the_nearest_player_folder() {
        let report = report(
            "egg Midcup",
            &[("players.txt", 30)],
            &["Players/Snuffy", "Players/Zed"],
            &[("players.txt", Ok(b"03 Snufy\n05 Qwxzj"))],
        );
        let missing: Vec<&ValidationIssue> = report
            .issues
            .iter()
            .filter(|issue| issue.code == "players_txt_target_missing")
            .collect();
        assert_eq!(missing.len(), 2);
        // `Snufy` finds `Snuffy`; `Qwxzj` has nothing near.
        assert_eq!(
            missing[0].context,
            vec![
                ("folder", "Snufy".to_owned()),
                ("closest", "Snuffy".to_owned())
            ]
        );
        assert_eq!(missing[1].context, vec![("folder", "Qwxzj".to_owned())]);
    }

    #[test]
    fn two_lines_naming_one_out_of_range_slot_are_each_invalid_not_a_duplicate() {
        // An out-of-range slot claims nothing, so the second `24` is a second
        // invalid line, not a duplicate.
        let report = report(
            "egg Midcup",
            &[("players.txt", 20)],
            &["Players/A", "Players/B"],
            &[("players.txt", Ok(b"24 A\n24 B"))],
        );
        assert_eq!(
            issues_of(&report),
            vec![
                (
                    "players_txt_slot_invalid",
                    roster_scope("players.txt", 1, Some(24)),
                    Disposition::DropSlot,
                ),
                (
                    "players_txt_slot_invalid",
                    roster_scope("players.txt", 2, Some(24)),
                    Disposition::DropSlot,
                ),
            ]
        );
        assert!(report.validated.is_some());
    }

    #[test]
    fn an_empty_team_roster_is_valid_and_every_folder_is_unlisted() {
        let report = report(
            "egg Midcup",
            &[("players.txt", 0), ("Kits/p1/kit.dds", 9)],
            &["Players/03 - A"],
            &[("players.txt", Ok(b""))],
        );
        assert_eq!(
            issues_of(&report),
            vec![(
                "player_unlisted",
                scope_folder("Players/03 - A"),
                Disposition::DropFolder,
            )]
        );
        assert!(report.validated.is_some());
    }

    // TC-ROS-10
    #[test]
    fn a_refs_export_without_a_roster_is_dropped() {
        let report = report("refs Cup", &[], &["Players/03 - A"], &[]);
        assert_eq!(
            issues_of(&report),
            vec![(
                "players_txt_missing",
                IssueScope::Export,
                Disposition::DropExport,
            )]
        );
        assert!(report.validated.is_none());
    }

    // TC-ROS-12
    #[test]
    fn a_refs_roster_maps_one_folder_to_several_ref_slots() {
        let report = report(
            "refs Cup",
            &[("players.txt", 40)],
            &["Players/Keeper"],
            &[("players.txt", Ok(b"01 Keeper\n20 Keeper\n35 Keeper"))],
        );
        assert_eq!(issues_of(&report), vec![]);
        let validated = report.validated.unwrap();
        assert_eq!(validated.players.len(), 1);
        let ValidatedRoster::Referees(map) = &validated.roster else {
            panic!("a refs export");
        };
        assert_eq!(
            map.keys().copied().map(RefSlot::get).collect::<Vec<_>>(),
            vec![1, 20, 35]
        );
        assert_eq!(map[&RefSlot::new(1).unwrap()], PlayerIndex(0));
        assert_eq!(map[&RefSlot::new(35).unwrap()], PlayerIndex(0));
    }

    // TC-ROS-12
    #[test]
    fn a_refs_roster_left_empty_is_dropped() {
        let report = report(
            "refs Cup",
            &[("players.txt", 10)],
            &["Players/Keeper"],
            &[("players.txt", Ok(b"x3 Keeper\n36 Keeper"))],
        );
        // Line 2 is complete and names Keeper, dropped slot or not, so the
        // folder is listed; both assignments drop and the refs roster is
        // left empty.
        let invalid = report
            .issues
            .iter()
            .find(|issue| issue.code == "players_txt_invalid")
            .unwrap();
        assert_eq!(invalid.context, vec![("cause", "no_assignment".to_owned())]);
        assert_eq!(
            issues_of(&report),
            vec![
                (
                    "players_txt_line_invalid",
                    roster_scope("players.txt", 1, None),
                    Disposition::DropSlot,
                ),
                (
                    "players_txt_slot_invalid",
                    roster_scope("players.txt", 2, Some(36)),
                    Disposition::DropSlot,
                ),
                (
                    "players_txt_invalid",
                    IssueScope::File(ScopePath::new("players.txt").unwrap()),
                    Disposition::DropExport,
                ),
            ]
        );
        assert!(report.validated.is_none());
    }

    #[test]
    fn an_unreadable_roster_reports_only_the_parse_issue() {
        // Parse's `players_txt_invalid` already drops the export; validate
        // adds nothing on top (no `player_unlisted` for the folder, no
        // `shared_folder_orphaned` for the shared folder it links).
        let report = report(
            "egg Midcup",
            &[
                ("players.txt", 7),
                ("Players/A/Duo.boots", 0),
                ("Boots/Duo/boots.fmdl", 10),
            ],
            &[],
            &[("players.txt", Ok(&b"\xff\xfe03 A"[..]))],
        );
        assert_eq!(
            issues_of(&report),
            vec![(
                "players_txt_invalid",
                IssueScope::File(ScopePath::new("players.txt").unwrap()),
                Disposition::DropExport,
            )]
        );
        assert!(report.validated.is_none());
    }

    #[test]
    fn a_roster_that_drops_the_export_leaves_no_shared_folder_orphaned() {
        // A slot given twice, and a referee export with no roster: which
        // players there are is not known, so neither is who links `Duo`, nor
        // whether nobody links `Solo`.
        for (name, roster, code) in [
            (
                "egg Midcup",
                Some(&b"03 A\n03 B"[..]),
                "players_txt_slot_duplicate",
            ),
            ("refs Cup", None, "players_txt_missing"),
        ] {
            let mut files = vec![
                ("Players/B/Duo.boots", 0),
                ("Boots/Duo/boots.fmdl", 10),
                ("Boots/Solo/boots.fmdl", 10),
            ];
            files.extend(roster.map(|_| ("players.txt", 9)));
            let metadata: Vec<_> = roster
                .map(|bytes| ("players.txt", Ok(bytes)))
                .into_iter()
                .collect();
            let report = report(name, &files, &["Players/A"], &metadata);
            let codes: Vec<&str> = report.issues.iter().map(|issue| issue.code).collect();
            assert_eq!(codes, [code], "{name}");
        }
    }

    #[test]
    fn a_folder_the_roster_leaves_out_gets_no_finding_on_its_files() {
        // Three other folders do get one: a folder left out for its number, which the member
        // means to have, one that the roster lists beside a folder it leaves out, and one
        // listed on a line that is dropped.
        for (roster, path, codes) in [
            (
                Some(&b"03 A"[..]),
                "Players/24 - B",
                &["player_unlisted"][..],
            ),
            (Some(&b"03 B"[..]), "Players/B", &["file_type_disallowed"]),
            (Some(&b"24 B"[..]), "Players/B", &["file_type_disallowed"]),
            (
                None,
                "Players/24 - B",
                &["player_folder_number_invalid", "file_type_disallowed"],
            ),
        ] {
            let file = format!("{path}/notes.psd");
            let mut files = vec![(file.as_str(), 9)];
            files.extend(roster.map(|_| ("players.txt", 4)));
            let metadata: Vec<_> = roster
                .map(|bytes| ("players.txt", Ok(bytes)))
                .into_iter()
                .collect();
            let report = report("egg Midcup", &files, &["Players/A"], &metadata);
            let scope = IssueScope::Folder(ScopePath::new(path).unwrap());
            let on_it: Vec<&str> = report
                .issues
                .iter()
                .filter(|issue| issue.scope == scope)
                .map(|issue| issue.code)
                .collect();
            assert_eq!(on_it, codes);
        }
    }

    #[test]
    fn a_roster_that_fails_to_read_reports_only_the_read_failure() {
        // As for an invalid roster: `source_read_failed` already drops the
        // export, so nothing follows for the folder or the one it links.
        let report = report(
            "egg Midcup",
            &[
                ("players.txt", 7),
                ("Players/A/Duo.boots", 0),
                ("Boots/Duo/boots.fmdl", 10),
            ],
            &[],
            &[("players.txt", Err("denied"))],
        );
        assert_eq!(
            issues_of(&report),
            vec![(
                "source_read_failed",
                IssueScope::File(ScopePath::new("players.txt").unwrap()),
                Disposition::DropExport,
            )]
        );
        assert!(report.validated.is_none());
    }

    #[test]
    fn player_name_takes_the_label_or_the_whole_name() {
        let without_roster = report(
            "egg Midcup",
            &[("Players/03 - Jean-Pierre/face_high.fmdl", 10)],
            &[],
            &[],
        );
        assert_eq!(
            without_roster.validated.unwrap().players[0].player_name,
            "Jean-Pierre"
        );
        // With a roster file the whole folder name is the player name.
        let with_roster = report(
            "egg Midcup",
            &[("players.txt", 10)],
            &["Players/Snuffy"],
            &[("players.txt", Ok(b"03 Snuffy"))],
        );
        assert_eq!(
            with_roster.validated.unwrap().players[0].player_name,
            "Snuffy"
        );
    }
}
