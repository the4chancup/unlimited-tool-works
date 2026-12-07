use super::*;

#[test]
fn the_texture_name_grammar() {
    for (name, expected) in [
        ("u0XXXp1.dds", Some((KitSlot::P1, ".dds", false))),
        ("u0714p2.dds", Some((KitSlot::P2, ".dds", false))),
        ("U0XXXP1_Back.DDS", Some((KitSlot::P1, "_Back.DDS", false))),
        ("u0XXXg1_name.dds", Some((KitSlot::G1, "_name.dds", false))),
        ("u0XXXp1.ftex", Some((KitSlot::P1, ".dds", true))),
        ("u0XXXg1_name.FTEX", Some((KitSlot::G1, "_name.dds", true))),
        ("u0XXXp0.dds", None),
        ("u0XXXg2.dds", None),
        ("u0XXXp1 copy.dds", None),
        ("u0XXXp1.png", None),
        ("u0XXXp1.ftx", None),
        ("kit.dds", None),
        ("u0XXXp1", None),
    ] {
        assert_eq!(
            texture_slot(name).map(|(slot, tail, ftex)| (slot, tail.into_owned(), ftex)),
            expected.map(|(slot, tail, ftex)| (slot, tail.to_owned(), ftex)),
            "{name}"
        );
    }
}

#[test]
fn the_kit_entry_grammar() {
    let icon = |entry: Option<KitEntry>| entry.map(|entry| entry.icon);
    // Two colors read as spelled; a third part 0-23 other than 3 is the
    // icon (3 is the default and writes none).
    let entry = kit_entry("211 74 79 - 162 62 77 - 3").expect("reads");
    assert_eq!(entry.colors, ["211 74 79", "162 62 77"]);
    assert_eq!(entry.icon, None);
    assert_eq!(icon(kit_entry("30 30 30 - 250 250 250 - 5")), Some(Some(5)));
    assert_eq!(icon(kit_entry("0 0 0 - 1 1 1 - 0")), Some(Some(0)));
    let entry = kit_entry("#D34A4F - #A23E4D").expect("reads");
    assert_eq!(entry.colors, ["#D34A4F", "#A23E4D"]);
    assert_eq!(entry.icon, None);
    assert_eq!(icon(kit_entry("1 2 3 - 4 5 6 - 24")), Some(None));
    assert_eq!(icon(kit_entry("1 2 3 - 4 5 6 - x")), Some(None));
    // An empty part (a trailing `-`) is no color: it reads nothing and
    // refuses nothing.
    for colors in [
        "#RRGGBB - #RRGGBB",
        "1 2 3",
        "1 2 3 - 4 5 6 - 7 - 8",
        "1 2 3 - ",
    ] {
        assert_eq!(
            kit_entry(colors).map(|entry| entry.colors),
            None,
            "{colors}"
        );
    }
}

#[test]
fn an_ftex_that_does_not_convert_is_unmigrated_content_with_its_error() {
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/u0XXXp1.ftex",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Textures/u0XXXp1.ftex", b"not an ftex"),
        ],
    );
    // No `kit.dds` is written; the input is consumed and reported with
    // the conversion's error as its `error` context.
    assert!(
        plan.written
            .iter()
            .all(|(output, _)| output != "Kits/p1/kit.dds")
    );
    assert!(plan.copies.is_empty());
    assert!(plan.consumed.contains("Kit Textures/u0XXXp1.ftex"));
    let finding = plan
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "unmigrated_content")
        .expect("an unmigrated_content finding");
    assert_eq!(
        finding.scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Kit Textures/u0XXXp1.ftex")
        }
    );
    assert_eq!(
        finding.context[0],
        ("reason".to_owned(), "texture_undecodable".to_owned())
    );
    let error = finding
        .context
        .iter()
        .find(|(key, _)| key == "error")
        .map(|(_, value)| value);
    assert!(error.is_some_and(|value| !value.is_empty()), "{finding:?}");
}

#[test]
fn a_full_exports_texture_of_an_ungiven_slot_is_a_leftover() {
    // A `Full` export's (`full` true): the slot no config and no Note
    // entry gives is a kit row that never named it (step 10).
    let plan = plan_full(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Configs/XXX_DEF_2nd_realUni.bin",
            "Kit Textures/u0XXXp5.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Configs/XXX_DEF_2nd_realUni.bin", CONFIG_2ND),
            ("Kit Textures/u0XXXp5.dds", b"tex"),
        ],
        true,
    );
    assert!(plan.leftovers.contains("Kit Textures/u0XXXp5.dds"));
    assert!(!plan.consumed.contains("Kit Textures/u0XXXp5.dds"));
    assert!(plan.copies.is_empty());
}

