use super::*;

#[test]
fn the_slot_is_two_digits_making_01_to_23() {
    for (name, accepted) in [
        ("XXX01", true),
        ("XXX15", true),
        ("71416", true),
        ("XXX23", true),
        ("XXX00", false),
        ("XXX24", false),
        ("XXXab", false),
        ("XX15", false),
        ("ab15x", false),
    ] {
        let plan = plan_with_bytes(
            &files(&[&format!("Faces/{name}/face.fmdl")]),
            None,
            Engine::Fox,
            &[],
        );
        assert_eq!(
            plan.copies.is_empty(),
            !accepted,
            "{name}: {:?}",
            plan.findings
        );
        if !accepted {
            assert!(plan.consumed.contains(&format!("Faces/{name}/face.fmdl")));
            assert_eq!(
                plan.findings[0].scope,
                Scope::Folder {
                    export_id: INPUT,
                    path: ScopePath::new(&format!("Faces/{name}")).unwrap()
                },
                "{name}"
            );
            assert_eq!(
                plan.findings[0].context,
                [("reason".to_owned(), "slot_invalid".to_owned())],
                "{name}"
            );
        }
    }
}

#[test]
fn the_first_folder_of_a_slot_by_name_is_kept() {
    let plan = plan_folders(&files(&[
        "Faces/XXX15 - Alpha/face.fmdl",
        "Faces/XXX15 - Beta/face.fmdl",
    ]));
    let refused: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "unmigrated_content")
        .collect();
    assert_eq!(refused.len(), 1);
    assert_eq!(
        refused[0].scope,
        Scope::Folder {
            export_id: INPUT,
            path: ScopePath::new("Faces/XXX15 - Beta").unwrap()
        }
    );
    // The second of one slot: `other` names the kept folder's input path.
    assert_eq!(
        refused[0].context,
        [
            ("reason".to_owned(), "slot_taken".to_owned()),
            ("other".to_owned(), "Faces/XXX15 - Alpha".to_owned()),
        ]
    );
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to.starts_with("Players/15 - Alpha/"))
    );
    assert!(!plan.copies.iter().any(|(_, to)| to.contains("Beta")));
}

#[test]
fn the_name_comes_from_the_face_folder_then_the_save_then_the_number() {
    // The face folder's own name part wins over the save's.
    let list = files(&["Faces/XXX09 - FaceName/face.fmdl"]);
    let plan = plan_with_bytes(&list, Some(&roster(&[(9, "SaveName")])), Engine::Fox, &[]);
    assert_eq!(plan.copies[0].1, "Players/09 - FaceName/face.fmdl");
    // Without a name part the save's name is taken.
    let list = files(&["Faces/XXX09/face.fmdl"]);
    let plan = plan_with_bytes(&list, Some(&roster(&[(9, "SaveName")])), Engine::Fox, &[]);
    assert_eq!(plan.copies[0].1, "Players/09 - SaveName/face.fmdl");
    // With neither, the number alone names the folder.
    let plan = plan_folders(&list);
    assert_eq!(plan.copies[0].1, "Players/09/face.fmdl");
    // A name part that cleans to nothing is absent too.
    let list = files(&["Faces/XXX09 -   ./face.fmdl"]);
    let plan = plan_folders(&list);
    assert_eq!(plan.copies[0].1, "Players/09/face.fmdl");
}

#[test]
fn a_cleaned_name_is_always_a_valid_segment() {
    for (input, expected) in [
        ("Snuffy", Some("Snuffy")),
        ("T.O.M.", Some("T.O.M")),
        ("a:b?c", Some("abc")),
        ("a<b>c", Some("abc")),
        ("a\"b|c", Some("abc")),
        ("a*b", Some("ab")),
        ("a/b\\c", Some("abc")),
        ("a b ", Some("a b")),
        ("> tfw", Some("tfw")),
        ("x  .  ", Some("x")),
        ("...", None),
        ("   ", None),
    ] {
        let cleaned = clean_folder_name(input);
        assert_eq!(cleaned.as_deref(), expected, "{input:?}");
        if let Some(cleaned) = &cleaned {
            assert!(ScopePath::new(cleaned).is_ok(), "{cleaned:?}");
        }
    }
}

