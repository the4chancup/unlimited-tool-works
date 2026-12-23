use super::*;

#[test]
fn the_stray_file_rule() {
    let fox_boots = Some((ItemKind::Boots, Engine::Fox));
    let fox_gloves = Some((ItemKind::Gloves, Engine::Fox));
    // A file `classify` reads as no known kind and that is no `.txt`
    // note is a stray wherever it sits, and so is a `.copy` file.
    for name in [
        "face.mtl.backup",
        "materials.mtl.bak",
        "junk.doc",
        "face_high.copy",
        "7511.copy.txt",
    ] {
        assert!(is_stray(name, None), "{name}");
        assert!(is_stray(name, fox_boots), "{name}");
    }
    // A `.txt` note is no stray; neither is a file of a known kind.
    for name in ["notes.txt", "face.mtl", "skin.dds"] {
        assert!(!is_stray(name, None), "{name}");
        assert!(!is_stray(name, fox_boots), "{name}");
    }
    // In a Fox boots or gloves folder an `.fmdl` under no name the
    // game loads is a stray; the names alone and after a prefix and
    // `_` are the folder's own.
    assert!(is_stray("boots - Copy.fmdl", fox_boots));
    assert!(is_stray("glove_l - Copy.fmdl", fox_gloves));
    for (name, item) in [
        ("boots.fmdl", fox_boots),
        ("kit_boots.fmdl", fox_boots),
        ("Boots.FMDL", fox_boots),
        ("glove_l.fmdl", fox_gloves),
        ("team_glove_r.fmdl", fox_gloves),
    ] {
        assert!(!is_stray(name, item), "{name}");
    }
    // The name rule is Fox-only: pre-Fox keeps a copy-named `.model`,
    // as today.
    assert!(!is_stray(
        "boots - Copy.model",
        Some((ItemKind::Boots, Engine::PreFox))
    ));
}

#[test]
fn a_stray_in_a_face_or_item_folder_is_a_leftover() {
    let files = files(&[
        "Faces/XXX05 - A/face.mtl",
        "Faces/XXX05 - A/face.mtl.backup",
        "Boots/k0430 - Crocs/boots.fmdl",
        "Boots/k0430 - Crocs/boots - Copy.fmdl",
    ]);
    let roster = wearing(&[(5, ("A", 430, 0))]);
    let plan = plan_with_bytes(&files, Some(&roster), Engine::Fox, &[]);
    for stray in [
        "Faces/XXX05 - A/face.mtl.backup",
        "Boots/k0430 - Crocs/boots - Copy.fmdl",
    ] {
        assert!(plan.leftovers.contains(stray), "{stray}");
        assert!(!plan.consumed.contains(stray), "{stray}");
    }
    for kept in ["face.mtl", "boots.fmdl"] {
        assert!(
            plan.copies
                .iter()
                .any(|(_, to)| to == &format!("Players/05 - A/{kept}")),
            "{kept}"
        );
    }
}

#[test]
fn an_empty_face_folder_forms_with_no_marker_and_no_name_change() {
    // Listed as a folder but holding no file: `has_face` is set (the
    // wearer keeps his own face), no `ingame_face`, the folder's name
    // part still names him.
    let plan = player_folders(
        &files(&["Boots/k0430 - Crocs/boots.fmdl"]),
        &files(&["Faces", "Faces/XXX05 - Bob", "Boots", "Boots/k0430 - Crocs"]),
        Some(&wearing(&[(5, ("SaveName", 430, 0))])),
        Engine::Fox,
        |_, _| false,
    );
    assert!(plan.folders.contains_key(&5), "{:?}", plan.folders.keys());
    assert_eq!(plan.folders[&5].path, "Players/05 - Bob");
    assert!(
        !plan
            .markers
            .contains(&"Players/05 - Bob/ingame_face.toml".to_owned())
    );
    // The merged boots still land in it.
    assert!(
        plan.copies
            .iter()
            .any(|(_, to)| to == "Players/05 - Bob/boots.fmdl")
    );
}

#[test]
fn a_game_path_face_folder_moves_its_innermost_folders_files() {
    let files = files(&[
        "Faces/71401/common/character0/model/character/face/real/71401/face.xml",
        "Faces/71401/common/character0/model/character/face/real/71401/face.mtl",
    ]);
    let plan = plan_folders(&files);
    for name in ["face.xml", "face.mtl"] {
        assert!(
            plan.copies
                .iter()
                .any(|(_, to)| to == &format!("Players/01/{name}")),
            "{name}: {:?}",
            plan.copies
        );
    }
}

#[test]
fn a_game_path_in_another_letter_case_is_the_game_path() {
    // Windows paths ignore case, so an extraction may spell the
    // segments either way: `Common/Character0/...` is the same path.
    let files = files(&[
        "Faces/71401/Common/Character0/Model/character/Face/REAL/71401/face.xml",
        "Faces/71401/common/character0/model/Character/face/real/71401/face.mtl",
    ]);
    let plan = plan_folders(&files);
    for name in ["face.xml", "face.mtl"] {
        assert!(
            plan.copies
                .iter()
                .any(|(_, to)| to == &format!("Players/01/{name}")),
            "{name}: {:?}",
            plan.copies
        );
    }
}

#[test]
fn a_face_folder_with_one_file_outside_the_game_path_keeps_its_paths() {
    // One file not below `real/<one folder>/` is no extracted game
    // path: the folder's files keep their places.
    let files = files(&[
        "Faces/71401/common/character0/model/character/face/real/71401/face.xml",
        "Faces/71401/face.mtl",
    ]);
    let plan = plan_folders(&files);
    for (from, to) in [
        (
            "Faces/71401/common/character0/model/character/face/real/71401/face.xml",
            "Players/01/common/character0/model/character/face/real/71401/face.xml",
        ),
        ("Faces/71401/face.mtl", "Players/01/face.mtl"),
    ] {
        assert!(
            plan.copies.contains(&(from.to_owned(), to.to_owned())),
            "{to}: {:?}",
            plan.copies
        );
    }
}

#[test]
fn two_innermost_game_path_folders_keep_their_paths() {
    // Two different folders below `real/` are no game's own path to a
    // face: `game_path` asks every file for the same innermost folder,
    // so the files keep the paths they sit at.
    let files = files(&[
        "Faces/71401/common/character0/model/character/face/real/71401/face.xml",
        "Faces/71401/common/character0/model/character/face/real/71402/face.mtl",
    ]);
    let plan = plan_folders(&files);
    for (from, to) in [
        (
            "Faces/71401/common/character0/model/character/face/real/71401/face.xml",
            "Players/01/common/character0/model/character/face/real/71401/face.xml",
        ),
        (
            "Faces/71401/common/character0/model/character/face/real/71402/face.mtl",
            "Players/01/common/character0/model/character/face/real/71402/face.mtl",
        ),
    ] {
        assert!(
            plan.copies.contains(&(from.to_owned(), to.to_owned())),
            "{to}: {:?}",
            plan.copies
        );
    }
}

#[test]
fn the_wearer_name_fold_keeps_letters_and_digits_lowercased() {
    for (name, expected) in [
        ("BANISHED", "banished"),
        ("81514- LET ME DEFEND", "81514letmedefend"),
        ("k2952 - BANISHED", "k2952banished"),
        ("XXX05 - Bob", "xxx05bob"),
        ("Änn-É", "änné"),
        ("   ", ""),
        ("!?.", ""),
    ] {
        assert_eq!(fold_wearer_name(name), expected, "{name:?}");
    }
}
