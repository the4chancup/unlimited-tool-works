use super::*;

#[test]
fn two_shared_folders_of_one_kind_sharing_a_name_resolve_by_lowest_id() {
    // `k0430 - Crocs` and `k0431 - crocs`, each worn by two: the lowest ID
    // keeps the name, the other takes its ID spelling.
    let files = files(&[
        "Boots/k0430 - Crocs/boots.fmdl",
        "Boots/k0431 - crocs/boots.fmdl",
    ]);
    let roster = wearing(&[
        (1, ("A", 430, 0)),
        (2, ("B", 430, 0)),
        (3, ("C", 431, 0)),
        (4, ("D", 431, 0)),
    ]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(plan.copies.iter().any(
        |(from, to)| from == "Boots/k0430 - Crocs/boots.fmdl" && to == "Boots/Crocs/boots.fmdl"
    ));
    assert!(plan.copies.iter().any(
        |(from, to)| from == "Boots/k0431 - crocs/boots.fmdl" && to == "Boots/k0431/boots.fmdl"
    ));
    // Their player folders take the worn folders' name parts (`Crocs`,
    // `crocs`), and each link follows its shared folder's name.
    for marker in [
        "Players/01 - Crocs/Crocs.boots",
        "Players/02 - Crocs/Crocs.boots",
        "Players/03 - crocs/k0431.boots",
        "Players/04 - crocs/k0431.boots",
    ] {
        assert!(plan.markers.contains(&marker.to_owned()), "{marker}");
    }
}

#[test]
fn two_same_named_shared_folders_merge_into_the_lowest_id_s_whatever_the_listing_order() {
    // `g567`'s three digits carry no name part, so it publishes `g0567`;
    // `g0600 - g0567` publishes the same and sorts first: the same-files
    // merge still goes into the lowest ID's files.
    let files = files(&[
        "Gloves/g0600 - g0567/glove_l.fmdl",
        "Gloves/g567/glove_l.fmdl",
    ]);
    let roster = wearing(&[(1, ("A", 0, 567)), (2, ("B", 0, 600))]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::PreFox,
        &[
            ("Gloves/g0600 - g0567/glove_l.fmdl", b"same"),
            ("Gloves/g567/glove_l.fmdl", b"same"),
        ],
    );
    assert_eq!(
        plan.copies,
        [(
            "Gloves/g567/glove_l.fmdl".to_owned(),
            "Gloves/g0567/glove_l.fmdl".to_owned()
        )]
    );
    // The link names the merged folder's name; slot 02's own folder
    // takes his worn folder's name part.
    for marker in [
        "Players/01 - A/g0567.gloves",
        "Players/02 - g0567/g0567.gloves",
    ] {
        assert!(plan.markers.contains(&marker.to_owned()), "{marker}");
    }
}

#[test]
fn a_byte_clash_keeps_the_item_folder_shared() {
    // Equal bytes merge silently; different bytes keep the folder shared
    // with `merge_kept_shared` naming it and its first clashing path.
    let files = files(&[
        "Faces/XXX05 - A/skin.dds",
        "Boots/k0430 - Crocs/skin.dds",
        "Boots/k0430 - Crocs/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("A", 430, 0))]);
    let equal = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Faces/XXX05 - A/skin.dds", b"same"),
            ("Boots/k0430 - Crocs/skin.dds", b"same"),
        ],
    );
    assert!(
        equal
            .copies
            .iter()
            .any(|(_, to)| to == "Players/05 - A/boots.fmdl")
    );
    assert_eq!(
        equal
            .copies
            .iter()
            .filter(|(_, to)| to == "Players/05 - A/skin.dds")
            .count(),
        1,
        "the equal path is kept once"
    );
    let differing = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Faces/XXX05 - A/skin.dds", b"mine"),
            ("Boots/k0430 - Crocs/skin.dds", b"theirs"),
        ],
    );
    let kept = differing
        .findings
        .iter()
        .find(|m| m.code.code == "merge_kept_shared")
        .expect("merge_kept_shared expected");
    assert_eq!(kept.severity, Severity::Info);
    assert_eq!(
        kept.context,
        vec![("path".to_owned(), "skin.dds".to_owned())]
    );
    assert_eq!(
        kept.scope,
        Scope::Folder {
            export_id: INPUT,
            path: ScopePath::new("Boots/k0430 - Crocs").unwrap()
        }
    );
    assert!(
        differing
            .copies
            .iter()
            .any(|(_, to)| to == "Boots/Crocs/skin.dds")
    );
    assert!(
        differing
            .markers
            .contains(&"Players/05 - A/Crocs.boots".to_owned())
    );
}

