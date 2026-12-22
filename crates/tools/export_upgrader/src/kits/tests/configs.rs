use super::*;

#[test]
fn a_classify_unknown_file_in_kit_configs_is_a_leftover() {
    // Step 10's stray rule wherever it sits: `notes.doc` is no `.txt`
    // note, `notes.txt` is unmigrated content — its name is no config
    // name.
    let plan = plan(
        &[
            "kit configs/XXX_DEF_1st_realUni.bin",
            "kit configs/notes.doc",
            "kit configs/notes.txt",
        ],
        &[("kit configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST)],
    );
    assert!(plan.leftovers.contains("kit configs/notes.doc"));
    assert!(!plan.consumed.contains("kit configs/notes.doc"));
    assert!(plan.consumed.contains("kit configs/notes.txt"));
    assert!(!plan.leftovers.contains("kit configs/notes.txt"));
    let finding = plan
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "unmigrated_content")
        .expect("unmigrated_content expected");
    assert_eq!(
        finding.scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("kit configs/notes.txt")
        }
    );
    assert_eq!(
        finding.context,
        [("reason".to_owned(), "config_name_invalid".to_owned())]
    );
}

#[test]
fn the_config_name_grammar() {
    for (name, expected) in [
        ("XXX_DEF_1st_realUni.bin", Some(KitSlot::P1)),
        ("714_def_2nd_realuni.bin", Some(KitSlot::P2)),
        ("XXX_DEF_GK1st_realUni.bin", Some(KitSlot::G1)),
        ("XXX_DEF_GK2nd_realUni.bin", None),
        ("XXX_DEF_10th_realUni.bin", None),
        ("XXX-DEF_1st_realUni.bin", None),
        ("XXX_DEF_1st_realUni.txt", None),
        ("XX_DEF_1st_realUni.bin", None),
    ] {
        assert_eq!(config_slot(name), expected, "{name}");
    }
}

#[test]
fn a_goalkeeper_config_past_the_first_is_a_leftover() {
    // `GK2nd` … `GK9th`, letter case aside, are the config names a
    // second or later goalkeeper kit carries (step 10); `GK1st` reads
    // a slot, `GK10th` and any other refused name stay for the
    // fallback.
    for (name, expected) in [
        ("XXX_DEF_GK2nd_realUni.bin", true),
        ("714_def_gk9th_realuni.bin", true),
        ("XXX_DEF_GK1st_realUni.bin", false),
        ("XXX_DEF_GK10th_realUni.bin", false),
        ("XXX_DEF_1st_realUni.bin", false),
        ("XXX_DEF_GK2nd.bin", false),
    ] {
        assert_eq!(gk_config_beyond_first(name), expected, "{name}");
    }
    let plan = plan(
        &["Kit Configs/XXX_DEF_GK2nd_realUni.bin"],
        &[("Kit Configs/XXX_DEF_GK2nd_realUni.bin", CONFIG_GK1ST)],
    );
    assert!(
        plan.leftovers
            .contains("Kit Configs/XXX_DEF_GK2nd_realUni.bin")
    );
    assert!(
        !plan
            .consumed
            .contains("Kit Configs/XXX_DEF_GK2nd_realUni.bin")
    );
    assert!(plan.written.is_empty());
}

