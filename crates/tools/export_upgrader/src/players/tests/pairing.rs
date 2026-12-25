use super::*;

#[test]
fn an_unworn_folder_named_for_a_player_pairs_his_unclaimed_id() {
    // A rostered player's worn custom ID (above 100) no folder of the
    // kind carries: the one unworn folder named after him is his, the
    // warning naming the folder, the slot and the save's ID.
    let files = files(&[
        "Faces/XXX05 - BANISHED/face.fmdl",
        "Boots/k2952 - BANISHED/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveName", 2552, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Players/05 - BANISHED/boots.fmdl"),
        "{:?}",
        plan.copies
    );
    assert!(!plan.leftovers.contains("Boots/k2952 - BANISHED/boots.fmdl"));
    let [worn] = plan.worn.as_slice() else {
        panic!("one worn folder: {:?}", plan.worn)
    };
    assert_eq!(worn.id, 2952, "the folder's own ID, not the save's");
    assert_eq!(worn.wearers, [5]);
    let finding = plan
        .findings
        .iter()
        .find(|m| m.code.code == "wearer_by_name")
        .expect("wearer_by_name expected");
    assert_eq!(finding.severity, Severity::Warning);
    assert_eq!(finding.disposition, Disposition::Keep);
    assert_eq!(
        finding.scope,
        Scope::Folder {
            export_id: INPUT,
            path: ScopePath::new("Boots/k2952 - BANISHED").unwrap()
        }
    );
    assert_eq!(
        finding.context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("id".to_owned(), "2552".to_owned()),
        ]
    );
}

#[test]
fn the_name_rule_reads_all_three_wearer_names() {
    // One missing boots ID beside two unworn boots folders: the counts
    // differ, so the order rule cannot pair and only the name rule can —
    // each case through a different one of its names (the face folder's
    // whole name, its name part, the save name).
    for (paths, roster, folder, slot, id, leftover) in [
        (
            vec![
                "Faces/81514- LET ME DEFEND/face.fmdl",
                "Boots/k2964 - 81514- LET ME DEFEND/boots.fmdl",
                "Boots/k2965 - Other/boots.fmdl",
            ],
            wearing(&[(14, ("SaveA", 2564, 0))]),
            "Boots/k2964 - 81514- LET ME DEFEND",
            "14",
            "2564",
            "Boots/k2965 - Other/boots.fmdl",
        ),
        (
            vec![
                "Faces/XXX05 - Ann/face.fmdl",
                "Boots/k2999 - Ann/boots.fmdl",
                "Boots/k2998 - Other/boots.fmdl",
            ],
            wearing(&[(5, ("SaveA", 2500, 0))]),
            "Boots/k2999 - Ann",
            "05",
            "2500",
            "Boots/k2998 - Other/boots.fmdl",
        ),
        (
            vec![
                "Boots/k2999 - Bob/boots.fmdl",
                "Boots/k2998 - Other/boots.fmdl",
            ],
            wearing(&[(5, ("Bob", 2500, 0))]),
            "Boots/k2999 - Bob",
            "05",
            "2500",
            "Boots/k2998 - Other/boots.fmdl",
        ),
    ] {
        let plan = plan_with_bytes(&files(&paths), Some(&roster), Engine::Fox, &[]);
        assert_eq!(
            finding_at(&plan, "wearer_by_name", folder).context,
            [
                ("slot".to_owned(), slot.to_owned()),
                ("id".to_owned(), id.to_owned()),
            ],
            "{folder}"
        );
        assert!(
            plan.leftovers.contains(leftover),
            "{leftover}: {:?}",
            plan.leftovers
        );
        assert!(
            plan.findings
                .iter()
                .all(|m| m.code.code != "custom_model_unpaired"),
            "{folder}: {:?}",
            plan.findings
        );
    }
}

