use super::*;

/// A small BC1 DDS of one flat color, made the way `dds_convert`'s own
/// tests make a source (`Decoded` by hand, `encode_dds`).
fn flat_dds(color: [u8; 4]) -> Vec<u8> {
    let decoded = dds_convert::Decoded {
        width: 4,
        height: 4,
        mips: vec![[color; 4 * 4].concat()],
        blocks: None,
        authored_mips: false,
        uncompressed: false,
    };
    dds_convert::encode_dds(&decoded, dds_convert::BlockCodec::Bc1).unwrap()
}

#[test]
fn a_field_names_its_texture_by_position() {
    let field = |text: &str| {
        let mut field = [0u8; 16];
        field[..text.len()].copy_from_slice(text.as_bytes());
        field
    };
    // `u`, four characters, the slot, the rest — `p0` the config's own
    // in any letter case.
    assert_eq!(
        field_texture(&field("u0XXXp1_back"), KitSlot::P1),
        Some((KitSlot::P1, "_back"))
    );
    assert_eq!(
        field_texture(&field("u0728p1_front"), KitSlot::P1),
        Some((KitSlot::P1, "_front"))
    );
    assert_eq!(
        field_texture(&field("u0XXXp0_back"), KitSlot::P2),
        Some((KitSlot::P2, "_back"))
    );
    assert_eq!(
        field_texture(&field("U0XXXP0_leg"), KitSlot::G1),
        Some((KitSlot::G1, "_leg"))
    );
    for text in ["", "kit_back", "u0p1_back", "u0XXXxx"] {
        assert_eq!(field_texture(&field(text), KitSlot::P1), None, "{text:?}");
    }
    // A field that is not UTF-8 names nothing either.
    let mut field = [0xFFu8; 16];
    field[0] = b'u';
    assert_eq!(field_texture(&field, KitSlot::P1), None);
}

#[test]
fn a_field_naming_another_stem_of_its_own_kit_copies_it() {
    // MGGG `1st`: its leg field names `u0811p1_back` — its own slot, the
    // back's stem — so `kit_leg.dds` is a copy of its `kit_back.dds`.
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/u0XXXp1.dds",
            "Kit Textures/u0XXXp1_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", MGGG_1ST),
            ("Kit Textures/u0XXXp1.dds", b"main"),
            ("Kit Textures/u0XXXp1_back.dds", b"back"),
        ],
    );
    assert!(plan.copies.contains(&(
        "Kit Textures/u0XXXp1_back.dds".to_owned(),
        "Kits/p1/kit_leg.dds".to_owned()
    )));
    // Its name field names `u0811p1_name`, which the export does not
    // ship: no `kit_name.dds` copy.
    assert!(
        !plan
            .copies
            .iter()
            .any(|(_, to)| to == "Kits/p1/kit_name.dds")
    );
    let copied: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| m.code.code.as_ref() == "kit_texture_copied")
        .collect();
    assert_eq!(copied.len(), 1, "{:?}", plan.findings);
    assert_eq!(copied[0].severity, Severity::Info);
    assert_eq!(copied[0].disposition, Disposition::Keep);
    assert_eq!(
        copied[0].context,
        vec![
            ("kit".to_owned(), "p1".to_owned()),
            ("stem".to_owned(), "kit_leg".to_owned()),
            ("from".to_owned(), "p1/kit_back".to_owned()),
        ]
    );
    assert_eq!(
        copied[0].scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Kit Configs/XXX_DEF_1st_realUni.bin")
        }
    );
}

#[test]
fn each_field_naming_another_kits_texture_gets_its_own_copy() {
    // MGGG `1st` and `2nd`: the 2nd's back, leg and name fields all name
    // `u0811p1_*` — three copies, three findings on its config file.
    // `full` as a Full export's: the empty `g1` keeps every stem
    // per-kit.
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1.dds",
            "Kit Textures/u0XXXp1_back.dds",
            "Kit Textures/u0XXXp1_name.dds",
            "Kit Textures/u0XXXp2.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", MGGG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", MGGG_2ND),
            ("Kit Textures/u0XXXp1.dds", b"p1 main"),
            ("Kit Textures/u0XXXp1_back.dds", b"p1 back"),
            ("Kit Textures/u0XXXp1_name.dds", b"p1 name"),
            ("Kit Textures/u0XXXp2.dds", b"p2 main"),
        ],
        true,
    );
    for to in [
        "Kits/p2/kit_back.dds",
        "Kits/p2/kit_leg.dds",
        "Kits/p2/kit_name.dds",
    ] {
        assert!(plan.copies.iter().any(|(_, target)| target == to), "{to}");
    }
    let p2: Vec<&Message> = plan
        .findings
        .iter()
        .filter(|m| {
            m.code.code.as_ref() == "kit_texture_copied"
                && m.scope
                    == Scope::File {
                        export_id: INPUT,
                        path: path_scope("Kit Configs/XXX_DEF_2nd_realUni.bin"),
                    }
        })
        .collect();
    // In `back`, `chest`, `leg`, `name` order: back, leg, name.
    assert_eq!(p2.len(), 3, "{:?}", plan.findings);
    assert_eq!(
        p2[0].context,
        vec![
            ("kit".to_owned(), "p2".to_owned()),
            ("stem".to_owned(), "kit_back".to_owned()),
            ("from".to_owned(), "p1/kit_back".to_owned()),
        ]
    );
    assert_eq!(p2[1].context[1].1, "kit_leg");
    assert_eq!(p2[2].context[1].1, "kit_name");
    assert_eq!(p2[2].context[2].1, "p1/kit_name");
}

