use super::*;

use crate::roster::{CopiedPlayer, SavePlayer};

/// `roster` with the player of `slot` copying the face of the player `id`, whom
/// the save's teams do not hold.
fn copying(mut roster: Roster, slot: u8, id: u32) -> Roster {
    let player = roster.0.get_mut(&slot).expect("a rostered slot");
    player.copies = Some(CopiedPlayer { id, of_save: None });
    roster
}

/// What was planned for slot 05's face: his markers' names, then each finding's code.
fn face_of(plan: &PlayerFolders) -> Vec<String> {
    let folder = format!("{}/", plan.folders[&5].path);
    let markers = plan
        .markers
        .iter()
        .filter_map(|marker| marker.strip_prefix(&folder))
        .map(str::to_owned);
    let codes = plan.findings.iter().map(|m| m.code.code.to_string());
    markers.chain(codes).collect()
}

#[test]
fn a_face_folder_with_a_model_or_a_face_xml_keeps_its_face_over_a_copy() {
    let real = "common/character0/model/character/face/real/71405";
    let extracted = [
        format!("{real}/face_high.fmdl"),
        format!("{real}/sub/x.model"),
    ];
    let link = "7511.copy";
    let warning = "base_copy_beside_face";
    for (names, engine, expected) in [
        (&["torso.fmdl"][..], Engine::Fox, warning),
        (&["parts/body/torso.model"], Engine::PreFox, warning),
        (&["face.xml"], Engine::PreFox, warning),
        (&["Face.XML", "skin.dds"], Engine::PreFox, warning),
        (&[extracted[0].as_str()], Engine::Fox, warning),
        (&[extracted[1].as_str()], Engine::PreFox, warning),
        (&["skin.dds", "portrait.dds"], Engine::Fox, link),
        (&["torso.fmdl", "ingame_face"], Engine::Fox, link),
        (&["ingame_face.txt", "face.xml"], Engine::PreFox, link),
        // A stray gives him no face, though its name holds a model's.
        (&["torso.fmdl.backup"], Engine::Fox, link),
    ] {
        let paths: Vec<String> = names
            .iter()
            .map(|name| format!("Faces/XXX05 - A/{name}"))
            .collect();
        let roster = copying(roster(&[(5, "A")]), 5, 7511);
        let plan = plan_with_bytes(&paths, Some(&roster), engine, &[]);
        assert_eq!(face_of(&plan), [expected], "{names:?}");
        assert!(!plan.folders[&5].ingame_face, "{names:?}");
    }
}

#[test]
fn a_kept_faces_warning_names_its_folder_and_the_copied_id() {
    let files = files(&["Faces/XXX05 - A/torso.fmdl"]);
    let roster = copying(roster(&[(5, "A")]), 5, 7511);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    let finding = finding_at(&plan, "base_copy_beside_face", "Faces/XXX05 - A");
    assert_eq!(finding.severity, Severity::Warning);
    assert_eq!(finding.disposition, Disposition::Keep);
    assert_eq!(finding.context, [("id".to_owned(), "7511".to_owned())]);
}

#[test]
fn an_empty_face_folder_gets_the_link() {
    let plan = player_folders(
        &[],
        &files(&["Faces", "Faces/XXX05 - A"]),
        Some(&copying(roster(&[(5, "A")]), 5, 7511)),
        Engine::Fox,
        |_, _| false,
    );
    assert_eq!(face_of(&plan), ["7511.copy"]);
}

#[test]
fn a_boots_folders_model_is_no_face_of_his_own() {
    // No face folder, or one holding textures alone, on each engine; then a
    // boots folder with no model. The boots merge into his folder on Fox and stay
    // shared on pre-Fox.
    let boots = "Boots/k0430 - Crocs/boots.fmdl";
    let texture = "Faces/XXX05 - A/skin.dds";
    for (paths, engine, expected) in [
        (&[boots][..], Engine::Fox, &["7511.copy"][..]),
        (&[boots, texture], Engine::Fox, &["7511.copy"]),
        (&[boots], Engine::PreFox, &["7511.copy", "Crocs.boots"]),
        (
            &[boots, texture],
            Engine::PreFox,
            &["7511.copy", "Crocs.boots"],
        ),
        (
            &["Boots/k0430 - Crocs/boots.skl"],
            Engine::Fox,
            &["7511.copy", "fpc_on"],
        ),
    ] {
        let roster = copying(wearing(&[(5, ("A", 430, 0))]), 5, 7511);
        let plan = plan_with_bytes(&files(paths), Some(&roster), engine, &[]);
        assert_eq!(face_of(&plan), expected, "{paths:?} {engine:?}");
        assert!(!plan.folders[&5].ingame_face, "{paths:?} {engine:?}");
    }
}

#[test]
fn only_a_written_link_to_a_player_of_the_save_is_reported() {
    // Slot 05 has no face of his own, 06 has one, 07 gets no folder.
    let files = files(&["Faces/XXX05 - A/skin.dds", "Faces/XXX06 - B/torso.fmdl"]);
    let mut roster = roster(&[(5, "moonman"), (6, "B"), (7, "C")]);
    for player in roster.0.values_mut() {
        player.copies = Some(CopiedPlayer {
            id: 71402,
            of_save: Some(SavePlayer {
                name: "snuffy".to_owned(),
                team: "/co/".to_owned(),
            }),
        });
    }
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    assert_eq!(plan.markers, ["Players/05 - A/71402.copy"]);
    let [reported, kept] = plan.findings.as_slice() else {
        panic!("one finding for 05 and one for 06: {:?}", plan.findings)
    };
    assert_eq!(kept.code.code, "base_copy_beside_face");
    assert_eq!(reported.code.code, "base_copy_of_save_player");
    assert_eq!(reported.severity, Severity::Info);
    assert_eq!(reported.disposition, Disposition::Keep);
    assert_eq!(reported.scope, Scope::Export { export_id: INPUT });
    assert_eq!(
        reported.context,
        [
            ("slot", "05"),
            ("name", "moonman"),
            ("id", "71402"),
            ("copied", "snuffy"),
            ("team", "/co/"),
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
    );
}
