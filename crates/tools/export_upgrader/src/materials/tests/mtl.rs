use super::*;

#[test]
fn a_local_reference_s_kit_magic_is_respelled() {
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &[],
        &[("face", &mtl(&["./skin_u0758p0.dds"]))],
    );
    assert_eq!(rewrites.links.len(), 0);
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(text.contains("path=\"./skin_kitN.dds\""), "{text}");
}

#[test]
fn a_game_directory_reference_is_left_as_written() {
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &[],
        &[(
            "face",
            &mtl(&["model/character/uniform/texture/u0814p1.dds"]),
        )],
    );
    // Nothing changed: no rewrite at all.
    assert!(rewrites.written.is_empty());
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn the_used_set_marks_every_folder_a_non_dummy_reference_reaches() {
    // `used` feeds the `.dds`/`.ftex` pair rule: a local or a game
    // directory reference marks its folded stem in every folder its
    // lookup reaches (the file's folder up to the model folder, or the
    // `./sub` one below the file's own folder alone); a `dummy_` stem in
    // either place is the game's, marking nothing.
    let rewrites = plan(
        &[("a", "Players/07 - A/realkit/face.mtl")],
        &[],
        &[(
            "a",
            &mtl(&[
                "shins.dds",
                "./worn/skin.ftex",
                "model/character/uniform/texture/u0814p1.dds",
                "model/character/uniform/texture/dummy_pad.dds",
                "./dummy_eye.ftex",
            ]),
        )],
    );
    let expected: BTreeSet<(String, String)> = [
        ("players/07 - a".to_owned(), "shins".to_owned()),
        ("players/07 - a/realkit".to_owned(), "shins".to_owned()),
        ("players/07 - a/realkit/worn".to_owned(), "skin".to_owned()),
        ("players/07 - a".to_owned(), "u0814p1".to_owned()),
        ("players/07 - a/realkit".to_owned(), "u0814p1".to_owned()),
    ]
    .into_iter()
    .collect();
    assert_eq!(rewrites.used, expected);
}

#[test]
fn a_local_kit_set_reference_marks_each_member_the_folder_holds() {
    // `kitN`'s set members the folder holds are marked used, as a
    // `Common/` set's are: the pair resolves to its `.dds`, the `.ftex`
    // dropped as the duplicate.
    let rewrites = plan(
        &[
            ("face", "Players/07 - A/face.mtl"),
            ("kit1", "Players/07 - A/kit1.dds"),
            ("kit1f", "Players/07 - A/kit1.ftex"),
            ("skin", "Players/07 - A/skin.dds"),
        ],
        &[],
        &[
            ("face", &mtl(&["./u0XXXp0"])),
            ("kit1", b"dds"),
            ("kit1f", b"ftex"),
            ("skin", b"dds"),
        ],
    );
    // A texture of the folder outside the set is not marked.
    assert!(
        !rewrites
            .used
            .contains(&("players/07 - a".to_owned(), "skin".to_owned())),
        "{:?}",
        rewrites.used
    );
    let copies: Vec<(String, String)> = [
        ("kit1".to_owned(), "Players/07 - A/kit1.dds".to_owned()),
        ("kit1f".to_owned(), "Players/07 - A/kit1.ftex".to_owned()),
    ]
    .into_iter()
    .collect();
    let pairs = crate::texture_pairs::stem_pairs(copies.iter());
    let (findings, dds_dropped) = crate::texture_pairs::resolve(&pairs, &rewrites.used);
    assert!(dds_dropped.is_empty(), "{dds_dropped:?}");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code.code.as_ref(), "texture_duplicate_dropped");
}

#[test]
fn a_kit_stand_in_s_old_spelling_is_written_the_studio_way_and_nothing_else_is() {
    for (name, studio) in [
        ("dummy_kit.dds", "team_kit.dds"),
        ("dummy_gk_kit.dds", "team_gk_kit.dds"),
        ("dummy_kit_srm.dds", "team_kit_srm.dds"),
        ("dummy_gk_kit_back.dds", "team_gk_kit_back.dds"),
        // Letter cases fold; the stem is written lowercase, the extension kept.
        ("Dummy_Kit_SRM.dds", "team_kit_srm.dds"),
        ("DUMMY_GK_KIT.DDS", "team_gk_kit.DDS"),
        // An FMDL texture entry, which carries no extension.
        ("dummy_kit", "team_kit"),
        ("Dummy_GK_Kit", "team_gk_kit"),
    ] {
        assert_eq!(studio_kit_name(name), Some(studio.to_owned()), "{name}");
    }
    for name in [
        "dummy_kitten.dds",
        "dummy_gk_kitten.dds",
        "dummy_nrm.dds",
        "dummy_srm.dds",
        "dummy_bsm.dds",
        "team_kit.dds",
        "team_kitten.dds",
        "hair.dds",
    ] {
        assert_eq!(studio_kit_name(name), None, "{name}");
    }
}