#[test]
fn a_kit_shipping_its_own_file_of_the_fields_name_gets_no_copy() {
    // MGGG `GK1st` ships its own `u0XXXg1_back.dds` while its config
    // names `u0811p1_back`: its own file wins (its leg field still gets
    // the copy, holding no `kit_leg` of its own).
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_GK1st_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
            "Kit Textures/u0XXXg1.dds",
            "Kit Textures/u0XXXg1_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_GK1st_realUni.bin", MGGG_GK1ST),
            ("Kit Textures/u0XXXp1_back.dds", b"p1 back"),
            ("Kit Textures/u0XXXg1.dds", b"g1 main"),
            ("Kit Textures/u0XXXg1_back.dds", b"g1 back"),
        ],
    );
    assert!(plan.copies.contains(&(
        "Kit Textures/u0XXXg1_back.dds".to_owned(),
        "Kits/g1/kit_back.dds".to_owned()
    )));
    assert!(!plan.copies.iter().any(|(from, to)| {
        from == "Kit Textures/u0XXXp1_back.dds" && to == "Kits/g1/kit_back.dds"
    }));
    assert!(plan.copies.contains(&(
        "Kit Textures/u0XXXp1_back.dds".to_owned(),
        "Kits/g1/kit_leg.dds".to_owned()
    )));
}

#[test]
fn a_field_naming_its_own_kit_of_the_fields_stem_does_nothing() {
    // 4CCG `1st` names its own back and name; a `p0` back field is the
    // config's own too.
    let mut second = CONFIG_2ND.to_vec();
    // The back field (index 1) at 0x38: `u0XXXp0_back` names the config's
    // own back as `p0`.
    second[0x38..0x38 + 12].copy_from_slice(b"u0XXXp0_back");
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
            "Kit Textures/u0XXXp2_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", &second),
            ("Kit Textures/u0XXXp1_back.dds", b"p1 back"),
            ("Kit Textures/u0XXXp2_back.dds", b"p2 back"),
        ],
    );
    // Only the two textures' own copies: no `kit_texture_copied` at all.
    assert_eq!(plan.copies.len(), 2, "{:?}", plan.copies);
    assert!(
        plan.findings
            .iter()
            .all(|m| m.code.code.as_ref() != "kit_texture_copied")
    );
}

#[test]
fn a_field_naming_a_texture_the_kit_s_own_ftex_ships_gets_no_copy() {
    // p2's own back arrives as an `.ftex`, converted into `written`: the
    // "holds its own" check reads it, so p1's back is not copied over it.
    let mut config = MGGG_2ND.to_vec();
    // The chest, leg and name fields (indexes 2-4) at 0x48…0x78 are
    // emptied: only the back field is left, naming `u0811p1_back`.
    config[0x48..0x78].fill(0);
    let back_ftex =
        ftex::dds_to_ftex(&flat_dds([30, 30, 200, 255]), ftex::ColorSpace::Srgb).unwrap();
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp1_back.dds",
            "Kit Textures/u0XXXp2_back.ftex",
        ],
        &[
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", &config),
            ("Kit Textures/u0XXXp1_back.dds", b"p1 back"),
            ("Kit Textures/u0XXXp2_back.ftex", &back_ftex),
        ],
    );
    // p2's own `kit_back.dds` is the converted `.ftex`'s.
    assert!(plan.written.contains(&(
        "Kits/p2/kit_back.dds".to_owned(),
        ftex::ftex_to_dds(&back_ftex).unwrap()
    )));
    // p1's back copies nowhere onto p2: the texture copy alone, no
    // `kit_texture_copied`.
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
            .all(|m| m.code.code.as_ref() != "kit_texture_copied"),
        "{:?}",
        plan.findings
    );
}

#[test]
fn a_chest_field_naming_its_own_kits_front_texture_copies_it() {
    // A chest field `u0728p1_front` in p1's config (JP's shape): `p1`
    // ships `u0XXXp1_front.dds`, so `kit_chest.dds` is its copy.
    let mut first = CONFIG_1ST.to_vec();
    // The chest field (index 2) at 0x48 is empty in the fixture.
    first[0x48..0x48 + 13].copy_from_slice(b"u0728p1_front");
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/u0XXXp1_front.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", &first),
            ("Kit Textures/u0XXXp1_front.dds", b"front"),
        ],
    );
    assert!(plan.copies.contains(&(
        "Kit Textures/u0XXXp1_front.dds".to_owned(),
        "Kits/p1/kit_chest.dds".to_owned()
    )));
    let copied = plan
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "kit_texture_copied")
        .expect("kit_texture_copied expected");
    assert_eq!(
        copied.context,
        vec![
            ("kit".to_owned(), "p1".to_owned()),
            ("stem".to_owned(), "kit_chest".to_owned()),
            ("from".to_owned(), "p1/kit_front".to_owned()),
        ]
    );
}
