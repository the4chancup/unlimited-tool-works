//! The compile record (`compile_record.toml`, in the output folder): what each save held after a
//! compile wrote it, by which the next one finds the values edited there since and reports the
//! ones it writes over (`savefile_edits_overwritten`).

use std::fs;
use std::path::Path;

use pes_savefile::EditFile;
use pes_version::PesVersion;
use studio_core::RunningPes;

use crate::common::{Run, Sandbox};
use crate::compile::pes21_settings;
use crate::deploy::install_pes;
use crate::savefile::{TEST_SALT, install_game_save, install_save, pes21_running};

/// Writes a `settings.toml` that sets `free_kick` alone for each of `slots` of `export`, and
/// completes the export.
fn free_kick_export(
    sandbox: &Sandbox,
    export: &str,
    slots: impl IntoIterator<Item = u8>,
    free_kick: u8,
) {
    for slot in slots {
        sandbox.write(
            &format!("exports/{export}/Players/{slot:02} - A/settings.toml"),
            format!("[appearance.motion]\nfree_kick = {free_kick}\n").as_bytes(),
        );
    }
    sandbox.complete(&format!("exports/{export}"));
}

/// The free kick motion of the player `id` in the save at `save`, as the game numbers it.
fn free_kick(save: &Path, id: u32) -> u8 {
    free_kicks(save, [id])[0]
}

/// `free_kick` of each of `ids`, from one load of the save.
fn free_kicks(save: &Path, ids: impl IntoIterator<Item = u32>) -> Vec<u8> {
    let file = EditFile::load(save).unwrap();
    ids.into_iter()
        .map(|id| file.player(id).unwrap().motion.free_kick + 1)
        .collect()
}

/// Gives each of `ids` the free kick motion `shown`, as the game numbers it, in the save at
/// `save`, which is left as the game's Edit mode would leave it. None of them may have it yet.
fn edit_free_kick(save: &Path, ids: impl IntoIterator<Item = u32>, shown: u8) {
    let mut file = EditFile::load(save).unwrap();
    for id in ids {
        let motion = &mut file.player_mut(id).unwrap().motion;
        assert_ne!(motion.free_kick, shown - 1, "{id}: the premise");
        motion.free_kick = shown - 1;
    }
    fs::write(save, file.to_bytes(&TEST_SALT).unwrap()).unwrap();
}

