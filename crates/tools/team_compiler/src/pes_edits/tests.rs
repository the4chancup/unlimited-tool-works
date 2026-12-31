//! What a search finds of a real compile's record: the save edited after it, the exports as the
//! compile read them or changed since. What is brought into the exports is in `tests/bring.rs`, and
//! the window's side in `view/tests/pes_edits.rs`.

mod bring;

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crossbeam_channel::Receiver;
use pes_savefile::EditFile;
use pes_savefile::model::player::PlayerEntry;
use pes_savefile::schema::ingame_face::IngameFaceField;
use studio_core::{ShellRequest, StudioTool};

use super::*;
use crate::Tool;
use crate::messages::TOOL_ID;
use crate::test_files::complete;
use crate::testing::{
    ScratchFolder, install_file, install_pes, poll_until_done, scratch, tool_context_for,
};

/// Player 05 of the tests' `/co/` export, `co Midcup Spring`.
pub(crate) const SNUFFY: &str = "co Midcup Spring/Players/05 - Snuffy";

/// A PES 2021 install with its save, and exports that a compile has written into both.
pub(crate) struct Scene {
    pub(crate) temp: ScratchFolder,
    pub(crate) ctx: ToolContext,
    pub(crate) requests: Receiver<ShellRequest>,
}

impl Scene {
    /// The scene `name`, whose exports hold `files`, each its path in the exports folder and its
    /// text, once a compile has run over them. The exports are completed first.
    pub(crate) fn compiled(name: &str, files: &[(&str, &str)]) -> Scene {
        Scene::compiled_for(PesVersion::Pes21, name, files)
    }

    /// [`Scene::compiled`] over `version`'s settings and save.
    pub(crate) fn compiled_for(version: PesVersion, name: &str, files: &[(&str, &str)]) -> Scene {
        let temp = scratch(name);
        let root = temp.path();
        fs::create_dir_all(root.join("data")).unwrap();
        let teams = "ID\tName\n702\t/a/\n714\t/co/\n792\t/egg/\n";
        fs::write(root.join("data/teams_list.txt"), teams).unwrap();
        install_pes(root);
        fs::create_dir_all(root.join("save")).unwrap();
        let (ctx, requests) = tool_context_for(version, root, "");
        let scene = Scene {
            temp,
            ctx,
            requests,
        };
        let save = pes_savefile::fixture_save(version);
        fs::write(scene.save(), save).unwrap();
        for (path, text) in files {
            scene.write(path, text);
        }
        for export in fs::read_dir(scene.exports()).unwrap() {
            let export = export.unwrap().path();
            if export.is_dir() {
                complete(&export, version, &[]);
            }
        }
        scene.compile();
        scene
    }

    pub(crate) fn exports(&self) -> PathBuf {
        self.temp.path().join("exports")
    }

    pub(crate) fn save(&self) -> PathBuf {
        self.temp.path().join("save/EDIT00000000")
    }

