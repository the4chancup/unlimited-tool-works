//! Multi-CPK mode (`spec/team_compiler/pipeline.md` "Multi-CPK mode: teams parts"): whole
//! teams filled first-fit into the official list's `teams` slots under
//! `cpk_part_max_size`, the placeholder in every slot left over, the overrides and the bins in
//! the bins CPK; every CPK installed into `download/` or none; and the single CPK's warning
//! past the same cap.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use kit_config::{KitConfig, KitSlot, TexturePresence, texture_names};
use pes_version::PesVersion;
use uniparam::UniformParameter;

use crate::bins::{
    KITS, dpfl_bytes, install_cpk, install_kit_bins, install_names, install_pre_fox_p1,
    installed_configs, p2_export, record, shirt_144_config, shirt_config, team_config_path,
    write_fpc_player,
};
use crate::clean_model;
use crate::collars::P1_SHIRT_144_CONFIG_TOML;
use crate::common::{Run, Sandbox};
use crate::compile::{
    cpk_counts, cpk_entries, kit_texture, pes_settings, pes21_settings, pixels_cut_dds, tracer_kit,
    tracer_player_file,
};
use crate::compile_exports::{
    TEAM_COLOR, UNI_COLOR, UNIFORM_PARAMETER, bundled_team_color, bundled_uni_color, config_path,
    record_of, uni_record, with_uni_record,
};
use crate::deploy::{install_pes, templates_folder, tracer_copy};
use crate::patch_written;
use crate::referees::{REFEREE_CONFIGS, REFS, write_refs_with_marker};
use crate::savefile::install_save;
use crate::snapshot;
use crate::upgrade::pes17_list;

/// The tracer's copies, one per team: /a/ 702, /b/ 707 and /co/ 714, in canonical order.
const EXPORTS: [&str; 3] = ["a Midcup Tracer", "b Midcup Tracer", "co Midcup Tracer"];

/// The refs CPK's file name at the default `refs_cpk_name`.
const REFS_CPK: &str = "4cc_18_referees.cpk";

/// The `config.toml` TC-OUT-22's second export gives p1: a shirt model the installed
/// `UniformParameter.bin` entry does not hold.
const P1_SHIRT_160_CONFIG_TOML: &[u8] = b"[shirt]\nmodel = 160\n";

/// The teams slots of the official list.
const TEAMS_SLOTS: [&str; 5] = [
    "4cc_41_teams.cpk",
    "4cc_42_teams.cpk",
    "4cc_43_teams.cpk",
    "4cc_44_teams.cpk",
    "4cc_45_teams.cpk",
];

/// A sandbox holding the tracer as each export of `exports`, completed.
fn sandbox_with(name: &str, exports: &[&str]) -> Sandbox {
    let sandbox = Sandbox::new(name);
    for export in exports {
        sandbox.copy_tracer(export);
        sandbox.complete(&format!("exports/{export}"));
    }
    sandbox
}

/// PES 21 settings with `multicpk_mode` on and the `[compiler]` lines `extra`.
fn multicpk_settings(sandbox: &Sandbox, extra: &str) -> String {
    format!(
        "{}[compiler]\nmulticpk_mode = true\n{extra}",
        pes21_settings(sandbox)
    )
}

/// `compile --no-deploy` in `sandbox` with `settings`.
fn compile(sandbox: &Sandbox, settings: &str) -> Run {
    sandbox.run(settings, &["compile", "--no-deploy"])
}