/// `ids` as the finding names them: each by his name in the save at `save` and his ID.
fn named(save: &Path, ids: impl IntoIterator<Item = u32>) -> String {
    let file = EditFile::load(save).unwrap();
    ids.into_iter()
        .map(|id| {
            let name = &file.player(id).unwrap().name;
            assert!(!name.is_empty(), "{id}: the premise");
            format!("{name} ({id})")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The finding's line for the save at `save`, its players listed as `players`.
fn overwritten(save: &Path, players: &str) -> String {
    format!(
        "Warning savefile_edits_overwritten [Keep] (players={players}, backup={}.bak)",
        save.display()
    )
}

/// The lines of `run` that report overwritten edits, after a check that it wrote the save.
fn reported(run: &Run) -> Vec<String> {
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines.iter().any(|line| line.contains("savefile_written")),
        "{lines:#?}"
    );
    lines
        .into_iter()
        .filter(|line| line.contains("savefile_edits_overwritten"))
        .collect()
}

// TC-SAV-25
#[test]
fn an_edit_a_compile_writes_over_is_reported_and_one_it_keeps_is_not() {
    let sandbox = Sandbox::new("record_edits");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    let export = "co Full Motions";
    let written = || free_kicks(&save, 71405..=71408);
    let fixture = written();
    assert!(!fixture.contains(&2), "the premise: {fixture:?}");
    free_kick_export(&sandbox, export, 5..=8, 2);
    let compile = || sandbox.run(&pes21_settings(&sandbox), &["compile"]);
    assert_eq!(reported(&compile()), Vec::<String>::new(), "no record yet");
    assert_eq!(written(), [2; 4], "the compile wrote them");
    edit_free_kick(&save, 71405..=71407, 5);
    // 71406's edit is in the export too, which changes another motion of his.
    let corner_kick = || {
        let file = EditFile::load(&save).unwrap();
        file.player(71406).unwrap().motion.corner_kick + 1
    };
    assert_ne!(corner_kick(), 4, "the premise");
    sandbox.write(
        &format!("exports/{export}/Players/06 - A/settings.toml"),
        b"[appearance.motion]\nfree_kick = 5\ncorner_kick = 4\n",
    );
    free_kick_export(&sandbox, export, [8], 7);
    let players = named(&save, [71405, 71407]);

    let run = compile();

    assert_eq!(reported(&run), [overwritten(&save, &players)]);
    assert_eq!(written(), [2, 5, 2, 7]);
    assert_eq!(corner_kick(), 4, "the export's own change");
    let backup = save.with_file_name("EDIT00000000.bak");
    assert_eq!(free_kick(&backup, 71405), 5, "the .bak has the edit");

    assert_eq!(reported(&compile()), Vec::<String>::new(), "no edit since");
}

// The skipped compile's values never reached the save, so the save holds no edit of them.
// TC-SAV-26
#[test]
fn a_compile_that_skipped_the_save_leaves_the_record_as_it_was() {
    for edited in [false, true] {
        let sandbox = Sandbox::new(&format!("record_skipped_{edited}"));
        install_pes(&sandbox);
        let save = install_game_save(&sandbox, PesVersion::Pes21);
        let settings = format!(
            "{}[compiler]\nsavefile_path = '{}'\n",
            pes21_settings(&sandbox),
            save.display()
        );
        let compile = |running: fn() -> Vec<RunningPes>| {
            sandbox.run_with_running(&settings, &["compile"], running)
        };
        let export = "co Full Motions";
        free_kick_export(&sandbox, export, 5..=8, 2);
        assert_eq!(reported(&compile(Vec::new)), Vec::<String>::new());
        let read_record =
            || fs::read_to_string(sandbox.root.join("output/compile_record.toml")).unwrap();
        let record = read_record();
        free_kick_export(&sandbox, export, 5..=8, 7);

        let lines = compile(pes21_running).messages();

        assert!(
            lines
                .iter()
                .any(|line| line.contains("savefile_skipped_pes_running")),
            "{lines:#?}"
        );
        assert_eq!(read_record(), record, "byte-identical");
        let mut expected = Vec::new();
        if edited {
            edit_free_kick(&save, [71405], 5);
            expected.push(overwritten(&save, &named(&save, [71405])));
        }

        let run = compile(Vec::new);

        assert_eq!(reported(&run), expected, "edited: {edited}");
        assert_eq!(free_kick(&save, 71405), 7, "edited: {edited}");
    }
}

// TC-SAV-27
#[test]
fn a_compile_of_another_team_keeps_what_the_record_has_of_the_first() {
    let sandbox = Sandbox::new("record_other_team");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    let settings = pes21_settings(&sandbox);
    let compile = |export: &str| {
        let path = sandbox.arg(&format!("exports/{export}"));
        sandbox.run(&settings, &["compile", "--export", &path])
    };
    for (export, id) in [("co Full Motions", 71405), ("egg Full Motions", 79205)] {
        assert_ne!(free_kick(&save, id), 3, "{export}: the premise");
        free_kick_export(&sandbox, export, 5..=6, 3);
        assert_eq!(reported(&compile(export)), Vec::<String>::new(), "{export}");
        assert_eq!(free_kick(&save, id), 3, "{export}: written");
    }
    edit_free_kick(&save, [71405], 5);
    let players = named(&save, [71405]);

    let run = compile("co Full Motions");

    assert_eq!(reported(&run), [overwritten(&save, &players)]);

    edit_free_kick(&save, [71405, 79205], 5);
    let players = named(&save, [71405, 79205]);

    let run = sandbox.run(&settings, &["compile"]);

    assert_eq!(reported(&run), [overwritten(&save, &players)], "both teams");
}

// TC-SAV-28
#[test]
fn each_save_is_compared_with_its_own_entry_and_ten_players_are_named() {
    let sandbox = Sandbox::new("record_other_save");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    // The other save holds other looks: a free kick that neither the fixture nor the export has.
    let other = save.with_file_name("OTHER");
    fs::copy(&save, &other).unwrap();
    edit_free_kick(&other, 71401..=71412, 9);
    let export = "co Full Motions";
    free_kick_export(&sandbox, export, 1..=12, 2);
    let settings = pes21_settings(&sandbox);
    let compile = |settings: &str| sandbox.run(settings, &["compile"]);
    assert_eq!(reported(&compile(&settings)), Vec::<String>::new());
    let named_other = format!(
        "{settings}[compiler]\nsavefile_path = '{}'\n",
        other.display()
    );
    free_kick_export(&sandbox, export, 1..=12, 3);

    let run = compile(&named_other);

    assert_eq!(reported(&run), Vec::<String>::new(), "another path");
    assert_eq!(free_kick(&other, 71401), 3, "written");

    // What the first path's entry holds is still 2, which the save now there does not have.
    fs::copy(&other, &save).unwrap();
    free_kick_export(&sandbox, export, 1..=12, 2);
    let players = format!("{} and 2 more", named(&save, 71401..=71410));

    let run = compile(&settings);

    assert_eq!(reported(&run), [overwritten(&save, &players)]);

    edit_free_kick(&other, [71401], 5);
    let players = named(&other, [71401]);

    let run = compile(&named_other);

    assert_eq!(
        reported(&run),
        [overwritten(&other, &players)],
        "the second save has an entry of its own"
    );
}

// TC-SAV-30
#[test]
fn a_name_changed_before_write_names_is_reported_once_the_marker_writes_over_it() {
    let sandbox = Sandbox::new("record_write_names");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    let export = "exports/co Full Motions";
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"name = \"Snuffy\"\n",
    );
    sandbox.complete(export);
    let compile = || sandbox.run(&pes21_settings(&sandbox), &["compile"]);
    let name = || {
        EditFile::load(&save)
            .unwrap()
            .player(71405)
            .unwrap()
            .name
            .clone()
    };
    assert_eq!(reported(&compile()), Vec::<String>::new());
    assert_ne!(name(), "Pepe", "the premise");
    let mut file = EditFile::load(&save).unwrap();
    file.player_mut(71405).unwrap().name = "Pepe".to_owned();
    fs::write(&save, file.to_bytes(&TEST_SALT).unwrap()).unwrap();
    assert_eq!(reported(&compile()), Vec::<String>::new(), "left alone");
    assert_eq!(name(), "Pepe");
    sandbox.write(&format!("{export}/write_names"), b"");

    let run = compile();

    assert_eq!(reported(&run), [overwritten(&save, "Pepe (71405)")]);
    assert_eq!(name(), "Snuffy");
}

// TC-SAV-29
#[test]
fn an_unreadable_record_changes_nothing_and_is_replaced() {
    for (case, name) in [
        (None, "none"),
        (Some("this is not toml"), "not_toml"),
        (Some("[saves]\ncount = 1\n"), "another_shape"),
    ] {
        let sandbox = Sandbox::new(&format!("record_unreadable_{name}"));
        install_pes(&sandbox);
        let save = install_save(&sandbox, PesVersion::Pes21);
        if let Some(text) = case {
            sandbox.write("output/compile_record.toml", text.as_bytes());
        }
        free_kick_export(&sandbox, "co Full Motions", [5], 2);
        let compile = || sandbox.run(&pes21_settings(&sandbox), &["compile"]);
        assert_ne!(free_kick(&save, 71405), 2, "{name}: the premise");

        // `reported` checks the exit code, 0 with the file as without it.
        assert_eq!(reported(&compile()), Vec::<String>::new(), "{name}");
        assert_eq!(free_kick(&save, 71405), 2, "{name}: written");

        edit_free_kick(&save, [71405], 5);
        let players = named(&save, [71405]);
        assert_eq!(
            reported(&compile()),
            [overwritten(&save, &players)],
            "{name}"
        );
    }
}