    /// Writes `text` to `path` in the exports folder.
    pub(crate) fn write(&self, path: &str, text: &str) {
        let path = self.exports().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// The text of the file at `path` in the exports folder.
    pub(crate) fn read(&self, path: &str) -> String {
        fs::read_to_string(self.exports().join(path)).unwrap()
    }

    /// Runs `compile`, which writes the save and the record.
    pub(crate) fn compile(&self) {
        let tool = Tool::new();
        let matches = tool.cli_command().get_matches_from([TOOL_ID, "compile"]);
        assert_eq!(tool.cli_run(&matches, &self.ctx).unwrap(), 0);
        let record = self.temp.path().join("output/compile_record.toml");
        assert!(record.is_file(), "premise: the compile recorded the save");
    }

    /// Makes `change` to the player `id` in the save, as Edit mode does.
    pub(crate) fn edit(&self, id: u32, change: impl FnOnce(&mut PlayerEntry)) {
        let mut save = EditFile::load(&self.save()).unwrap();
        let player = save.player_mut(id).unwrap();
        let before = player.clone();
        change(player);
        assert_ne!(*player, before, "{id}: premise, the edit changes him");
        fs::write(self.save(), save.to_bytes(&[7; 320]).unwrap()).unwrap();
    }

    /// The player `id` as the save holds him.
    pub(crate) fn player(&self, id: u32) -> PlayerEntry {
        let save = EditFile::load(&self.save()).unwrap();
        save.player(id).unwrap().clone()
    }

    /// The players that a search finds.
    fn players(&self) -> Vec<PlayerEdits> {
        search(&self.ctx, |_, _| None).players
    }

    /// What a search finds: a line for each edit.
    fn found(&self) -> Vec<String> {
        lines(&self.players())
    }
}

/// Each edit of `players` on a line: `/a/ 07 - Snuffy: Free kick motion 1 -> 5`, the value the next
/// compile writes before the save's.
fn lines(players: &[PlayerEdits]) -> Vec<String> {
    players
        .iter()
        .flat_map(|player| {
            player.edits.iter().map(|edit| {
                format!(
                    "{}: {} {} -> {}",
                    player.label, edit.setting, edit.export, edit.save
                )
            })
        })
        .collect()
}

/// A `settings.toml` with the free kick motion `number`.
pub(crate) fn free_kick(number: u8) -> String {
    format!("[appearance.motion]\nfree_kick = {number}\n")
}

/// Gives a player the free kick motion `number`, as the game numbers it.
pub(crate) fn kicks(number: u8) -> impl FnOnce(&mut PlayerEntry) {
    move |player| player.motion.free_kick = number - 1
}

#[test]
fn an_edit_is_held_against_what_the_export_gives_now() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("pes_edits_export_now", &[(&settings, &free_kick(2))]);
    assert_eq!(scene.found(), Vec::<String>::new(), "nothing edited");
    scene.edit(71405, kicks(5));
    let edit = |export: u8| vec![format!("/co/ 05 - Snuffy: Free kick motion {export} -> 5")];
    assert_eq!(scene.found(), edit(2));
    // The member made the same edit in the file, then another one.
    scene.write(&settings, &free_kick(5));
    assert_eq!(scene.found(), Vec::<String>::new());
    scene.write(&settings, &free_kick(7));
    assert_eq!(scene.found(), edit(7));
}

#[test]
fn a_marker_decides_the_sleeves_whatever_the_file_says() {
    let scene = Scene::compiled(
        "pes_edits_marker",
        &[
            (
                &format!("{SNUFFY}/settings.toml"),
                "[appearance.strip]\nsleeves = \"seasonal\"\n",
            ),
            (&format!("{SNUFFY}/fpc_on"), ""),
        ],
    );
    scene.edit(71405, |player| player.appearance.sleeves = 1);
    assert_eq!(scene.found(), ["/co/ 05 - Snuffy: Sleeves Long -> Short"]);
}

#[test]
fn a_star_rating_the_compile_wrote_as_0_is_held_against_0() {
    let settings = format!("{SNUFFY}/settings.toml");
    let rating = |stars: &str| format!("[appearance.presentation]\nstar_rating = {stars}\n");
    let scene = Scene::compiled(
        "pes_edits_star_rating",
        &[(&settings, &rating("5")), (&format!("{SNUFFY}/fpc_on"), "")],
    );
    let stars = |scene: &Scene| scene.player(71405).stats.star;
    assert_eq!(stars(&scene), Some(0), "premise: the kit does not show");
    scene.edit(71405, |player| player.stats.star = Some(5));
    assert_eq!(scene.found(), ["/co/ 05 - Snuffy: Star rating 0 -> 5"]);
    // The minus keeps the rating, which is then the save's.
    scene.write(&settings, &rating("-5"));
    assert_eq!(scene.found(), Vec::<String>::new());
}

#[test]
fn a_player_whose_settings_file_is_refused_has_no_look_to_compare() {
    let settings = format!("{SNUFFY}/settings.toml");
    let other = "co Midcup Spring/Players/06 - Hibiki/settings.toml";
    let scene = Scene::compiled(
        "pes_edits_refused_settings",
        &[(&settings, &free_kick(2)), (other, &free_kick(2))],
    );
    for id in [71405, 71406] {
        scene.edit(id, kicks(5));
    }
    assert_eq!(scene.found().len(), 2, "premise: both are found");
    scene.write(&settings, "free_kick = \n");
    let hibiki = ["/co/ 06 - Hibiki: Free kick motion 2 -> 5"];
    assert_eq!(scene.found(), hibiki);
    // The in-game face's file holds back the whole look too.
    scene.write(&settings, &free_kick(2));
    scene.write(&format!("{SNUFFY}/ingame_face.toml"), "[face]\njaw = 1\n");
    assert_eq!(scene.found(), hibiki);
}