#[test]
fn a_root_and_a_subfolder_config_with_equal_bytes_are_one() {
    let plan = plan(
        &[
            "Kit Configs/714/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_1st_realUni.bin",
        ],
        &[
            ("Kit Configs/714/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
        ],
    );
    assert_eq!(
        plan.written,
        vec![("Kits/p1/config.toml".to_owned(), expected_toml(CONFIG_1ST))]
    );
    for file in [
        "Kit Configs/714/XXX_DEF_1st_realUni.bin",
        "Kit Configs/XXX_DEF_1st_realUni.bin",
    ] {
        assert!(plan.consumed.contains(file), "{file}");
    }
    assert!(
        !plan
            .findings
            .iter()
            .any(|m| m.code.code.as_ref() == "unmigrated_content"),
        "nothing was lost with the second file: {:?}",
        plan.findings
    );
}

#[test]
fn a_second_config_of_a_slot_with_other_bytes_is_unmigrated_content() {
    let plan = plan(
        &[
            "Kit Configs/714/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_1st_realUni.bin",
        ],
        &[
            ("Kit Configs/714/XXX_DEF_1st_realUni.bin", CONFIG_2ND),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
        ],
    );
    // The root's is the kit's whatever order the listing puts them in;
    // the second is unmigrated, `other` naming the kept config.
    assert_eq!(
        plan.written,
        vec![("Kits/p1/config.toml".to_owned(), expected_toml(CONFIG_1ST))]
    );
    assert!(
        plan.consumed
            .contains("Kit Configs/714/XXX_DEF_1st_realUni.bin")
    );
    assert!(
        plan.consumed
            .contains("Kit Configs/XXX_DEF_1st_realUni.bin")
    );
    let finding = plan
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "unmigrated_content")
        .expect("unmigrated_content expected");
    assert_eq!(
        finding.scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Kit Configs/714/XXX_DEF_1st_realUni.bin")
        }
    );
    assert_eq!(
        finding.context,
        [
            ("reason".to_owned(), "config_taken".to_owned()),
            (
                "other".to_owned(),
                "Kit Configs/XXX_DEF_1st_realUni.bin".to_owned()
            ),
        ]
    );
}

#[test]
fn the_first_root_config_of_a_slot_by_path_is_the_kits() {
    let plan = plan(
        &[
            "Kit Configs/714_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_1st_realUni.bin",
        ],
        &[
            ("Kit Configs/714_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_2ND),
        ],
    );
    assert_eq!(plan.written[0].1, expected_toml(CONFIG_1ST));
    assert!(
        plan.consumed
            .contains("Kit Configs/XXX_DEF_1st_realUni.bin")
    );
    // The second of the slot is unmigrated, `other` the kept config.
    let finding = plan
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "unmigrated_content")
        .expect("unmigrated_content expected");
    assert_eq!(
        finding.context,
        [
            ("reason".to_owned(), "config_taken".to_owned()),
            (
                "other".to_owned(),
                "Kit Configs/714_DEF_1st_realUni.bin".to_owned()
            ),
        ]
    );
}

#[test]
fn a_config_deeper_than_one_subfolder_is_unmigrated_content() {
    let plan = plan(
        &["Kit Configs/a/b/XXX_DEF_1st_realUni.bin"],
        &[("Kit Configs/a/b/XXX_DEF_1st_realUni.bin", CONFIG_1ST)],
    );
    assert!(plan.written.is_empty());
    assert!(
        plan.consumed
            .contains("Kit Configs/a/b/XXX_DEF_1st_realUni.bin")
    );
    assert_eq!(plan.findings.len(), 1, "{:?}", plan.findings);
    assert_eq!(
        plan.findings[0].context,
        [("reason".to_owned(), "config_too_deep".to_owned())]
    );
}

#[test]
fn a_config_that_does_not_decode_is_unmigrated_content() {
    let plan = plan(
        &["Kit Configs/XXX_DEF_2nd_realUni.bin"],
        &[("Kit Configs/XXX_DEF_2nd_realUni.bin", b"bad cfg")],
    );
    assert_eq!(plan.findings.len(), 1, "{:?}", plan.findings);
    let finding = &plan.findings[0];
    assert_eq!(finding.code.code.as_ref(), "unmigrated_content");
    assert_eq!(
        finding.context,
        vec![
            ("reason".to_owned(), "config_undecodable".to_owned()),
            (
                "error".to_owned(),
                "kit config is 7 bytes, expected 120".to_owned()
            ),
        ]
    );
    assert_eq!(
        finding.scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Kit Configs/XXX_DEF_2nd_realUni.bin")
        }
    );
    assert!(
        plan.consumed
            .contains("Kit Configs/XXX_DEF_2nd_realUni.bin")
    );
    assert!(plan.written.is_empty());
}