/// The names of the files directly in the sandbox's `output/`.
fn output_files(sandbox: &Sandbox) -> BTreeSet<String> {
    fs::read_dir(sandbox.root.join("output"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

/// The shipped placeholder CPK's bytes.
fn placeholder() -> Vec<u8> {
    fs::read(templates_folder().join("placeholder.cpk")).unwrap()
}

/// The line `deploy_skipped_by_flag` reports for `output/<name>`.
fn skipped(sandbox: &Sandbox, name: &str) -> String {
    format!(
        "Info deploy_skipped_by_flag [Keep] (path={})",
        sandbox.display(&format!("output/{name}"))
    )
}

/// `cpk_part_max_size` as the findings show it: `N bytes` under 1 KiB, else in the largest of
/// KiB, MiB and GiB it reaches, to one decimal, rounded to the nearest, a trailing `.0` left
/// out.
fn size_text(bytes: u64) -> String {
    let units = [("GiB", 1u64 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)];
    let Some((unit, size)) = units.into_iter().find(|(_, size)| bytes >= *size) else {
        return format!("{bytes} bytes");
    };
    let tenths = (bytes * 10 + size / 2) / size;
    match tenths % 10 {
        0 => format!("{} {unit}", tenths / 10),
        digit => format!("{}.{digit} {unit}", tenths / 10),
    }
}

/// The length of the first teams part, and its entries, when /a/ and /b/ alone are compiled
/// at the default cap in the sandbox `name`: a cap at which they fill one part exactly.
fn first_part_of_a_and_b(name: &str) -> (u64, BTreeMap<String, Vec<u8>>) {
    let sandbox = sandbox_with(name, &EXPORTS[..2]);
    let run = compile(&sandbox, &multicpk_settings(&sandbox, ""));
    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let part = sandbox.root.join("output/4cc_41_teams.cpk");
    (fs::metadata(&part).unwrap().len(), cpk_entries(&part))
}

// TC-OUT-12
#[test]
fn teams_fill_the_slots_first_fit_and_the_bins_go_into_the_bins_cpk() {
    let (cap, a_and_b) = first_part_of_a_and_b("multicpk_parts_a_and_b");
    let sandbox = sandbox_with("multicpk_parts", &EXPORTS);
    let settings = multicpk_settings(&sandbox, &format!("cpk_part_max_size = {cap}\n"));

    let run = compile(&sandbox, &settings);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let output = sandbox.root.join("output");
    let mut expected_files: BTreeSet<String> = TEAMS_SLOTS.map(str::to_owned).into();
    expected_files.insert("4cc_08_bins.cpk".to_owned());
    expected_files.insert("aesthetics_patch.toml".to_owned());
    assert_eq!(
        output_files(&sandbox),
        expected_files,
        "no 99_test, no teams2"
    );
    assert!(
        cpk_entries(&output.join("4cc_41_teams.cpk")) == a_and_b,
        "the first part holds exactly /a/ and /b/"
    );
    let second = cpk_entries(&output.join("4cc_42_teams.cpk"));
    assert!(second.contains_key(&kit_texture("u0714g1")), "/co/'s kit");
    for team in ["u0702g1", "u0707g1"] {
        assert!(!second.contains_key(&kit_texture(team)), "{team}");
    }
    for slot in &TEAMS_SLOTS[2..] {
        assert!(
            fs::read(output.join(slot)).unwrap() == placeholder(),
            "{slot} is the placeholder"
        );
    }
    let bins: Vec<String> = cpk_entries(&output.join("4cc_08_bins.cpk"))
        .into_keys()
        .collect();
    let mut expected_bins = vec![
        TEAM_COLOR.to_owned(),
        UNI_COLOR.to_owned(),
        UNIFORM_PARAMETER.to_owned(),
    ];
    expected_bins.sort();
    assert_eq!(bins, expected_bins);
    let lines = run.messages();
    let mut expected_end = vec![skipped(&sandbox, "4cc_08_bins.cpk")];
    expected_end.extend(TEAMS_SLOTS.map(|slot| skipped(&sandbox, slot)));
    expected_end.push(patch_written(&sandbox, "702, 707, 714"));
    assert_eq!(lines[lines.len() - 7..], expected_end);
    // `Complete` counts every entry of every CPK the run wrote, and their bytes: the bins
    // CPK, the two parts it filled and the placeholders of the slots it left.
    let cpks: Vec<PathBuf> = std::iter::once("4cc_08_bins.cpk")
        .chain(TEAMS_SLOTS)
        .map(|name| output.join(name))
        .collect();
    let complete = run.complete();
    assert_eq!(
        (complete.files_written, complete.bytes_written),
        cpk_counts(&cpks)
    );
    assert!(!output.join(".staging").exists());
}

// TC-REF-12
#[test]
fn a_refs_export_alone_on_fox_writes_the_bins_cpk_for_its_configs_and_every_part_a_placeholder() {
    let sandbox = Sandbox::new("multicpk_refs_alone");
    write_refs_with_marker(&sandbox, Some(&tracer_player_file("shirt.dds")));
    sandbox.complete(REFS);

    let run = compile(&sandbox, &multicpk_settings(&sandbox, ""));

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let output = sandbox.root.join("output");
    let mut expected_files: BTreeSet<String> = run_cpks().into_iter().collect();
    expected_files.insert(REFS_CPK.to_owned());
    assert_eq!(output_files(&sandbox), expected_files);
    // The bins alone: no team committed anything.
    let bins = cpk_entries(&output.join("4cc_08_bins.cpk"));
    let mut expected_bins = vec![
        TEAM_COLOR.to_owned(),
        UNI_COLOR.to_owned(),
        UNIFORM_PARAMETER.to_owned(),
    ];
    expected_bins.sort();
    assert_eq!(bins.keys().cloned().collect::<Vec<_>>(), expected_bins);
    let uniform_parameter = UniformParameter::read(&bins[UNIFORM_PARAMETER]).unwrap();
    let refs = cpk_entries(&output.join(REFS_CPK));
    let mut configs = 0;
    for (path, bytes) in &refs {
        let Some(name) = path.strip_prefix(REFEREE_CONFIGS) else {
            continue;
        };
        configs += 1;
        assert!(
            uniform_parameter.get(name) == Some(bytes.as_slice()),
            "{path}: the refs CPK's loose file"
        );
    }
    assert_eq!(configs, 20);
    for slot in TEAMS_SLOTS {
        assert!(
            fs::read(output.join(slot)).unwrap() == placeholder(),
            "{slot} is the placeholder"
        );
    }
    let mut expected_end: Vec<String> = run_cpks()
        .iter()
        .map(|name| skipped(&sandbox, name))
        .collect();
    expected_end.push(skipped(&sandbox, REFS_CPK));
    assert_eq!(lines[lines.len() - 7..], expected_end);
}

/// Asserts `run` in `sandbox` was aborted with the Fatal `line` last, and wrote no CPK.
fn assert_aborted_with(sandbox: &Sandbox, run: &Run, line: impl Fn(&str) -> bool) {
    assert_eq!(run.exit_code(), 3);
    let lines = run.messages();
    let last = lines.last().unwrap();
    assert!(line(last), "{lines:#?}");
    let written: Vec<_> = snapshot(&sandbox.root.join("output"))
        .into_keys()
        .filter(|path| path.extension().is_some_and(|extension| extension == "cpk"))
        .collect();
    assert_eq!(
        written,
        Vec::<std::path::PathBuf>::new(),
        "no part is written"
    );
    assert!(!sandbox.root.join("output/.staging").exists());
}

// TC-OUT-13
#[test]
fn a_team_larger_than_the_cap_aborts_the_run_and_writes_no_part() {
    let sandbox = sandbox_with("multicpk_team_over_cap", &EXPORTS);
    let settings = multicpk_settings(&sandbox, "cpk_part_max_size = 4096\n");

    let run = compile(&sandbox, &settings);

    assert_aborted_with(&sandbox, &run, |line| {
        line.starts_with("Fatal cpk_team_exceeds_cap [AbortRun] (export=a Midcup Tracer, size=")
            && line.ends_with(", cap=4 KiB)")
    });
}

// TC-OUT-14
#[test]
fn content_past_the_last_slot_aborts_the_run_naming_the_shortfall() {
    let (cap, _) = first_part_of_a_and_b("multicpk_slots_exhausted_a_and_b");
    let sandbox = sandbox_with("multicpk_slots_exhausted", &EXPORTS);
    sandbox.write(
        "data/templates/DpFileList.bin",
        &dpfl_bytes(&["4cc_08_bins.cpk", "4cc_41_teams.cpk", "4cc_99_test.cpk"]),
    );
    let settings = multicpk_settings(&sandbox, &format!("cpk_part_max_size = {cap}\n"));

    let run = compile(&sandbox, &settings);

    let expected = format!(
        "Fatal cpk_slots_exhausted [AbortRun] (export=co Midcup Tracer, stem=teams, slots=1, \
         cap={})",
        size_text(cap)
    );
    assert_aborted_with(&sandbox, &run, |line| line == expected);
}

// TC-OUT-15
#[test]
fn a_single_cpk_past_the_cap_is_a_warning_and_is_written_whole() {
    let sandbox = Sandbox::new("single_cpk_over_cap");
    let tracer = tracer_copy(&sandbox);
    let settings = format!(
        "{}[compiler]\ncpk_part_max_size = 4096\n",
        pes21_settings(&sandbox)
    );

    let run = sandbox.run(&settings, &["compile", "--no-deploy", "--export", &tracer]);

    assert_eq!(run.exit_code(), 0);
    let lines = run.messages();
    let warning = lines
        .iter()
        .find(|line| line.contains("cpk_size_over_limit"))
        .unwrap_or_else(|| panic!("{lines:#?}"));
    assert!(
        warning.starts_with("Warning cpk_size_over_limit [Keep] (cpk=4cc_99_test.cpk, size=")
            && warning.ends_with(", cap=4 KiB)"),
        "{warning}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(entries.contains_key(&kit_texture("u0792g1")), "the kit");
}

// TC-OUT-16
#[test]
fn a_second_slot_run_is_filled_by_its_own_stem_and_the_first_is_left_alone() {
    let sandbox = teams2_sandbox("multicpk_teams2");
    let settings = teams2_settings(&sandbox);

    let run = compile(&sandbox, &settings);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    assert_eq!(
        output_files(&sandbox),
        BTreeSet::from([
            "4cc_08_bins.cpk".to_owned(),
            "4cc_51_teams2.cpk".to_owned(),
            "aesthetics_patch.toml".to_owned(),
        ])
    );
    let part = cpk_entries(&sandbox.root.join("output/4cc_51_teams2.cpk"));
    for team in ["u0702g1", "u0707g1", "u0714g1"] {
        assert!(part.contains_key(&kit_texture(team)), "{team}");
    }
}

/// A sandbox holding the three tracers for a `teams2` multi-CPK compile, its templates'
/// DPFL reserving the bins CPK and the `teams2` slot.
fn teams2_sandbox(name: &str) -> Sandbox {
    let sandbox = sandbox_with(name, &EXPORTS);
    sandbox.write(
        "data/templates/DpFileList.bin",
        &dpfl_bytes(&["4cc_08_bins.cpk", "4cc_41_teams.cpk", "4cc_51_teams2.cpk"]),
    );
    sandbox
}

/// `multicpk_settings` with `teams_cpk_name` teams2.
fn teams2_settings(sandbox: &Sandbox) -> String {
    multicpk_settings(sandbox, "teams_cpk_name = \"teams2\"\n")
}

// TC-OUT-20
#[test]
fn a_teams2_compile_keeps_the_main_cups_teams_in_the_bins_cpk() {
    let sandbox = teams2_sandbox("multicpk_teams2_bins");
    install_names(
        &sandbox,
        &["4cc_08_bins.cpk", "4cc_41_teams.cpk", "4cc_51_teams2.cpk"],
    );
    // The main cup's installed bins CPK: team 730's row, record and config, a team no
    // export of this run compiles, all distinct from the bundled ones; the compiled
    // teams' rows seeded with trailing colours the exports do not set.
    let bundled = bundled_team_color();
    let mut installed_color = bundled.clone();
    let edits = [0xc1, 0x12, 0x00, 0x41, 0x41, 0x41];
    for (team, seed) in [(702, [0x02; 6]), (707, [0x07; 6]), (714, [0xa6; 6])] {
        let row = (team - 100) * 16;
        assert_ne!(
            &seed[..],
            &bundled[row + 10..row + 16],
            "team {team}'s seed is not the bundled row's trailing colours"
        );
        assert_ne!(
            &edits[..],
            &installed_color[row + 4..row + 10],
            "team {team}'s export colours are not the installed row's"
        );
        installed_color[row + 10..row + 16].copy_from_slice(&seed);
    }
    let row_730 = (730 - 100) * 16;
    installed_color[row_730 + 4..row_730 + 16].copy_from_slice(&[0x5a; 12]);
    let installed_uni =
        with_uni_record(&bundled_uni_color(), 730, &record_of(730, 1, &[[0x2a; 8]]));
    let uniform_parameter_730 = installed_configs(&[(730, KitSlot::P1)]);
    install_cpk(
        &sandbox,
        "4cc_08_bins.cpk",
        &[
            (TEAM_COLOR, &installed_color),
            (UNI_COLOR, &installed_uni),
            (UNIFORM_PARAMETER, &uniform_parameter_730),
        ],
    );
    let settings = teams2_settings(&sandbox);

    let run = compile(&sandbox, &settings);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let lines = run.messages();
    for bin in ["TeamColor.bin", "UniColor.bin", "UniformParameter.bin"] {
        let line = format!("Info bin_source [Keep] (bin={bin}, cpk=4cc_08_bins.cpk)");
        assert!(lines.contains(&line), "{line}: {lines:#?}");
    }
    let written = cpk_entries(&sandbox.root.join("output/4cc_08_bins.cpk"));
    let team_color = &written[TEAM_COLOR];
    assert_eq!(
        team_color[row_730..row_730 + 16],
        installed_color[row_730..row_730 + 16],
        "team 730's row is the installed bins CPK's, unchanged"
    );
    assert_eq!(
        uni_record(&written[UNI_COLOR], 730),
        uni_record(&installed_uni, 730),
        "team 730's record is the installed bins CPK's, unchanged"
    );
    let uniform_parameter = UniformParameter::read(&written[UNIFORM_PARAMETER]).unwrap();
    let installed_up = UniformParameter::read(&uniform_parameter_730).unwrap();
    assert_eq!(
        uniform_parameter.get("730_DEF_1st_realUni.bin"),
        installed_up.get("730_DEF_1st_realUni.bin"),
        "team 730's config is the installed bins CPK's, unchanged"
    );
    // Each compiled team's row is its installed row with bytes 4 to 10 set to its export's
    // colors: #c11200 and #414141.
    for team in [702, 707, 714] {
        let row = (team - 100) * 16;
        let mut expected = installed_color[row..row + 16].to_vec();
        expected[4..10].copy_from_slice(&edits);
        assert_eq!(
            team_color[row..row + 16],
            expected,
            "team {team}'s whole row is its seeded row with its export's colours set"
        );
    }
}

/// The installed-list names a multi-CPK compile's walk sees: the bins CPK, then the teams
/// slots.
fn bins_and_teams() -> Vec<&'static str> {
    std::iter::once("4cc_08_bins.cpk")
        .chain(TEAMS_SLOTS)
        .collect()
}

/// p4's kit config template, encoded for PES 21 with p4's texture names (TC-KIT-34's).
fn p4_template() -> Vec<u8> {
    let names = texture_names(
        714,
        KitSlot::P4,
        TexturePresence {
            kit: true,
            ..TexturePresence::default()
        },
    );
    KitConfig::template()
        .encode_with_names(PesVersion::Pes21, &names)
        .to_vec()
}

/// The output bins CPK's `UniformParameter.bin`.
fn output_uniform_parameter(sandbox: &Sandbox) -> UniformParameter {
    let entries = cpk_entries(&sandbox.root.join("output/4cc_08_bins.cpk"));
    UniformParameter::read(&entries[UNIFORM_PARAMETER]).unwrap()
}

/// Asserts the output bins CPK holds p4's template as its loose file and team 730's loose
/// config `config_730` byte for byte.
fn assert_bins_configs(sandbox: &Sandbox, config_730: &[u8], path_730: &str) {
    let entries = cpk_entries(&sandbox.root.join("output/4cc_08_bins.cpk"));
    let template = p4_template();
    assert_eq!(
        entries.get(&config_path("4th")).map(Vec::as_slice),
        Some(template.as_slice()),
        "p4's loose config is the template"
    );
    assert_eq!(
        entries.get(path_730).map(Vec::as_slice),
        Some(config_730),
        "team 730's config is carried unchanged"
    );
}

// TC-OUT-22
#[test]
fn a_second_compile_keeps_the_generated_config_s_loose_file() {
    let sandbox = Sandbox::new("multicpk_carried_configs_fox");
    // TC-KIT-34's export and install: the co Midcup Kits export with p4's kit.dds alone,
    // the installed bins CPK also holding a stale p4 loose config and team 730's loose p1
    // config.
    sandbox.write(&format!("{KITS}/Kits/p4/kit.dds"), &tracer_kit());
    sandbox.complete(KITS);
    install_names(&sandbox, &bins_and_teams());
    let stale_p4 = shirt_144_config(PesVersion::Pes21, 714, KitSlot::P4, false);
    assert_ne!(
        stale_p4,
        p4_template(),
        "the stale p4 config is not the template"
    );
    let path_p4 = team_config_path(714, KitSlot::P4);
    let config_730 = shirt_144_config(PesVersion::Pes21, 730, KitSlot::P1, false);
    let path_730 = team_config_path(730, KitSlot::P1);
    install_kit_bins(&sandbox, &[(&path_p4, &stale_p4), (&path_730, &config_730)]);
    let settings = multicpk_settings(&sandbox, "");

    let first = compile(&sandbox, &settings);
    assert_eq!(first.exit_code(), 0, "{:#?}", first.messages());
    assert_not_reported(&first, "duplicate_path");
    assert_bins_configs(&sandbox, &config_730, &path_730);
    // The first compile generated p4's config: it is `UniformParameter.bin`'s entry too.
    let uniform_parameter = output_uniform_parameter(&sandbox);
    assert_eq!(
        uniform_parameter.get("714_DEF_4th_realUni.bin"),
        Some(p4_template().as_slice()),
        "p4's UniformParameter.bin entry is the template"
    );

    // The bins CPK written is installed; the export gains p1 with its own config, so the
    // second compile writes `UniformParameter.bin` while the loose file was lost.
    fs::rename(
        sandbox.root.join("output/4cc_08_bins.cpk"),
        sandbox.root.join("PES/download/4cc_08_bins.cpk"),
    )
    .unwrap();
    sandbox.write(&format!("{KITS}/Kits/p1/kit.dds"), &tracer_kit());
    sandbox.write(
        &format!("{KITS}/Kits/p1/config.toml"),
        P1_SHIRT_160_CONFIG_TOML,
    );
    sandbox.complete(KITS);
    let second = compile(&sandbox, &settings);

    assert_eq!(second.exit_code(), 0, "{:#?}", second.messages());
    assert_not_reported(&second, "kit_config_generated");
    assert_bins_configs(&sandbox, &config_730, &path_730);
    // p4's entry is the one the first compile wrote, kept from the installed bins CPK;
    // p1's is the export's own config.
    let uniform_parameter = output_uniform_parameter(&sandbox);
    assert_eq!(
        uniform_parameter.get("714_DEF_4th_realUni.bin"),
        Some(p4_template().as_slice()),
        "p4's UniformParameter.bin entry is the template"
    );
    let p1 = shirt_config(160, PesVersion::Pes21, 714, KitSlot::P1, false);
    assert_ne!(
        p1,
        shirt_144_config(PesVersion::Pes21, 714, KitSlot::P1, false),
        "the export's p1 config is not the installed entry"
    );
    assert_eq!(
        uniform_parameter.get(&KitSlot::P1.config_name(714)),
        Some(p1.as_slice()),
        "p1's UniformParameter.bin entry is the export's config"
    );
}

/// Asserts the output bins CPK holds team 714's p1 config with the FPC values, once, and
/// `run` reported `kit_config_fpc_adjusted` for p1 when `adjusted`.
fn assert_p1_fpc(sandbox: &Sandbox, run: &Run, adjusted: bool) {
    let entries = cpk_entries(&sandbox.root.join("output/4cc_08_bins.cpk"));
    let expected = shirt_144_config(PesVersion::Pes17, 714, KitSlot::P1, true);
    assert_eq!(
        entries.get(&config_path("1st")),
        Some(&expected),
        "p1's config is the installed one with the FPC values"
    );
    assert_not_reported(run, "duplicate_path");
    let reported = run
        .messages()
        .iter()
        .any(|line| line.contains("kit_config_fpc_adjusted") && line.contains("slot=p1"));
    assert_eq!(reported, adjusted, "{:?}", run.messages());
}

// TC-OUT-23
#[test]
fn a_second_compile_keeps_the_edited_loose_config() {
    let sandbox = Sandbox::new("multicpk_carried_configs_prefox");
    // TC-BIN-18's install and export, multi-CPK for PES 17.
    p2_export(&sandbox);
    write_fpc_player(&sandbox, "co Midcup Kits");
    sandbox.complete_for(KITS, PesVersion::Pes17, &[]);
    install_pre_fox_p1(&sandbox);
    install_names(&sandbox, &bins_and_teams());
    let settings = format!(
        "{}[compiler]\nmulticpk_mode = true\n",
        pes_settings(&sandbox, 17)
    );

    let first = sandbox.run(&settings, &["compile", "--no-deploy"]);
    assert_eq!(first.exit_code(), 0, "{:#?}", first.messages());
    assert_p1_fpc(&sandbox, &first, true);

    // The bins CPK written is installed, and the export compiled again.
    fs::rename(
        sandbox.root.join("output/4cc_08_bins.cpk"),
        sandbox.root.join("PES/download/4cc_08_bins.cpk"),
    )
    .unwrap();
    let second = sandbox.run(&settings, &["compile", "--no-deploy"]);

    assert_eq!(second.exit_code(), 0, "{:#?}", second.messages());
    assert_p1_fpc(&sandbox, &second, false);
}

// TC-OUT-24
#[test]
fn a_kit_tasks_loose_config_is_not_carried_into_the_bins_cpk() {
    let sandbox = Sandbox::new("multicpk_carried_configs_fox_part");
    sandbox.write(&format!("{KITS}/Kits/p1/kit.dds"), &tracer_kit());
    sandbox.write(
        &format!("{KITS}/Kits/p1/config.toml"),
        P1_SHIRT_144_CONFIG_TOML,
    );
    sandbox.complete(KITS);
    install_names(&sandbox, &bins_and_teams());
    let stale_p1 = shirt_144_config(PesVersion::Pes21, 714, KitSlot::P1, true);
    let path_p1 = config_path("1st");
    assert_ne!(
        stale_p1,
        shirt_144_config(PesVersion::Pes21, 714, KitSlot::P1, false),
        "the stale p1 config is not the export's"
    );
    let config_730 = shirt_144_config(PesVersion::Pes21, 730, KitSlot::P1, false);
    let path_730 = team_config_path(730, KitSlot::P1);
    install_kit_bins(&sandbox, &[(&path_p1, &stale_p1), (&path_730, &config_730)]);
    let settings = multicpk_settings(&sandbox, "");

    let run = compile(&sandbox, &settings);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let teams = cpk_entries(&sandbox.root.join("output/4cc_41_teams.cpk"));
    let p1 = shirt_144_config(PesVersion::Pes21, 714, KitSlot::P1, false);
    assert_eq!(
        teams.get(&path_p1).map(Vec::as_slice),
        Some(p1.as_slice()),
        "the teams part holds the export's p1 config"
    );
    let bins = cpk_entries(&sandbox.root.join("output/4cc_08_bins.cpk"));
    assert!(
        !bins.contains_key(&path_p1),
        "the bins CPK holds no p1 loose config"
    );
    assert_eq!(
        bins.get(&path_730).map(Vec::as_slice),
        Some(config_730.as_slice()),
        "team 730's config is carried unchanged"
    );
    assert_not_reported(&run, "duplicate_path");
}

// Beside p1, which compiles, p2's task fails (its pixel data is cut short), so the run writes
// no file at the path of p2's config either.
// TC-BIN-16, TC-OUT-22
#[test]
fn a_full_export_s_dropped_kit_is_not_carried_and_a_midcup_s_absent_one_is() {
    for (number, coverage, p3_carried) in [
        (21, "Full", false),
        (21, "Midcup", true),
        (17, "Full", false),
        (17, "Midcup", true),
    ] {
        let version = PesVersion::from_number(number.into()).unwrap();
        let case = format!("{coverage}, {version}");
        let sandbox = Sandbox::new(&format!("multicpk_dropped_kit_{coverage}_{number}"));
        let export = format!("exports/co {coverage} Kits");
        sandbox.write(&format!("{export}/Kits/p1/kit.dds"), &tracer_kit());
        sandbox.write(&format!("{export}/Kits/p2/kit.dds"), &pixels_cut_dds());
        sandbox.complete_for(&export, version, &[]);
        install_names(&sandbox, &bins_and_teams());
        let installed = [
            (714, KitSlot::P2, true),
            (714, KitSlot::P3, p3_carried),
            (730, KitSlot::P3, true),
        ]
        .map(|(team, slot, carried)| {
            let config = shirt_144_config(version, team, slot, false);
            (team_config_path(team, slot), config, carried)
        });
        let entries: Vec<(&str, &[u8])> = installed
            .iter()
            .map(|(path, config, _)| (path.as_str(), config.as_slice()))
            .collect();
        install_kit_bins(&sandbox, &entries);
        let settings = format!(
            "{}[compiler]\nmulticpk_mode = true\n",
            pes_settings(&sandbox, number)
        );

        let run = compile(&sandbox, &settings);

        let lines = run.messages();
        assert!(
            lines
                .iter()
                .any(|line| line.contains("folder_pack_failed [DropFolder] at Kits/p2")),
            "{case}: the premise, p2 failed: {lines:#?}"
        );
        let bins = cpk_entries(&sandbox.root.join("output/4cc_08_bins.cpk"));
        for (path, config, carried) in &installed {
            assert_eq!(
                bins.get(path),
                carried.then_some(config),
                "{case}: {path}, carried: {carried}"
            );
        }
    }
}

/// Asserts `run` reported no line holding `code`.
fn assert_not_reported(run: &Run, code: &str) {
    assert!(
        !run.messages().iter().any(|line| line.contains(code)),
        "{code}: {:?}",
        run.messages()
    );
}

// TC-OUT-21
#[test]
fn a_teams2_compile_keeps_the_main_cups_shared_ids_records_in_the_bins_cpk() {
    let sandbox = teams2_sandbox("multicpk_teams2_shared_ids");
    install_names(
        &sandbox,
        &[
            "4cc_06_gameplay.cpk",
            "4cc_08_bins.cpk",
            "4cc_41_teams.cpk",
            "4cc_51_teams2.cpk",
        ],
    );
    // The main cup's installed bins CPK: team 730's record, a team no export of this run
    // compiles, and team 714's, which the co export's planned record replaces. A CPK
    // listed below it holds team 731's record, which the walk merges but the bins CPK's
    // replacement does not carry.
    let record_730 = record(&[(1284, "Nike")]);
    let record_714 = record(&[(644, "adidas")]);
    install_cpk(
        &sandbox,
        "4cc_08_bins.cpk",
        &[
            (
                "unlimited-tool-works/shared_ids/730.toml",
                record_730.as_slice(),
            ),
            (
                "unlimited-tool-works/shared_ids/714.toml",
                record_714.as_slice(),
            ),
        ],
    );
    install_cpk(
        &sandbox,
        "4cc_06_gameplay.cpk",
        &[(
            "unlimited-tool-works/shared_ids/731.toml",
            record(&[(1324, "Asics")]).as_slice(),
        )],
    );
    // The co export resends a shared boots folder the installed record does not name, so
    // its planned record keeps 644 and gives the folder the next free shared ID, 645.
    let export = "exports/co Midcup Tracer";
    sandbox.write(&format!("{export}/Boots/Birk/boots.fmdl"), &clean_model());
    sandbox.write(&format!("{export}/Players/06 - B/Birk.boots"), b"");
    sandbox.write(&format!("{export}/Players/07 - C/Birk.boots"), b"");
    sandbox.complete(export);
    let settings = teams2_settings(&sandbox);

    let run = compile(&sandbox, &settings);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let written = cpk_entries(&sandbox.root.join("output/4cc_08_bins.cpk"));
    assert_eq!(
        written.get("unlimited-tool-works/shared_ids/730.toml"),
        Some(&record_730),
        "team 730's record, carried unchanged"
    );
    assert_eq!(
        written.get("unlimited-tool-works/shared_ids/714.toml"),
        Some(&record(&[(644, "adidas"), (645, "Birk")])),
        "team 714's planned record"
    );
    assert!(
        !written.contains_key("unlimited-tool-works/shared_ids/731.toml"),
        "a lower CPK's record is not carried"
    );
}

// TC-CLI-05
#[test]
fn multi_cpk_mode_needs_a_valid_bins_cpk_name() {
    let sandbox = sandbox_with("multicpk_refused", &EXPORTS[..1]);

    let settings = multicpk_settings(&sandbox, "bins_cpk_name = \"con\"\n");
    let run = compile(&sandbox, &settings);
    run.assert_refused(2, &["bins_cpk_name = \"con\""]);

    assert!(!sandbox.root.join("output").exists(), "nothing is written");
}

/// Every CPK a multi-CPK run writes at the default settings, in promotion order: the bins CPK,
/// then the teams slots.
fn run_cpks() -> Vec<String> {
    bins_and_teams().into_iter().map(str::to_owned).collect()
}

/// A sandbox holding /a/ and /co/, `name`, whose game folder is `install`ed.
fn deploying_sandbox(name: &str, install: impl Fn(&Sandbox)) -> Sandbox {
    let sandbox = sandbox_with(name, &[EXPORTS[0], EXPORTS[2]]);
    install(&sandbox);
    sandbox
}

/// A deploying `compile` in `sandbox` with `multicpk_mode` on.
fn compile_deploying(sandbox: &Sandbox) -> Run {
    sandbox.run(&multicpk_settings(sandbox, ""), &["compile"])
}

/// The names of the files and folders in the sandbox's `download/` that a deployment makes
/// and must not leave: `.partial` and `.old`.
fn leftovers(sandbox: &Sandbox) -> Vec<String> {
    fs::read_dir(sandbox.root.join("PES/download"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".partial") || name.ends_with(".old"))
        .collect()
}

/// Asserts the bins CPK at `bins` holds the three bins, and the teams part at `part` the
/// kits of /a/ and /co/.
fn assert_run_s_cpks(bins: &Path, part: &Path) {
    let mut expected_bins = vec![
        TEAM_COLOR.to_owned(),
        UNI_COLOR.to_owned(),
        UNIFORM_PARAMETER.to_owned(),
    ];
    expected_bins.sort();
    assert_eq!(
        cpk_entries(bins).into_keys().collect::<Vec<_>>(),
        expected_bins
    );
    let part = cpk_entries(part);
    for team in ["u0702g1", "u0714g1"] {
        assert!(part.contains_key(&kit_texture(team)), "{team}");
    }
}

/// Asserts every CPK of the run is in the sandbox's output folder, the refs CPK holding the
/// referee of slot 01 last among them when the run held a refs export (`refs`), and nothing
/// else but the `aesthetics_patch.toml` and a `teamnotes.txt` when the run wrote one.
fn assert_every_cpk_promoted(sandbox: &Sandbox, refs: bool) {
    let mut files = output_files(sandbox);
    files.remove("teamnotes.txt");
    files.remove("aesthetics_patch.toml");
    let mut expected: BTreeSet<String> = run_cpks().into_iter().collect();
    if refs {
        expected.insert(REFS_CPK.to_owned());
    }
    assert_eq!(files, expected);
    let output = sandbox.root.join("output");
    assert_run_s_cpks(
        &output.join("4cc_08_bins.cpk"),
        &output.join("4cc_41_teams.cpk"),
    );
    if refs {
        let referee = "Asset/model/character/face/real/referee001/#Win/face.fpk";
        assert!(cpk_entries(&output.join(REFS_CPK)).contains_key(referee));
        let part = cpk_entries(&output.join("4cc_41_teams.cpk"));
        assert!(!part.contains_key(referee), "the referees are no team");
    }
}

// TC-DEP-01
#[test]
fn a_deploying_multi_cpk_compile_installs_every_cpk_and_leaves_nothing_in_the_output_folder() {
    let sandbox = deploying_sandbox("multicpk_deploys", install_pes);

    let run = compile_deploying(&sandbox);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let download = sandbox.root.join("PES/download");
    assert_run_s_cpks(
        &download.join("4cc_08_bins.cpk"),
        &download.join("4cc_41_teams.cpk"),
    );
    for slot in &TEAMS_SLOTS[1..] {
        assert!(
            fs::read(download.join(slot)).unwrap() == placeholder(),
            "{slot} is the placeholder"
        );
    }
    assert_eq!(leftovers(&sandbox), Vec::<String>::new());
    let cpks_in_output: Vec<String> = output_files(&sandbox)
        .into_iter()
        .filter(|name| name.ends_with(".cpk"))
        .collect();
    assert_eq!(cpks_in_output, Vec::<String>::new());
    assert!(!sandbox.root.join("output/.staging").exists());
}

// TC-DEP-08
#[test]
fn a_list_without_the_teams_slots_is_one_dpfilelist_outdated_and_stops_the_run() {
    let sandbox = deploying_sandbox("multicpk_outdated", |sandbox| {
        sandbox.write("PES/PES2021.exe", b"the game");
        sandbox.write("PES/download/DpFileList.bin", &pes17_list());
    });
    let download = snapshot(&sandbox.root.join("PES/download"));

    let run = compile_deploying(&sandbox);

    // The PES 2017 list has the bins CPK, and none of the teams slots: the one Fatal line,
    // and nothing else — the run ends at the preflight, before any export is read.
    let expected = format!(
        "Fatal dpfilelist_outdated [AbortRun] (cpk={}, path={}, command={} \
         compiler upgrade-dpfl)",
        TEAMS_SLOTS.join(", "),
        sandbox.display("PES/download/DpFileList.bin"),
        studio_core::EXE_NAME
    );
    assert_eq!(run.messages(), [expected]);
    assert_eq!(run.exit_code(), 3);
    assert!(
        output_files(&sandbox).is_empty(),
        "no CPK, no patch: nothing is written"
    );
    assert!(!sandbox.root.join("output/.staging").exists());
    assert_eq!(snapshot(&sandbox.root.join("PES/download")), download);
}

#[cfg(windows)]
// TC-DEP-11
#[test]
fn a_locked_teams_part_is_old_cpk_locked_and_no_cpk_of_the_run_is_installed() {
    // Windows only: Linux renames over a file another process holds open.
    use std::os::windows::fs::OpenOptionsExt;
    /// `FILE_SHARE_READ` alone, as PES holds its CPKs: read, not deleted or replaced.
    const FILE_SHARE_READ: u32 = 1;

    let sandbox = deploying_sandbox("multicpk_locked", install_pes);
    crate::referees::write_ref_a(&sandbox, &["01"]);
    let download = snapshot(&sandbox.root.join("PES/download"));
    let locked = sandbox.root.join("PES/download/4cc_42_teams.cpk");
    let held_open = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&locked)
        .unwrap();

    let run = compile_deploying(&sandbox);

    drop(held_open);
    let lines = run.messages();
    // The error ends with the platform's own text, so only its shape is fixed.
    let prefix = format!(
        "Error old_cpk_locked [Keep] (path={}, error=",
        sandbox.display("PES/download/4cc_42_teams.cpk")
    );
    let suffix = format!(", output={})", sandbox.display("output"));
    let locked_lines: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("old_cpk_locked"))
        .collect();
    assert_eq!(locked_lines.len(), 1, "{lines:#?}");
    assert!(
        locked_lines[0].starts_with(&prefix) && locked_lines[0].ends_with(&suffix),
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 1);
    assert_every_cpk_promoted(&sandbox, true);
    assert_eq!(snapshot(&sandbox.root.join("PES/download")), download);
    assert_eq!(leftovers(&sandbox), Vec::<String>::new());
}

// TC-DEP-11
#[test]
fn a_failing_copy_of_one_cpk_is_deploy_target_unwritable_and_installs_none() {
    let sandbox = deploying_sandbox("multicpk_copy_failed", install_pes);
    // A folder where the copy of the fourth CPK would go: the copy alone fails, the probe made
    // before any export is read passes, since `4cc_43_teams.cpk` itself is writable.
    let blocking = sandbox.root.join("PES/download/4cc_43_teams.cpk.partial");
    fs::create_dir_all(&blocking).unwrap();
    let download = snapshot(&sandbox.root.join("PES/download"));

    let run = compile_deploying(&sandbox);

    let lines = run.messages();
    let prefix = format!(
        "Error deploy_target_unwritable [Keep] (path={}, error=",
        sandbox.display("PES/download")
    );
    let suffix = format!(", output={})", sandbox.display("output"));
    let unwritable: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("deploy_target_unwritable"))
        .collect();
    assert_eq!(unwritable.len(), 1, "{lines:#?}");
    assert!(
        unwritable[0].starts_with(&prefix) && unwritable[0].ends_with(&suffix),
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 1);
    assert_every_cpk_promoted(&sandbox, false);
    assert_eq!(snapshot(&sandbox.root.join("PES/download")), download);
    assert_eq!(leftovers(&sandbox), ["4cc_43_teams.cpk.partial"]);
    assert!(blocking.is_dir(), "the folder that was there stays");
}

