//! Which edits can be brought into the exports, and what bringing them writes, with no window.

use pes_savefile::settings_toml::IngameFaceSettings;

use super::*;
use crate::testing::names_in;

/// A folder that two slots of `co Midcup Spring` share.
const SAIYAN: &str = "co Midcup Spring/Players/Saiyan/settings.toml";

/// The scene `name` of `SAIYAN`, its file holding `settings`, given to slots 06 and 08.
fn shared_folder(name: &str, settings: &str) -> Scene {
    let roster = "06 Saiyan\n08 Saiyan\n";
    Scene::compiled(
        name,
        &[("co Midcup Spring/players.txt", roster), (SAIYAN, settings)],
    )
}

/// The path of the file `name` in Snuffy's folder.
fn snuffy(name: &str) -> String {
    format!("{SNUFFY}/{name}")
}

/// The box of each edit that a search finds, `[x]` or `[ ]`, or why it has none.
fn boxes(scene: &Scene) -> Vec<String> {
    let players = scene.players();
    let edits = players
        .iter()
        .flat_map(|player| player.edits.iter().map(move |edit| (player, edit)));
    edits
        .map(|(player, edit)| {
            let start = match edit.value {
                Ok(_) if player.starts_ticked(edit) => "[x]",
                Ok(_) => "[ ]",
                Err(no_box) => no_box.words().unwrap_or("archive"),
            };
            format!("{:02} {}: {start}", player.id % 100, edit.setting)
        })
        .collect()
}

/// Brings the edits of `players` that `picked` takes.
fn bring_some(players: &[PlayerEdits], picked: impl Fn(&PlayerEdits, &Edit) -> bool) -> Brought {
    let edits = players
        .iter()
        .flat_map(|player| player.edits.iter().map(move |edit| (player, edit)));
    bring(edits.filter(|(player, edit)| picked(player, edit)))
}

/// Brings every edit that a search finds in `scene`.
fn bring_all(scene: &Scene) {
    let brought = bring_some(&scene.players(), |_, _| true);
    assert_eq!(brought.refused, Vec::<String>::new());
}

#[test]
fn an_edit_that_the_next_compile_would_not_keep_has_no_box_and_says_why() {
    let goku = "a Midcup Spring/Players/07 - Goku";
    let hibiki = "co Midcup Spring/Players/06 - Hibiki";
    let scene = Scene::compiled(
        "pes_edits_no_box",
        &[
            (&snuffy("settings.toml"), "name = true\n"),
            (&snuffy("fpc_on"), ""),
            (&format!("{hibiki}/settings.toml"), "name = true\n"),
            (&format!("{hibiki}/ingame_face.toml"), ""),
            ("co Midcup Spring/write_names", ""),
            (&format!("{goku}/settings.toml"), "boots_id = 12\n"),
            (&format!("{goku}/fpc_off"), ""),
        ],
    );
    scene.edit(71405, |player| {
        player.name = "Snaffy".to_owned();
        player.appearance.sleeves = 1;
        player.stats.star = Some(5);
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::Jawline, 3).unwrap();
        // The marker takes this skin away, and so does PES 2021 without it.
        face.set(IngameFaceField::SkinColor, 7).unwrap();
    });
    scene.edit(71406, |player| player.name = "Habiki".to_owned());
    scene.edit(70207, |player| {
        player.appearance.boots_id = 1200;
        player.appearance.sleeves = 2;
        player.appearance.gloves_id = 9;
    });
    // Broken since, the face's file holds the look back, and the name is still written.
    scene.write(&format!("{hibiki}/ingame_face.toml"), "[face]\njaw = 1\n");
    assert_eq!(
        boxes(&scene),
        [
            "07 Boots ID: not a stock ID",
            "07 Gloves ID: [x]",
            "07 Sleeves: set by his fpc_off",
            "05 Name: [x]",
            "05 Skin: outside the game's range",
            "05 Sleeves: set by his fpc_on",
            "05 Star rating: set by his fpc_on",
            "05 Jawline: no ingame_face.toml",
            "06 Name: error in his settings file",
        ]
    );
}

