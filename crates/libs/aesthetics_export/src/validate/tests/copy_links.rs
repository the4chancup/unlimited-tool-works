use teams_list::TeamId;

use super::*;

/// The default context for an export of /co/, team 714, whose slot 05 is player 71405.
fn co() -> ValidationContext {
    ValidationContext {
        team_id: Some(TeamId::new(714).unwrap()),
        ..crate::testing::context()
    }
}

/// The report under `context` on a /co/ export holding the files `paths`, `roster` its
/// `players.txt` when given.
fn co_report(
    context: &ValidationContext,
    paths: &[&str],
    roster: Option<&[u8]>,
) -> ValidationReport {
    let mut files: Vec<(&str, u64)> = paths.iter().map(|path| (*path, 9)).collect();
    let metadata: Vec<_> = roster
        .map(|bytes| ("players.txt", Ok(bytes)))
        .into_iter()
        .collect();
    files.extend(metadata.iter().map(|(name, _)| (*name, 9)));
    report_with(context, "co Midcup", &files, &[], &metadata)
}

/// Each finding of `report` as one line: its code, disposition, path and context.
fn lines(report: &ValidationReport) -> Vec<String> {
    let line = |issue: &ValidationIssue| {
        let (IssueScope::Folder(path) | IssueScope::File(path)) = &issue.scope else {
            panic!("no finding here is on the export or its roster: {issue:?}");
        };
        let context: Vec<String> = issue
            .context
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        format!(
            "{} {:?} {}: {}",
            issue.code,
            issue.disposition,
            path.as_str(),
            context.join("; ")
        )
    };
    report.issues.iter().map(line).collect()
}

/// Each player folder `report` keeps, by name, with the id its link names.
fn copies(report: &ValidationReport) -> Vec<(&str, Option<u32>)> {
    let players = &report.validated.as_ref().unwrap().players;
    players
        .iter()
        .map(|player| (player.path.name(), player.base_copy))
        .collect()
}

// TC-STR-21
#[test]
fn a_link_beside_a_face_of_the_player_s_own_drops_the_folder() {
    // A face model counts below a subfolder, and through a `.common` link, as it does directly
    // in the folder. Slot 09's own boots and the shared ones he links are no face.
    let cases: [(&str, &[&str]); 5] = [
        ("face_high.fmdl", &[]),
        ("parts/hair_high.model", &[]),
        (
            "Round.face",
            &["Faces/Round/face_high.fmdl", "Players/11 - C/Round.face"],
        ),
        ("oral.fmdl.common", &["Common/oral.fmdl"]),
        ("ingame_face.toml", &[]),
    ];
    for (own_face, others) in cases {
        let path = format!("Players/05 - A/{own_face}");
        let mut files = vec![
            "Players/05 - A/101334.copy",
            &path,
            "Players/09 - B/101334.copy",
            "Players/09 - B/boots.fmdl",
            "Players/09 - B/Crocs.boots",
            "Boots/Crocs/boots.fmdl",
        ];
        files.extend(others);

        let report = co_report(&co(), &files, None);

        let name = own_face.rsplit('/').next().unwrap();
        assert_eq!(
            lines(&report),
            [format!(
                "copy_link_with_face DropFolder Players/05 - A: link=101334.copy; face={name}"
            )]
        );
        let kept = copies(&report);
        assert!(kept.iter().all(|(name, _)| *name != "05 - A"), "{kept:?}");
        assert!(kept.contains(&("09 - B", Some(101334))), "{kept:?}");
    }
}

/// A copy and an `ingame_face.toml` each leave the player without a face folder. One who has
/// neither, whatever else he brings, gets one.
#[test]
fn a_copy_or_an_ingame_face_leaves_no_face_folder() {
    let report = co_report(
        &co(),
        &[
            "Players/05 - A/101334.copy",
            "Players/09 - B/ingame_face.toml",
            "Players/11 - C/boots.fmdl",
        ],
        None,
    );

    let players = &report.validated.as_ref().unwrap().players;
    let without: Vec<(&str, bool)> = players
        .iter()
        .map(|player| (player.path.name(), player.has_no_face_folder()))
        .collect();
    assert_eq!(
        without,
        [("05 - A", true), ("09 - B", true), ("11 - C", false)]
    );
}