#[test]
fn two_spellings_of_one_kit_texture_clash_and_dedupe_as_written() {
    // `u0XXXp1.dds` and `u0792p1.dds` both write `kit1.dds` (the real
    // export's spellings): the merge compares the path as written, so
    // equal bytes keep the player folder's one copy and differing bytes
    // keep the item folder shared — never a `path_taken` at the output.
    let files = files(&[
        "Faces/XXX05 - A/u0XXXp1.dds",
        "Boots/k0430 - Crocs/u0792p1.dds",
        "Boots/k0430 - Crocs/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("A", 430, 0))]);
    let equal = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Faces/XXX05 - A/u0XXXp1.dds", b"same"),
            ("Boots/k0430 - Crocs/u0792p1.dds", b"same"),
        ],
    );
    assert!(
        equal
            .findings
            .iter()
            .all(|m| m.code.code != "merge_kept_shared"),
        "{:?}",
        equal.findings
    );
    assert_eq!(
        equal
            .copies
            .iter()
            .filter(|(_, to)| to == "Players/05 - A/u0XXXp1.dds")
            .count(),
        1,
        "{:?}",
        equal.copies
    );
    assert!(
        equal.copies.iter().all(|(_, to)| !to.contains("u0792p1")),
        "{:?}",
        equal.copies
    );
    let differing = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Faces/XXX05 - A/u0XXXp1.dds", b"mine"),
            ("Boots/k0430 - Crocs/u0792p1.dds", b"theirs"),
        ],
    );
    let kept = differing
        .findings
        .iter()
        .find(|m| m.code.code == "merge_kept_shared")
        .expect("merge_kept_shared expected");
    assert_eq!(
        kept.context,
        vec![("path".to_owned(), "u0792p1.dds".to_owned())]
    );
    assert!(
        differing
            .copies
            .iter()
            .any(|(_, to)| to == "Boots/Crocs/u0792p1.dds"),
        "{:?}",
        differing.copies
    );
}

#[test]
fn the_clash_check_sees_a_common_link_under_the_name_it_is_written_with() {
    // The boots folder's `u0792p0.dds.common` is written `kitN.dds.common`: it
    // meets a link already spelled so, and not one spelled `kitF`.
    for (held, clashes) in [("kitN.dds.common", true), ("kitF.dds.common", false)] {
        let held = format!("Faces/XXX05 - A/{held}");
        let link = "Boots/k0430 - Crocs/u0792p0.dds.common";
        let files = files(&[&held, link, "Boots/k0430 - Crocs/boots.fmdl"]);
        let plan = plan_with_bytes(
            &files,
            Some(&wearing(&[(5, ("A", 430, 0))])),
            Engine::Fox,
            &[(&held, b"mine"), (link, b"theirs")],
        );
        let kept_shared = plan
            .findings
            .iter()
            .any(|m| m.code.code == "merge_kept_shared");
        assert_eq!(kept_shared, clashes, "{held}: {:?}", plan.findings);
    }
    // Links are empty files, so the two hold the same bytes: the boots folder
    // merges, and the one link left is the player folder's own, spelled as it was.
    let held = "Faces/XXX05 - A/kitN.dds.common";
    let link = "Boots/k0430 - Crocs/u0792p0.dds.common";
    let files = files(&[held, link, "Boots/k0430 - Crocs/boots.fmdl"]);
    let plan = plan_with_bytes(
        &files,
        Some(&wearing(&[(5, ("A", 430, 0))])),
        Engine::Fox,
        &[(held, b""), (link, b"")],
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "merge_kept_shared"),
        "{:?}",
        plan.findings
    );
    let links: Vec<_> = plan
        .copies
        .iter()
        .filter(|(_, to)| to.ends_with(".common"))
        .collect();
    let own = (held.to_owned(), "Players/05 - A/kitN.dds.common".to_owned());
    assert_eq!(links, [&own]);
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Players/05 - A/boots.fmdl"),
        "{:?}",
        plan.copies
    );
}