#[test]
fn a_midcup_texture_of_an_ungiven_slot_is_its_kits_update() {
    // A `Midcup` export's (`full` false) migrates: the slot's kit
    // folder holds its textures and no `config.toml`.
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/u0XXXp3.dds",
            "Kit Textures/u0XXXp3_back.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Textures/u0XXXp3.dds", b"main"),
            ("Kit Textures/u0XXXp3_back.dds", b"back"),
        ],
    );
    for (input, output) in [
        ("Kit Textures/u0XXXp3.dds", "Kits/p3/kit.dds"),
        ("Kit Textures/u0XXXp3_back.dds", "Kits/p3/kit_back.dds"),
    ] {
        assert!(
            plan.copies.contains(&(input.to_owned(), output.to_owned())),
            "{output}: {:?}",
            plan.copies
        );
        assert!(plan.consumed.contains(input), "{input}");
    }
    assert!(
        !plan
            .written
            .iter()
            .any(|(output, _)| output.starts_with("Kits/p3/")),
        "no config.toml or colors.txt for p3: {:?}",
        plan.written
    );
}

#[test]
fn a_name_texture_slot_does_not_read_is_a_leftover() {
    // In any export kind (step 10): a name of no kit texture of a
    // given slot — no `u`-led stem, a rest not `_`-led, a `g2`/`p0`
    // slot, a non-DDS/FTEX extension.
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/back.dds",
            "Kit Textures/u0XXXp2 - Copy.dds",
            "Kit Textures/u0XXXg2.dds",
            "Kit Textures/u0XXXp0.dds",
            "Kit Textures/u0XXXp3.png",
        ],
        &[("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST)],
    );
    for file in [
        "Kit Textures/back.dds",
        "Kit Textures/u0XXXp2 - Copy.dds",
        "Kit Textures/u0XXXg2.dds",
        "Kit Textures/u0XXXp0.dds",
        "Kit Textures/u0XXXp3.png",
    ] {
        assert!(plan.leftovers.contains(file), "{file}");
        assert!(!plan.consumed.contains(file), "{file}");
    }
    assert!(plan.copies.is_empty());
}

#[test]
fn a_texture_inside_a_subfolder_is_a_leftover() {
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/714/u0XXXp1.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Textures/714/u0XXXp1.dds", b"tex"),
        ],
    );
    assert!(plan.leftovers.contains("Kit Textures/714/u0XXXp1.dds"));
    assert!(!plan.consumed.contains("Kit Textures/714/u0XXXp1.dds"));
    assert!(plan.copies.is_empty());
}

#[test]
fn a_kit_texture_name_outside_kit_textures_is_not_consumed() {
    let plan = plan(
        &["Kit Configs/XXX_DEF_1st_realUni.bin", "Other/u0XXXp1.dds"],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Other/u0XXXp1.dds", b"tex"),
        ],
    );
    assert!(!plan.consumed.contains("Other/u0XXXp1.dds"));
    assert!(plan.copies.is_empty());
}

#[test]
fn two_textures_landing_on_one_name_keep_the_first() {
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/u0714p1.dds",
            "Kit Textures/u0XXXp1.dds",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Textures/u0714p1.dds", b"714"),
            ("Kit Textures/u0XXXp1.dds", b"xxx"),
        ],
    );
    assert_eq!(
        plan.copies,
        vec![(
            "Kit Textures/u0714p1.dds".to_owned(),
            "Kits/p1/kit.dds".to_owned()
        )]
    );
    assert!(plan.consumed.contains("Kit Textures/u0714p1.dds"));
    // The second is unmigrated, `other` the texture that took the name.
    assert!(plan.consumed.contains("Kit Textures/u0XXXp1.dds"));
    let finding = plan
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "unmigrated_content")
        .expect("unmigrated_content expected");
    assert_eq!(
        finding.scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Kit Textures/u0XXXp1.dds")
        }
    );
    assert_eq!(
        finding.context,
        [
            ("reason".to_owned(), "texture_name_taken".to_owned()),
            ("other".to_owned(), "Kit Textures/u0714p1.dds".to_owned()),
        ]
    );
}

#[test]
fn the_top_folders_match_in_any_letter_case() {
    let plan = plan(
        &[
            "kit configs/XXX_DEF_1st_realUni.bin",
            "KIT TEXTURES/u0XXXp1.dds",
        ],
        &[
            ("kit configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("KIT TEXTURES/u0XXXp1.dds", b"main"),
        ],
    );
    assert_eq!(plan.written[0].0, "Kits/p1/config.toml");
    assert!(plan.copies.contains(&(
        "KIT TEXTURES/u0XXXp1.dds".to_owned(),
        "Kits/p1/kit.dds".to_owned()
    )));
}