// TC-STR-21
#[test]
fn links_to_two_ids_drop_the_folder_and_two_spellings_of_one_do_not() {
    let report = co_report(
        &co(),
        &[
            "Players/05 - A/101334.copy",
            "Players/05 - A/7511.copy",
            "Players/09 - B/101334.copy",
            "Players/09 - B/101334.copy.txt",
        ],
        None,
    );
    assert_eq!(
        lines(&report),
        ["copy_link_duplicate DropFolder Players/05 - A: links=101334.copy, 7511.copy"]
    );
    assert_eq!(copies(&report), [("09 - B", Some(101334))]);
}

#[test]
fn a_folder_with_several_faults_reports_each() {
    let report = co_report(
        &co(),
        &[
            "Players/05 - A/0.copy",
            "Players/05 - A/7511.copy",
            "Players/05 - A/Bob.copy",
            "Players/05 - A/face_high.fmdl",
            "Players/05 - A/ingame_face.toml",
            // Two names that give no id are not one link.
            "Players/06 - B/0.copy",
            "Players/06 - B/Bob.copy",
            // Nor are two spellings of such a name, while two of the player's own id are.
            "Players/07 - C/Bob.copy",
            "Players/07 - C/Bob.copy.txt",
            "Players/08 - D/71408.copy",
            "Players/08 - D/71408.copy.txt",
        ],
        None,
    );
    assert_eq!(
        lines(&report),
        [
            "ingame_face_explicit_face_model DropFolder Players/05 - A: file=face_high.fmdl",
            "copy_link_duplicate DropFolder Players/05 - A: links=0.copy, 7511.copy, Bob.copy",
            "copy_link_with_face DropFolder Players/05 - A: link=0.copy; face=ingame_face.toml",
            "copy_link_id_invalid DropFolder Players/05 - A: link=0.copy",
            "copy_link_id_invalid DropFolder Players/05 - A: link=Bob.copy",
            "copy_link_duplicate DropFolder Players/06 - B: links=0.copy, Bob.copy",
            "copy_link_id_invalid DropFolder Players/06 - B: link=0.copy",
            "copy_link_id_invalid DropFolder Players/06 - B: link=Bob.copy",
            "copy_link_duplicate DropFolder Players/07 - C: links=Bob.copy, Bob.copy.txt",
            "copy_link_id_invalid DropFolder Players/07 - C: link=Bob.copy",
            "copy_link_id_invalid DropFolder Players/07 - C: link=Bob.copy.txt",
            "copy_link_id_invalid DropFolder Players/08 - D: link=71408.copy",
            "copy_link_id_invalid DropFolder Players/08 - D: link=71408.copy.txt",
        ]
    );
}

// TC-STR-21
#[test]
fn a_link_whose_name_is_no_other_player_s_id_drops_the_folder() {
    for link in ["0.copy", "Bob.copy", "71405.copy", "071405.copy.txt"] {
        let path = format!("Players/05 - A/{link}");
        let report = co_report(
            &co(),
            // Beside it a teammate's id, and a link with the `.txt` tail.
            &[
                &path,
                "Players/06 - B/71402.copy",
                "Players/09 - C/101334.copy.txt",
            ],
            None,
        );
        assert_eq!(
            lines(&report),
            [format!(
                "copy_link_id_invalid DropFolder Players/05 - A: link={link}"
            )]
        );
        assert_eq!(
            copies(&report),
            [("06 - B", Some(71402)), ("09 - C", Some(101334))]
        );
    }
}

// TC-STR-21
#[test]
fn a_folder_players_txt_maps_twice_may_name_neither_of_its_players() {
    let roster = Some(&b"09 B\n10 B\n11 C"[..]);
    for (id, refused) in [(71409, true), (71410, true), (71411, false)] {
        let path = format!("Players/B/{id}.copy");
        let report = co_report(&co(), &[&path, "Players/C/71410.copy"], roster);
        if refused {
            assert_eq!(
                lines(&report),
                [format!(
                    "copy_link_id_invalid DropFolder Players/B: link={id}.copy"
                )]
            );
            assert_eq!(copies(&report), [("C", Some(71410))]);
        } else {
            assert_eq!(lines(&report), [""; 0]);
            assert_eq!(copies(&report), [("B", Some(id)), ("C", Some(71410))]);
        }
    }
}

