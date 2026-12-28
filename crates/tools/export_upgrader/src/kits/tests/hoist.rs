use super::*;

#[test]
fn a_texture_every_kit_shares_moves_to_all() {
    // Midcup (`full` false): the two kits' equal `kit_back` hoists.
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
            "Kit Textures/u0XXXp2_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", CONFIG_2ND),
            ("Kit Textures/u0XXXp1_back.dds", b"back"),
            ("Kit Textures/u0XXXp2_back.dds", b"back"),
        ],
        false,
    );
    assert_eq!(
        plan.copies,
        vec![(
            "Kit Textures/u0XXXp1_back.dds".to_owned(),
            "Kits/all/kit_back.dds".to_owned()
        )]
    );
    // Each kit's input keeps the output its copy held in its own folder
    // before the hoist, the first kit's included.
    assert_eq!(
        plan.hoisted,
        vec![
            (
                "Kit Textures/u0XXXp1_back.dds".to_owned(),
                "Kits/p1/kit_back.dds".to_owned()
            ),
            (
                "Kit Textures/u0XXXp2_back.dds".to_owned(),
                "Kits/p2/kit_back.dds".to_owned()
            ),
        ]
    );
    let hoisted: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code.as_ref() == "kit_texture_hoisted")
        .collect();
    assert_eq!(hoisted.len(), 1, "{:?}", plan.findings);
    assert_eq!(hoisted[0].severity, Severity::Info);
    assert_eq!(hoisted[0].disposition, Disposition::Keep);
    assert_eq!(hoisted[0].scope, Scope::Export { export_id: INPUT });
    assert_eq!(
        hoisted[0].context,
        vec![("stem".to_owned(), "kit_back".to_owned())]
    );
}

#[test]
fn a_full_exports_empty_p1_counts_only_when_no_player_kit_is() {
    // `p2` is a player kit, so the empty `p1` is not added; `g1` is
    // present — `kit_back` shared byte for byte hoists.
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Configs/XXX_DEF_GK1st_realUni.bin",
            "Kit Textures/u0XXXp2_back.dds",
            "Kit Textures/u0XXXg1_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", CONFIG_2ND),
            ("Kit Configs/XXX_DEF_GK1st_realUni.bin", CONFIG_GK1ST),
            ("Kit Textures/u0XXXp2_back.dds", b"back"),
            ("Kit Textures/u0XXXg1_back.dds", b"back"),
        ],
        true,
    );
    assert_eq!(
        plan.copies,
        vec![(
            "Kit Textures/u0XXXp2_back.dds".to_owned(),
            "Kits/all/kit_back.dds".to_owned()
        )]
    );
    assert!(
        plan.findings
            .iter()
            .any(|m| m.code.code.as_ref() == "kit_texture_hoisted")
    );
}

#[test]
fn the_empty_g1_a_full_export_gains_counts_for_the_hoist() {
    // Full (`full` true): the same two kits, and the empty `g1` they
    // gain — no stem is in every kit folder, so nothing hoists.
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
            "Kit Textures/u0XXXp2_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", CONFIG_2ND),
            ("Kit Textures/u0XXXp1_back.dds", b"back"),
            ("Kit Textures/u0XXXp2_back.dds", b"back"),
        ],
        true,
    );
    assert!(plan.copies.contains(&(
        "Kit Textures/u0XXXp2_back.dds".to_owned(),
        "Kits/p2/kit_back.dds".to_owned()
    )));
    assert!(
        !plan
            .copies
            .iter()
            .any(|(_, to)| to.starts_with("Kits/all/"))
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code.as_ref() != "kit_texture_hoisted")
    );
}