#[test]
fn a_stock_boots_id_is_brought_and_the_id_of_a_folder_s_models_has_no_box() {
    let settings = snuffy("settings.toml");
    let scene = Scene::compiled("pes_edits_bring_boots", &[(&settings, "boots_id = 12\n")]);
    scene.edit(71405, |player| player.appearance.boots_id = 45);
    assert_eq!(boxes(&scene), ["05 Boots ID: [x]"]);
    bring_all(&scene);
    assert_eq!(scene.read(&settings), "boots_id = 45\n");

    // The game's default boots, an ID like the others.
    scene.edit(71405, |player| player.appearance.boots_id = 0);
    bring_all(&scene);
    assert_eq!(scene.read(&settings), "boots_id = 0\n");
    assert_eq!(boxes(&scene), Vec::<String>::new());

    // One past the stock ones, which a byte still holds.
    scene.edit(71405, |player| player.appearance.boots_id = 101);
    assert_eq!(boxes(&scene), ["05 Boots ID: not a stock ID"]);

    let model = scene.exports().join(SNUFFY).join("boots.fmdl");
    fs::write(model, crate::test_files::clean_model()).unwrap();
    scene.compile();
    scene.edit(71405, |player| player.appearance.boots_id = 38);
    assert_eq!(boxes(&scene), ["05 Boots ID: set by his models"]);
}

#[test]
fn gloves_made_out_of_a_body_model_are_set_by_his_models() {
    let settings = snuffy("settings.toml");
    // 100 is the last stock ID, so no model's.
    let ids = "boots_id = 12\ngloves_id = 100\n";
    let scene = Scene::compiled("pes_edits_bring_split", &[(&settings, ids)]);
    scene.edit(71405, |player| player.appearance.gloves_id = 45);
    assert_eq!(boxes(&scene), ["05 Gloves ID: [x]"]);

    add_body_model(&scene, &snuffy("body.fmdl"));
    scene.compile();
    let made = scene.player(71405).appearance.gloves_id;
    assert!(made > 100, "premise: {made} is the split hands' ID");
    scene.edit(71405, |player| {
        player.appearance.boots_id = 45;
        player.appearance.gloves_id = 45;
    });
    assert_eq!(
        boxes(&scene),
        ["05 Boots ID: [x]", "05 Gloves ID: set by his models"]
    );
    let export = &scene.players()[0].edits[1].export;
    assert_eq!(*export, made.to_string());
}

#[test]
fn the_last_stock_gloves_are_not_set_by_a_player_s_face_model() {
    let settings = snuffy("settings.toml");
    let scene = Scene::compiled(
        "pes_edits_bring_last_gloves",
        &[(&settings, "gloves_id = 100\n")],
    );
    let model = scene.exports().join(snuffy("face_high.fmdl"));
    fs::write(model, crate::test_files::clean_model()).unwrap();
    scene.compile();
    let kept = scene.player(71405).appearance.gloves_id;
    assert_eq!(kept, 100, "premise: his model makes none");
    scene.edit(71405, |player| player.appearance.gloves_id = 45);
    assert_eq!(boxes(&scene), ["05 Gloves ID: [x]"]);
}

/// Puts at `path` in the exports folder a model whose hands a compile splits off into gloves.
fn add_body_model(scene: &Scene, path: &str) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let path = scene.exports().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(fixtures.join("hand_split/body.fmdl"), path).unwrap();
}

/// Gives Snuffy a gloves ID past the stock ones, as an earlier cup's compile leaves in a save, and
/// makes the record again from the save that holds it.
fn keep_an_earlier_cups_gloves(scene: &Scene) {
    scene.edit(71405, |player| player.appearance.gloves_id = 625);
    fs::remove_file(scene.temp.path().join("output/compile_record.toml")).unwrap();
    scene.compile();
    let kept = scene.player(71405).appearance.gloves_id;
    assert_eq!(kept, 625, "premise: the compile leaves them");
}