#[test]
fn a_common_keeper_reference_names_the_respelled_file() {
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &["Common/gk_kit1.dds"],
        &[(
            "face",
            &mtl(&["model/character/uniform/common/XXX/u0XXXg1.dds"]),
        )],
    );
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(text.contains("path=\"./gk_kit1.dds\""), "{text}");
    assert_eq!(
        rewrites.links,
        vec!["Players/07 - A/gk_kit1.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_common_dummy_stem_gets_its_marker_respelled_alone() {
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &[],
        &[(
            "face",
            &mtl(&["model/character/uniform/common/XXX/dummy_nrm.dds"]),
        )],
    );
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(
        text.contains("path=\"team_common_folder/dummy_nrm.dds\""),
        "{text}"
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_common_dummy_stem_in_a_sub_keeps_the_sub_as_written() {
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &[],
        &[(
            "face",
            &mtl(&["model/character/uniform/common/XXX/u0XXXp0/dummy_kit.dds"]),
        )],
    );
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(
        text.contains("path=\"team_common_folder/u0XXXp0/team_kit.dds\""),
        "{text}"
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_common_kit_reference_links_the_set_s_members() {
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &["Common/kit1.dds", "Common/kit2.dds"],
        &[(
            "face",
            &mtl(&["model/character/uniform/common/XXX/u0XXXp0.dds"]),
        )],
    );
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(text.contains("path=\"./kitN.dds\""), "{text}");
    assert_eq!(
        rewrites.links,
        vec!["Players/07 - A/kitN.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_kit_set_reference_with_a_member_in_the_folder_is_kept() {
    let rewrites = plan(
        &[
            ("face", "Players/07 - A/face.mtl"),
            ("kit1", "Players/07 - A/kit1.dds"),
        ],
        &["Common/kit1.dds", "Common/kit2.dds"],
        &[
            (
                "face",
                &mtl(&["model/character/uniform/common/XXX/u0XXXp0.dds"]),
            ),
            ("kit1", b"dds"),
        ],
    );
    assert_eq!(rewrites.links.len(), 0);
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(
        text.contains("path=\"team_common_folder/kitN.dds\""),
        "{text}"
    );
    assert_eq!(rewrites.findings.len(), 1);
    assert_eq!(
        rewrites.findings[0].code.code.as_ref(),
        "common_reference_kept"
    );
}

#[test]
fn a_shared_folder_mtl_respells_a_local_reference() {
    let rewrites = plan(
        &[("boots", "Boots/Crocs/boots.mtl")],
        &[],
        &[("boots", &mtl(&["./u0XXXp1.dds"]))],
    );
    let text = written_text(&rewrites, "Boots/Crocs/boots.mtl");
    assert!(text.contains("path=\"./kit1.dds\""), "{text}");
}

#[test]
fn a_shared_folder_mtl_reference_to_a_missing_common_file_is_kept() {
    let rewrites = plan(
        &[("boots", "Boots/Crocs/boots.mtl")],
        &[],
        &[(
            "boots",
            &mtl(&["model/character/uniform/common/XXX/hair.dds"]),
        )],
    );
    assert!(rewrites.links.is_empty());
    let text = written_text(&rewrites, "Boots/Crocs/boots.mtl");
    assert!(
        text.contains("path=\"team_common_folder/hair.dds\""),
        "{text}"
    );
    assert_eq!(rewrites.findings.len(), 1);
    assert_eq!(
        rewrites.findings[0].code.code.as_ref(),
        "common_reference_kept"
    );
    assert_eq!(
        rewrites.findings[0].context,
        vec![(
            "reference".to_owned(),
            "model/character/uniform/common/XXX/hair.dds".to_owned()
        )]
    );
}

#[test]
fn each_missing_common_file_of_an_mtl_is_reported_once() {
    let hair = "model/character/uniform/common/XXX/hair.dds";
    let skin = "model/character/uniform/common/XXX/skin.dds";
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &[],
        &[("face", &mtl(&[hair, hair, skin]))],
    );
    assert_eq!(codes(&rewrites), ["common_reference_kept"; 2]);
    let named: Vec<&str> = rewrites
        .findings
        .iter()
        .map(|finding| finding.context[0].1.as_str())
        .collect();
    assert_eq!(named, [hair, skin]);
}

#[test]
fn two_references_in_one_mtl_link_their_own_common_files() {
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &["Common/hair.dds", "Common/jessie/hair.dds"],
        &[(
            "face",
            &mtl(&[
                "model/character/uniform/common/XXX/hair.dds",
                "model/character/uniform/common/XXX/jessie/hair.dds",
            ]),
        )],
    );
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(text.contains("path=\"./hair.dds\""), "{text}");
    assert!(text.contains("path=\"./jessie/hair.dds\""), "{text}");
    assert_eq!(
        rewrites.links,
        [
            "Players/07 - A/hair.dds.common".to_owned(),
            "Players/07 - A/jessie/hair.dds.common".to_owned(),
        ]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_common_mtl_keeps_its_common_references() {
    let rewrites = plan(
        &[("mtl", "Common/hair.mtl")],
        &["Common/hair.dds"],
        &[(
            "mtl",
            &mtl(&["model/character/uniform/common/XXX/hair.dds"]),
        )],
    );
    let text = written_text(&rewrites, "Common/hair.mtl");
    assert!(
        text.contains("path=\"team_common_folder/hair.dds\""),
        "{text}"
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}
