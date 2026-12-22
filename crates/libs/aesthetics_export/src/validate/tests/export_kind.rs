use super::*;

// TC-STR-04
#[test]
fn an_export_with_no_usable_content_is_dropped_empty() {
    let export = TestExport::new("egg Midcup", PesVersion::Pes21)
        .sized("readme.txt", 10)
        .without(Requirement::Content);
    let report = report_of(&export);
    assert_eq!(
        issue_codes(&report),
        vec![("export_empty", Disposition::DropExport)]
    );
    assert_eq!(report.issues[0].scope, IssueScope::Export);
    assert!(report.validated.is_none());
}

#[test]
fn an_ambiguous_or_conflicting_root_reports_no_export_empty() {
    for files in [
        &[("a/Players/x/face_high.fmdl", 10), ("b/Kits/p1/kit.dds", 9)][..],
        &[
            ("notes.txt", 5),
            ("wrapper/notes.txt", 5),
            ("wrapper/Players/03 - A/face_high.fmdl", 10),
        ][..],
    ] {
        let mut export =
            TestExport::new("egg Midcup", PesVersion::Pes21).without(Requirement::Content);
        for &(path, size) in files {
            export = export.sized(path, size);
        }
        let report = report_of(&export);
        assert!(
            report
                .issues
                .iter()
                .all(|issue| issue.code != "export_empty"),
            "{files:?}"
        );
    }
}

// TC-ID-04
#[test]
fn a_stem_with_no_team_token_is_dropped_unknown() {
    let report = report("--- ", &[("Players/03 - A/face_high.fmdl", 10)], &[], &[]);
    assert_eq!(
        issue_codes(&report),
        vec![("team_name_unknown", Disposition::DropExport)]
    );
    assert_eq!(report.issues[0].scope, IssueScope::Export);
    assert_eq!(report.issues[0].context, vec![("team_name", String::new())]);
    assert!(report.validated.is_none());
}

#[test]
fn a_team_export_without_its_coverage_tag_is_dropped() {
    let report = report(
        "co Spring 2026",
        &[("Players/03 - A/face_high.fmdl", 10)],
        &[],
        &[],
    );
    assert_eq!(
        issue_codes(&report),
        vec![("export_tag_missing", Disposition::DropExport)]
    );
    assert_eq!(report.issues[0].scope, IssueScope::Export);
    assert_eq!(
        report.issues[0].context,
        vec![
            ("name", "co Spring 2026".to_owned()),
            ("full", "co Full Spring 2026".to_owned()),
            ("midcup", "co Midcup Spring 2026".to_owned()),
        ]
    );
    assert!(report.validated.is_none());
}

#[test]
fn an_old_layout_export_is_export_layout_old_alone() {
    for kit_configs in ["Kit Configs", "kit configs"] {
        let report = report(
            "co Spring 2026",
            &[
                ("Faces/01 - A/face.model", 10),
                (&format!("{kit_configs}/co_DEF_1st_realUni.bin"), 10),
                ("Kit Textures/u0714p1.dds", 10),
                ("Portraits/01.dds", 10),
            ],
            &[],
            &[],
        );
        assert_eq!(
            issue_codes(&report),
            vec![("export_layout_old", Disposition::DropExport)],
            "{kit_configs}"
        );
        assert_eq!(report.issues[0].scope, IssueScope::Export);
        assert_eq!(
            report.issues[0].context,
            vec![("folder", kit_configs.to_owned())]
        );
        assert!(report.validated.is_none());
    }
}

#[test]
fn a_referee_export_with_its_referees_at_the_root_is_export_layout_old_alone() {
    // Each referee folder holds a `Common/`, so each looks like a root of its own: two of them
    // leave the root undecided, and one alone is flattened.
    let two = [
        ("boston/Face/boston.model", 10),
        ("boston/Common/kwt.dds", 9),
        ("cena/Face/cena.model", 10),
        ("cena/Common/kwt.dds", 9),
    ];
    for (list, referees) in [
        ("Refs list.txt", &two[..]),
        ("refs LIST.txt", &two[..]),
        ("Refs list.txt", &two[..2]),
    ] {
        let mut files = vec![(list, 10)];
        files.extend(referees);
        let report = report("refs Winter 25", &files, &[], &[]);
        let case = format!("{list}, {} files", referees.len());
        assert_eq!(
            issue_codes(&report),
            vec![("export_layout_old", Disposition::DropExport)],
            "{case}"
        );
        assert_eq!(report.issues[0].scope, IssueScope::Export, "{case}");
        assert_eq!(
            report.issues[0].context,
            vec![("file", list.to_owned())],
            "{case}"
        );
        assert!(report.validated.is_none(), "{case}");
    }
}

#[test]
fn a_refs_list_is_no_old_layout_in_a_team_export_or_beside_player_folders() {
    for (name, files) in [
        (
            "co Midcup Winter 25",
            &[("Refs list.txt", 10), ("Kits/p1/kit.dds", 9)][..],
        ),
        (
            "refs Winter 25",
            &[
                ("Refs list.txt", 10),
                ("players.txt", 10),
                ("Players/boston/face_high.fmdl", 10),
            ][..],
        ),
    ] {
        let report = report(name, files, &[], &[("players.txt", Ok(b"01 boston"))]);
        assert!(
            report
                .issues
                .iter()
                .all(|issue| issue.code != "export_layout_old"),
            "{name}: {:?}",
            issue_codes(&report)
        );
    }
}

#[test]
fn a_tagged_team_export_carries_its_coverage() {
    for (name, coverage) in [
        ("co Full Spring 2026", ExportCoverage::Full),
        ("co midcup day 5", ExportCoverage::Midcup),
    ] {
        let files = [
            ("Players/03 - A/face_high.fmdl", 10),
            ("Players/03 - A/portrait.dds", 9),
            ("logo.png", 9),
        ];
        let report = report(name, &files, &[], &[]);
        assert_eq!(issue_codes(&report), vec![], "{name}");
        assert_eq!(report.validated.unwrap().coverage, coverage, "{name}");
    }
}

#[test]
fn a_referee_export_needs_no_tag_and_is_full() {
    let report = report(
        "refs Spring 2026",
        &[("players.txt", 10)],
        &["Players/Keeper"],
        &[("players.txt", Ok(b"01 Keeper"))],
    );
    assert_eq!(issue_codes(&report), vec![]);
    assert_eq!(report.validated.unwrap().coverage, ExportCoverage::Full);
}
