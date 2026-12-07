use super::*;

#[test]
fn the_item_folder_grammar() {
    // `k`/`g` lower case, four digits, name part trimmed; `g` and exactly
    // three digits alone reads as four with the `gNNNN` fallback name.
    for (kind, name, expected) in [
        (
            ItemKind::Boots,
            "k0430 - Crocs",
            Some((430, "Crocs".to_owned())),
        ),
        (ItemKind::Boots, "k0430", Some((430, String::new()))),
        (ItemKind::Gloves, "g567", Some((567, String::new()))),
        (
            ItemKind::Gloves,
            "g0432 Mitts",
            Some((432, "Mitts".to_owned())),
        ),
        (ItemKind::Gloves, "g567 - X", None),
        (ItemKind::Boots, "K0430", None),
        (ItemKind::Boots, "k430 - X", None),
        // Three digits alone read as four for gloves only.
        (ItemKind::Boots, "k430", None),
        (ItemKind::Boots, "boots", None),
    ] {
        assert_eq!(parse_item_name(kind, name), expected, "{name}");
    }
    // `g567`'s shared-name fallback is `g0567`, as the folder's ID spells.
    let files = files(&["Gloves/g567/glove_l.fmdl"]);
    let roster = wearing(&[(1, ("A", 0, 567)), (2, ("B", 0, 567))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Gloves/g0567/glove_l.fmdl")
    );
    assert!(
        plan.markers
            .contains(&"Players/01 - A/g0567.gloves".to_owned())
    );
    assert!(
        plan.markers
            .contains(&"Players/02 - B/g0567.gloves".to_owned())
    );
}

#[test]
fn a_wearer_without_a_face_folder_is_named_by_the_item_then_roster() {
    // The worn boots folder's name part first, then the gloves folder's,
    // then the save's, then `NN` alone.
    let roster = wearing(&[(5, ("Save", 430, 432))]);
    for (paths, expected) in [
        (
            vec![
                "Boots/k0430 - Crocs/boots.fmdl",
                "Gloves/g0432 - Mitts/glove_l.fmdl",
            ],
            "Players/05 - Crocs/ingame_face.toml",
        ),
        (
            vec![
                "Boots/k0430/boots.fmdl",
                "Gloves/g0432 - Mitts/glove_l.fmdl",
            ],
            "Players/05 - Mitts/ingame_face.toml",
        ),
        (
            vec!["Boots/k0430/boots.fmdl", "Gloves/g0432/glove_l.fmdl"],
            "Players/05 - Save/ingame_face.toml",
        ),
    ] {
        let plan = plan_with_bytes(&files(&paths), Some(&roster), Engine::Fox, &[]);
        assert!(plan.markers.contains(&expected.to_owned()), "{paths:?}");
    }
    // And `NN` alone when nothing names it.
    let plan = plan_with_bytes(
        &files(&["Boots/k0430/boots.fmdl"]),
        Some(&wearing(&[(5, ("", 430, 0))])),
        Engine::Fox,
        &[],
    );
    assert!(
        plan.markers
            .contains(&"Players/05/ingame_face.toml".to_owned())
    );
}

#[test]
fn a_gloves_folder_merges_into_a_player_folder_that_merged_boots() {
    // Boots are planned before gloves: both kinds land in the one
    // wearer's folder.
    let files = files(&[
        "Faces/XXX05 - A/face.fmdl",
        "Boots/k0430 - Crocs/boots.fmdl",
        "Gloves/g0432 - Mitts/glove_l.fmdl",
        "Gloves/g0432 - Mitts/glove_r.fmdl",
    ]);
    let roster = wearing(&[(5, ("A", 430, 432))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    for rel in ["face.fmdl", "boots.fmdl", "glove_l.fmdl", "glove_r.fmdl"] {
        assert!(
            plan.copies
                .iter()
                .any(|(_, to)| *to == format!("Players/05 - A/{rel}")),
            "{rel}"
        );
    }
    assert!(
        !plan
            .copies
            .iter()
            .any(|(_, to)| to.contains("Crocs/") || to.contains("Mitts/"))
    );
}

#[test]
fn the_pre_fox_engine_never_merges() {
    // Even one wearer stays shared on pre-Fox, with the link file.
    let files = files(&[
        "Faces/XXX05 - A/face.fmdl",
        "Boots/k0430 - Crocs/oral_boots_win32.model",
    ]);
    let roster = wearing(&[(5, ("A", 430, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::PreFox, &[]);
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Boots/Crocs/oral_boots_win32.model")
    );
    assert!(
        plan.markers
            .contains(&"Players/05 - A/Crocs.boots".to_owned())
    );
    assert!(
        !plan
            .copies
            .iter()
            .any(|(_, to)| to.starts_with("Players/05 - A/oral"))
    );
}

#[test]
fn a_modelless_item_folder_marks_its_wearers_fpc_on() {
    // A folder holding no model (an empty one included) hides the
    // player's boots or hands: `fpc_on`, the category claimed, its
    // files leftovers, its name part naming nobody.
    let folders = files(&[
        "Boots/k0430 - EMPTY",
        "Gloves/g0432 - EMPTY",
        "Faces/XXX03 - Ann",
    ]);
    let plan = player_folders(
        &files(&["Boots/k0430 - EMPTY/boots.skl"]),
        &folders,
        Some(&wearing(&[
            (3, ("Save", 430, 432)),
            (4, ("NoFace", 430, 0)),
        ])),
        Engine::Fox,
        |_, _| false,
    );
    // One `fpc_on` each; the empty face folder leaves 03 no
    // `ingame_face`, while 04, no face folder, gets it.
    for (folder, markers) in [
        ("Players/03 - Ann", vec!["fpc_on"]),
        ("Players/04 - NoFace", vec!["fpc_on", "ingame_face.toml"]),
    ] {
        for marker in ["fpc_on", "ingame_face.toml"] {
            let expected = markers.contains(&marker);
            assert_eq!(
                plan.markers.contains(&format!("{folder}/{marker}")),
                expected,
                "{folder}/{marker}"
            );
        }
    }
    assert!(plan.leftovers.contains("Boots/k0430 - EMPTY/boots.skl"));
    assert!(plan.folders[&3].boots_folder);
    assert!(plan.folders[&3].gloves_folder);
    assert!(plan.folders[&4].boots_folder);
    // `EMPTY` names nobody: 04's name fell to the save's.
    assert_eq!(plan.folders[&4].path, "Players/04 - NoFace");
}

#[test]
fn a_stock_item_is_never_missing() {
    // Stock IDs (at or under 100) are never missing: the unworn folder
    // beside them pairs nothing and drops as a leftover. Boots 100, the
    // last stock ID, so the boundary itself is held.
    let files = files(&["Boots/k2701 - Other/boots.fmdl"]);
    let roster = wearing(&[(5, ("SaveA", 100, 3))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.findings
            .iter()
            .all(|m| !m.code.code.starts_with("wearer_by_")),
        "{:?}",
        plan.findings
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "custom_model_unpaired"),
        "{:?}",
        plan.findings
    );
    assert!(plan.leftovers.contains("Boots/k2701 - Other/boots.fmdl"));
}

#[test]
fn a_refused_item_folders_files_are_consumed() {
    // The second `k0430` is refused `id_taken` as a whole folder: its
    // files are still consumed, or the fallback reports each of them
    // again on top of the folder finding.
    let plan = plan_folders(&files(&[
        "Boots/k0430 - A/x.model",
        "Boots/k0430 - B/x.model",
    ]));
    let finding = finding_at(&plan, "unmigrated_content", "Boots/k0430 - B");
    assert_eq!(
        finding.context,
        [
            ("reason".to_owned(), "id_taken".to_owned()),
            ("other".to_owned(), "Boots/k0430 - A".to_owned()),
        ]
    );
    assert!(plan.consumed.contains("Boots/k0430 - B/x.model"));
}