#[test]
fn either_marker_spelling_becomes_one_ingame_face_toml() {
    for names in [
        vec!["ingame_face"],
        vec!["ingame_face.txt"],
        vec!["ingame_face", "ingame_face.txt"],
    ] {
        let files: Vec<String> = names
            .iter()
            .map(|name| format!("Faces/XXX05 - A/{name}"))
            .chain(std::iter::once("Faces/XXX05 - A/face.fmdl".to_owned()))
            .collect();
        let plan = plan_folders(&files);
        assert_eq!(
            plan.markers,
            ["Players/05 - A/ingame_face.toml".to_owned()],
            "{names:?}"
        );
        assert!(!plan.copies.iter().any(|(_, to)| to.contains("ingame_face")));
        assert!(
            plan.consumed
                .contains(&format!("Faces/XXX05 - A/{}", names[0]))
        );
    }
}

#[test]
fn one_portrait_is_renamed_and_two_are_reported_as_named() {
    let list = files(&[
        "Faces/XXX15 - A/x_portrait.dds",
        "Faces/XXX15 - A/face.fmdl",
    ]);
    let plan = plan_folders(&list);
    assert!(plan.copies.contains(&(
        "Faces/XXX15 - A/x_portrait.dds".to_owned(),
        "Players/15 - A/portrait.dds".to_owned()
    )));
    // Step 7's comparison map: the renamed portrait alone gives an
    // entry; two portraits as named give none.
    assert_eq!(
        plan.portraits.get(&15),
        Some(&"Faces/XXX15 - A/x_portrait.dds".to_owned())
    );
    let list = files(&[
        "Faces/XXX16 - A/portrait.dds",
        "Faces/XXX16 - A/alt_portrait.dds",
    ]);
    let plan = plan_folders(&list);
    let reported: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "unmigrated_content")
        .collect();
    assert_eq!(reported.len(), 2);
    // Each names the other candidate's input path.
    assert_eq!(
        reported[0].context,
        [
            ("reason".to_owned(), "portrait_taken".to_owned()),
            (
                "other".to_owned(),
                "Faces/XXX16 - A/alt_portrait.dds".to_owned()
            ),
        ]
    );
    assert_eq!(
        reported[1].context,
        [
            ("reason".to_owned(), "portrait_taken".to_owned()),
            (
                "other".to_owned(),
                "Faces/XXX16 - A/portrait.dds".to_owned()
            ),
        ]
    );
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Players/16 - A/portrait.dds")
    );
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Players/16 - A/alt_portrait.dds")
    );
    assert!(!plan.portraits.contains_key(&16));
}

#[test]
fn an_empty_roster_slot_is_a_warning_and_the_folder_still_forms() {
    let files = files(&["Faces/XXX23 - Pinto/face.fmdl"]);
    let plan = plan_with_bytes(&files, Some(&roster(&[])), Engine::Fox, &[]);
    let warning = plan
        .findings
        .iter()
        .find(|m| m.code.code == "roster_slot_empty")
        .expect("roster_slot_empty expected");
    assert_eq!(warning.severity, Severity::Warning);
    assert_eq!(warning.disposition, Disposition::Keep);
    assert_eq!(warning.context, vec![("slot".to_owned(), "23".to_owned())]);
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to.starts_with("Players/23 - Pinto/"))
    );
}

#[test]
fn a_file_below_a_subfolder_of_another_top_folder_is_not_planned() {
    // A file below `Other/` is not a face folder's.
    let plan = plan_folders(&files(&[
        "Faces/XXX15 - A/face.fmdl",
        "Other/docs/readme.txt",
    ]));
    let scopes: Vec<String> = plan
        .findings
        .iter()
        .map(|m| match &m.scope {
            Scope::Folder { path, .. } | Scope::File { path, .. } => path.as_str().to_owned(),
            Scope::Run | Scope::Export { .. } | Scope::RosterEntry { .. } => String::new(),
        })
        .collect();
    let path = "Other/docs/readme.txt";
    assert!(!plan.consumed.contains(path), "{path}");
    assert!(
        !plan.copies.iter().any(|(_, to)| to.contains(path)),
        "{path}"
    );
    assert!(scopes.iter().all(|s| s != path), "{path}: {scopes:?}");
    assert_eq!(plan.copies.len(), 1);
}