#[test]
fn a_decode_failure_leaves_the_slot_to_the_next_config() {
    let plan = plan(
        &[
            "Kit Configs/714/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_1st_realUni.bin",
        ],
        &[
            ("Kit Configs/714/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", b"bad cfg"),
        ],
    );
    // The root's failed to decode; the subfolder's becomes the kit's.
    assert_eq!(
        plan.written,
        vec![("Kits/p1/config.toml".to_owned(), expected_toml(CONFIG_1ST))]
    );
    assert!(
        plan.consumed
            .contains("Kit Configs/XXX_DEF_1st_realUni.bin")
    );
    assert!(
        plan.consumed
            .contains("Kit Configs/714/XXX_DEF_1st_realUni.bin")
    );
    // Input-path order: the surviving config's warning on `714/`'s file,
    // then the root file's decode failure.
    assert_eq!(plan.findings.len(), 2, "{:?}", plan.findings);
    assert_eq!(
        plan.findings[0].code.code.as_ref(),
        "config_without_kit_entry"
    );
    assert_eq!(plan.findings[1].code.code.as_ref(), "unmigrated_content");
    assert_eq!(
        plan.findings[1].context[0],
        ("reason".to_owned(), "config_undecodable".to_owned())
    );
}

#[test]
fn an_unreadable_kit_entry_keeps_its_slot_for_the_later_entries() {
    // The first player entry's colors do not read: it is unmigrated
    // content, but its slot still counts — the second entry's colors
    // land on `p2`, and `p1`'s config is no `config_without_kit_entry`.
    let plan = plan_note(
        &["Kit Configs/XXX_DEF_1st_realUni.bin"],
        &[("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST)],
        (
            "co Note.txt",
            "Kit Colours:\n- 1st player: not colors\n- 2nd player: 30 30 30 - 250 250 250\n",
        ),
    );
    assert_eq!(
        plan.written,
        vec![
            ("Kits/p1/config.toml".to_owned(), expected_toml(CONFIG_1ST)),
            (
                "Kits/p2/colors.txt".to_owned(),
                b"30 30 30\n250 250 250\n".to_vec()
            ),
        ]
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code.as_ref() != "config_without_kit_entry"),
        "{:?}",
        plan.findings
    );
    let unreadable = plan
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "unmigrated_content")
        .expect("unmigrated_content expected");
    assert_eq!(
        unreadable.context,
        [
            ("reason".to_owned(), "colors_unreadable".to_owned()),
            ("line".to_owned(), "- 1st player: not colors".to_owned()),
        ]
    );
}

#[test]
fn a_configs_read_failure_is_reported_and_the_next_candidate_decides() {
    let files: Vec<String> = [
        "Kit Configs/714/XXX_DEF_1st_realUni.bin",
        "Kit Configs/XXX_DEF_1st_realUni.bin",
    ]
    .iter()
    .map(|file| (*file).to_owned())
    .collect();
    let plan = kit_folders(&files, PesVersion::Pes21, None, false, |path| {
        if path == "Kit Configs/XXX_DEF_1st_realUni.bin" {
            Err(SourceFailure {
                path: path.to_owned(),
                error: "denied".to_owned(),
            })
        } else {
            Ok(CONFIG_1ST.to_vec())
        }
    });
    // The subfolder's decides p1; the root file's read failure is
    // reported and the file consumed.
    assert_eq!(plan.written[0].0, "Kits/p1/config.toml");
    assert!(
        plan.consumed
            .contains("Kit Configs/XXX_DEF_1st_realUni.bin")
    );
    assert!(
        plan.consumed
            .contains("Kit Configs/714/XXX_DEF_1st_realUni.bin")
    );
    // Input-path order: `714/`'s warning (its config survives), then the
    // root file's `source_read_failed`.
    let failed: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code.as_ref() == "source_read_failed")
        .collect();
    assert_eq!(failed.len(), 1, "{:?}", plan.findings);
    assert_eq!(failed[0].disposition, Disposition::DropFile);
    assert_eq!(
        failed[0].scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Kit Configs/XXX_DEF_1st_realUni.bin")
        }
    );
}