#[test]
fn a_renamed_folder_and_a_renamed_export_are_still_found() {
    let named = format!("name = true\n{}", free_kick(2));
    let scene = Scene::compiled(
        "pes_edits_renamed",
        &[
            (&format!("{SNUFFY}/settings.toml"), &named),
            ("co Midcup Spring/write_names", ""),
        ],
    );
    assert_eq!(
        scene.player(71405).name,
        "Snuffy",
        "premise: the record has the folder's name"
    );
    scene.edit(71405, kicks(5));
    assert_eq!(scene.found().len(), 1, "premise");
    let exports = scene.exports();
    let players = exports.join("co Midcup Spring/Players");
    fs::rename(players.join("05 - Snuffy"), players.join("05 - Hibiki")).unwrap();
    fs::rename(
        exports.join("co Midcup Spring"),
        exports.join("co Midcup Autumn"),
    )
    .unwrap();
    assert_eq!(scene.found(), ["/co/ 05 - Hibiki: Free kick motion 2 -> 5"]);
}

// Exports for one changed player link the textures that an earlier day's compile installed.
#[test]
fn a_link_to_an_installed_texture_keeps_its_player_listed() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("pes_edits_installed", &[(&settings, &free_kick(2))]);
    scene.edit(71405, kicks(5));
    scene.write(&format!("{SNUFFY}/hair.dds.common"), "");
    assert_eq!(
        scene.found(),
        Vec::<String>::new(),
        "premise: his folder is dropped while nothing has the texture"
    );
    let texture = "Asset/model/character/common/714/sourceimages/#windx11/hair.ftex";
    install_file(scene.temp.path(), texture, b"compiled on an earlier day");
    assert_eq!(scene.found(), ["/co/ 05 - Snuffy: Free kick motion 2 -> 5"]);
}

#[test]
fn exports_that_the_next_compile_skips_list_nobody() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("pes_edits_skipped", &[(&settings, &free_kick(2))]);
    scene.edit(71405, kicks(5));
    assert_eq!(scene.found().len(), 1, "premise");

    let marker = "co Midcup Spring/NO_USE";
    scene.write(marker, "");
    assert_eq!(scene.found(), Vec::<String>::new(), "set aside");
    fs::remove_file(scene.exports().join(marker)).unwrap();

    // The two exports of one team refuse each other.
    let twin = "co Midcup Autumn";
    scene.write(&format!("{twin}/Players/06 - Hibiki/settings.toml"), "");
    complete(&scene.exports().join(twin), PesVersion::Pes21, &[]);
    assert_eq!(scene.found(), Vec::<String>::new(), "refused");
    // The second set aside, the first compiles again.
    scene.write(&format!("{twin}/NO_USE"), "");
    assert_eq!(scene.found().len(), 1);

    let teams_list = scene.temp.path().join("data/teams_list.txt");
    fs::write(teams_list, "ID\tName\n702\t/a/\n").unwrap();
    assert_eq!(scene.found(), Vec::<String>::new(), "an unknown team");
}

#[test]
fn names_are_compared_only_where_the_export_writes_them() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled(
        "pes_edits_names",
        &[
            (&settings, "name = true\nshirt_name = \"SNUFFY\"\n"),
            ("co Midcup Spring/write_names", ""),
        ],
    );
    scene.edit(71405, |player| {
        // A colour code is no part of the name that a member reads.
        player.name = "\x11cFF0000FFSnaffy".to_owned();
        player.shirt_name = "SNAFFY".to_owned();
    });
    assert_eq!(
        scene.found(),
        [
            "/co/ 05 - Snuffy: Name Snuffy -> Snaffy",
            "/co/ 05 - Snuffy: Shirt name SNUFFY -> SNAFFY",
        ]
    );
    fs::remove_file(scene.exports().join("co Midcup Spring/write_names")).unwrap();
    assert_eq!(scene.found(), Vec::<String>::new());
}