/// Puts an old CPK at the path of every CPK the run promotes to `output/`, but a folder at
/// `4cc_42_teams.cpk`'s, which fails the promotion after the bins CPK and `4cc_41_teams.cpk`.
fn block_a_later_promotion(sandbox: &Sandbox) {
    for name in run_cpks() {
        if name == "4cc_42_teams.cpk" {
            sandbox.write(&format!("output/{name}/kept.txt"), b"kept");
        } else {
            sandbox.write(&format!("output/{name}"), format!("old {name}").as_bytes());
        }
    }
}

/// Asserts `run`, which met the folder of `block_a_later_promotion`, ended on
/// `output_commit_failed` naming it with exit code 3, and left in `output/` every old CPK, the
/// folder and the files `others`, nothing else.
fn assert_promotion_blocked(sandbox: &Sandbox, run: &Run, others: &[&str]) {
    let output = sandbox.root.join("output");
    let lines = run.messages();
    let last = lines.last().unwrap();
    // The error ends with the platform's own text, so only its shape is fixed.
    let prefix = format!(
        "Fatal output_commit_failed [AbortRun] (path={}, error=cannot replace {} with the new CPK: ",
        sandbox.display("output"),
        sandbox.display("output/4cc_42_teams.cpk")
    );
    assert!(
        last.starts_with(&prefix) && last.ends_with(')'),
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 3);
    for name in run_cpks() {
        if name == "4cc_42_teams.cpk" {
            continue;
        }
        assert_eq!(
            fs::read(output.join(&name)).unwrap(),
            format!("old {name}").into_bytes(),
            "{name} keeps its old bytes"
        );
    }
    assert!(output.join("4cc_42_teams.cpk/kept.txt").is_file());
    let mut expected: BTreeSet<String> = run_cpks().into_iter().collect();
    expected.extend(others.iter().map(|name| (*name).to_owned()));
    assert_eq!(
        output_files(sandbox),
        expected,
        "no .old and no .staging beside them"
    );
}

