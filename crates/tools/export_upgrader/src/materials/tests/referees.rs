use super::*;

#[test]
fn a_referee_common_reference_his_folder_holds_names_it_there() {
    let face = mtl(&["model/character/uniform/common/XXX/hair.dds"]);
    let rewrites = plan_for(
        &refs(),
        &[
            ("face", "Players/arbiter/face.mtl"),
            ("hair", "Players/arbiter/hair.dds"),
        ],
        &[],
        &[("face", &face), ("hair", b"h")],
    );
    let text = written_text(&rewrites, "Players/arbiter/face.mtl");
    assert!(text.contains("path=\"./hair.dds\""), "{text}");
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
    // A team's folder holding the stem keeps the reference, as before.
    let rewrites = plan(
        &[
            ("face", "Players/07 - A/face.mtl"),
            ("hair", "Players/07 - A/hair.dds"),
        ],
        &[],
        &[("face", &face), ("hair", b"h")],
    );
    let text = written_text(&rewrites, "Players/07 - A/face.mtl");
    assert!(
        text.contains("path=\"team_common_folder/hair.dds\""),
        "{text}"
    );
    assert!(rewrites.links.is_empty());
    assert_eq!(codes(&rewrites), ["common_reference_kept"]);
}

#[test]
fn a_referee_common_subfolder_reference_names_the_folder_s_subfolder() {
    let face = mtl(&["model/character/uniform/common/XXX/kit/sock.dds"]);
    let rewrites = plan_for(
        &refs(),
        &[
            ("face", "Players/arbiter/face.mtl"),
            ("sock", "Players/arbiter/kit/sock.dds"),
        ],
        &[],
        &[("face", &face), ("sock", b"s")],
    );
    let text = written_text(&rewrites, "Players/arbiter/face.mtl");
    assert!(text.contains("path=\"./kit/sock.dds\""), "{text}");
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
    // From a subfolder's `.mtl`, `./kit/` would name `kit/kit/`: the
    // team rule keeps the reference.
    let rewrites = plan_for(
        &refs(),
        &[
            ("face", "Players/arbiter/kit/face.mtl"),
            ("sock", "Players/arbiter/kit/sock.dds"),
        ],
        &[],
        &[("face", &face), ("sock", b"s")],
    );
    let text = written_text(&rewrites, "Players/arbiter/kit/face.mtl");
    assert!(
        text.contains("path=\"team_common_folder/kit/sock.dds\""),
        "{text}"
    );
    assert_eq!(codes(&rewrites), ["common_reference_kept"]);
}

#[test]
fn a_referee_common_reference_his_folder_lacks_links_the_export_s_common() {
    let face = mtl(&["model/character/uniform/common/XXX/moe.dds"]);
    let rewrites = plan_for(
        &refs(),
        &[("face", "Players/arbiter/face.mtl")],
        &["Common/moe.dds"],
        &[("face", &face)],
    );
    let text = written_text(&rewrites, "Players/arbiter/face.mtl");
    assert!(text.contains("path=\"./moe.dds\""), "{text}");
    assert_eq!(
        rewrites.links,
        ["Players/arbiter/moe.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
}

#[test]
fn a_referee_bare_reference_only_common_holds_is_linked() {
    let face = mtl(&["./whistle.dds"]);
    let rewrites = plan_for(
        &refs(),
        &[("face", "Players/arbiter/face.mtl")],
        &["Common/whistle.dds"],
        &[("face", &face)],
    );
    // The reference is already the Studio spelling: no rewrite.
    assert!(rewrites.written.is_empty());
    assert_eq!(
        rewrites.links,
        ["Players/arbiter/whistle.dds.common".to_owned()]
    );
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
    // A team's bare reference gets no link.
    let rewrites = plan(
        &[("face", "Players/07 - A/face.mtl")],
        &["Common/whistle.dds"],
        &[("face", &face)],
    );
    assert!(rewrites.written.is_empty());
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
}

#[test]
fn a_referee_bare_reference_his_folder_holds_gets_no_link() {
    let face = mtl(&["./skin.dds"]);
    let rewrites = plan_for(
        &refs(),
        &[
            ("face", "Players/arbiter/face.mtl"),
            ("skin", "Players/arbiter/skin.dds"),
        ],
        &["Common/skin.dds"],
        &[("face", &face), ("skin", b"s")],
    );
    assert!(rewrites.written.is_empty());
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
}

#[test]
fn a_referee_bare_dummy_reference_is_neither_linked_nor_marked() {
    // A `dummy_` stem is the game's, looked up nowhere: no link though
    // `Common/` holds the stem, and the pair's stem not marked used.
    let face = mtl(&["./dummy_srm.dds"]);
    let rewrites = plan_for(
        &refs(),
        &[
            ("face", "Players/arbiter/face.mtl"),
            ("srm", "Players/arbiter/dummy_srm.ftex"),
        ],
        &["Common/dummy_srm.dds"],
        &[("face", &face), ("srm", b"f")],
    );
    assert!(rewrites.written.is_empty());
    assert!(rewrites.links.is_empty());
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
    assert!(
        !rewrites
            .used
            .contains(&("players/arbiter".to_owned(), "dummy_srm".to_owned()))
    );
}

#[test]
fn a_referee_fmdl_names_his_folder_s_texture_and_links_a_bare_common_one() {
    let boots = fmdl(&[
        (
            "/Assets/pes16/model/character/common/000/sourceimages/",
            "arbiter.dds",
        ),
        ("./", "whistle"),
        ("", "horn"),
    ]);
    let rewrites = plan_for(
        &refs(),
        &[
            ("boots", "Players/arbiter/boots.fmdl"),
            ("arbiter", "Players/arbiter/arbiter.dds"),
        ],
        &["Common/horn.dds", "Common/whistle.dds"],
        &[("boots", &boots), ("arbiter", b"a")],
    );
    let paths = fmdl_paths(&rewrites, "Players/arbiter/boots.fmdl");
    assert_eq!(paths[0], ("./".to_owned(), "arbiter.dds".to_owned()));
    assert_eq!(paths[1], ("./".to_owned(), "whistle".to_owned()));
    assert_eq!(paths[2], ("".to_owned(), "horn".to_owned()));
    // An empty directory is a bare reference too.
    assert_eq!(
        rewrites.links,
        [
            "Players/arbiter/horn.dds.common".to_owned(),
            "Players/arbiter/whistle.dds.common".to_owned()
        ]
    );
    assert!(rewrites.findings.is_empty(), "{:?}", codes(&rewrites));
}

#[test]
fn a_kept_common_reference_writes_team_folder_its_kit_magic_respelled() {
    // The kept reference's folder after `common/` is `team_folder`, its
    // kit magic still respelled, the missing file still reported.
    let face = mtl(&["model/character/uniform/common/XXX/u0XXXp1/missing.dds"]);
    let rewrites = plan_for(
        &team(),
        &[("face", "Players/15 - Snuffy/face.mtl")],
        &[],
        &[("face", &face)],
    );
    let text = written_text(&rewrites, "Players/15 - Snuffy/face.mtl");
    assert!(
        text.contains("path=\"team_common_folder/kit1/missing.dds\""),
        "{text}"
    );
    assert_eq!(codes(&rewrites), ["common_reference_kept"]);
}