#[test]
fn the_face_reads_as_its_file_writes_it_and_the_rest_as_the_save_editor_shows_it() {
    let scene = Scene::compiled(
        "pes_edits_words",
        &[(
            &format!("{SNUFFY}/ingame_face.toml"),
            "iris_color = \"green\"\n[face]\njaw_height = 2\n",
        )],
    );
    scene.edit(71405, |player| {
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::JawHeight, 3).unwrap();
        face.set(IngameFaceField::IrisColor, 10).unwrap();
    });
    assert_eq!(
        scene.found(),
        [
            "/co/ 05 - Snuffy: Iris Green -> Violet",
            "/co/ 05 - Snuffy: Jaw height 2 -> -4",
        ]
    );
}

// A `Midcup` compile leaves alone the IDs of players whose folders give none, so an ID changed in
// the game stays in the save.
#[test]
fn an_id_is_listed_only_when_the_next_compile_writes_one() {
    let midcup = format!("{SNUFFY}/settings.toml");
    let full = "a Full Spring/Players/05 - Goku/settings.toml";
    let ids = "boots_id = 12\ngloves_id = 7\n";
    let scene = Scene::compiled("pes_edits_ids", &[(&midcup, ""), (full, ids)]);
    for id in [71405, 70205] {
        scene.edit(id, |player| {
            player.appearance.boots_id = 38;
            player.appearance.gloves_id = 9;
        });
    }
    let goku = |boots: u8, gloves: u8| {
        [
            format!("/a/ 05 - Goku: Boots ID {boots} -> 38"),
            format!("/a/ 05 - Goku: Gloves ID {gloves} -> 9"),
        ]
    };
    assert_eq!(scene.found(), goku(12, 7));
    // Taken out of the file, the IDs are a `Full` export's default, not what was recorded.
    scene.write(full, "");
    assert_eq!(scene.found(), goku(0, 0));
    scene.write(&midcup, "boots_id = 12\n");
    let [boots, gloves] = goku(0, 0);
    let snuffy = "/co/ 05 - Snuffy: Boots ID 12 -> 38".to_owned();
    assert_eq!(scene.found(), [boots, gloves, snuffy]);
    // Refused, a file gives no ID, and the default is held back too.
    scene.write(&midcup, "boots_id = 12\nfree_kick = \n");
    scene.write(full, "free_kick = \n");
    assert_eq!(scene.found(), Vec::<String>::new());
}

// On PES 2015 to 2017 a base copy's player gets a plain pair where the default is 0. His gloves get 0.
#[test]
fn a_base_copy_s_boots_are_held_against_the_pair_the_last_compile_gave() {
    let copy = "a Full Spring/Players/05 - Goku/71405.copy";
    let scene = Scene::compiled("pes_edits_plain_boots", &[(copy, "")]);
    let mut inputs = cli::check_inputs(&scene.ctx).unwrap();
    let wearing = |(boots, gloves): (u16, u16)| PatchPlayer {
        boots_id: Some(boots),
        gloves_id: Some(gloves),
        ..PatchPlayer::from_player(&scene.player(70205)).unwrap()
    };
    for (version, boots) in [(PesVersion::Pes17, 61), (PesVersion::Pes21, 0)] {
        inputs.common.pes_version = version;
        let [recorded, save] = [(61, 7), (38, 9)].map(wearing);
        let edited = BTreeMap::from([(70205, Edited { recorded, save })]);
        let exports = read_exports(&inputs, &edited).unwrap();
        let players = export_edits(&inputs, &exports[0], &edited);
        assert_eq!(
            lines(&players),
            [
                format!("/a/ 05 - Goku: Boots ID {boots} -> 38"),
                "/a/ 05 - Goku: Gloves ID 0 -> 9".to_owned()
            ],
            "{version:?}"
        );
        // Another ID than 0 is his own.
        assert!(players[0].edits[0].value.is_ok(), "{version:?}: a box");
    }
}

