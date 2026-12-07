use super::*;

#[test]
fn loose_mode_pairs_each_id_by_its_position_in_the_block() {
    // Step 11: the lowest boots ID 0128 infers the 126 block, so 0128 is
    // slot 03 and 0130 slot 05; 0149 and 0155 (positions 24 and 30) name
    // nobody and are unmigrated as whole folders.
    let files = files(&[
        "Faces/XXX03 - Ann/face.fmdl",
        "Boots/k0128 - Rex/boots.fmdl",
        "Boots/k0130/boots.fmdl",
        "Boots/k0149/boots.fmdl",
        "Boots/k0155/boots.fmdl",
    ]);
    let plan = plan_with_bytes(&files, None, Engine::Fox, &[]);
    for (from, to) in [
        (
            "Boots/k0128 - Rex/boots.fmdl",
            "Players/03 - Ann/boots.fmdl",
        ),
        ("Boots/k0130/boots.fmdl", "Players/05/boots.fmdl"),
    ] {
        assert!(
            plan.copies.contains(&(from.to_owned(), to.to_owned())),
            "{from} → {to}: {:?}",
            plan.copies
        );
    }
    for refused in ["k0149", "k0155"] {
        assert!(
            !plan.copies.iter().any(|(from, _)| from.contains(refused)),
            "{refused}"
        );
    }
    // Slot 05 has no face folder: the bare marker; 03 - Ann's own face
    // means none.
    assert!(
        plan.markers
            .contains(&"Players/05/ingame_face.toml".to_owned())
    );
    assert!(
        !plan
            .markers
            .contains(&"Players/03 - Ann/ingame_face.toml".to_owned())
    );
    let unmigrated: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "unmigrated_content")
        .collect();
    assert_eq!(unmigrated.len(), 2, "{:?}", plan.findings);
    for (finding, folder) in unmigrated.iter().zip(["Boots/k0149", "Boots/k0155"]) {
        assert_eq!(finding.disposition, Disposition::DropFolder);
        assert_eq!(
            finding.scope,
            Scope::Folder {
                export_id: INPUT,
                path: ScopePath::new(folder).unwrap()
            }
        );
        assert_eq!(
            finding.context,
            [("reason".to_owned(), "loose_unplaceable".to_owned())]
        );
    }
    // Each assumed pairing is reported on its item folder.
    let assumed: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "wearer_assumed")
        .collect();
    assert_eq!(assumed.len(), 2, "{:?}", plan.findings);
    for (finding, (folder, context)) in assumed.iter().zip([
        (
            "Boots/k0128 - Rex",
            vec![
                ("id".to_owned(), "0128".to_owned()),
                ("slot".to_owned(), "03".to_owned()),
            ],
        ),
        (
            "Boots/k0130",
            vec![
                ("id".to_owned(), "0130".to_owned()),
                ("slot".to_owned(), "05".to_owned()),
            ],
        ),
    ]) {
        assert_eq!(finding.severity, Severity::Info);
        assert_eq!(finding.disposition, Disposition::Keep);
        assert_eq!(
            finding.scope,
            Scope::Folder {
                export_id: INPUT,
                path: ScopePath::new(folder).unwrap()
            }
        );
        assert_eq!(finding.context, context);
    }
    assert!(plan.folders[&3].named);
    assert!(!plan.folders[&5].named);
}

#[test]
fn loose_mode_infers_each_kinds_block_from_its_own_lowest_id() {
    // Each kind's block comes from its own lowest ID: g0160's minimum
    // infers the 151 block, so it is player 10; sharing the boots' 126
    // block would put it past the block.
    let files = files(&["Boots/k0128/boots.fmdl", "Gloves/g0160/glove_l.fmdl"]);
    let plan = plan_with_bytes(&files, None, Engine::Fox, &[]);
    assert!(
        plan.copies.contains(&(
            "Boots/k0128/boots.fmdl".to_owned(),
            "Players/03/boots.fmdl".to_owned()
        )),
        "{:?}",
        plan.copies
    );
    assert!(
        plan.copies.contains(&(
            "Gloves/g0160/glove_l.fmdl".to_owned(),
            "Players/10/glove_l.fmdl".to_owned()
        )),
        "{:?}",
        plan.copies
    );
}

#[test]
fn loose_mode_block_bounds() {
    // The lowest ID 0101 infers the 101 block: positions 1 to 23 pair,
    // 24 and 25 are the block's spare positions, and 0126 falls past it.
    let files = files(&[
        "Boots/k0101/boots.fmdl",
        "Boots/k0123/boots.fmdl",
        "Boots/k0124/boots.fmdl",
        "Boots/k0125/boots.fmdl",
        "Boots/k0126/boots.fmdl",
    ]);
    let plan = plan_with_bytes(&files, None, Engine::Fox, &[]);
    for (from, to) in [
        ("Boots/k0101/boots.fmdl", "Players/01/boots.fmdl"),
        ("Boots/k0123/boots.fmdl", "Players/23/boots.fmdl"),
    ] {
        assert!(
            plan.copies.contains(&(from.to_owned(), to.to_owned())),
            "{from} → {to}: {:?}",
            plan.copies
        );
    }
    let unmigrated: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "unmigrated_content")
        .collect();
    let folders: Vec<String> = unmigrated
        .iter()
        .filter_map(|m| match &m.scope {
            Scope::Folder { path, .. } => Some(path.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(
        folders,
        [
            "Boots/k0124".to_owned(),
            "Boots/k0125".to_owned(),
            "Boots/k0126".to_owned()
        ]
    );
    for finding in unmigrated {
        assert_eq!(
            finding.context,
            [("reason".to_owned(), "loose_unplaceable".to_owned())]
        );
    }
}

#[test]
fn loose_mode_keeps_a_pre_fox_folder_shared_with_a_link() {
    // Pre-Fox never merges: the one assumed wearer links the shared
    // folder, named by its name part.
    let files = files(&[
        "Faces/XXX03 - Ann/face.xml",
        "Boots/k0128 - Rex/boots.model",
    ]);
    let plan = plan_with_bytes(&files, None, Engine::PreFox, &[]);
    assert!(
        plan.copies.contains(&(
            "Boots/k0128 - Rex/boots.model".to_owned(),
            "Boots/Rex/boots.model".to_owned()
        )),
        "{:?}",
        plan.copies
    );
    assert!(
        plan.markers
            .contains(&"Players/03 - Ann/Rex.boots".to_owned())
    );
}