#[test]
fn two_spellings_of_one_kit_texture_in_an_item_folder_both_merge() {
    // `u0731p2.dds` and `u0XXXp2.dds` in one boots folder are the pair the
    // output's collision rule decides: both reach `plan.copies`, so the
    // lettered one — the copy the game loaded — is the one written.
    let files = files(&[
        "Faces/XXX05 - A/face.fmdl",
        "Boots/k0860/boots.fmdl",
        "Boots/k0860/u0731p2.dds",
        "Boots/k0860/u0XXXp2.dds",
    ]);
    let roster = wearing(&[(5, ("A", 860, 0))]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Boots/k0860/u0731p2.dds", b"older"),
            ("Boots/k0860/u0XXXp2.dds", b"newer"),
        ],
    );
    for name in ["u0731p2.dds", "u0XXXp2.dds"] {
        assert!(
            plan.copies.iter().any(|(from, to)| {
                from == &format!("Boots/k0860/{name}") && to == &format!("Players/05 - A/{name}")
            }),
            "{name}: {:?}",
            plan.copies
        );
    }
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code != "merge_kept_shared"),
        "{:?}",
        plan.findings
    );
}

#[test]
fn a_clash_checks_every_spelling_the_player_folder_holds() {
    // The face folder holds both spellings of one kit texture; the boots
    // folder's `u0799p2.dds` is byte-equal to the first of them
    // (`u0731p2.dds`, which the map orders first) but not to the lettered
    // one: it still clashes.
    let files = files(&[
        "Faces/XXX05 - A/u0731p2.dds",
        "Faces/XXX05 - A/u0XXXp2.dds",
        "Boots/k0860/boots.fmdl",
        "Boots/k0860/u0799p2.dds",
    ]);
    let roster = wearing(&[(5, ("A", 860, 0))]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Faces/XXX05 - A/u0731p2.dds", b"one"),
            ("Faces/XXX05 - A/u0XXXp2.dds", b"two"),
            ("Boots/k0860/u0799p2.dds", b"one"),
        ],
    );
    // `player.files` is a `BTreeMap`: `u0731p2.dds` orders before
    // `u0XXXp2.dds`, so a first-match check meets the byte-equal one.
    let at = |name: &str| {
        plan.copies
            .iter()
            .position(|(_, to)| to == &format!("Players/05 - A/{name}"))
            .unwrap_or_else(|| panic!("{name}: {:?}", plan.copies))
    };
    assert!(at("u0731p2.dds") < at("u0XXXp2.dds"));
    let kept = plan
        .findings
        .iter()
        .find(|m| m.code.code == "merge_kept_shared")
        .expect("merge_kept_shared expected");
    assert_eq!(
        kept.context,
        vec![("path".to_owned(), "u0799p2.dds".to_owned())]
    );
}