#[test]
fn a_player_s_own_id_is_not_looked_for_when_the_team_is_not_known() {
    let context = crate::testing::context();
    let report = co_report(&context, &["Players/05 - A/71405.copy"], None);
    assert_eq!(lines(&report), [""; 0]);
    assert_eq!(copies(&report), [("05 - A", Some(71405))]);
}

#[test]
fn a_link_beside_the_marker_s_old_spelling_has_no_face_there() {
    let files = ["Players/05 - A/101334.copy", "Players/05 - A/ingame_face"];
    let report = co_report(&co(), &files, None);
    assert_eq!(
        lines(&report),
        ["ingame_face_marker_renamed DropFile Players/05 - A/ingame_face: "]
    );
    assert_eq!(copies(&report), [("05 - A", Some(101334))]);
}

/// Asserts `report` holds one `file_type_disallowed` on the folder at `path`, of `disposition`,
/// for the known file `file` out of its place.
fn assert_out_of_place(
    report: &ValidationReport,
    disposition: Disposition,
    path: &str,
    file: &str,
) {
    assert_eq!(
        lines(report),
        [format!(
            "file_type_disallowed {disposition:?} {path}: file={file}; case=place"
        )]
    );
}

// TC-STR-21
#[test]
fn a_link_in_a_subfolder_is_out_of_place_and_no_link_where_it_stays() {
    // Beside a face of his own, which a link that counts would be refused with.
    let files = [
        "Players/05 - A/parts/7511.copy",
        "Players/05 - A/face_high.fmdl",
    ];
    let report = co_report(&co(), &files, None);
    assert_out_of_place(
        &report,
        Disposition::DropFolder,
        "Players/05 - A",
        "parts/7511.copy",
    );
    assert_eq!(copies(&report), []);

    for (strict, pass_through) in [(true, true), (false, false)] {
        let lenient = ValidationContext {
            strict_file_type_check: strict,
            pass_through,
            ..co()
        };
        let report = co_report(&lenient, &files, None);
        assert_out_of_place(
            &report,
            Disposition::Keep,
            "Players/05 - A",
            "parts/7511.copy",
        );
        assert_eq!(copies(&report), [("05 - A", None)]);
    }
}

// TC-STR-21
#[test]
fn a_link_in_a_referee_s_folder_is_out_of_place_and_no_link_where_it_stays() {
    let referees = |context: &ValidationContext| {
        report_with(
            context,
            "refs",
            &[
                ("Players/Ref A/face_high.fmdl", 9),
                ("Players/Ref A/7511.copy", 0),
                ("players.txt", 9),
            ],
            &[],
            &[("players.txt", Ok(b"01 Ref A"))],
        )
    };
    let strict = referees(&crate::testing::context());
    assert_out_of_place(
        &strict,
        Disposition::DropFolder,
        "Players/Ref A",
        "7511.copy",
    );
    assert_eq!(copies(&strict), []);

    let kept = referees(&context_with(true, true));
    assert_out_of_place(&kept, Disposition::Keep, "Players/Ref A", "7511.copy");
    assert_eq!(copies(&kept), [("Ref A", None)]);
}

#[test]
fn a_link_in_a_shared_or_kit_folder_or_in_common_is_out_of_place() {
    let report = co_report(
        &co(),
        &[
            "Players/05 - A/Crocs.boots",
            "Boots/Crocs/boots.fmdl",
            "Boots/Crocs/7511.copy",
            "Kits/p1/7511.copy",
            "Common/7511.copy",
        ],
        None,
    );
    assert_eq!(
        lines(&report),
        [
            "file_type_disallowed DropFolder Boots/Crocs: file=7511.copy; case=place",
            "common_file_disallowed DropFile Common/7511.copy: case=place",
            "link_target_dropped DropFolder Players/05 - A: link=Crocs.boots; \
             target=Boots/Crocs; finding=file_type_disallowed",
            "file_type_disallowed DropFolder Kits/p1: file=7511.copy; case=place",
        ]
    );
}