/// Checks that three kits of a Midcup export, `p1` and `p2` with one back between them and `p3`
/// with the files of `third`, each keep their back in their own folder.
fn check_three_kits_stay_apart(third: &[(&str, &[u8])]) {
    let first_two: [(&str, &[u8]); 4] = [
        ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
        ("Kit Configs/XXX_DEF_2nd_realUni.bin", CONFIG_2ND),
        ("Kit Textures/u0XXXp1_back.dds", b"back"),
        ("Kit Textures/u0XXXp2_back.dds", b"back"),
    ];
    let mut files = [&first_two[..], third].concat();
    files.sort_unstable();
    let listing: Vec<&str> = files.iter().map(|(path, _)| *path).collect();
    let plan = plan(&listing, &files);
    assert_eq!(
        plan.copies,
        ["p1", "p2", "p3"].map(|kit| (
            format!("Kit Textures/u0XXX{kit}_back.dds"),
            format!("Kits/{kit}/kit_back.dds")
        ))
    );
    assert!(plan.hoisted.is_empty(), "{:?}", plan.hoisted);
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code.as_ref() != "kit_texture_hoisted")
    );
}

// EU-KIT-20
#[test]
fn a_kit_of_textures_alone_keeps_them_all_in_its_folder() {
    // `p3` is a texture update, and all that it ships is what the two kits
    // with a config hold too.
    check_three_kits_stay_apart(&[("Kit Textures/u0XXXp3_back.dds", b"back")]);
}

#[test]
fn a_texture_that_the_third_kit_has_otherwise_stays_in_each_folder() {
    check_three_kits_stay_apart(&[
        ("Kit Configs/XXX_DEF_3rd_realUni.bin", CONFIG_2ND),
        ("Kit Textures/u0XXXp3_back.dds", b"another"),
    ]);
}

#[test]
fn a_copied_texture_the_hoist_takes_out_keeps_the_input_it_came_from() {
    // MGGG's `2nd` names the 1st's back, which `p1` alone ships.
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", MGGG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", MGGG_2ND),
            ("Kit Textures/u0XXXp1_back.dds", b"back"),
        ],
        false,
    );
    for kit in ["p1", "p2"] {
        let pair = (
            "Kit Textures/u0XXXp1_back.dds".to_owned(),
            format!("Kits/{kit}/kit_back.dds"),
        );
        assert!(plan.hoisted.contains(&pair), "{kit}: {:?}", plan.hoisted);
    }
}

#[test]
fn one_kit_alone_never_hoists() {
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Textures/u0XXXp1_back.dds", b"back"),
        ],
        false,
    );
    assert_eq!(
        plan.copies,
        vec![(
            "Kit Textures/u0XXXp1_back.dds".to_owned(),
            "Kits/p1/kit_back.dds".to_owned()
        )]
    );
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code.as_ref() != "kit_texture_hoisted")
    );
}

#[test]
fn textures_of_different_bytes_do_not_hoist() {
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
            "Kit Textures/u0XXXp2_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", CONFIG_2ND),
            ("Kit Textures/u0XXXp1_back.dds", b"one"),
            ("Kit Textures/u0XXXp2_back.dds", b"two"),
        ],
        false,
    );
    for to in ["Kits/p1/kit_back.dds", "Kits/p2/kit_back.dds"] {
        assert!(plan.copies.iter().any(|(_, target)| target == to), "{to}");
    }
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code.as_ref() != "kit_texture_hoisted")
    );
}

#[test]
fn a_case_folded_pair_of_equal_bytes_hoists_as_one_name() {
    // `kit_Back.DDS` and `kit_back.dds` fold to one name; the first
    // kit's spelling is kept under `all/`.
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1_Back.DDS",
            "Kit Textures/u0XXXp2_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", CONFIG_2ND),
            ("Kit Textures/u0XXXp1_Back.DDS", b"back"),
            ("Kit Textures/u0XXXp2_back.dds", b"back"),
        ],
        false,
    );
    assert_eq!(
        plan.copies,
        vec![(
            "Kit Textures/u0XXXp1_Back.DDS".to_owned(),
            "Kits/all/kit_Back.DDS".to_owned()
        )]
    );
    assert!(
        plan.findings
            .iter()
            .any(|m| m.code.code.as_ref() == "kit_texture_hoisted")
    );
}