#[test]
fn a_folder_nobody_wears_is_leftovers_and_a_second_folder_of_one_id_is_refused() {
    // EU-PLY-06's shape: no rostered wearer → the folder's files are
    // leftovers; a second folder of the same ID follows the first by
    // name and stays unmigrated.
    let files = files(&[
        "Boots/k0430 - A/boots.fmdl",
        "Boots/k0430 - B/boots.fmdl",
        "Gloves/g0432 - Mitts/glove_l.fmdl",
    ]);
    let roster = wearing(&[(5, ("A", 430, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    let folders: Vec<String> = plan
        .findings
        .iter()
        .filter(|m| m.code.code == "unmigrated_content")
        .filter_map(|m| match &m.scope {
            Scope::Folder { path, .. } => Some(path.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(folders, ["Boots/k0430 - B".to_owned()]);
    let second = plan
        .findings
        .iter()
        .find(|m| m.code.code == "unmigrated_content")
        .expect("the second folder of the ID is reported");
    assert_eq!(
        second.context,
        [
            ("reason".to_owned(), "id_taken".to_owned()),
            ("other".to_owned(), "Boots/k0430 - A".to_owned()),
        ]
    );
    assert!(
        plan.leftovers.contains("Gloves/g0432 - Mitts/glove_l.fmdl"),
        "{:?}",
        plan.leftovers
    );
    assert!(!plan.consumed.contains("Gloves/g0432 - Mitts/glove_l.fmdl"));
    assert!(
        !plan
            .copies
            .iter()
            .any(|(_, to)| to.contains("g0432") || to.contains("Mitts/"))
    );
}

#[test]
fn a_file_directly_in_faces_belongs_to_no_plan() {
    // A referee export's folders are `referees.rs`'s: `run` does not
    // call `player_folders` for one.
    let files = files(&["Faces/loose.fmdl", "Faces/XXX15 - A/face.fmdl"]);
    let plan = plan_folders(&files);
    assert!(!plan.consumed.contains("Faces/loose.fmdl"));
}

#[test]
fn a_case_folded_clash_keeps_the_item_folder_shared() {
    // `Skin.dds` in the face folder and `skin.dds` in the boots folder:
    // paths compare folded, so of different bytes they clash.
    let files = files(&[
        "Faces/XXX05 - A/Skin.dds",
        "Boots/k0430 - Crocs/skin.dds",
        "Boots/k0430 - Crocs/boots.fmdl",
    ]);
    let roster = wearing(&[(5, ("A", 430, 0))]);
    let differing = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Faces/XXX05 - A/Skin.dds", b"face"),
            ("Boots/k0430 - Crocs/skin.dds", b"boots"),
        ],
    );
    let kept = differing
        .findings
        .iter()
        .find(|m| m.code.code == "merge_kept_shared")
        .expect("merge_kept_shared expected");
    // The item folder's spelling of the clashing path.
    assert_eq!(
        kept.context,
        vec![("path".to_owned(), "skin.dds".to_owned())]
    );
    assert!(
        differing
            .copies
            .iter()
            .any(|(_, to)| to == "Boots/Crocs/skin.dds")
    );
    // Equal bytes merge once, the player folder's own spelling kept.
    let equal = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Faces/XXX05 - A/Skin.dds", b"same"),
            ("Boots/k0430 - Crocs/skin.dds", b"same"),
        ],
    );
    assert!(
        equal
            .copies
            .iter()
            .any(|(_, to)| to == "Players/05 - A/Skin.dds")
    );
    assert!(
        equal
            .copies
            .iter()
            .any(|(_, to)| to == "Players/05 - A/boots.fmdl")
    );
    assert!(
        !equal
            .copies
            .iter()
            .any(|(_, to)| to == "Players/05 - A/skin.dds")
    );
}

#[test]
fn two_shared_folders_matching_only_by_fold_resolve_by_lowest_id() {
    // `Éclair` and `éclair` fold to one name where `to_ascii_lowercase`
    // kept them apart.
    let files = files(&[
        "Boots/k0430 - Éclair/boots.fmdl",
        "Boots/k0431 - éclair/boots.fmdl",
    ]);
    let roster = wearing(&[
        (1, ("A", 430, 0)),
        (2, ("B", 430, 0)),
        (3, ("C", 431, 0)),
        (4, ("D", 431, 0)),
    ]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Boots/Éclair/boots.fmdl")
    );
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Boots/k0431/boots.fmdl")
    );
}

#[test]
fn identical_shared_folders_merge_into_the_lowest_ids() {
    // `k0430 - Crocs` and `k0431 - Crocs`, the same files byte for byte:
    // one `Boots/Crocs/`, every wearer of either linking it.
    let files = files(&[
        "Boots/k0430 - Crocs/boots.fmdl",
        "Boots/k0430 - Crocs/boots.skl",
        "Boots/k0431 - Crocs/boots.fmdl",
        "Boots/k0431 - Crocs/boots.skl",
    ]);
    let roster = wearing(&[
        (1, ("A", 430, 0)),
        (2, ("B", 430, 0)),
        (3, ("C", 431, 0)),
        (4, ("D", 431, 0)),
    ]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0431 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0430 - Crocs/boots.skl", b"skel"),
            ("Boots/k0431 - Crocs/boots.skl", b"skel"),
        ],
    );
    // Two files, from `k0430 - Crocs` alone.
    assert_eq!(
        plan.copies,
        [
            (
                "Boots/k0430 - Crocs/boots.fmdl".to_owned(),
                "Boots/Crocs/boots.fmdl".to_owned()
            ),
            (
                "Boots/k0430 - Crocs/boots.skl".to_owned(),
                "Boots/Crocs/boots.skl".to_owned()
            ),
        ]
    );
    for player in ["01 - Crocs", "02 - Crocs", "03 - Crocs", "04 - Crocs"] {
        assert!(
            plan.markers
                .contains(&format!("Players/{player}/Crocs.boots")),
            "{player}"
        );
    }
    // Its files are not copied but stay consumed — nothing is lost and
    // nothing is reported.
    for file in ["boots.fmdl", "boots.skl"] {
        assert!(
            plan.consumed
                .contains(&format!("Boots/k0431 - Crocs/{file}")),
            "{file}"
        );
    }
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code.as_ref() != "unmigrated_content")
    );
}