#[test]
fn gloves_of_an_earlier_cup_are_not_set_by_a_player_s_models_when_none_makes_gloves() {
    for (case, boots) in [("no_model", false), ("boots", true)] {
        let settings = snuffy("settings.toml");
        let name = format!("pes_edits_bring_old_gloves_{case}");
        let scene = Scene::compiled(&name, &[(&settings, "")]);
        if boots {
            let model = scene.exports().join(snuffy("boots.fmdl"));
            fs::write(model, crate::test_files::clean_model()).unwrap();
        }
        keep_an_earlier_cups_gloves(&scene);
        scene.edit(71405, |player| player.appearance.gloves_id = 45);
        // The next compile leaves his gloves alone.
        assert_eq!(boxes(&scene), Vec::<String>::new(), "{case}");

        scene.write(&settings, "gloves_id = 9\n");
        assert_eq!(boxes(&scene), ["05 Gloves ID: [ ]"], "{case}");
    }
}

#[test]
fn gloves_made_out_of_a_body_model_that_he_links_are_set_by_his_models() {
    let cases = [
        (
            "face",
            "co Midcup Spring/Faces/Round/body.fmdl",
            "Round.face",
        ),
        (
            "common",
            "co Midcup Spring/Common/body.fmdl",
            "body.fmdl.common",
        ),
    ];
    for (case, model, link) in cases {
        let settings = snuffy("settings.toml");
        let name = format!("pes_edits_bring_linked_{case}");
        let scene = Scene::compiled(&name, &[(&settings, "")]);
        add_body_model(&scene, model);
        scene.write(&snuffy(link), "");
        scene.compile();
        let made = scene.player(71405).appearance.gloves_id;
        assert!(made > 100, "premise, {case}: {made} is the split hands' ID");
        scene.edit(71405, |player| player.appearance.gloves_id = 45);
        assert_eq!(boxes(&scene), ["05 Gloves ID: set by his models"], "{case}");
    }
}

// Before Fox a model's hands stay in the face, so no model of his gives him gloves.
#[test]
fn before_fox_a_model_does_not_set_gloves_of_an_earlier_cup() {
    let settings = snuffy("settings.toml");
    let name = "pes_edits_bring_pre_fox_gloves";
    let scene = Scene::compiled_for(PesVersion::Pes17, name, &[(&settings, "")]);
    for (file, bytes) in &crate::test_files::clean_files().pre_fox_player {
        fs::write(scene.exports().join(SNUFFY).join(file), bytes).unwrap();
    }
    keep_an_earlier_cups_gloves(&scene);
    scene.edit(71405, |player| player.appearance.gloves_id = 45);
    assert_eq!(boxes(&scene), Vec::<String>::new());
}

// `fpc_on` sets the sleeves, the socks and the shirt tail, and of the skins takes only the custom
// one away.
#[test]
fn a_value_that_the_marker_leaves_alone_is_brought() {
    let settings = snuffy("settings.toml");
    let scene = Scene::compiled(
        "pes_edits_bring_skin",
        &[
            (
                &settings,
                "[appearance]\nskin_color = \"light\"\n[appearance.strip]\nsleeves = \"seasonal\"\n",
            ),
            (&snuffy("fpc_on"), ""),
        ],
    );
    let player = scene.player(71405);
    assert_eq!(
        player.appearance.sleeves, 2,
        "premise: Long, as the marker sets"
    );
    scene.edit(71405, |player| {
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::SkinColor, 4).unwrap();
    });
    // The sleeves, which the save has as the marker does and the file otherwise, are no edit.
    assert_eq!(boxes(&scene), ["05 Skin: [x]"]);
    bring_all(&scene);
    assert_eq!(scene.found(), Vec::<String>::new());
    scene.compile();
    let face = scene.player(71405).appearance.ingame_face;
    assert_eq!(face.get(IngameFaceField::SkinColor).unwrap(), 4);
}

