use super::*;

#[test]
fn a_named_common_segment_links_as_the_team_s_common() {
    // `common/vg/` is the team's Common as `XXX` is: the compiler reads
    // any segment as the team's own there.
    let face = mtl(&["model/character/uniform/common/vg/env.dds"]);
    let rewrites = plan_for(
        &vg(),
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/env.dds"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    let out = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(out.contains("./env.dds"), "{out}");
    assert_eq!(rewrites.links, ["Players/07 - A/env.dds.common".to_owned()]);
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_named_common_segment_kept_is_respelled_team_folder() {
    let face = mtl(&["model/character/uniform/common/VG/fbm_s.dds"]);
    let rewrites = plan_for(
        &vg(),
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &[],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    let out = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(out.contains("team_common_folder/fbm_s.dds"), "{out}");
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
fn a_common_mtl_s_segment_of_another_length_is_respelled_team_folder() {
    let file = mtl(&["model/character/uniform/common/refs/refkit/texture.dds"]);
    let rewrites = plan_for(
        &vg(),
        &[("Common/refkit.mtl", "Common/refkit.mtl")],
        &[],
        &[("Common/refkit.mtl", &file)],
    );
    let out = written_text(&rewrites, "Common/refkit.mtl");
    assert!(
        out.contains("team_common_folder/refkit/texture.dds"),
        "{out}"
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
fn a_reference_into_common_becomes_the_bare_name_and_the_link() {
    let face = mtl(&["model/character/uniform/common/XXX/hair.dds"]);
    let rewrites = plan(
        &[
            ("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl"),
            ("Faces/XXX07 - A/face.fmdl", "Players/07 - A/face.fmdl"),
        ],
        &["Common/hair.dds"],
        &[
            ("Faces/XXX07 - A/face.mtl", &face),
            ("Faces/XXX07 - A/face.fmdl", b"x"),
        ],
    );
    let out = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(out.contains("./hair.dds"), "{out}");
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/hair.dds.common".to_owned()]
    );
    // The marker's own spelling and case likewise.
    let face = mtl(&["MODEL/Character/Uniform/Common/714/Hair.DDS"]);
    let rewrites = plan(
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/hair.dds"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    let out = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(out.contains("./Hair.DDS"), "{out}");
    // `Common/hair.png` is found by stem and the link names its file.
    let rewrites = plan(
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/hair.png"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/hair.png.common".to_owned()]
    );
}

#[test]
fn a_common_subfolder_reference_links_at_the_path_below_the_folder() {
    let face = mtl(&["model/character/uniform/common/XXX/jessie/hair.dds"]);
    let rewrites = plan(
        &[
            ("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl"),
            (
                "Faces/XXX07 - A/realkit/x.mtl",
                "Players/07 - A/realkit/x.mtl",
            ),
        ],
        &["Common/jessie/hair.dds"],
        &[
            ("Faces/XXX07 - A/face.mtl", &face),
            ("Faces/XXX07 - A/realkit/x.mtl", &face),
        ],
    );
    // The root `.mtl` gets the path below the model folder and the
    // mirrored link; the subfolder `.mtl`'s is kept, `???` respelled.
    let out = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(out.contains("./jessie/hair.dds"), "{out}");
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/jessie/hair.dds.common".to_owned()]
    );
    let out = written_text(&rewrites, "Players/07 - A/realkit/x.mtl");
    assert!(out.contains("team_common_folder/jessie/hair.dds"), "{out}");
    let kept = rewrites
        .findings
        .iter()
        .find(|m| m.code.code.as_ref() == "common_reference_kept")
        .expect("common_reference_kept expected");
    assert_eq!(
        kept.context,
        vec![(
            "reference".to_owned(),
            "model/character/uniform/common/XXX/jessie/hair.dds".to_owned()
        )]
    );
    assert_eq!(
        kept.scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Faces/XXX07 - A/realkit/x.mtl")
        }
    );
}

#[test]
fn a_folder_file_of_the_stem_keeps_the_reference() {
    // `Players/07 - A/` already holds `hair.png`: the link would clash
    // or lose to the nearer file — kept.
    let face = mtl(&["model/character/uniform/common/XXX/hair.dds"]);
    let rewrites = plan(
        &[
            ("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl"),
            ("Faces/XXX07 - A/hair.png", "Players/07 - A/hair.png"),
        ],
        &["Common/hair.dds"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    let out = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(out.contains("team_common_folder/hair.dds"), "{out}");
    assert!(rewrites.links.is_empty());
    // From a subfolder `.mtl` the bare name looks up to the model folder,
    // so the root's `hair.png` keeps it too.
    let rewrites = plan(
        &[
            (
                "Faces/XXX07 - A/realkit/apc.mtl",
                "Players/07 - A/realkit/apc.mtl",
            ),
            ("Faces/XXX07 - A/hair.png", "Players/07 - A/hair.png"),
        ],
        &["Common/hair.dds"],
        &[("Faces/XXX07 - A/realkit/apc.mtl", &face)],
    );
    let out = written_text(&rewrites, "Players/07 - A/realkit/apc.mtl");
    assert!(out.contains("team_common_folder/hair.dds"), "{out}");
    assert!(rewrites.links.is_empty());
    // A model's link of that stem claims no texture: the link is made.
    let rewrites = plan(
        &[
            ("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl"),
            (
                "Faces/XXX07 - A/hair.model.common",
                "Players/07 - A/hair.model.common",
            ),
        ],
        &["Common/hair.dds"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    assert_eq!(
        rewrites.links,
        ["Players/07 - A/hair.dds.common".to_owned()]
    );
    // Two `.mtl` files naming one `Common/` file share its one link.
    let two = plan(
        &[
            ("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl"),
            ("Faces/XXX07 - A/other.mtl", "Players/07 - A/other.mtl"),
        ],
        &["Common/hair.dds"],
        &[
            ("Faces/XXX07 - A/face.mtl", &face),
            ("Faces/XXX07 - A/other.mtl", &face),
        ],
    );
    assert_eq!(two.links, ["Players/07 - A/hair.dds.common".to_owned()]);
    for output in ["Players/07 - A/face.mtl", "Players/07 - A/other.mtl"] {
        assert!(
            written_text(&two, output).contains("./hair.dds"),
            "{output}"
        );
    }
}

#[test]
fn an_mtl_naming_nothing_stays_as_it_is_an_unparsable_one_is_unmigrated() {
    // `./face.dds` and `model/character/face/common/` are not the team's
    // Common — nothing changes, so nothing is written. `bad.mtl` does
    // not parse even dropping stray text: unmigrated content, its parse
    // error in the context (step 7); the copy loop still carries it.
    let unchanged = mtl(&["./face.dds", "model/character/face/common/face_eyelash.dds"]);
    let bad = b"mtl".to_vec();
    let plan = plan(
        &[
            ("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl"),
            ("Faces/XXX07 - A/bad.mtl", "Players/07 - A/bad.mtl"),
        ],
        &["Common/hair.dds"],
        &[
            ("Faces/XXX07 - A/face.mtl", &unchanged),
            ("Faces/XXX07 - A/bad.mtl", &bad),
        ],
    );
    assert!(plan.written.is_empty());
    assert!(plan.links.is_empty());
    assert_eq!(codes(&plan), ["unmigrated_content"]);
    let finding = &plan.findings[0];
    assert_eq!(
        finding.scope,
        Scope::File {
            export_id: INPUT,
            path: path_scope("Faces/XXX07 - A/bad.mtl"),
        }
    );
    assert_eq!(
        finding.context[0],
        ("reason".to_owned(), "mtl_unparsable".to_owned())
    );
    assert!(
        finding.context.iter().any(|(key, _)| key == "error"),
        "{:?}",
        finding.context
    );
}

#[test]
fn stray_text_is_dropped_and_the_set_written_back_as_it_came() {
    // Step 7's clean (the real `72117 - Lisa`'s `apc.mtl` `\`): the text
    // is dropped on the tolerant read, the set written back — wrapped
    // again when it was — and the file reported. Neither reference
    // changes, so the write-back is the stray text's alone.
    let stray = mtl(&["./skin.dds"]);
    let stray = String::from_utf8(stray)
        .unwrap()
        .replace("    </material>", "\\\n    </material>")
        .into_bytes();
    let wrapped = wezlib::compress(&stray);
    let rewrites = plan(
        &[
            ("Faces/XXX07 - A/apc.mtl", "Players/07 - A/apc.mtl"),
            ("Faces/XXX07 - A/wrapped.mtl", "Players/07 - A/wrapped.mtl"),
        ],
        &[],
        &[
            ("Faces/XXX07 - A/apc.mtl", &stray),
            ("Faces/XXX07 - A/wrapped.mtl", &wrapped),
        ],
    );
    for (output, was_wrapped) in [
        ("Players/07 - A/apc.mtl", false),
        ("Players/07 - A/wrapped.mtl", true),
    ] {
        let (_, bytes) = rewrites
            .written
            .iter()
            .find(|(path, _)| path == output)
            .unwrap_or_else(|| panic!("{output} was not written back"));
        assert_eq!(wezlib::is_wrapped(bytes), was_wrapped, "{output}");
        let set = MaterialSet::read(bytes).expect("the written set parses");
        assert_eq!(set.materials.len(), 1, "{output}");
    }
    assert_eq!(
        codes(&rewrites),
        ["mtl_stray_text_dropped", "mtl_stray_text_dropped"]
    );
}

#[test]
fn the_common_file_must_match_both_folder_and_stem() {
    // `Common/` holds `beard.dds` (the folder, not the stem) and
    // `jessie/hair.dds` (the stem, not the folder): `hair` is kept.
    let face = mtl(&["model/character/uniform/common/XXX/hair.dds"]);
    let rewrites = plan(
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/beard.dds", "Common/jessie/hair.dds"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    let out = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(out.contains("team_common_folder/hair.dds"), "{out}");
    assert!(rewrites.links.is_empty());
}

#[test]
fn two_common_files_named_from_one_folder_both_link() {
    let face = mtl(&[
        "model/character/uniform/common/XXX/hair.dds",
        "model/character/uniform/common/XXX/beard.dds",
    ]);
    let rewrites = plan(
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/beard.dds", "Common/hair.dds"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    assert_eq!(
        rewrites.links,
        [
            "Players/07 - A/beard.dds.common".to_owned(),
            "Players/07 - A/hair.dds.common".to_owned()
        ]
    );
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_shared_folder_mtl_keeps_the_reference_with_team_folder() {
    // A `.mtl` of a shared `Boots/`/`Gloves/` folder keeps its Common
    // references as written but `team_folder` — no finding and no link
    // (the pre-Fox compile reads no shared folder's `.common` links).
    let boots = mtl(&["model/character/uniform/common/XXX/hair.dds"]);
    let rewrites = plan(
        &[("Boots/k0430 - Crocs/boots.mtl", "Boots/Crocs/boots.mtl")],
        &["Common/hair.dds"],
        &[("Boots/k0430 - Crocs/boots.mtl", &boots)],
    );
    let out = written_text(&rewrites, "Boots/Crocs/boots.mtl");
    assert!(out.contains("team_common_folder/hair.dds"), "{out}");
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty());
}

#[test]
fn a_non_texture_of_the_stem_in_common_is_no_link_target() {
    // `Common/hair.mtl` shares the stem but is no texture: kept and
    // warned, no link.
    let face = mtl(&["model/character/uniform/common/XXX/hair.dds"]);
    let rewrites = plan(
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/hair.mtl"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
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
fn two_textures_of_the_stem_in_one_common_directory_keep_the_reference() {
    // `Common/hair.dds` beside `Common/hair.png`: both textures of the
    // stem in the directory, so no single file the link could spell —
    // kept and warned.
    let face = mtl(&["model/character/uniform/common/XXX/hair.dds"]);
    let rewrites = plan(
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/hair.dds", "Common/hair.png"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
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
fn a_rewritten_mtl_keeps_the_wesys_wrap() {
    let face = wezlib::compress(&mtl(&["model/character/uniform/common/XXX/hair.dds"]));
    let rewrites = plan(
        &[("Faces/XXX07 - A/face.mtl", "Players/07 - A/face.mtl")],
        &["Common/hair.dds"],
        &[("Faces/XXX07 - A/face.mtl", &face)],
    );
    let (_, bytes) = rewrites
        .written
        .iter()
        .find(|(path, _)| path == "Players/07 - A/face.mtl")
        .expect("the .mtl was rewritten");
    assert!(wezlib::is_wrapped(bytes));
    let out = String::from_utf8(wezlib::decompress(bytes).unwrap()).unwrap();
    assert!(out.contains("./hair.dds"), "{out}");
}