#[test]
fn two_unworn_folders_of_one_name_refuse_the_missing_id() {
    // Two candidates for one player: nothing pairs by name, and the
    // missing ID left beside unworn folders is `custom_model_unpaired`.
    let files = files(&[
        "Faces/XXX05 - BANISHED/face.fmdl",
        "Boots/k2952 - BANISHED/boots.fmdl",
        "Boots/k2953 - banished/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveName", 2552, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    for folder in ["k2952 - BANISHED", "k2953 - banished"] {
        assert!(
            plan.leftovers
                .contains(&format!("Boots/{folder}/boots.fmdl")),
            "{folder}"
        );
    }
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "wearer_by_name")
    );
    let refused = plan
        .findings
        .iter()
        .find(|m| m.code.code == "custom_model_unpaired")
        .expect("custom_model_unpaired expected");
    assert_eq!(refused.severity, Severity::Error);
    assert_eq!(
        refused.context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("key".to_owned(), "boots_id".to_owned()),
            ("id".to_owned(), "2552".to_owned()),
        ]
    );
    assert!(
        !plan.copies.iter().any(|(_, to)| to.ends_with("boots.fmdl")),
        "{:?}",
        plan.copies
    );
}

#[test]
fn the_number_rule_runs_across_kinds_in_either_direction() {
    // A folder paired in one kind lets an unworn same-numbered folder
    // of the other kind take its ID, whether the first pairing was
    // boots or gloves: `k2701` follows `g2701` (2700 missing in boots)
    // and `g2802` follows `k2802` (2800 missing in gloves).
    let files = files(&[
        "Faces/XXX05 - Alpha/face.fmdl",
        "Faces/XXX06 - Beta/face.fmdl",
        "Gloves/g2701 - Alpha/glove_l.fmdl",
        "Boots/k2701 - Other/boots.fmdl",
        "Boots/k2802 - Beta/boots.fmdl",
        "Gloves/g2802 - Other/glove_l.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveA", 2700, 2700)), (6, ("SaveB", 2800, 2800))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    for (folder, code, context) in [
        (
            "Gloves/g2701 - Alpha",
            "wearer_by_name",
            vec![
                ("slot".to_owned(), "05".to_owned()),
                ("id".to_owned(), "2700".to_owned()),
            ],
        ),
        (
            "Boots/k2802 - Beta",
            "wearer_by_name",
            vec![
                ("slot".to_owned(), "06".to_owned()),
                ("id".to_owned(), "2800".to_owned()),
            ],
        ),
        (
            "Boots/k2701 - Other",
            "wearer_by_number",
            vec![
                ("slot".to_owned(), "05".to_owned()),
                ("id".to_owned(), "2700".to_owned()),
                ("from".to_owned(), "Gloves/g2701 - Alpha".to_owned()),
            ],
        ),
        (
            "Gloves/g2802 - Other",
            "wearer_by_number",
            vec![
                ("slot".to_owned(), "06".to_owned()),
                ("id".to_owned(), "2800".to_owned()),
                ("from".to_owned(), "Boots/k2802 - Beta".to_owned()),
            ],
        ),
    ] {
        assert_eq!(finding_at(&plan, code, folder).context, context, "{folder}");
    }
    for (folder, names) in [
        ("Players/05 - Alpha", vec!["glove_l.fmdl", "boots.fmdl"]),
        ("Players/06 - Beta", vec!["boots.fmdl", "glove_l.fmdl"]),
    ] {
        for name in names {
            assert!(
                plan.copies
                    .iter()
                    .any(|(_, to)| to == &format!("{folder}/{name}")),
                "{folder}/{name}: {:?}",
                plan.copies
            );
        }
    }
}

#[test]
fn the_order_rule_waits_for_the_number_rule() {
    // `k2999 - Ann` pairs by name; `g2999` follows it by number while
    // its kind still holds two missing IDs and two unworn folders —
    // the order rule must not fire first, or `g2999` would take 2601
    // by rank instead of 2500 by `from`.
    let files = files(&[
        "Faces/XXX05 - Ann/face.fmdl",
        "Faces/XXX06 - Bob/face.fmdl",
        "Boots/k2999 - Ann/boots.fmdl",
        "Gloves/g2999 - Other/glove_l.fmdl",
        "Gloves/g2998 - Other/glove_l.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveA", 2500, 2500)), (6, ("SaveB", 0, 2601))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert_eq!(
        finding_at(&plan, "wearer_by_number", "Gloves/g2999 - Other").context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("id".to_owned(), "2500".to_owned()),
            ("from".to_owned(), "Boots/k2999 - Ann".to_owned()),
        ]
    );
    assert_eq!(
        finding_at(&plan, "wearer_by_order", "Gloves/g2998 - Other").context,
        [
            ("slot".to_owned(), "06".to_owned()),
            ("id".to_owned(), "2601".to_owned()),
        ]
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "custom_model_unpaired"),
        "{:?}",
        plan.findings
    );
}