#[test]
fn a_star_rating_keeps_its_minus_and_the_next_compile_the_rating() {
    let settings = snuffy("settings.toml");
    let rating =
        |stars: &str| format!("[appearance.presentation]\nstar_rating = {stars}  # ours\n");
    let scene = Scene::compiled(
        "pes_edits_bring_stars",
        &[(&settings, &rating("-7")), (&snuffy("fpc_on"), "")],
    );
    scene.edit(71405, |player| player.stats.star = Some(5));
    assert_eq!(boxes(&scene), ["05 Star rating: [x]"]);
    bring_all(&scene);
    assert_eq!(scene.read(&settings), rating("-5"));
    scene.compile();
    assert_eq!(scene.player(71405).stats.star, Some(5));
}

#[test]
fn two_players_of_one_folder_each_bring_a_setting_into_its_file() {
    let scene = shared_folder("pes_edits_bring_shared", &free_kick(2));
    scene.edit(71406, kicks(5));
    // The other player counts before he is changed too.
    assert_eq!(scene.players()[0].shared_with, [8]);
    assert_eq!(boxes(&scene), ["06 Free kick motion: [ ]"]);
    scene.edit(71408, |player| player.motion.corner_kick = 3);
    let players = scene.players();
    let shared_with: Vec<&[u8]> = players
        .iter()
        .map(|player| &player.shared_with[..])
        .collect();
    assert_eq!(shared_with, [&[8][..], &[6]]);
    assert_eq!(
        boxes(&scene),
        ["06 Free kick motion: [ ]", "08 Corner kick motion: [ ]"]
    );
    bring_all(&scene);
    let text = scene.read(SAIYAN);
    assert_eq!(
        text,
        "[appearance.motion]\nfree_kick = 5\ncorner_kick = 4\n"
    );
}

#[test]
fn what_the_member_wrote_after_the_search_stays() {
    let settings = snuffy("settings.toml");
    let scene = Scene::compiled("pes_edits_bring_meanwhile", &[(&settings, &free_kick(2))]);
    scene.edit(71405, kicks(5));
    let players = scene.players();
    scene.write(
        &settings,
        "[appearance.motion]\n# for the final\npenalty_kick = 3\nfree_kick = 2 # low\n",
    );
    assert_eq!(
        bring_some(&players, |_, _| true).refused,
        Vec::<String>::new()
    );
    assert_eq!(
        scene.read(&settings),
        "[appearance.motion]\n# for the final\npenalty_kick = 3\nfree_kick = 5 # low\n"
    );
}

#[test]
fn a_file_broken_after_the_search_is_left_as_it_is_and_the_others_are_written() {
    let settings = snuffy("settings.toml");
    let goku = "a Midcup Spring/Players/07 - Goku/settings.toml";
    let hibiki = "co Midcup Spring/Players/06 - Hibiki/settings.toml";
    let scene = Scene::compiled(
        "pes_edits_bring_broken",
        &[
            (&settings, &free_kick(2)),
            (goku, &free_kick(2)),
            (hibiki, &free_kick(2)),
        ],
    );
    for id in [71405, 70207, 71406] {
        scene.edit(id, kicks(5));
    }
    let players = scene.players();
    // One is no TOML any more, and the other holds a value that the next compile refuses.
    let broken = "[appearance.motion]\nfree_kick = \n";
    let refused = "[appearance.motion]\nfree_kick = 2\npenalty_kick = 99\n";
    scene.write(goku, broken);
    scene.write(&settings, refused);
    let brought = bring_some(&players, |_, _| true);
    assert_eq!(scene.read(goku), broken);
    assert_eq!(scene.read(&settings), refused);
    assert_eq!(scene.read(hibiki), free_kick(5));
    assert_eq!(
        brought.refused,
        [
            "/a/ 07 - Goku: settings.toml not changed because it has an error: \
             TOML parse error at line 2, column 13",
            "/co/ 05 - Snuffy: settings.toml not changed because it has an error: \
             appearance.motion.penalty_kick: 99 is outside 1 to 7",
        ]
    );
    assert_eq!(Vec::from_iter(brought.rows), ["co Midcup Spring"]);
}