// TC-OUT-05
#[test]
fn a_folder_where_a_later_cpk_goes_fails_the_run_and_every_cpk_keeps_its_old_bytes() {
    let sandbox = sandbox_with("multicpk_promotion_blocked", &EXPORTS[..1]);
    block_a_later_promotion(&sandbox);

    let run = compile(&sandbox, &multicpk_settings(&sandbox, ""));

    assert_promotion_blocked(&sandbox, &run, &[]);
}

// TC-SAV-24
#[test]
fn a_savefile_failure_whose_promotion_fails_keeps_every_old_cpk_in_both_folders() {
    let sandbox = deploying_sandbox("multicpk_savefile_promotion_blocked", install_pes);
    let save = install_save(&sandbox, PesVersion::Pes21);
    // The save goes to `<save>.bak` before it is replaced: a folder of that name stops both.
    fs::create_dir_all(sandbox.root.join("save/EDIT00000000.bak")).unwrap();
    // The one CPK `install_pes` leaves out: a listed CPK missing would skip the savefile step.
    sandbox.write("PES/download/4cc_99_test.cpk", &placeholder());
    let download = snapshot(&sandbox.root.join("PES/download"));
    block_a_later_promotion(&sandbox);

    let run = compile_deploying(&sandbox);

    let lines = run.messages();
    let prefix = format!(
        "Fatal savefile_write_failed [AbortRun] (path={}, error=",
        save.display()
    );
    assert!(
        lines[lines.len() - 2].starts_with(&prefix),
        "{prefix}: {lines:#?}"
    );
    assert_promotion_blocked(&sandbox, &run, &["aesthetics_patch.toml"]);
    assert_eq!(run.complete().files_written, 0);
    assert_eq!(snapshot(&sandbox.root.join("PES/download")), download);
}

// TC-OUT-07
#[test]
fn test_mode_writes_its_loose_files_as_without_multi_cpk_mode() {
    let mut trees = Vec::new();
    for (name, multicpk) in [
        ("multicpk_test_mode_on", true),
        ("multicpk_test_mode_off", false),
    ] {
        let sandbox = Sandbox::new(name);
        let tracer = tracer_copy(&sandbox);
        let settings = format!(
            "{}[compiler]\nmulticpk_mode = {multicpk}\n",
            pes21_settings(&sandbox)
        );
        let run = sandbox.run(
            &settings,
            &["compile", "--mode", "test", "--export", &tracer],
        );
        assert_eq!(run.exit_code(), 0, "{name}");
        assert_eq!(
            output_files(&sandbox),
            BTreeSet::from(["test_output".to_owned(), "aesthetics_patch.toml".to_owned()]),
            "{name}"
        );
        trees.push(snapshot(&sandbox.root.join("output/test_output")));
    }
    assert!(trees[0] == trees[1], "the same loose files");
}