#[test]
fn the_pairing_rounds_repeat_until_neither_kind_pairs() {
    // Round 1 pairs `g2701` by order — the gloves' one missing ID to
    // their one unworn folder — while the boots, one missing ID
    // beside two unworn folders, pair nothing; round 2's number rule
    // then has `k2701` follow `g2701`. A single pass would leave the
    // boots' ID beside `k2702` and refuse.
    let files = files(&[
        "Faces/XXX05 - Ann/face.fmdl",
        "Gloves/g2701 - Other/glove_l.fmdl",
        "Boots/k2701 - Other/boots.fmdl",
        "Boots/k2702 - Other/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveA", 2500, 2500))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert_eq!(
        finding_at(&plan, "wearer_by_order", "Gloves/g2701 - Other").context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("id".to_owned(), "2500".to_owned()),
        ]
    );
    assert_eq!(
        finding_at(&plan, "wearer_by_number", "Boots/k2701 - Other").context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("id".to_owned(), "2500".to_owned()),
            ("from".to_owned(), "Gloves/g2701 - Other".to_owned()),
        ]
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "custom_model_unpaired"),
        "{:?}",
        plan.findings
    );
    assert!(plan.leftovers.contains("Boots/k2702 - Other/boots.fmdl"));
}

#[test]
fn a_missing_id_the_other_kind_numbers_is_not_worn_and_outside_the_order() {
    // Slot 05's gloves 2780 is a boots folder's number: no custom
    // gloves, claimed as `not_worn` for `custom_model_not_worn`, and it
    // counts toward neither side of the order rule — which still pairs
    // 3000 to `g2999`.
    let files = files(&[
        "Faces/XXX05 - Ann/face.fmdl",
        "Faces/XXX06 - Bob/face.fmdl",
        "Boots/k2780 - A/boots.fmdl",
        "Gloves/g2999 - Other/glove_l.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveA", 0, 2780)), (6, ("SaveB", 0, 3000))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(plan.not_worn.contains(&(ItemKind::Gloves, 2780)));
    let finding = plan
        .findings
        .iter()
        .find(|m| m.code.code == "wearer_by_order")
        .expect("wearer_by_order expected");
    assert_eq!(
        finding.context,
        [
            ("slot".to_owned(), "06".to_owned()),
            ("id".to_owned(), "3000".to_owned()),
        ]
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "custom_model_unpaired"),
        "{:?}",
        plan.findings
    );
    // `k2780` itself is worn by nobody: a leftover as ever.
    assert!(plan.leftovers.contains("Boots/k2780 - A/boots.fmdl"));
}

#[test]
fn the_order_rule_pairs_id_rank_to_folder_number_rank() {
    // `g567` lists after `g0999 - X` but numbers before it: the missing
    // IDs' sorted order meets the folder numbers', not the listing's —
    // 2800 to 567 (slot 06), 2900 to 999 (slot 05).
    let files = files(&["Gloves/g567/glove_l.fmdl", "Gloves/g0999 - X/glove_l.fmdl"]);
    let roster = wearing(&[(5, ("SaveA", 0, 2900)), (6, ("SaveB", 0, 2800))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    for (folder, slot, id) in [
        ("Gloves/g567", "06", "2800"),
        ("Gloves/g0999 - X", "05", "2900"),
    ] {
        assert_eq!(
            finding_at(&plan, "wearer_by_order", folder).context,
            [
                ("slot".to_owned(), slot.to_owned()),
                ("id".to_owned(), id.to_owned()),
            ],
            "{folder}"
        );
    }
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "custom_model_unpaired"),
        "{:?}",
        plan.findings
    );
}