// Saved by an editor that writes an accented letter as one byte. Read as a file that is not there,
// it would be written over.
#[test]
fn a_settings_file_that_is_no_longer_utf_8_is_refused_and_stays() {
    let settings = snuffy("settings.toml");
    let scene = Scene::compiled("pes_edits_bring_no_utf8", &[(&settings, &free_kick(2))]);
    scene.edit(71405, kicks(5));
    let players = scene.players();
    let path = scene.exports().join(&settings);
    let saved = b"# Andr\xe9\n[appearance.motion]\nfree_kick = 2\n";
    fs::write(&path, saved).unwrap();
    assert_eq!(
        bring_some(&players, |_, _| true).refused,
        ["/co/ 05 - Snuffy: cannot read settings.toml: stream did not contain valid UTF-8"]
    );
    assert_eq!(fs::read(&path).unwrap(), saved);
}

#[test]
fn an_ingame_face_file_gone_since_the_search_is_not_made_again() {
    let face = snuffy("ingame_face.toml");
    let scene = Scene::compiled("pes_edits_bring_face_gone", &[(&face, "")]);
    scene.edit(71405, |player| {
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::Jawline, 3).unwrap();
    });
    assert_eq!(boxes(&scene), ["05 Jawline: [x]"]);
    let players = scene.players();
    let path = scene.exports().join(&face);
    fs::remove_file(&path).unwrap();
    assert_eq!(
        bring_some(&players, |_, _| true).refused,
        ["/co/ 05 - Snuffy: ingame_face.toml is no longer there"]
    );
    assert!(!path.exists());
}

#[test]
fn the_file_of_an_export_in_folders_of_its_own_name_is_found() {
    let scene = Scene::compiled(
        "pes_edits_bring_nested",
        &[(&snuffy("Settings.TOML"), &free_kick(2))],
    );
    scene.edit(71405, kicks(5));
    let export = scene.exports().join("co Midcup Spring");
    // Each of the two folders goes into another of its own name.
    for folder in [export.join("Players"), export.clone()] {
        let aside = scene.temp.path().join("aside");
        fs::rename(&folder, &aside).unwrap();
        fs::create_dir(&folder).unwrap();
        fs::rename(&aside, folder.join(folder.file_name().unwrap())).unwrap();
    }
    let player = "co Midcup Spring/co Midcup Spring/Players/Players/05 - Snuffy";
    let names = || names_in(&scene.exports().join(player));
    let before = names();
    assert_eq!(boxes(&scene), ["05 Free kick motion: [x]"]);
    bring_all(&scene);
    assert_eq!(scene.read(&format!("{player}/Settings.TOML")), free_kick(5));
    assert_eq!(names(), before, "the file that was there");
    assert_eq!(names_in(&export), ["co Midcup Spring"], "nothing beside it");
}

#[test]
fn a_folder_with_no_settings_file_gets_one_with_the_ticked_setting_alone() {
    let scene = Scene::compiled("pes_edits_bring_new_file", &[(&snuffy("notes.txt"), "")]);
    scene.edit(71405, |player| {
        kicks(5)(player);
        player.motion.corner_kick = 3;
    });
    let players = scene.players();
    assert_eq!(players[0].edits.len(), 2, "premise");
    let brought = bring_some(&players, |_, edit| edit.setting == "Free kick motion");
    assert_eq!(brought.refused, Vec::<String>::new());
    let mut free_kick = PlayerSettings::default();
    free_kick.set(SettingKey::FreeKick, 4).unwrap();
    let text = scene.read(&snuffy("settings.toml"));
    assert_eq!(text, free_kick.to_toml().unwrap());
    assert!(text.starts_with("# settings.toml, inside a player folder."));
    assert_eq!(PlayerSettings::parse(&text).unwrap(), free_kick);
}