// The boots' own model takes the ID that the last compile gave it, whatever his file authors.
#[test]
fn the_id_of_a_player_s_own_model_is_the_recorded_one() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("pes_edits_own_model", &[(&settings, "")]);
    fs::write(
        scene.exports().join(SNUFFY).join("boots.fmdl"),
        crate::test_files::clean_model(),
    )
    .unwrap();
    scene.compile();
    let own = scene.player(71405).appearance.boots_id;
    assert!(own > 100, "premise: {own} is a model of the export's");
    scene.edit(71405, |player| player.appearance.boots_id = 38);
    let edit = [format!("/co/ 05 - Snuffy: Boots ID {own} -> 38")];
    assert_eq!(scene.found(), edit);
    scene.write(&settings, "boots_id = 12\n");
    assert_eq!(scene.found(), edit);
}

// Without it the window would show what the search found only at the next move of the mouse.
#[test]
fn a_search_s_end_asks_for_a_repaint() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("pes_edits_repaint", &[(&settings, &free_kick(2))]);
    let asked = Arc::new(AtomicBool::new(false));
    let seen = asked.clone();
    scene
        .ctx
        .set_wake(move |_| seen.store(true, Ordering::Relaxed));
    let mut search = EditSearch::new(|_, _| None);
    search.start(&scene.ctx);
    poll_until_done(|| !asked.load(Ordering::Relaxed));
    assert!(search.poll(&scene.ctx).is_some(), "asked before its answer");
}

#[test]
fn a_search_with_nothing_to_compare_creates_no_exports_folder() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("pes_edits_no_record", &[(&settings, &free_kick(2))]);
    let record = scene.temp.path().join("output/compile_record.toml");
    fs::rename(scene.exports(), scene.temp.path().join("elsewhere")).unwrap();
    assert_eq!(scene.found(), Vec::<String>::new());
    assert!(!scene.exports().exists(), "no edit");
    scene.edit(71405, kicks(5));
    assert_eq!(scene.found(), Vec::<String>::new());
    assert!(!scene.exports().exists(), "an edit, and no folder");
    fs::remove_file(record).unwrap();
    assert_eq!(scene.found(), Vec::<String>::new());
    assert!(!scene.exports().exists(), "no record");
}

#[test]
fn only_the_archives_of_teams_with_an_edited_player_are_read() {
    let scene = Scene::compiled(
        "pes_edits_archives",
        &[(&format!("{SNUFFY}/settings.toml"), "")],
    );
    fs::remove_dir_all(scene.exports().join("co Midcup Spring")).unwrap();
    let archive =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/egg Midcup Tracer.7z");
    let [co, egg] = ["co", "egg"].map(|team| scene.exports().join(format!("{team} Midcup Cup.7z")));
    for path in [&co, &egg] {
        fs::copy(&archive, path).unwrap();
    }
    scene.compile();
    scene.edit(71405, kicks(5));
    let label = "05 - The Chad Stormworks Player: Free kick motion 1 -> 5";
    assert_eq!(scene.found(), [format!("/co/ {label}")]);
    let read = |path: &PathBuf| SETTINGS_READ.lock().unwrap().contains(path);
    assert!(read(&co), "the edited player's");
    assert!(!read(&egg), "nobody edited in it");
    scene.edit(79205, kicks(5));
    assert_eq!(scene.found().len(), 2, "premise: the other can be read");
    assert!(read(&egg));
}

// The save the search was asked for again about may be newer than what the first one read.
#[test]
fn a_search_asked_for_during_another_replaces_it() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("pes_edits_replaced", &[(&settings, &free_kick(2))]);
    let mut searches = EditSearch::new(|_, _| None);
    let (first, found) = bounded(1);
    searches.running = Some(Running {
        found,
        let_go: false,
    });
    searches.start(&scene.ctx);
    scene.edit(71405, kicks(5));
    first.send(Found::default()).unwrap();
    let mut players = searches.poll(&scene.ctx);
    assert_eq!(players, None, "the first one's is not taken");
    poll_until_done(|| {
        players = searches.poll(&scene.ctx);
        players.is_none()
    });
    assert_eq!(
        lines(&players.unwrap()),
        ["/co/ 05 - Snuffy: Free kick motion 2 -> 5"]
    );
}
