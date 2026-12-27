use super::*;

#[test]
fn an_fmdl_common_reference_becomes_the_stem_and_the_link() {
    let face = fmdl(&[(
        "/Assets/pes16/model/character/common/000/sourceimages/",
        "hair.dds",
    )]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &["Common/hair.dds"],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./".to_owned(), "hair.dds".to_owned())
    );
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/hair.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_shared_fmdl_common_subfolder_links_below_the_folder() {
    let boots = fmdl(&[(
        "/Assets/pes16/model/character/common/000/Boots/sourceimages/",
        "x.dds",
    )]);
    let rewrites = plan(
        &[("boots", "Boots/Crocs/boots.fmdl")],
        &["Common/Boots/x.dds"],
        &[("boots", &boots)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Boots/Crocs/boots.fmdl")[0],
        ("./Boots/".to_owned(), "x.dds".to_owned())
    );
    assert_eq!(
        rewrites.links,
        ["Boots/Crocs/Boots/x.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_common_reference_with_a_studio_token_beside_the_legacy_one_links_the_set() {
    // The real VGL26 layout: the file's own `kit1_` prefix reads as the
    // author's variant, so the respelled reference is the set's only token.
    let boots = fmdl(&[(
        "/Assets/pes16/model/character/common/000/sourceimages/",
        "kit1_u0827p0.dds",
    )]);
    let rewrites = plan(
        &[("boots", "Boots/VIVLOS/boots.fmdl")],
        &[
            "Common/kit_tex1_kit1.dds",
            "Common/kit_tex1_kit2.dds",
            "Common/kit_tex1_kit3.dds",
            "Common/kit_tex1_kit4.dds",
        ],
        &[("boots", &boots)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Boots/VIVLOS/boots.fmdl")[0],
        ("./".to_owned(), "kit_tex1_kitN.dds".to_owned())
    );
    assert_eq!(
        rewrites.links,
        ["Boots/VIVLOS/kit_tex1_kitN.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_common_kit_reference_links_the_set() {
    let face = fmdl(&[(
        "/Assets/pes16/model/character/common/000/u0XXXp0/sourceimages/",
        "armor_bsm",
    )]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &["Common/kit1/armor_bsm.dds"],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./kitN/".to_owned(), "armor_bsm".to_owned())
    );
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/kitN/armor_bsm.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_common_keeper_reference_respells_to_gk_kit() {
    let face = fmdl(&[(
        "/Assets/pes16/model/character/common/000/sourceimages/",
        "u0XXXg1.dds",
    )]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &["Common/gk_kit1.dds"],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./".to_owned(), "gk_kit1.dds".to_owned())
    );
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/gk_kit1.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_common_reference_whose_texture_is_missing_is_kept() {
    let face = fmdl(&[(
        "/Assets/pes16/model/character/common/000/sourceimages/",
        "hair.dds",
    )]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &[],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("team_common_folder/".to_owned(), "hair.dds".to_owned())
    );
    assert!(rewrites.links.is_empty());
    assert_eq!(rewrites.findings.len(), 1);
    assert_eq!(
        rewrites.findings[0].code.code.as_ref(),
        "common_reference_kept"
    );
    assert_eq!(
        rewrites.findings[0].context,
        vec![(
            "reference".to_owned(),
            "/Assets/pes16/model/character/common/000/sourceimages/hair.dds".to_owned()
        )]
    );
}

#[test]
fn an_fmdl_common_reference_the_folder_claims_is_kept() {
    // `hair.dds` is in `Common/` but the folder holds a texture of its
    // stem: the link would clash — kept and reported.
    let face = fmdl(&[(
        "/Assets/pes16/model/character/common/000/sourceimages/",
        "hair.dds",
    )]);
    let rewrites = plan(
        &[
            (
                "Faces/XXX07 - A/face_high.fmdl",
                "Players/07 - A/face_high.fmdl",
            ),
            ("Faces/XXX07 - A/hair.dds", "Players/07 - A/hair.dds"),
        ],
        &["Common/hair.dds"],
        &[
            ("Faces/XXX07 - A/face_high.fmdl", &face),
            ("Faces/XXX07 - A/hair.dds", b"h"),
        ],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("team_common_folder/".to_owned(), "hair.dds".to_owned())
    );
    assert!(rewrites.links.is_empty());
    assert_eq!(
        rewrites
            .findings
            .iter()
            .map(|m| m.code.code.as_ref())
            .collect::<Vec<_>>(),
        ["common_reference_kept"]
    );
}

#[test]
fn an_fmdl_common_reference_in_another_letter_case_respells_the_marker() {
    let face = fmdl(&[(
        "/ASSETS/PES16/MODEL/CHARACTER/COMMON/000/sourceimages/",
        "hair.dds",
    )]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &[],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("team_common_folder/".to_owned(), "hair.dds".to_owned())
    );
    assert_eq!(
        rewrites
            .findings
            .iter()
            .map(|m| m.code.code.as_ref())
            .collect::<Vec<_>>(),
        ["common_reference_kept"]
    );
}

#[test]
fn an_fmdl_in_a_subfolder_naming_a_common_subfolder_is_kept() {
    // `realkit/x.fmdl` naming `common/000/Boots/…`: the path below the
    // model folder and the mirrored link cannot agree — kept.
    let kit = fmdl(&[(
        "/Assets/pes16/model/character/common/000/Boots/sourceimages/",
        "x.dds",
    )]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/realkit/x.fmdl",
            "Players/07 - A/realkit/x.fmdl",
        )],
        &["Common/Boots/x.dds"],
        &[("Faces/XXX07 - A/realkit/x.fmdl", &kit)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/realkit/x.fmdl")[0],
        ("team_common_folder/Boots/".to_owned(), "x.dds".to_owned())
    );
    assert!(rewrites.links.is_empty());
    assert_eq!(
        rewrites
            .findings
            .iter()
            .map(|m| m.code.code.as_ref())
            .collect::<Vec<_>>(),
        ["common_reference_kept"]
    );
}

#[test]
fn the_fox_common_reference_needs_a_folder_but_sourceimages_and_sourceimages() {
    assert_eq!(
        reference_into_fox_common("/Assets/pes16/model/character/common/000/sourceimages/"),
        Some(("000", ""))
    );
    // Any folder but the game's own `sourceimages` is the team's, however
    // long: a team ID, `XXX`, a name.
    for (directory, marker) in [
        (
            "/Assets/pes16/model/character/common/00/sourceimages/",
            "00",
        ),
        (
            "/Assets/pes16/model/character/common/0000/sourceimages/",
            "0000",
        ),
        (
            "/Assets/pes16/model/character/common/ikachan/sourceimages/",
            "ikachan",
        ),
    ] {
        assert_eq!(
            reference_into_fox_common(directory),
            Some((marker, "")),
            "{directory}"
        );
    }
    // The game's own `sourceimages` is no team's, a folder below it ending in
    // `sourceimages/` too, and the rest must end in `sourceimages/`.
    for directory in [
        "/Assets/pes16/model/character/common/sourceimages/",
        "/Assets/pes16/model/character/common/sourceimages/sourceimages/",
        "/Assets/pes16/model/character/common/SourceImages/sourceimages/",
        "/Assets/pes16/model/character/common/000/not_the_marker_end_at_all/",
    ] {
        assert_eq!(reference_into_fox_common(directory), None, "{directory}");
    }
}

#[test]
fn fmdl_entries_the_classes_keep_are_not_written() {
    // The kept spellings: the Studio short form for a `dummy_` stem, the
    // game's kit texture folder, and a directory below the game's own
    // `sourceimages/` in either letter case (kept as written, not
    // `common_folder/`).
    let face = fmdl(&[
        ("team_common_folder/", "dummy_nrm.dds"),
        (
            "/Assets/pes16/model/character/uniform/texture/",
            "u0XXXp1.dds",
        ),
        (
            "/Assets/pes16/model/character/common/sourceimages/sub/",
            "zero.dds",
        ),
        (
            "/Assets/pes16/model/character/common/SourceImages/sub/",
            "zero.dds",
        ),
    ]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &[],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    // Nothing respelled, nothing linked, nothing reported: no rewrite.
    assert!(rewrites.written.is_empty());
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_common_directory_without_sourceimages_keeps_its_path_and_names_team_folder() {
    // `common/000/foo/` is no team-Common reference (no `sourceimages/`
    // end) but its folder is the old spelling the compiler refuses: kept,
    // the folder respelled, nothing linked or reported. The game's own
    // `common/sourceimages/` beside it is written `common_folder/`.
    let face = fmdl(&[
        ("/Assets/pes16/model/character/common/000/foo/", "a.dds"),
        (
            "/Assets/pes16/model/character/common/sourceimages/",
            "zero.dds",
        ),
    ]);
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &[],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    // The first two entries: `fmdl` keeps the base model's own after them.
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[..2],
        [
            (
                "/Assets/pes16/model/character/common/team_folder/foo/".to_owned(),
                "a.dds".to_owned()
            ),
            ("common_folder/".to_owned(), "zero.dds".to_owned()),
        ]
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_other_directory_becomes_the_model_s_own_folder() {
    let face = fmdl(&[(
        "/Assets/pes16/model/character/face/real/00000/sourceimages/",
        "skin.dds",
    )]);
    // `skin.dds` in the folder: `./`, no link.
    let rewrites = plan(
        &[
            (
                "Faces/XXX07 - A/face_high.fmdl",
                "Players/07 - A/face_high.fmdl",
            ),
            ("Faces/XXX07 - A/skin.dds", "Players/07 - A/skin.dds"),
        ],
        &[],
        &[
            ("Faces/XXX07 - A/face_high.fmdl", &face),
            ("Faces/XXX07 - A/skin.dds", b"s"),
        ],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./".to_owned(), "skin.dds".to_owned())
    );
    assert!(rewrites.links.is_empty());
    // `skin.dds` only in `Common/`: `./` and the link.
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &["Common/skin.dds"],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./".to_owned(), "skin.dds".to_owned())
    );
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/skin.dds.common".to_owned()]
    );
    // Nowhere: `./`, no link, no finding.
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &[],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./".to_owned(), "skin.dds".to_owned())
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_kit_name_links_when_a_member_sits_in_the_folder() {
    let face = fmdl(&[(
        "/Assets/pes16/model/character/face/real/00000/sourceimages/",
        "u0805p0.dds",
    )]);
    let rewrites = plan(
        &[
            (
                "Faces/XXX07 - A/face_high.fmdl",
                "Players/07 - A/face_high.fmdl",
            ),
            ("Faces/XXX07 - A/kit1.dds", "Players/07 - A/kit1.dds"),
        ],
        &[],
        &[
            ("Faces/XXX07 - A/face_high.fmdl", &face),
            ("Faces/XXX07 - A/kit1.dds", b"k"),
        ],
    );
    // `kit1.dds` in the folder is a member of `kitN`'s set: `./` `kitN`,
    // no link.
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./".to_owned(), "kitN.dds".to_owned())
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_common_fmdl_keeps_its_common_references() {
    let boots = fmdl(&[(
        "/Assets/pes16/model/character/common/000/sourceimages/",
        "x.dds",
    )]);
    let rewrites = plan(
        &[("common", "Common/boots.fmdl")],
        &["Common/x.dds"],
        &[("common", &boots)],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Common/boots.fmdl")[0],
        ("team_common_folder/".to_owned(), "x.dds".to_owned())
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_fallback_entry_respells_its_file_name_alone() {
    // The dropped directory's legacy token marks nothing the output
    // keeps: `…/u0714p1/sourceimages/` + `kit1` becomes `./` + `kit1`,
    // not `kit_tex1`.
    let face = fmdl(&[(
        "/Assets/pes16/model/character/uniform/u0714p1/sourceimages/",
        "kit1",
    )]);
    let rewrites = plan(
        &[
            (
                "Faces/XXX07 - A/face_high.fmdl",
                "Players/07 - A/face_high.fmdl",
            ),
            ("Faces/XXX07 - A/kit1.dds", "Players/07 - A/kit1.dds"),
        ],
        &[],
        &[
            ("Faces/XXX07 - A/face_high.fmdl", &face),
            ("Faces/XXX07 - A/kit1.dds", b"k"),
        ],
    );
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("./".to_owned(), "kit1".to_owned())
    );
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_that_does_not_read_is_copied_as_it_is() {
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &[],
        &[("Faces/XXX07 - A/face_high.fmdl", b"fmdl")],
    );
    assert!(rewrites.written.is_empty());
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn an_fmdl_the_lift_refuses_keeps_its_rewrite_and_finding() {
    // A file with anti-blur copies, since one without is never lifted.
    let file = FmdlFile::read(&fmdl(&[(
        "/Assets/pes16/model/character/common/000/sourceimages/",
        "hair.dds",
    )]))
    .unwrap();
    let mut model = fmdl::Model::from_file(&file).unwrap();
    model.extensions.antiblur = false;
    for mesh in &mut model.meshes {
        mesh.has_antiblur_meshes = true;
    }
    fmdl::ops::antiblur::encode(&mut model).unwrap();
    let mut file = model.to_file().unwrap();
    // Mesh 0's material index dangling: `FmdlFile::read` accepts the
    // file, `Model::from_file` refuses it.
    file.meshes[0].material_instance_id = u16::try_from(file.material_instances.len()).unwrap();
    assert!(fmdl::has_antiblur_copies(&file));
    assert!(fmdl::Model::from_file(&file).is_err());
    let face = file.write();
    let rewrites = plan(
        &[(
            "Faces/XXX07 - A/face_high.fmdl",
            "Players/07 - A/face_high.fmdl",
        )],
        &[],
        &[("Faces/XXX07 - A/face_high.fmdl", &face)],
    );
    // The lift failed after the texture rewrite: the file is written
    // with it, and the finding the rewrite made is reported, once though
    // the copy's material names the texture too.
    assert_eq!(
        fmdl_paths(&rewrites, "Players/07 - A/face_high.fmdl")[0],
        ("team_common_folder/".to_owned(), "hair.dds".to_owned())
    );
    assert_eq!(codes(&rewrites), ["common_reference_kept"]);
}