#[test]
fn a_name_is_brought_with_its_colour_codes() {
    let settings = snuffy("settings.toml");
    let scene = Scene::compiled(
        "pes_edits_bring_name",
        &[
            (
                &settings,
                "name = true  # the folder's\nshirt_name = \"SNUFFY\"\n",
            ),
            ("co Midcup Spring/write_names", ""),
        ],
    );
    let coloured = "\x11cFF0000FFSnaffy";
    scene.edit(71405, |player| {
        player.name = coloured.to_owned();
        player.shirt_name = "SNAFFY".to_owned();
    });
    bring_all(&scene);
    let text = scene.read(&settings);
    let written = PlayerSettings::parse(&text).unwrap();
    let name = NameSetting::Explicit(coloured.to_owned());
    assert_eq!(written.name, Some(name));
    assert_eq!(written.shirt_name.as_deref(), Some("SNAFFY"));
    assert!(text.contains("  # the folder's\n"), "{text}");
    scene.compile();
    let player = scene.player(71405);
    assert_eq!((&*player.name, &*player.shirt_name), (coloured, "SNAFFY"));

    // Changed in their colours alone, the names read the same on both sides.
    scene.edit(71405, |player| {
        player.name = "\x11c00FF00FFSnaffy".to_owned();
        player.shirt_name = "\x11c00FF00FFSNAFFY".to_owned();
    });
    assert_eq!(
        scene.found(),
        [
            "/co/ 05 - Snuffy: Name Snaffy -> Snaffy (other colors)",
            "/co/ 05 - Snuffy: Shirt name SNAFFY -> SNAFFY (other colors)",
        ]
    );
}

// The face that he wears is another player's, so whether it shows the kit isn't known.
#[test]
fn a_star_rating_of_0_that_a_copy_link_keeps_is_brought() {
    let settings = snuffy("settings.toml");
    let rating = |stars: u8| format!("[appearance.presentation]\nstar_rating = {stars}\n");
    let scene = Scene::compiled(
        "pes_edits_bring_copy_stars",
        &[
            (&settings, &rating(0)),
            (&snuffy("fpc_on"), ""),
            (&snuffy("7511.copy"), ""),
        ],
    );
    assert_eq!(scene.player(71405).stats.star, Some(0), "premise");
    scene.edit(71405, |player| player.stats.star = Some(5));
    assert_eq!(boxes(&scene), ["05 Star rating: [x]"]);
    bring_all(&scene);
    scene.compile();
    assert_eq!(scene.player(71405).stats.star, Some(5));
}

#[test]
fn a_file_whose_folder_takes_no_new_one_is_refused_by_its_own_name() {
    let settings = snuffy("settings.toml");
    let scene = Scene::compiled("pes_edits_bring_no_room", &[(&settings, &free_kick(2))]);
    scene.edit(71405, kicks(5));
    let players = scene.players();
    let path = players[0].files.as_ref().unwrap().settings.clone();
    // A folder in the way of the file that would take its place.
    fs::create_dir(crate::paths::temporary_beside(&path)).unwrap();
    let refused = bring_some(&players, |_, _| true).refused;
    let reason = format!("/co/ 05 - Snuffy: cannot write {}: ", path.display());
    assert_eq!(refused.len(), 1);
    assert!(refused[0].starts_with(&reason), "{refused:?}");
    assert_eq!(scene.read(&settings), free_kick(2));
}

#[test]
fn the_face_goes_into_its_own_file_and_the_rest_into_settings_toml() {
    let [settings, face] = ["settings.toml", "ingame_face.toml"].map(snuffy);
    let scene = Scene::compiled(
        "pes_edits_bring_both_files",
        &[(&settings, &free_kick(2)), (&face, "")],
    );
    scene.edit(71405, |player| {
        kicks(5)(player);
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::Jawline, 3).unwrap();
    });
    bring_all(&scene);
    assert_eq!(scene.read(&settings), free_kick(5));
    let mut jawline = IngameFaceSettings::default();
    jawline.face.jawline = Some(3);
    let text = scene.read(&face);
    assert_eq!(IngameFaceSettings::parse(&text).unwrap(), jawline, "{text}");
    assert_eq!(scene.found(), Vec::<String>::new());
}