#[test]
fn the_order_rule_counts_missing_ids_not_their_wearers() {
    // Two wearers of one missing ID beside one unworn folder: one ID to
    // one folder, so the order rule pairs it and both wear it shared.
    let files = files(&["Boots/k2701 - Other/boots.fmdl"]);
    let roster = wearing(&[(5, ("SaveA", 2500, 0)), (6, ("SaveB", 2500, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    let mut by_order: Vec<Vec<(String, String)>> = plan
        .findings
        .iter()
        .filter(|m| {
            m.code.code == "wearer_by_order"
                && matches!(
                    &m.scope,
                    Scope::Folder { path, .. } if path.as_str() == "Boots/k2701 - Other"
                )
        })
        .map(|m| m.context.clone())
        .collect();
    by_order.sort();
    assert_eq!(
        by_order,
        [
            [
                ("slot".to_owned(), "05".to_owned()),
                ("id".to_owned(), "2500".to_owned()),
            ],
            [
                ("slot".to_owned(), "06".to_owned()),
                ("id".to_owned(), "2500".to_owned()),
            ],
        ]
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "custom_model_unpaired"),
        "{:?}",
        plan.findings
    );
    // Both wear it: the shared `Boots/Other/`, a link in each folder.
    assert!(plan.copies.contains(&(
        "Boots/k2701 - Other/boots.fmdl".to_owned(),
        "Boots/Other/boots.fmdl".to_owned()
    )));
    for marker in [
        "Players/05 - Other/Other.boots",
        "Players/06 - Other/Other.boots",
    ] {
        assert!(plan.markers.contains(&marker.to_owned()), "{marker}");
    }
}

#[test]
fn the_name_rule_pairs_before_the_not_worn_check() {
    // The missing boots 2780 is a gloves folder's number — the "no
    // custom item" claim — but `k2999 - Ann` pairs it by name first, so
    // the player wears the folder instead.
    let files = files(&[
        "Faces/XXX05 - Ann/face.fmdl",
        "Boots/k2999 - Ann/boots.fmdl",
        "Gloves/g2780 - Other/glove_l.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveA", 2780, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert_eq!(
        finding_at(&plan, "wearer_by_name", "Boots/k2999 - Ann").context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("id".to_owned(), "2780".to_owned()),
        ]
    );
    assert!(!plan.not_worn.contains(&(ItemKind::Boots, 2780)));
}

#[test]
fn the_order_rule_needs_as_many_missing_ids_as_unworn_folders() {
    // Two missing boots IDs beside one unworn boots folder: the counts
    // differ so the order rule does not fire, each wearer is refused
    // his own ID, and the folder drops as a leftover.
    let files = files(&["Boots/k2701 - Other/boots.fmdl"]);
    let roster = wearing(&[(5, ("SaveA", 2500, 0)), (6, ("SaveB", 2600, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "wearer_by_order"),
        "{:?}",
        plan.findings
    );
    let mut refused: Vec<Vec<(String, String)>> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "custom_model_unpaired")
        .map(|m| m.context.clone())
        .collect();
    refused.sort();
    assert_eq!(
        refused,
        [
            [
                ("slot".to_owned(), "05".to_owned()),
                ("key".to_owned(), "boots_id".to_owned()),
                ("id".to_owned(), "2500".to_owned()),
            ],
            [
                ("slot".to_owned(), "06".to_owned()),
                ("key".to_owned(), "boots_id".to_owned()),
                ("id".to_owned(), "2600".to_owned()),
            ],
        ]
    );
    assert!(plan.leftovers.contains("Boots/k2701 - Other/boots.fmdl"));
}

#[test]
fn the_number_rule_needs_the_id_missing_of_its_own_kind() {
    // `k2452 - Ann` pairs the missing boots 2600 by name; `g2452`
    // shares its number, but no gloves ID is missing, so the number
    // rule does not fire and the folder drops as a leftover.
    let files = files(&[
        "Faces/XXX05 - Ann/face.fmdl",
        "Boots/k2452 - Ann/boots.fmdl",
        "Gloves/g2452 - Other/glove_l.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveA", 2600, 3))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert_eq!(
        finding_at(&plan, "wearer_by_name", "Boots/k2452 - Ann").context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("id".to_owned(), "2600".to_owned()),
        ]
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "wearer_by_number"),
        "{:?}",
        plan.findings
    );
    assert!(plan.leftovers.contains("Gloves/g2452 - Other/glove_l.fmdl"));
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "custom_model_unpaired"),
        "{:?}",
        plan.findings
    );
}

#[test]
fn a_folder_two_missing_ids_name_pairs_neither_by_name() {
    // Two missing boots IDs whose wearers' names fold to the one unworn
    // folder `k2999 - Bob`: the folder is claimed by both, so the name
    // rule pairs nothing and the order rule pairs rank to rank, each
    // pairing reported — never one ID silently overwriting the other's.
    let files = files(&[
        "Boots/k2999 - Bob/boots.fmdl",
        "Boots/k2998 - Other/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("Bob", 2500, 0)), (6, ("Bob", 2600, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "wearer_by_name"),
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
    assert_eq!(
        plan.findings
            .iter()
            .filter(|m| m.code.code == "wearer_by_order")
            .count(),
        2,
        "{:?}",
        plan.findings
    );
    assert!(plan.leftovers.is_empty(), "{:?}", plan.leftovers);
}

#[test]
fn a_folder_an_ambiguous_ids_wearers_also_name_pairs_neither_by_name() {
    // Missing boots 2500's wearers are named Ann and Bob, 2600's Bob:
    // `k2999 - Bob` is named by both IDs' wearers and `k2998 - Ann` by
    // 2500's alone — but 2500 names two folders, so the name rule pairs
    // nothing and the order rule pairs rank to rank.
    let files = files(&[
        "Boots/k2999 - Bob/boots.fmdl",
        "Boots/k2998 - Ann/boots.fmdl",
    ]);
    let roster = wearing(&[
        (5, ("Ann", 2500, 0)),
        (6, ("Bob", 2500, 0)),
        (7, ("Bob", 2600, 0)),
    ]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "wearer_by_name"),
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
    let mut by_order: Vec<Vec<(String, String)>> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "wearer_by_order")
        .map(|m| m.context.clone())
        .collect();
    by_order.sort();
    assert_eq!(
        by_order,
        [
            [
                ("slot".to_owned(), "05".to_owned()),
                ("id".to_owned(), "2500".to_owned()),
            ],
            [
                ("slot".to_owned(), "06".to_owned()),
                ("id".to_owned(), "2500".to_owned()),
            ],
            [
                ("slot".to_owned(), "07".to_owned()),
                ("id".to_owned(), "2600".to_owned()),
            ],
        ]
    );
    assert!(plan.leftovers.is_empty(), "{:?}", plan.leftovers);
}

#[test]
fn an_empty_wearer_name_pairs_no_unworn_folder() {
    // The face folder `XXX05` has no name part, so "" stands among the
    // missing ID's wearer names: kept in, it would match the unworn
    // folder whose name part folds to "" too (`k0430 - ---`), pairing
    // it where nothing should. A second unworn folder keeps the order
    // rule's counts apart, so only the name rule could pair `k0430`.
    let files = files(&[
        "Faces/XXX05/face.fmdl",
        "Boots/k0430 - ---/boots.fmdl",
        "Boots/k0500 - Other/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("SaveA", 2500, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "wearer_by_name"),
        "{:?}",
        plan.findings
    );
    let refused = plan
        .findings
        .iter()
        .find(|m| m.code.code == "custom_model_unpaired")
        .expect("custom_model_unpaired expected");
    assert_eq!(
        refused.context,
        [
            ("slot".to_owned(), "05".to_owned()),
            ("key".to_owned(), "boots_id".to_owned()),
            ("id".to_owned(), "2500".to_owned()),
        ]
    );
    for file in [
        "Boots/k0430 - ---/boots.fmdl",
        "Boots/k0500 - Other/boots.fmdl",
    ] {
        assert!(plan.leftovers.contains(file), "{file}");
    }
}