#[test]
fn a_difference_in_one_file_keeps_the_id_spelling() {
    // `boots.skl` differing in one byte: two shared folders of one name
    // keep it for the lowest ID, and the other takes its ID, `Boots/k0431/`.
    let files = files(&[
        "Boots/k0430 - Crocs/boots.fmdl",
        "Boots/k0430 - Crocs/boots.skl",
        "Boots/k0431 - Crocs/boots.fmdl",
        "Boots/k0431 - Crocs/boots.skl",
    ]);
    let roster = wearing(&[
        (1, ("A", 430, 0)),
        (2, ("B", 430, 0)),
        (3, ("C", 431, 0)),
        (4, ("D", 431, 0)),
    ]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0431 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0430 - Crocs/boots.skl", b"one"),
            ("Boots/k0431 - Crocs/boots.skl", b"two"),
        ],
    );
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Boots/k0431/boots.skl")
    );
    assert!(
        plan.markers
            .contains(&"Players/03 - Crocs/k0431.boots".to_owned())
    );
    assert!(
        plan.markers
            .contains(&"Players/04 - Crocs/k0431.boots".to_owned())
    );
}

#[test]
fn an_extra_file_means_no_merge() {
    // `k0431 - Crocs` holding one more file than `k0430 - Crocs`.
    let files = files(&[
        "Boots/k0430 - Crocs/boots.fmdl",
        "Boots/k0430 - Crocs/boots.skl",
        "Boots/k0431 - Crocs/boots.fmdl",
        "Boots/k0431 - Crocs/boots.skl",
        "Boots/k0431 - Crocs/extra.dds",
    ]);
    let roster = wearing(&[
        (1, ("A", 430, 0)),
        (2, ("B", 430, 0)),
        (3, ("C", 431, 0)),
        (4, ("D", 431, 0)),
    ]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0431 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0430 - Crocs/boots.skl", b"skel"),
            ("Boots/k0431 - Crocs/boots.skl", b"skel"),
            ("Boots/k0431 - Crocs/extra.dds", b"extra"),
        ],
    );
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Boots/k0431/extra.dds")
    );
    assert!(
        plan.markers
            .contains(&"Players/03 - Crocs/k0431.boots".to_owned())
    );
}

#[test]
fn a_case_folded_file_set_merges_too() {
    // `Boots.fmdl` in `k0431 - crocs` is `boots.fmdl` in `k0430 - Crocs`,
    // paths folded: equal bytes merge them.
    let files = files(&[
        "Boots/k0430 - Crocs/boots.fmdl",
        "Boots/k0431 - crocs/Boots.fmdl",
    ]);
    let roster = wearing(&[
        (1, ("A", 430, 0)),
        (2, ("B", 430, 0)),
        (3, ("C", 431, 0)),
        (4, ("D", 431, 0)),
    ]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0431 - crocs/Boots.fmdl", b"model"),
        ],
    );
    assert_eq!(
        plan.copies,
        [(
            "Boots/k0430 - Crocs/boots.fmdl".to_owned(),
            "Boots/Crocs/boots.fmdl".to_owned()
        )]
    );
    assert!(
        plan.markers
            .contains(&"Players/03 - crocs/Crocs.boots".to_owned())
    );
}

#[test]
fn among_three_folders_only_the_identical_pair_merges() {
    // `k0431 - Crocs` is `k0430 - Crocs` byte for byte, `k0432 - Crocs`
    // is not: the middle merges, the third keeps its ID spelling.
    let files = files(&[
        "Boots/k0430 - Crocs/boots.fmdl",
        "Boots/k0431 - Crocs/boots.fmdl",
        "Boots/k0432 - Crocs/boots.fmdl",
    ]);
    let roster = wearing(&[
        (1, ("A", 430, 0)),
        (2, ("B", 430, 0)),
        (3, ("C", 431, 0)),
        (4, ("D", 431, 0)),
        (5, ("E", 432, 0)),
        (6, ("F", 432, 0)),
    ]);
    let plan = plan_with_bytes(
        &files,
        Some(&roster),
        Engine::Fox,
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0431 - Crocs/boots.fmdl", b"model"),
            ("Boots/k0432 - Crocs/boots.fmdl", b"other"),
        ],
    );
    assert_eq!(
        plan.copies,
        [
            (
                "Boots/k0430 - Crocs/boots.fmdl".to_owned(),
                "Boots/Crocs/boots.fmdl".to_owned()
            ),
            (
                "Boots/k0432 - Crocs/boots.fmdl".to_owned(),
                "Boots/k0432/boots.fmdl".to_owned()
            ),
        ]
    );
    for marker in [
        "Players/01 - Crocs/Crocs.boots",
        "Players/03 - Crocs/Crocs.boots",
        "Players/05 - Crocs/k0432.boots",
        "Players/06 - Crocs/k0432.boots",
    ] {
        assert!(plan.markers.contains(&marker.to_owned()), "{marker}");
    }
}
