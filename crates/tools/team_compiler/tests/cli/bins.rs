//! `compile`'s working bins taken from the installed CPKs: the walk of the PES folder's
//! `download/DpFileList.bin` (`spec/team_compiler/pipeline.md` "Bins accumulation").

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use kit_config::{KitConfig, KitSlot, TexturePresence, texture_names};
use pes_savefile::interchange::aesthetics_patch::PatchTeam;
use pes_savefile::settings_toml::{IngameFaceSettings, PlayerSettings, SettingKey};
use pes_version::PesVersion;
use uniparam::UniformParameter;

use crate::collars::pre_fox_model;
use crate::common::Sandbox;
use crate::compile::{cpk_entries, pes_settings, pes21_settings, tracer_kit, tracer_player_file};
use crate::compile_exports::{
    TEAM_COLOR, UNI_COLOR, UNIFORM_PARAMETER, bundled_team_color, bundled_uni_color,
    bundled_uniform_parameter, config_path, record_of, uni_record, with_uni_record,
};
use crate::models::conflicting_boots;
use crate::patch::read_patch;
use crate::prefox_faces::write_slot_05_face;
use crate::{BUNDLED_BINS, clean_model, deploy_skipped, no_deploy_lines, patch_written};

/// Team `/co/`, whose `UniColor.bin` record the tests set.
const CO: usize = 714;

/// An installed `UniColor.bin` entry for team 714's kit 0 (p1).
const A: [u8; 8] = [0x00, 0x03, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66];

/// Another installed entry for team 714's kit 0, in a CPK loaded above `A`'s.
const B: [u8; 8] = [0x00, 0x03, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff];

/// The entry `p2_export`'s kit compiles to: kit 1, icon 3, the two colors of its `colors.txt`.
const P2: [u8; 8] = [0x01, 0x03, 0x0a, 0x1b, 0x2c, 0xd4, 0xe5, 0xf6];

/// `p2_export`'s export folder, which a test completes once it wrote its own files into it.
pub(crate) const KITS: &str = "exports/co Midcup Kits";

/// The export every test compiles: a Midcup `/co/` export with only `p2/`, its kit texture and
/// a `colors.txt` giving two colors, and no root `colors.txt`.
pub(crate) fn p2_export(sandbox: &Sandbox) {
    sandbox.write("exports/co Midcup Kits/Kits/p2/kit.dds", &tracer_kit());
    sandbox.write(
        "exports/co Midcup Kits/Kits/p2/colors.txt",
        b"#0a1b2c\n#d4e5f6\n",
    );
}

/// What `p2_export` reports, after the walk's findings: no `kit_config_generated`, p2's
/// `Midcup` kit keeping the installed config where it holds no `config.toml` of its own.
const P2_FINDINGS: [&str; 2] = [
    "co Midcup Kits: Info export_identified [Keep] (team=/co/, id=714)",
    "co Midcup Kits: Info team_colors_missing [Keep] ()",
];

/// `check` with `settings` reports the export identified, then each of `warnings` on it.
fn assert_check_warns(sandbox: &Sandbox, settings: &str, warnings: &[&str]) {
    let run = sandbox.run(settings, &["check"]);
    let mut expected = vec![P2_FINDINGS[0].to_owned()];
    expected.extend(
        warnings
            .iter()
            .map(|warning| format!("co Midcup Kits: Warning {warning}")),
    );
    assert_eq!(run.messages(), expected, "check");
}

/// Writes `PES/download/DpFileList.bin` listing `4cc_08_bins.cpk`, `4cc_61_midcup.cpk` and
/// `4cc_99_test.cpk`, in that load order (the `walk.bin` fixture).
fn install_list(sandbox: &Sandbox) {
    let list = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dpfl/walk.bin"))
        .unwrap();
    sandbox.write("PES/download/DpFileList.bin", &list);
}

/// Writes `PES/download/DpFileList.bin` listing `names`, in that load order.
pub(crate) fn install_names(sandbox: &Sandbox, names: &[&str]) {
    sandbox.write("PES/download/DpFileList.bin", &dpfl_bytes(names));
}

/// A `DpFileList.bin` listing `names`, in that load order: a 16-byte header holding the count,
/// then one 48-byte record per CPK, its name NUL-padded.
pub(crate) fn dpfl_bytes(names: &[&str]) -> Vec<u8> {
    let count = u32::try_from(names.len()).unwrap();
    let mut list = vec![0; 4];
    list.extend(count.to_le_bytes());
    list.extend([0; 8]);
    for name in names {
        let mut record = [0; 48];
        record[..name.len()].copy_from_slice(name.as_bytes());
        list.extend(record);
    }
    list
}

/// Writes `PES/download/<name>` as a CPK holding `entries` (CPK path, bytes).
pub(crate) fn install_cpk(sandbox: &Sandbox, name: &str, entries: &[(&str, &[u8])]) {
    let path = sandbox.root.join("PES/download").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut cpk = cpk::CpkWriter::new(fs::File::create(path).unwrap(), "test").unwrap();
    for (entry, bytes) in entries {
        cpk.add(entry, bytes, None).unwrap();
    }
    cpk.finish().unwrap();
}

/// The bundled `UniColor.bin` with team 714's kit-0 entry (its first) replaced by `kit_0`.
fn uni_color_with_kit_0(kit_0: [u8; 8]) -> Vec<u8> {
    let base = bundled_uni_color();
    let mut record = uni_record(&base, CO).to_vec();
    assert_eq!(record[5], 0x00, "the base's first entry is kit 0");
    record[5..13].copy_from_slice(&kit_0);
    with_uni_record(&base, CO, &record)
}

/// `installed` with team 714's kit-1 entry (its second) set to `P2`: what a compile of
/// `p2_export` builds on it.
fn with_p2(installed: &[u8]) -> Vec<u8> {
    let mut record = uni_record(installed, CO).to_vec();
    assert_eq!(record[13], 0x01, "the record's second entry is kit 1");
    record[13..21].copy_from_slice(&P2);
    with_uni_record(installed, CO, &record)
}

/// The `bin_source` line naming `bin` and `cpk`.
fn source(bin: &str, cpk: &str) -> String {
    format!("Info bin_source [Keep] (bin={bin}, cpk={cpk})")
}

/// TC-BIN-05's install: `4cc_08_bins.cpk` holding the bundled `TeamColor.bin` and a
/// `UniColor.bin` whose team 714 kit 0 is `A`, `4cc_61_midcup.cpk` one where it is `B`.
fn install_two_cpks(sandbox: &Sandbox) {
    install_list(sandbox);
    install_cpk(
        sandbox,
        "4cc_08_bins.cpk",
        &[
            (TEAM_COLOR, &bundled_team_color()),
            (UNI_COLOR, &uni_color_with_kit_0(A)),
        ],
    );
    install_cpk(
        sandbox,
        "4cc_61_midcup.cpk",
        &[(UNI_COLOR, &uni_color_with_kit_0(B))],
    );
}

// TC-BIN-05
#[test]
fn each_bin_comes_from_the_nearest_cpk_listed_below_the_run_s_own() {
    let sandbox = Sandbox::new("bins_walk");
    install_two_cpks(&sandbox);
    p2_export(&sandbox);
    sandbox.complete(KITS);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let mut expected = vec![
        source("TeamColor.bin", "4cc_08_bins.cpk"),
        source("UniColor.bin", "4cc_61_midcup.cpk"),
        source("UniformParameter.bin", "bundled"),
    ];
    expected.extend(P2_FINDINGS.map(str::to_owned));
    expected.push(deploy_skipped(&sandbox));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(
        entries[UNI_COLOR] == with_p2(&uni_color_with_kit_0(B)),
        "UniColor.bin is 4cc_61_midcup's with p2's entry set"
    );
    assert!(entries[TEAM_COLOR] == bundled_team_color());

    // The midcup CPK is the run's own: it and everything above it are skipped.
    let settings = format!(
        "{}[compiler]\ncpk_name = \"4cc_61_midcup\"\n",
        pes21_settings(&sandbox)
    );
    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);

    let mut expected = vec![
        source("TeamColor.bin", "4cc_08_bins.cpk"),
        source("UniColor.bin", "4cc_08_bins.cpk"),
        source("UniformParameter.bin", "bundled"),
    ];
    expected.extend(P2_FINDINGS.map(str::to_owned));
    expected.push(format!(
        "Info deploy_skipped_by_flag [Keep] (path={})",
        sandbox.display("output/4cc_61_midcup.cpk")
    ));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_61_midcup.cpk"));
    assert!(
        entries[UNI_COLOR] == with_p2(&uni_color_with_kit_0(A)),
        "UniColor.bin is 4cc_08_bins' with p2's entry set"
    );
}

/// Writes a complete refs export: `Keeper` in slot 01, holding a face model.
fn write_refs_keeper(sandbox: &Sandbox) {
    sandbox.write("exports/refs Cup/players.txt", b"01 Keeper\n");
    sandbox.write(
        "exports/refs Cup/Players/Keeper/face_high.fmdl",
        &clean_model(),
    );
    sandbox.complete("exports/refs Cup");
}

// TC-BIN-05
#[test]
fn the_installed_refs_cpk_is_passed_over_when_the_run_holds_a_refs_export() {
    let sandbox = Sandbox::new("bins_walk_refs");
    install_names(
        &sandbox,
        &["4cc_08_bins.cpk", "4cc_18_referees.cpk", "4cc_99_test.cpk"],
    );
    install_cpk(
        &sandbox,
        "4cc_08_bins.cpk",
        &[(TEAM_COLOR, &bundled_team_color())],
    );
    // The bundled bin with team 702's (/a/'s) first two colors changed, which no other copy has.
    let mut refs_team_color = bundled_team_color();
    let record = (702 - 100) * 16;
    refs_team_color[record + 4..record + 10].copy_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc]);
    install_cpk(
        &sandbox,
        "4cc_18_referees.cpk",
        &[(TEAM_COLOR, &refs_team_color)],
    );
    p2_export(&sandbox);
    sandbox.complete(KITS);
    let bins_sources = |team_color_cpk: &str| {
        vec![
            source("TeamColor.bin", team_color_cpk),
            source("UniColor.bin", "bundled"),
            source("UniformParameter.bin", "bundled"),
        ]
    };
    let team_cpk = sandbox.root.join("output/4cc_99_test.cpk");

    // Without a refs export the installed refs CPK is one more CPK listed below the run's.
    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    assert_eq!(run.messages()[..3], bins_sources("4cc_18_referees.cpk"));
    assert!(cpk_entries(&team_cpk)[TEAM_COLOR] == refs_team_color);

    write_refs_keeper(&sandbox);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    // The run replaces it, so the walk goes on to the bins CPK below it.
    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    assert_eq!(run.messages()[..3], bins_sources("4cc_08_bins.cpk"));
    assert!(cpk_entries(&team_cpk)[TEAM_COLOR] == bundled_team_color());
}

// TC-CLI-10
#[test]
fn the_walk_reads_the_pes_folder_with_its_version_placeholder_expanded() {
    let sandbox = Sandbox::new("bins_placeholder");
    install_list(&sandbox);
    install_cpk(
        &sandbox,
        "4cc_08_bins.cpk",
        &[(UNI_COLOR, &uni_color_with_kit_0(A))],
    );
    fs::rename(sandbox.root.join("PES"), sandbox.root.join("PES2021")).unwrap();
    p2_export(&sandbox);
    sandbox.complete(KITS);
    let settings = format!(
        "[common]\npes_version = 21\npes_folder_path = '{}'\n",
        sandbox.root.join("PES20**").display()
    );

    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    assert_eq!(
        run.messages()[..3],
        [
            source("TeamColor.bin", "bundled"),
            source("UniColor.bin", "4cc_08_bins.cpk"),
            source("UniformParameter.bin", "bundled"),
        ]
    );
}

// TC-BIN-08
#[test]
fn a_wesys_wrapped_installed_bin_is_read_unwrapped_and_written_plain() {
    let sandbox = Sandbox::new("bins_wrapped");
    install_list(&sandbox);
    let wrapped = wezlib::compress(&uni_color_with_kit_0(A));
    install_cpk(&sandbox, "4cc_08_bins.cpk", &[(UNI_COLOR, &wrapped)]);
    p2_export(&sandbox);
    sandbox.complete(KITS);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    assert_eq!(
        run.messages()[..3],
        [
            source("TeamColor.bin", "bundled"),
            source("UniColor.bin", "4cc_08_bins.cpk"),
            source("UniformParameter.bin", "bundled"),
        ]
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(!wezlib::is_wrapped(&entries[UNI_COLOR]), "written plain");
    assert_eq!(uni_record(&entries[UNI_COLOR], CO)[5..13], A);
    assert!(entries[UNI_COLOR] == with_p2(&uni_color_with_kit_0(A)));
}

// TC-BIN-09
#[test]
fn with_no_dpfilelist_the_bins_are_bundled_and_the_list_s_absence_reported() {
    let alone = Sandbox::new("bins_no_pes");
    p2_export(&alone);
    alone.complete(KITS);
    let run = alone.run(&pes21_settings(&alone), &["compile", "--no-deploy"]);
    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let bundled = cpk_entries(&alone.root.join("output/4cc_99_test.cpk"));

    let sandbox = Sandbox::new("bins_no_list");
    fs::create_dir_all(sandbox.root.join("PES/download")).unwrap();
    // The run's exe, so the deploying run's only finding about the install is the list's.
    sandbox.write("PES/PES2021.exe", b"the game");
    p2_export(&sandbox);
    sandbox.complete(KITS);
    let list = sandbox.display("PES/download/DpFileList.bin");
    let bundled_sources = [
        source("TeamColor.bin", "bundled"),
        source("UniColor.bin", "bundled"),
        source("UniformParameter.bin", "bundled"),
    ];

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let mut expected = vec![format!("Error dpfilelist_missing [Keep] (path={list})")];
    expected.extend(bundled_sources.clone());
    expected.extend(P2_FINDINGS.map(str::to_owned));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 1);
    let cpk = sandbox.root.join("output/4cc_99_test.cpk");
    let entries = cpk_entries(&cpk);
    assert!(entries[UNI_COLOR] == bundled[UNI_COLOR]);
    assert!(entries[TEAM_COLOR] == bundled[TEAM_COLOR]);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let mut expected = vec![format!("Warning dpfilelist_missing [Keep] (path={list})")];
    expected.extend(bundled_sources);
    expected.extend(P2_FINDINGS.map(str::to_owned));
    expected.push(format!(
        "Info deploy_skipped_by_flag [Keep] (path={})",
        sandbox.display("output/4cc_99_test.cpk")
    ));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
}

// TC-OUT-18
#[test]
fn test_and_sideload_modes_without_a_dpfilelist_warn_and_build_on_the_bundled_bins() {
    let sandbox = Sandbox::new("bins_no_list_modes");
    fs::create_dir_all(sandbox.root.join("PES/download")).unwrap();
    sandbox.write("PES/PES2021.exe", b"the game");
    p2_export(&sandbox);
    sandbox.complete(KITS);
    let list = sandbox.display("PES/download/DpFileList.bin");
    // Neither mode deploys a CPK, so the list's absence is a Warning in both, and neither
    // ends with a deployment note.
    let mut expected = vec![format!("Warning dpfilelist_missing [Keep] (path={list})")];
    expected.extend([
        source("TeamColor.bin", "bundled"),
        source("UniColor.bin", "bundled"),
        source("UniformParameter.bin", "bundled"),
    ]);
    expected.extend(P2_FINDINGS.map(str::to_owned));

    for mode in ["test", "sideload"] {
        let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--mode", mode]);

        assert_eq!(run.messages(), expected, "--mode {mode}");
        assert_eq!(run.exit_code(), 0, "--mode {mode}");
    }
}

// TC-BIN-13
#[test]
fn an_installed_team_color_record_whose_header_holds_colors_gets_its_header_back() {
    let sandbox = Sandbox::new("bins_header_repaired");
    install_list(&sandbox);
    let mut installed = bundled_team_color();
    let record = (799 - 100) * 16;
    installed[record..record + 4].copy_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd]);
    install_cpk(&sandbox, "4cc_08_bins.cpk", &[(TEAM_COLOR, &installed)]);
    p2_export(&sandbox);
    sandbox.complete(KITS);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let lines = run.messages();
    assert_eq!(lines[0], source("TeamColor.bin", "4cc_08_bins.cpk"));
    let repaired: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("bin_header_repaired"))
        .collect();
    assert_eq!(
        repaired,
        ["Warning bin_header_repaired [Keep] (bin=TeamColor.bin, teams=799)"]
    );
    let emitted = &cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"))[TEAM_COLOR];
    // Team ID 799 and count 4, little-endian, then the installed record's other bytes.
    assert_eq!(emitted[record..record + 4], [0x1f, 0x03, 0x04, 0x00]);
    assert_eq!(
        emitted[record + 4..record + 16],
        installed[record + 4..record + 16]
    );
    assert_eq!(emitted[..record], installed[..record]);
    assert_eq!(emitted[record + 16..], installed[record + 16..]);
}

// TC-BIN-21
#[test]
fn an_installed_cpk_that_cannot_be_read_stops_the_run_before_any_export_is_read() {
    let sandbox = Sandbox::new("bins_unreadable");
    install_two_cpks(&sandbox);
    sandbox.write("PES/download/4cc_61_midcup.cpk", b"not a cpk");
    p2_export(&sandbox);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    let [line] = lines.as_slice() else {
        panic!("one finding, on no export: {lines:#?}");
    };
    let prefix = format!(
        "Fatal installed_bin_unreadable [AbortRun] (path={}, error=",
        sandbox.display("PES/download/4cc_61_midcup.cpk")
    );
    assert!(line.starts_with(&prefix), "{line}");
    assert_eq!(run.exit_code(), 3);
    assert!(!sandbox.root.join("output/4cc_99_test.cpk").exists());
}

// TC-BIN-21
#[test]
fn an_installed_bin_that_does_not_parse_stops_the_run_before_any_export_is_read() {
    let sandbox = Sandbox::new("bins_unparsable");
    install_two_cpks(&sandbox);
    // One byte short of a whole 85-byte record.
    install_cpk(&sandbox, "4cc_61_midcup.cpk", &[(UNI_COLOR, &[0; 84])]);
    p2_export(&sandbox);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(
        run.messages(),
        [format!(
            "Fatal installed_bin_unreadable [AbortRun] (path={}, error=cannot read {UNI_COLOR}: \
             UniColor.bin is 84 bytes, not a whole number of 85-byte records)",
            sandbox.display("PES/download/4cc_61_midcup.cpk")
        )],
        "one finding, on no export"
    );
    assert_eq!(run.exit_code(), 3);
    assert!(!sandbox.root.join("output/4cc_99_test.cpk").exists());
}

/// Team `team_id`'s kit config of `slot` holding shirt model 144, which lacks the FPC values,
/// with `fpc` the FPC values set, encoded for `version` with the slot's main texture name.
pub(crate) fn shirt_144_config(
    version: PesVersion,
    team_id: u16,
    slot: KitSlot,
    fpc: bool,
) -> Vec<u8> {
    shirt_config(144, version, team_id, slot, fpc)
}

/// Team `team_id`'s kit config of `slot` holding shirt model `model`, with `fpc` the FPC
/// values set, encoded for `version` with the slot's main texture name.
pub(crate) fn shirt_config(
    model: u8,
    version: PesVersion,
    team_id: u16,
    slot: KitSlot,
    fpc: bool,
) -> Vec<u8> {
    let mut config = KitConfig::template();
    config.shirt.model = model;
    assert!(
        !kit_config::matches_fpc(&config),
        "shirt model {model} is no FPC shirt"
    );
    if fpc {
        kit_config::apply_fpc(&mut config);
    }
    let names = texture_names(
        team_id,
        slot,
        TexturePresence {
            kit: true,
            ..TexturePresence::default()
        },
    );
    config.encode_with_names(version, &names).to_vec()
}

/// The bundled `UniColor.bin` with team 714's record holding kits 0, 1 and 2: p1, p2 and p3.
pub(crate) fn uni_color_p1_p2_p3() -> Vec<u8> {
    let record = record_of(
        714,
        3,
        &[
            A,
            [0x01, 0x03, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06],
            [0x02, 0x03, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c],
        ],
    );
    with_uni_record(&bundled_uni_color(), CO, &record)
}

/// A `UniformParameter.bin` holding `configs` (team ID, slot), each `shirt_144_config`.
pub(crate) fn installed_configs(configs: &[(u16, KitSlot)]) -> Vec<u8> {
    let mut bin = UniformParameter::new();
    for (team_id, slot) in configs {
        bin.insert(
            slot.config_name(*team_id),
            shirt_144_config(PesVersion::Pes21, *team_id, *slot, false),
        )
        .unwrap();
    }
    bin.write()
}

/// `4cc_08_bins.cpk` as TC-KIT-34's install has it: the bundled `TeamColor.bin`, the
/// `uni_color_p1_p2_p3` record and team 714's `installed_configs` of p1, p2 and p3, then
/// `extra` entries, written into `sandbox`'s `download/`.
pub(crate) fn install_kit_bins(sandbox: &Sandbox, extra: &[(&str, &[u8])]) {
    let team_color = bundled_team_color();
    let uni_color = uni_color_p1_p2_p3();
    let configs = installed_configs(&[(714, KitSlot::P1), (714, KitSlot::P2), (714, KitSlot::P3)]);
    let mut entries = vec![
        (TEAM_COLOR, team_color.as_slice()),
        (UNI_COLOR, uni_color.as_slice()),
        (UNIFORM_PARAMETER, configs.as_slice()),
    ];
    entries.extend_from_slice(extra);
    install_cpk(sandbox, "4cc_08_bins.cpk", &entries);
}

/// The CPK path of team `team_id`'s loose kit config of `slot`, `config_path`'s for 714.
pub(crate) fn team_config_path(team_id: u16, slot: KitSlot) -> String {
    format!(
        "common/character0/model/character/uniform/team/{team_id}/{}",
        slot.config_name(team_id)
    )
}

/// The emitted `UniformParameter.bin`'s entries whose name starts with `prefix`, by name.
fn configs_of(entries: &BTreeMap<String, Vec<u8>>, prefix: &str) -> Vec<(String, Vec<u8>)> {
    UniformParameter::read(&entries[UNIFORM_PARAMETER])
        .unwrap()
        .entries()
        .filter(|(name, _)| name.starts_with(prefix))
        .map(|(name, bytes)| (name.to_owned(), bytes.to_vec()))
        .collect()
}

// TC-BIN-06
#[test]
fn a_midcup_fpc_on_export_patches_the_installed_configs_of_the_kits_it_does_not_hold() {
    let sandbox = Sandbox::new("bins_fpc_absent_slots");
    install_list(&sandbox);
    let uni_color = uni_color_p1_p2_p3();
    // `UniformParameter::new()` plus p1's config: team 714 has no p3 config.
    let installed = installed_configs(&[(714, KitSlot::P1)]);
    install_cpk(
        &sandbox,
        "4cc_08_bins.cpk",
        &[
            (TEAM_COLOR, &bundled_team_color()),
            (UNI_COLOR, &uni_color),
            (UNIFORM_PARAMETER, &installed),
        ],
    );
    p2_export(&sandbox);
    sandbox.write(
        "exports/co Midcup Kits/Players/05 - A/face_high.fmdl",
        &clean_model(),
    );
    sandbox.write("exports/co Midcup Kits/Players/05 - A/fpc_on", b"");
    sandbox.complete(KITS);

    assert_check_warns(
        &sandbox,
        &pes21_settings(&sandbox),
        &["kit_config_fpc_unpatched [Keep] (slot=p3)"],
    );
    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let mut expected = vec![
        source("TeamColor.bin", "4cc_08_bins.cpk"),
        source("UniColor.bin", "4cc_08_bins.cpk"),
        source("UniformParameter.bin", "4cc_08_bins.cpk"),
    ];
    expected.extend(P2_FINDINGS.map(str::to_owned));
    // p1 patched in place, p2 generated (the install holds no p2 config), p3 unpatched.
    expected.extend([
        "co Midcup Kits: Info kit_config_fpc_adjusted [Keep] (slot=p1)".to_owned(),
        "co Midcup Kits: Info kit_config_generated [Keep] at Kits/p2 ()".to_owned(),
        "co Midcup Kits: Warning kit_config_fpc_unpatched [Keep] (slot=p3)".to_owned(),
    ]);
    expected.push(deploy_skipped(&sandbox));
    expected.push(patch_written(&sandbox, "714"));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let configs = configs_of(&entries, "714_");
    let names: Vec<&str> = configs.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["714_DEF_1st_realUni.bin", "714_DEF_2nd_realUni.bin"],
        "no 714_DEF_3rd"
    );
    assert!(
        configs[0].1 == shirt_144_config(PesVersion::Pes21, 714, KitSlot::P1, true),
        "p1 is the installed config with the FPC values"
    );
    // p2 emits no config of its own and the install holds none: the template stands in.
    let names = texture_names(
        714,
        KitSlot::P2,
        TexturePresence {
            kit: true,
            ..TexturePresence::default()
        },
    );
    let generated = KitConfig::template().encode_with_names(PesVersion::Pes21, &names);
    assert!(configs[1].1 == generated, "p2 is the generated config");
    assert_eq!(entries[&config_path("2nd")], generated);
}

// TC-BIN-05
#[test]
fn check_warns_on_the_installed_kit_configs_a_normal_compile_would_edit() {
    let sandbox = Sandbox::new("bins_check_layouts");
    install_names(
        &sandbox,
        &[
            "4cc_05_base.cpk",
            "4cc_08_bins.cpk",
            "4cc_18_referees.cpk",
            "4cc_99_test.cpk",
        ],
    );
    // Of team 714's p1 and p3, each CPK holds the config of one.
    let p3 = installed_configs(&[(714, KitSlot::P3)]);
    install_cpk(
        &sandbox,
        "4cc_05_base.cpk",
        &[(UNI_COLOR, &uni_color_p1_p2_p3()), (UNIFORM_PARAMETER, &p3)],
    );
    let p1 = installed_configs(&[(714, KitSlot::P1)]);
    install_cpk(&sandbox, "4cc_18_referees.cpk", &[(UNIFORM_PARAMETER, &p1)]);
    p2_export(&sandbox);
    sandbox.write(
        "exports/co Midcup Kits/Players/05 - A/face_high.fmdl",
        &clean_model(),
    );
    sandbox.write("exports/co Midcup Kits/Players/05 - A/fpc_on", b"");
    sandbox.complete(KITS);
    let settings = pes21_settings(&sandbox);
    let assert_warns_on = |settings: &str, slot: &str, why: &str| {
        let run = sandbox.run(settings, &["check"]);
        let mut messages = run.messages();
        assert_eq!(run.exit_code(), 0, "{why}: {messages:#?}");
        messages.retain(|message| message.contains("kit_config_fpc_unpatched"));
        let warning =
            format!("co Midcup Kits: Warning kit_config_fpc_unpatched [Keep] (slot={slot})");
        assert_eq!(messages, [warning], "{why}");
    };

    assert_warns_on(&settings, "p3", "the nearest CPK below the single one");
    let multicpk = format!("{settings}[compiler]\nmulticpk_mode = true\n");
    assert_warns_on(&multicpk, "p1", "the nearest below the bins CPK");

    write_refs_keeper(&sandbox);
    assert_warns_on(&settings, "p1", "the refs CPK passed over");
}

// TC-BIN-23
#[test]
fn a_midcup_export_s_collar_reports_the_kit_it_does_not_hold_that_has_no_config_to_wear_it() {
    let sandbox = Sandbox::new("bins_collar_absent_slots");
    install_list(&sandbox);
    // Team 714 has p1's config and no p3 config.
    install_cpk(
        &sandbox,
        "4cc_08_bins.cpk",
        &[
            (TEAM_COLOR, &bundled_team_color()),
            (UNI_COLOR, &uni_color_p1_p2_p3()),
            (UNIFORM_PARAMETER, &installed_configs(&[(714, KitSlot::P1)])),
        ],
    );
    p2_export(&sandbox);
    sandbox.write(
        "exports/co Midcup Kits/Collars/collar_12.fmdl",
        &clean_model(),
    );
    sandbox.complete(KITS);

    assert_check_warns(
        &sandbox,
        &pes21_settings(&sandbox),
        &["kit_config_collar_unpatched [Keep] (slot=p3)"],
    );
    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let mut expected = vec![
        source("TeamColor.bin", "4cc_08_bins.cpk"),
        source("UniColor.bin", "4cc_08_bins.cpk"),
        source("UniformParameter.bin", "4cc_08_bins.cpk"),
    ];
    expected.extend(P2_FINDINGS.map(str::to_owned));
    // p1 wears the collar with no finding; p2's template wears it (the install holds
    // no p2 config); p3 has none to wear it.
    expected.extend([
        "co Midcup Kits: Info kit_config_generated [Keep] at Kits/p2 ()".to_owned(),
        "co Midcup Kits: Warning kit_config_collar_unpatched [Keep] (slot=p3)".to_owned(),
    ]);
    expected.push(deploy_skipped(&sandbox));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let configs = configs_of(&entries, "714_");
    let names: Vec<&str> = configs.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["714_DEF_1st_realUni.bin", "714_DEF_2nd_realUni.bin"],
        "no 714_DEF_3rd"
    );
    for (name, config) in &configs {
        let config = KitConfig::decode(config, PesVersion::Pes21).unwrap();
        assert_eq!(
            (config.shirt.collar, config.shirt.winter_collar),
            (12, 12),
            "{name}"
        );
    }
}

// A `Midcup` kit without `config.toml` over a slot with no installed config gets the
// template, reported `kit_config_generated`, as a `Full` export's would.
// TC-KIT-34
#[test]
fn a_midcup_kit_without_config_or_an_installed_one_gets_the_template() {
    let sandbox = Sandbox::new("bins_midcup_generated");
    install_list(&sandbox);
    install_kit_bins(&sandbox, &[]);
    // p4: a `kit.dds` alone; the install holds no p4 config.
    sandbox.write("exports/co Midcup Kits/Kits/p4/kit.dds", &tracer_kit());
    sandbox.complete(KITS);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let mut expected = vec![
        source("TeamColor.bin", "4cc_08_bins.cpk"),
        source("UniColor.bin", "4cc_08_bins.cpk"),
        source("UniformParameter.bin", "4cc_08_bins.cpk"),
        "co Midcup Kits: Info export_identified [Keep] (team=/co/, id=714)".to_owned(),
        "co Midcup Kits: Info team_colors_missing [Keep] ()".to_owned(),
        "co Midcup Kits: Info kit_config_generated [Keep] at Kits/p4 ()".to_owned(),
    ];
    expected.push(deploy_skipped(&sandbox));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let names = texture_names(
        714,
        KitSlot::P4,
        TexturePresence {
            kit: true,
            ..TexturePresence::default()
        },
    );
    let generated = KitConfig::template().encode_with_names(PesVersion::Pes21, &names);
    assert_eq!(
        entries[&config_path("4th")],
        generated,
        "the loose config is the template"
    );
    let bin = uniparam::UniformParameter::read(&entries[UNIFORM_PARAMETER]).unwrap();
    assert_eq!(
        bin.get("714_DEF_4th_realUni.bin"),
        Some(generated.as_slice()),
        "p4's entry is the template"
    );
}

/// TC-BIN-18's install: `4cc_08_bins.cpk` holding the bundled `TeamColor.bin`,
/// `uni_color_p1_p2_p3` and team 714's loose p1 config, shirt model 144 encoded for PES 17;
/// team 714 has no p3 config.
pub(crate) fn install_pre_fox_p1(sandbox: &Sandbox) {
    install_pre_fox(
        sandbox,
        &shirt_144_config(PesVersion::Pes17, 714, KitSlot::P1, false),
    );
}

/// `install_pre_fox_p1` with `p1` as team 714's loose p1 config.
fn install_pre_fox(sandbox: &Sandbox, p1: &[u8]) {
    install_list(sandbox);
    install_cpk(
        sandbox,
        "4cc_08_bins.cpk",
        &[
            (TEAM_COLOR, &bundled_team_color()),
            (UNI_COLOR, &uni_color_p1_p2_p3()),
            (&config_path("1st"), p1),
        ],
    );
}

/// Writes player slot 05 into the export `export`, a pre-Fox face with the marker `fpc_on`.
pub(crate) fn write_fpc_player(sandbox: &Sandbox, export: &str) {
    write_slot_05_face(sandbox, export);
    sandbox.write(&format!("exports/{export}/Players/05 - A/fpc_on"), b"");
}

/// The lines of a PES 17 `compile --no-deploy` of `p2_export` over `install_pre_fox_p1`:
/// both color bins from the installed CPK, the export's findings, then `fpc_findings`.
fn pre_fox_lines(sandbox: &Sandbox, fpc_findings: &[&str]) -> Vec<String> {
    let mut lines = vec![
        source("TeamColor.bin", "4cc_08_bins.cpk"),
        source("UniColor.bin", "4cc_08_bins.cpk"),
    ];
    lines.extend(P2_FINDINGS.map(str::to_owned));
    lines.extend(fpc_findings.iter().map(|line| (*line).to_owned()));
    lines.push(deploy_skipped(sandbox));
    lines
}

// TC-BIN-18
#[test]
fn a_midcup_fpc_on_pes_17_export_re_emits_the_loose_configs_of_the_kits_it_does_not_hold() {
    let sandbox = Sandbox::new("bins_fpc_loose_configs");
    install_pre_fox_p1(&sandbox);
    p2_export(&sandbox);
    write_fpc_player(&sandbox, "co Midcup Kits");
    sandbox.complete_for(KITS, PesVersion::Pes17, &[]);

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    // p1 patched in place, p2 generated (the install holds no p2 config), p3 unpatched.
    let mut expected = pre_fox_lines(
        &sandbox,
        &[
            "co Midcup Kits: Info kit_config_fpc_adjusted [Keep] (slot=p1)",
            "co Midcup Kits: Info kit_config_generated [Keep] at Kits/p2 ()",
            "co Midcup Kits: Warning kit_config_fpc_unpatched [Keep] (slot=p3)",
        ],
    );
    expected.push(patch_written(&sandbox, "714"));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(
        entries.get(&config_path("1st"))
            == Some(&shirt_144_config(PesVersion::Pes17, 714, KitSlot::P1, true)),
        "p1 is the installed config with the FPC values"
    );
    // The install holds no p2 config: the template stands in.
    let p2 = KitConfig::decode(&entries[&config_path("2nd")], PesVersion::Pes17).unwrap();
    assert!(kit_config::matches_fpc(&p2));
    assert!(!entries.contains_key(&config_path("3rd")));
    let bins: Vec<&String> = entries
        .keys()
        .filter(|path| path.ends_with("UniformParameter.bin"))
        .collect();
    assert_eq!(bins, Vec::<&String>::new());
}

// TC-BIN-24
#[test]
fn an_installed_loose_config_re_encoded_for_the_fpc_values_keeps_name_y_as_read() {
    let sandbox = Sandbox::new("bins_fpc_loose_name_y");
    let mut config = KitConfig::decode(
        &shirt_144_config(PesVersion::Pes17, 714, KitSlot::P1, false),
        PesVersion::Pes17,
    )
    .unwrap();
    config.name.y = 40;
    let installed = config.encode(PesVersion::Pes17).to_vec();
    install_pre_fox(&sandbox, &installed);
    p2_export(&sandbox);
    write_fpc_player(&sandbox, "co Midcup Kits");
    sandbox.complete_for(KITS, PesVersion::Pes17, &[]);

    assert_check_warns(
        &sandbox,
        &pes_settings(&sandbox, 17),
        &["kit_config_fpc_unpatched [Keep] (slot=p3)"],
    );
    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    let mut expected = pre_fox_lines(
        &sandbox,
        &[
            "co Midcup Kits: Info kit_config_fpc_adjusted [Keep] (slot=p1)",
            "co Midcup Kits: Info kit_config_generated [Keep] at Kits/p2 ()",
            "co Midcup Kits: Warning kit_config_fpc_unpatched [Keep] (slot=p3)",
        ],
    );
    expected.push(patch_written(&sandbox, "714"));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let p1 = KitConfig::decode(&entries[&config_path("1st")], PesVersion::Pes17).unwrap();
    assert!(kit_config::matches_fpc(&p1), "p1 carries the FPC values");
    assert_eq!(p1.name.y, 40, "Name Y is re-emitted as read");
}

// TC-BIN-23
#[test]
fn a_midcup_pes_17_export_s_collar_reaches_the_loose_configs_of_the_kits_it_does_not_hold() {
    let sandbox = Sandbox::new("bins_collar_loose_configs");
    install_pre_fox_p1(&sandbox);
    p2_export(&sandbox);
    sandbox.write(
        "exports/co Midcup Kits/Collars/collar_12.model",
        &pre_fox_model(),
    );
    sandbox.complete_for(KITS, PesVersion::Pes17, &[]);

    assert_check_warns(
        &sandbox,
        &pes_settings(&sandbox, 17),
        &["kit_config_collar_unpatched [Keep] (slot=p3)"],
    );
    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    // No FPC finding; p2's template wears the collar, p3 has no config to wear it.
    assert_eq!(
        run.messages(),
        pre_fox_lines(
            &sandbox,
            &[
                "co Midcup Kits: Info kit_config_generated [Keep] at Kits/p2 ()",
                "co Midcup Kits: Warning kit_config_collar_unpatched [Keep] (slot=p3)",
            ]
        )
    );
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let installed = shirt_144_config(PesVersion::Pes17, 714, KitSlot::P1, false);
    let mut expected = KitConfig::decode(&installed, PesVersion::Pes17).unwrap();
    expected.shirt.collar = 12;
    expected.shirt.winter_collar = 12;
    assert!(
        entries.get(&config_path("1st")) == Some(&expected.encode(PesVersion::Pes17).to_vec()),
        "p1 is the installed config wearing collar 12"
    );
    assert!(!entries.contains_key(&config_path("3rd")));
}

// TC-BIN-18
#[test]
fn a_full_pes_17_export_re_emits_no_installed_loose_config() {
    let sandbox = Sandbox::new("bins_full_loose_configs");
    install_pre_fox_p1(&sandbox);
    sandbox.write("exports/co Full Kits/Kits/p2/kit.dds", &tracer_kit());
    write_fpc_player(&sandbox, "co Full Kits");
    sandbox.complete_for("exports/co Full Kits", PesVersion::Pes17, &[]);

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines.iter().all(|line| !line.contains("kit_config_fpc_")),
        "no FPC finding for p1 or p3: {lines:#?}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(!entries.contains_key(&config_path("1st")));
    assert!(!entries.contains_key(&config_path("3rd")));
}

// TC-BIN-18
#[test]
fn the_nearest_cpk_s_loose_config_is_the_one_an_absent_slot_s_edit_starts_from() {
    let sandbox = Sandbox::new("bins_nearest_loose_config");
    install_pre_fox_p1(&sandbox);
    // Loaded above `4cc_08_bins.cpk`'s shirt-144 copy: p1 with the FPC values already.
    install_cpk(
        &sandbox,
        "4cc_61_midcup.cpk",
        &[(
            &config_path("1st"),
            &shirt_144_config(PesVersion::Pes17, 714, KitSlot::P1, true),
        )],
    );
    p2_export(&sandbox);
    write_fpc_player(&sandbox, "co Midcup Kits");
    sandbox.complete_for(KITS, PesVersion::Pes17, &[]);

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    // p2's is generated (no installed p2 config in any CPK); p3's is unpatched.
    let mut expected = pre_fox_lines(
        &sandbox,
        &[
            "co Midcup Kits: Info kit_config_generated [Keep] at Kits/p2 ()",
            "co Midcup Kits: Warning kit_config_fpc_unpatched [Keep] (slot=p3)",
        ],
    );
    expected.push(patch_written(&sandbox, "714"));
    assert_eq!(run.messages(), expected, "nothing for p1");
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(
        !entries.contains_key(&config_path("1st")),
        "the installed p1 stands"
    );
}

// TC-BIN-16
#[test]
fn a_full_export_removes_its_team_s_installed_configs_of_kits_it_does_not_hold() {
    let sandbox = Sandbox::new("bins_full_configs");
    install_list(&sandbox);
    let installed = installed_configs(&[
        (714, KitSlot::P1),
        (714, KitSlot::P2),
        (714, KitSlot::P3),
        (702, KitSlot::P1),
    ]);
    install_cpk(
        &sandbox,
        "4cc_08_bins.cpk",
        &[
            (TEAM_COLOR, &bundled_team_color()),
            (UNI_COLOR, &bundled_uni_color()),
            (UNIFORM_PARAMETER, &installed),
        ],
    );
    sandbox.write("exports/co Full Kits/Kits/p1/kit.dds", &tracer_kit());
    sandbox.complete("exports/co Full Kits");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let configs = configs_of(&entries, "714_");
    let names: Vec<&str> = configs.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["714_DEF_1st_realUni.bin", "714_DEF_GK1st_realUni.bin"],
        "p2 and p3 removed, the placeholder g1 added"
    );
    assert!(configs[0].1 == entries[&config_path("1st")]);
    assert!(configs[1].1 == entries[&config_path("GK1st")]);
    assert_eq!(
        configs_of(&entries, "702_"),
        [(
            "702_DEF_1st_realUni.bin".to_owned(),
            shirt_144_config(PesVersion::Pes21, 702, KitSlot::P1, false)
        )],
        "team 702's config is the installed one"
    );
}

// TC-BIN-07
#[test]
fn a_templates_file_replaces_the_bundled_base_and_one_that_cannot_be_read_stops_the_run() {
    let sandbox = Sandbox::new("bins_templates");
    // The bundled base with one color byte of team 701's first kit entry changed, so a CPK
    // built on the template is told from one built on the base.
    let base = bundled_uni_color();
    let mut record = uni_record(&base, 701).to_vec();
    record[7] = record[7].wrapping_add(1);
    let template = with_uni_record(&base, 701, &record);
    sandbox.write("data/templates/UniColor.bin", &template);
    p2_export(&sandbox);
    sandbox.complete(KITS);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let mut expected = vec![format!(
        "Info template_override_active [Keep] (path={})",
        sandbox.display("data/templates/UniColor.bin")
    )];
    expected.extend(BUNDLED_BINS.map(str::to_owned));
    expected.extend(P2_FINDINGS.map(str::to_owned));
    expected.push(deploy_skipped(&sandbox));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0);
    let cpk = sandbox.root.join("output/4cc_99_test.cpk");
    let emitted = &cpk_entries(&cpk)[UNI_COLOR];
    assert!(
        *emitted == with_p2(&template),
        "UniColor.bin is the template with p2's entry set"
    );
    assert_eq!(uni_record(emitted, 701), record, "team 701's changed byte");

    // A folder where a template's file goes cannot be read as one.
    fs::remove_file(&cpk).unwrap();
    fs::create_dir_all(sandbox.root.join("data/templates/TeamColor.bin")).unwrap();

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    let [line] = lines.as_slice() else {
        panic!("one finding, on no export: {lines:#?}");
    };
    let prefix = format!(
        "Fatal template_override_unreadable [AbortRun] (path={}, error=",
        sandbox.display("data/templates/TeamColor.bin")
    );
    assert!(line.starts_with(&prefix), "{line}");
    assert_eq!(run.exit_code(), 3);
    assert!(!cpk.exists());
}

/// Installs `4cc_08_bins.cpk`, listed below the run's CPK, holding the bundled color and kit
/// config bins and `extra`'s files (CPK path, bytes).
pub(crate) fn install_bins(sandbox: &Sandbox, extra: &[(&str, &[u8])]) {
    install_list(sandbox);
    let team_color = bundled_team_color();
    let uni_color = bundled_uni_color();
    let uniform_parameter = bundled_uniform_parameter();
    let mut entries: Vec<(&str, &[u8])> = vec![
        (TEAM_COLOR, &team_color),
        (UNI_COLOR, &uni_color),
        (UNIFORM_PARAMETER, &uniform_parameter),
    ];
    entries.extend_from_slice(extra);
    install_cpk(sandbox, "4cc_08_bins.cpk", &entries);
}

/// The patch's `[[teams]]` the run wrote — none when no player has an entry
/// (no patch file is written at all then).
fn patch_teams(sandbox: &Sandbox) -> Vec<PatchTeam> {
    let path = sandbox.root.join("output/aesthetics_patch.toml");
    if !path.exists() {
        return Vec::new();
    }
    read_patch(sandbox).teams
}

// TC-BIN-50
#[test]
fn a_player_whose_boots_task_fails_gives_him_no_boots_id() {
    let sandbox = Sandbox::new("bins_boots_failed");
    let folder = "exports/co Midcup Boots/Players/05 - A";
    // The boots task fails, and the folder's blank face still commits.
    conflicting_boots(&sandbox, folder);
    sandbox.write(
        &format!("{folder}/shirt.dds"),
        &tracer_player_file("shirt.dds"),
    );

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert!(
        lines.iter().any(|line| line
            == "co Midcup Boots: Error skl_merge_conflict [DropPart] at Players/05 - A (skeleton=differs, parts=boots.fmdl, kit_boots.fmdl, part=boots)"),
        "{lines:#?}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(!entries.contains_key("Asset/model/character/boots/k0625/#Win/boots.fpk"));
    // His entry holds no `boots_id`, so the save keeps his.
    assert_eq!(
        read_patch(&sandbox).teams[0].players[&5].boots_id,
        None,
        "the failed task's ID reaches no patch entry"
    );
}

// TC-BIN-51
#[test]
fn a_player_s_own_gloves_and_a_linked_shared_folder_s_give_their_gloves_ids() {
    let sandbox = Sandbox::new("bins_gloves_rows");
    let export = "exports/co Midcup Gloves";
    for name in ["glove_l.fmdl", "glove_r.fmdl"] {
        sandbox.write(
            &format!("{export}/Players/05 - A/{name}"),
            &tracer_player_file(name),
        );
        sandbox.write(
            &format!("{export}/Gloves/Keeper/{name}"),
            &tracer_player_file(name),
        );
    }
    sandbox.write(&format!("{export}/Players/07 - B/Keeper.gloves"), b"");
    sandbox.write(&format!("{export}/Players/08 - C/Keeper.gloves"), b"");
    // Grip, which slot 09 alone wears, takes his exclusive id.
    sandbox.write(&format!("{export}/Players/09 - D/Grip.gloves"), b"");
    sandbox.write(
        &format!("{export}/Gloves/Grip/glove_l.fmdl"),
        &tracer_player_file("glove_l.fmdl"),
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(entries.contains_key("Asset/model/character/glove/g0625/#Win/glove.fpk"));
    assert!(entries.contains_key("Asset/model/character/glove/g0644/#Win/glove.fpk"));
    assert!(entries.contains_key("Asset/model/character/glove/g0629/#Win/glove.fpk"));
    // The same four gloves IDs in the players' patch entries.
    let patch = read_patch(&sandbox);
    for (slot, id) in [(5u8, 625u16), (7, 644), (8, 644), (9, 629)] {
        assert_eq!(
            patch.teams[0].players[&slot].gloves_id,
            Some(id),
            "slot {slot:02}'s gloves_id"
        );
    }
}

// TC-BIN-52
#[test]
fn a_full_export_zeroes_a_markerless_player_s_boots_id_and_a_midcup_gives_none() {
    for (coverage, patch_ids) in [
        ("Full", [(5u8, Some(625u16)), (6, Some(0)), (7, Some(0))]),
        ("Midcup", [(5u8, Some(625u16)), (6, None), (7, Some(0))]),
    ] {
        let sandbox = Sandbox::new(&format!("bins_boots_rows_{coverage}"));
        let export = format!("exports/co {coverage} Boots");
        sandbox.write(
            &format!("{export}/Players/05 - A/boots.fmdl"),
            &tracer_player_file("boots.fmdl"),
        );
        sandbox.write(
            &format!("{export}/Players/06 - B/face_high.fmdl"),
            &clean_model(),
        );
        sandbox.write(
            &format!("{export}/Players/07 - C/face_high.fmdl"),
            &clean_model(),
        );
        sandbox.write(&format!("{export}/Players/07 - C/fpc_off"), b"");
        sandbox.complete(&export);

        let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

        assert_eq!(run.exit_code(), 0, "{coverage}: {:#?}", run.messages());
        // None for the `Midcup` markerless player, whose save keeps his ID.
        let patch = read_patch(&sandbox);
        for (slot, id) in patch_ids {
            assert_eq!(
                patch.teams[0].players[&slot].boots_id, id,
                "{coverage} slot {slot:02}'s boots_id"
            );
        }
    }
}

// TC-BIN-53
#[test]
fn a_compile_writes_only_the_three_bins_and_the_patch_carries_the_boots_id() {
    let sandbox = Sandbox::new("bins_no_tables");
    sandbox.write(
        "exports/co Full Boots/Players/05 - A/boots.fmdl",
        &tracer_player_file("boots.fmdl"),
    );
    sandbox.complete("exports/co Full Boots");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let mut expected = no_deploy_lines(
        &sandbox,
        [
            "co Full Boots: Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=boots.fmdl, count=1662)",
            "co Full Boots: Info export_identified [Keep] (team=/co/, id=714)",
            "co Full Boots: Warning kit_colors_missing [Keep] at Kits/p1 ()",
            "co Full Boots: Warning kit_colors_missing [Keep] at Kits/g1 ()",
            "co Full Boots: Info team_colors_missing [Keep] ()",
            "co Full Boots: Info kit_config_generated [Keep] at Kits/p1 ()",
            "co Full Boots: Info kit_placeholder [Keep] at Kits/p1 ()",
            "co Full Boots: Info kit_config_generated [Keep] at Kits/g1 ()",
            "co Full Boots: Info kit_placeholder [Keep] at Kits/g1 ()",
        ],
    );
    expected.push(patch_written(&sandbox, "714"));
    assert_eq!(run.messages(), expected);
    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(entries.contains_key("Asset/model/character/boots/k0625/#Win/boots.fpk"));
    // The only bins the CPK holds are the three the compiler builds and the kit
    // configs it generates.
    assert!(
        entries.keys().all(|path| {
            !path.ends_with(".bin")
                || [TEAM_COLOR, UNI_COLOR, UNIFORM_PARAMETER].contains(&path.as_str())
                || path.contains("/uniform/")
        }),
        "{:?}",
        entries.keys()
    );
    // The patch half: 71405's boots_id is his exclusive ID.
    assert_eq!(
        read_patch(&sandbox).teams[0].players[&5].boots_id,
        Some(625)
    );
}

// TC-BIN-54
#[test]
fn the_authored_stock_id_the_marker_defaults_and_the_assigned_id_resolve_in_order() {
    let sandbox = Sandbox::new("bins_id_resolution");
    let export = "exports/co Full Ids";
    // Slot 05: fpc_on and an authored stock boots ID.
    sandbox.write(&format!("{export}/Players/05 - A/fpc_on"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"boots_id = 12\n",
    );
    // Slot 06: fpc_on, nothing else.
    sandbox.write(&format!("{export}/Players/06 - B/fpc_on"), b"");
    sandbox.write(
        &format!("{export}/Players/06 - B/face_high.fmdl"),
        &clean_model(),
    );
    // Slot 07: its own boots and an authored stock boots ID, which loses.
    sandbox.write(
        &format!("{export}/Players/07 - C/boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    sandbox.write(
        &format!("{export}/Players/07 - C/settings.toml"),
        b"boots_id = 12\n",
    );
    sandbox.complete(export);

    // A `settings.toml` finding: `check` and `compile` report it alike. Slot 07's own boots
    // take the assigned ID, so its key conflicts; slot 05's is used (the folder has no boots
    // model), and slot 06 sets none.
    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        let conflicts: Vec<&str> = lines
            .iter()
            .filter(|line| line.contains("settings_model_id_conflict"))
            .map(String::as_str)
            .collect();
        assert_eq!(
            conflicts,
            [
                "co Full Ids: Warning settings_model_id_conflict [Keep] at Players/07 - C \
                 (key=boots_id)"
            ],
            "{args:?}"
        );
    }
    let patch = read_patch(&sandbox);
    for (slot, boots, gloves) in [(5u8, 12u16, 11u16), (6, 55, 11), (7, 627, 0)] {
        let player = &patch.teams[0].players[&slot];
        assert_eq!(player.boots_id, Some(boots), "slot {slot:02}'s boots_id");
        assert_eq!(player.gloves_id, Some(gloves), "slot {slot:02}'s gloves_id");
    }
}

// The hide preset's boots and gloves IDs are the common settings
// `fpc_hide_boots_id` and `fpc_hide_gloves_id` (55 and 11 by default): an
// `fpc_on` player with no models or authored IDs resolves to them, and a
// value outside the stock band (1 to 100) refuses the run before any
// output, the message naming the setting and its range.
// TC-BIN-43
#[test]
fn the_fpc_marker_defaults_are_the_common_settings_hide_ids() {
    let sandbox = Sandbox::new("bins_hide_ids_setting");
    let export = "exports/co Full Hide Ids";
    // Slot 05: fpc_on, no boots or gloves models and no authored IDs.
    sandbox.write(&format!("{export}/Players/05 - A/fpc_on"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/face_high.fmdl"),
        &clean_model(),
    );
    sandbox.complete(export);

    let settings = format!(
        "{}fpc_hide_boots_id = 60\nfpc_hide_gloves_id = 12\n",
        pes21_settings(&sandbox)
    );
    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let patch = read_patch(&sandbox);
    assert_eq!(patch.teams[0].players[&5].boots_id, Some(60));
    assert_eq!(patch.teams[0].players[&5].gloves_id, Some(12));

    // fpc_hide_boots_id = 627 is outside the stock band: the run is
    // refused as an invalid configuration before any output.
    let sandbox = Sandbox::new("bins_hide_ids_refused");
    sandbox.write(&format!("{export}/Players/05 - A/fpc_on"), b"");
    let settings = format!("{}fpc_hide_boots_id = 627\n", pes21_settings(&sandbox));
    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);
    run.assert_refused(2, &["fpc_hide_boots_id", "1 to 100"]);
    assert!(
        !sandbox.root.join("output").exists(),
        "the refusal wrote no output"
    );
}

// TC-BIN-59
#[test]
fn a_linked_shared_folder_s_gloves_id_wins_over_an_authored_gloves_id() {
    let sandbox = Sandbox::new("bins_gloves_link_conflict");
    let export = "exports/co Midcup Gloves Id";
    let folder = format!("{export}/Players/05 - A");
    // A plain link, the folder holding no gloves model: its assigned ID, his own as its one
    // wearer, is his row, and his settings.toml's stock `gloves_id` conflicts.
    sandbox.write(&format!("{folder}/Crocs.gloves"), b"");
    sandbox.write(&format!("{folder}/settings.toml"), b"gloves_id = 3\n");
    sandbox.write(
        &format!("{export}/Gloves/Crocs/glove_l.fmdl"),
        &tracer_player_file("glove_l.fmdl"),
    );
    sandbox.complete(export);

    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().any(|line| line
                == "co Midcup Gloves Id: Warning settings_model_id_conflict [Keep] at \
                    Players/05 - A (key=gloves_id)"),
            "{args:?}: {lines:#?}"
        );
    }
    // The patch: the same exclusive ID in his entry, not the authored 3.
    assert_eq!(
        read_patch(&sandbox).teams[0].players[&5].gloves_id,
        Some(625)
    );
}

// TC-BIN-59
#[test]
fn a_combined_face_folder_s_boots_part_assigns_the_id() {
    let sandbox = Sandbox::new("bins_face_link_boots_part");
    let export = "exports/co Midcup Face Boots";
    let folder = format!("{export}/Players/05 - A");
    // A face link always combines, and a `Faces/` folder may hold any model name: the
    // boots.fmdl Round holds is a part of his boots, which take his exclusive ID, and his
    // authored boots_id conflicts.
    sandbox.write(&format!("{folder}/Round.face"), b"");
    sandbox.write(&format!("{folder}/settings.toml"), b"boots_id = 3\n");
    sandbox.write(
        &format!("{export}/Faces/Round/face_high.fmdl"),
        &clean_model(),
    );
    sandbox.write(
        &format!("{export}/Faces/Round/boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    sandbox.complete(export);

    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().any(|line| line
                == "co Midcup Face Boots: Warning settings_model_id_conflict [Keep] at \
                    Players/05 - A (key=boots_id)"),
            "{args:?}: {lines:#?}"
        );
    }
    // The patch: the same exclusive ID in his entry.
    assert_eq!(
        read_patch(&sandbox).teams[0].players[&5].boots_id,
        Some(625)
    );
}

// TC-BIN-59
#[test]
fn a_plainly_linked_folder_holding_no_model_leaves_the_authored_id_its_row() {
    let sandbox = Sandbox::new("bins_plain_link_no_model");
    let export = "exports/co Midcup Plain";
    let folder = format!("{export}/Players/05 - A");
    // Crocs holds textures alone, no boots model: the link stays plain, the folder takes no
    // ID, and the authored boots_id is his row with no conflict.
    sandbox.write(&format!("{folder}/Crocs.boots"), b"");
    sandbox.write(&format!("{folder}/settings.toml"), b"boots_id = 3\n");
    sandbox.write(
        &format!("{export}/Boots/Crocs/crocs.dds"),
        &tracer_player_file("shirt.dds"),
    );
    sandbox.complete(export);

    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().any(|line| line
                == "co Midcup Plain: Warning shared_folder_no_model [Keep] at Boots/Crocs \
                    (player=Players/05 - A)"),
            "{args:?}: {lines:#?}"
        );
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("settings_model_id_conflict")),
            "{args:?}: {lines:#?}"
        );
    }
    // The patch: the authored stock ID in his entry, Crocs having nothing to assign.
    assert_eq!(read_patch(&sandbox).teams[0].players[&5].boots_id, Some(3));
}

// TC-BIN-59
#[test]
fn a_hand_split_face_part_assigns_the_gloves_id_over_an_authored_one() {
    let sandbox = Sandbox::new("bins_hand_split_gloves_id");
    let export = "exports/co Midcup Hands Id";
    // A full-body model with both hands on (`tests/fixtures/hand_split/README.md`): the
    // hands split off it give him a gloves package, which takes his exclusive ID.
    let body =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hand_split/body.fmdl"))
            .unwrap();
    sandbox.write(&format!("{export}/Players/05 - A/body.fmdl"), &body);
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"gloves_id = 3\n",
    );
    sandbox.complete(export);

    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().any(|line| line
                == "co Midcup Hands Id: Warning settings_model_id_conflict [Keep] at \
                    Players/05 - A (key=gloves_id)"),
            "{args:?}: {lines:#?}"
        );
    }
    // The patch: the same exclusive ID in his entry.
    assert_eq!(
        read_patch(&sandbox).teams[0].players[&5].gloves_id,
        Some(625)
    );
}

// TC-BIN-61
#[test]
fn a_midcup_export_holding_only_settings_files_writes_the_cpk_and_patch() {
    let sandbox = Sandbox::new("bins_settings_only");
    // `ingame_face.toml` keeps the folder's only work to the patch: with no face model
    // it plans no package, so no task commits.
    let face_toml = "[face]\nfacial_hair_type = 3\n";
    sandbox.write(
        "exports/co Midcup Settings/Players/05 - A/ingame_face.toml",
        face_toml.as_bytes(),
    );
    let toml = "boots_id = 12\n";
    sandbox.write(
        "exports/co Midcup Settings/Players/05 - A/settings.toml",
        toml.as_bytes(),
    );

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    // The patch is the run's whole work, and still writes the CPK to publish beside.
    assert!(sandbox.root.join("output/4cc_99_test.cpk").is_file());
    let mut settings = PlayerSettings::parse(toml).unwrap();
    settings.set_ingame_face(IngameFaceSettings::parse(face_toml).unwrap());
    // The patch: the same look in `[appearance]` form, the facial hair
    // type the `ingame_face.toml`'s, and the authored boots ID.
    let patch = read_patch(&sandbox);
    assert_eq!(
        patch.teams[0].players[&5].boots_id,
        Some(12),
        "the authored stock ID"
    );
    assert_eq!(
        patch.teams[0].players[&5].appearance.as_ref(),
        Some(&settings.appearance.resolved(PesVersion::Pes21)),
        "71405's [appearance]"
    );
    assert_eq!(
        patch.teams[0].players[&5]
            .appearance
            .as_ref()
            .unwrap()
            .face
            .facial_hair_type,
        Some(3),
        "the facial hair type"
    );
}

// TC-BIN-62
#[test]
fn a_settings_value_past_the_target_s_range_writes_the_key_s_default() {
    let toml = "[appearance.motion]\nhunching_dribbling = 5\npenalty_kick = 7\ndribbling = 2\n";
    let face_toml = "[face]\nfacial_hair_type = 20\n[hair]\nstyle = 4\ncolor_red = 40\n";
    for (number, version) in [(18u8, PesVersion::Pes18), (21, PesVersion::Pes21)] {
        let sandbox = Sandbox::new(&format!("bins_ranges_{number}"));
        let export = format!("co Full Ranges{number}");
        sandbox.write(
            &format!("exports/{export}/Players/05 - A/settings.toml"),
            toml.as_bytes(),
        );
        sandbox.write(
            &format!("exports/{export}/Players/05 - A/ingame_face.toml"),
            face_toml.as_bytes(),
        );
        sandbox.complete_for(&format!("exports/{export}"), version, &[]);

        let run = sandbox.run(&pes_settings(&sandbox, number), &["compile", "--no-deploy"]);

        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{number}: {lines:#?}");
        if version == PesVersion::Pes18 {
            for finding in [
                "key=appearance.motion.hunching_dribbling, value=5, range=1 to 3",
                "key=appearance.motion.penalty_kick, value=7, range=1 to 4",
            ] {
                let expected = format!(
                    "{export}: Warning settings_value_out_of_range [Keep] at Players/05 - A \
                     ({finding})"
                );
                assert!(lines.contains(&expected), "{lines:#?}");
            }
            // `dribbling` is a PES 20 and 21 key: dropped on PES 18, no finding names it.
            // PES 18's facial-hair cap is unmeasured, the field's bits:
            // the authored 20 is inside it, so no finding names it either.
            for key in ["appearance.motion.dribbling", "face.facial_hair_type"] {
                assert!(
                    !lines
                        .iter()
                        .any(|line| line.contains(&format!("key={key}"))),
                    "{key} in {lines:#?}"
                );
            }
        } else {
            // PES 21's measured facial-hair cap is 19: the authored 20 is
            // the only out-of-range value.
            let expected = format!(
                "{export}: Warning settings_value_out_of_range [Keep] at Players/05 - A \
                 (key=face.facial_hair_type, value=20, range=0 to 19)"
            );
            assert!(lines.contains(&expected), "{lines:#?}");
        }
        // The narrowed settings as the patch gets them: on PES 18
        // the hunching is back at the template's 1 and the facial hair kept
        // at its authored 20 (the unmeasured cap is the field's bits); on
        // PES 21's measured cap the facial hair narrows to its 0 default.
        let mut expected = PlayerSettings::parse(toml).unwrap();
        expected.set_ingame_face(IngameFaceSettings::parse(face_toml).unwrap());
        expected.narrow_to(version);
        assert_eq!(
            expected.get(SettingKey::FacialHairType),
            Some(if version == PesVersion::Pes18 { 20 } else { 0 }),
            "{number}: the facial hair type"
        );
        // The patch half: the narrowed motions and facial hair in
        // `[appearance]` form, `dribbling` only where the version holds it,
        // the in-game hair carried either way.
        let patch = fs::read_to_string(sandbox.root.join("output/aesthetics_patch.toml")).unwrap();
        if version == PesVersion::Pes18 {
            for key in ["hunching_dribbling = 1", "penalty_kick = 1"] {
                assert!(
                    patch.lines().any(|line| line == key),
                    "{number}, {key}: {patch}"
                );
            }
            assert!(
                patch.lines().any(|line| line == "facial_hair_type = 20"),
                "{number}: {patch}"
            );
            assert!(
                !patch.lines().any(|line| line.starts_with("dribbling")),
                "{number}: {patch}"
            );
        } else {
            assert!(
                patch.contains("hunching_dribbling = 5"),
                "{number}: {patch}"
            );
            assert!(
                patch.lines().any(|line| line == "facial_hair_type = 0"),
                "{number}: {patch}"
            );
            assert!(patch.contains("dribbling = 2"), "{number}: {patch}");
        }
        for expected in ["style = 4", "color_red = 40"] {
            assert!(
                patch.lines().any(|line| line == expected),
                "{number}: the in-game hair: {patch}"
            );
        }
    }
}

// TC-SAV-21
#[test]
fn an_invalid_ingame_face_toml_is_reported_and_gives_no_patch_entry() {
    let sandbox = Sandbox::new("str_face_invalid");
    let export = "exports/co Midcup Faces";
    let toml = "[appearance]\nskin_color = \"olive\"\n";
    // Slot 05's `ingame_face.toml` is not TOML at all; slot 06's holds a key
    // the file does not know.
    for (slot, face_toml) in [("05 - A", "this is not toml"), ("06 - B", "nonsense = 1\n")] {
        let player = format!("{export}/Players/{slot}");
        sandbox.write(&format!("{player}/settings.toml"), toml.as_bytes());
        sandbox.write(&format!("{player}/ingame_face.toml"), face_toml.as_bytes());
    }
    // `check` and `compile` report alike: each file's error on its own line.
    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 1, "{args:?}: {lines:#?}");
        for (slot, face_toml) in [("05 - A", "this is not toml"), ("06 - B", "nonsense = 1\n")] {
            let error = IngameFaceSettings::parse(face_toml)
                .unwrap_err()
                .to_string();
            assert!(
                lines.iter().any(|line| line
                    == &format!(
                        "co Midcup Faces: Error ingame_face_toml_invalid [Keep] at \
                         Players/{slot}/ingame_face.toml (file=ingame_face.toml, error={error})"
                    )),
                "{slot} {args:?}: {lines:#?}"
            );
        }
    }
    // Both players keep the in-game face: nothing of theirs commits, so no
    // CPK is written.
    assert!(
        !sandbox.root.join("output/4cc_99_test.cpk").exists(),
        "no face folder of theirs commits"
    );
    // An invalid settings file holds the player's whole look back from the
    // patch, and with nothing else of his to write he gets no entry.
    for slot in [5u8, 6] {
        assert!(
            !patch_teams(&sandbox)
                .iter()
                .any(|team| team.players.contains_key(&slot)),
            "slot {slot}: no entry for a refused file"
        );
    }
}

// TC-SAV-21
#[test]
fn a_settings_toml_with_a_moved_key_is_invalid_and_gives_no_patch_entry() {
    let sandbox = Sandbox::new("str_face_keys_moved");
    let export = "exports/co Midcup Moved";
    let player = format!("{export}/Players/05 - A");
    // `[appearance.hair]` is an unknown key in `settings.toml` now: the whole
    // file is refused, so the patch holds no entry for him.
    let toml = "[appearance]\nskin_color = \"olive\"\n[appearance.hair]\nlength = 5\n";
    sandbox.write(&format!("{player}/settings.toml"), toml.as_bytes());
    sandbox.write(
        &format!("{player}/ingame_face.toml"),
        b"iris_color = \"blue\"\n",
    );

    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 1, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().any(|line| line
                == "co Midcup Moved: Error settings_toml_invalid [DropFile] at \
                    Players/05 - A/settings.toml (file=settings.toml, \
                    error=appearance.hair: unknown key)"),
            "{args:?}: {lines:#?}"
        );
    }
    // The patch: his whole look held back, and with nothing else of
    // his to write he gets no entry.
    assert!(
        !patch_teams(&sandbox)
            .iter()
            .any(|team| team.players.contains_key(&5)),
        "no entry for a refused settings.toml"
    );
}

// TC-BIN-60
#[test]
fn an_ingame_face_toml_s_keys_reach_the_patch_beside_a_plain_one_s_defaults() {
    let sandbox = Sandbox::new("bins_face_keys");
    let export = "exports/egg Midcup Keys";
    let folder = format!("{export}/Players/05 - A");
    sandbox.write(&format!("{folder}/face_high.fmdl"), &clean_model());
    let toml = "[appearance]\nskin_color = \"medium\"\n";
    sandbox.write(&format!("{folder}/settings.toml"), toml.as_bytes());
    let face_toml = "iris_color = \"blue\"\n[hair]\nlength = 5\n";
    sandbox.write(
        &format!("{export}/Players/06 - B/ingame_face.toml"),
        face_toml.as_bytes(),
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let mut settings = PlayerSettings::default();
    settings.set_ingame_face(IngameFaceSettings::parse(face_toml).unwrap());
    // The patch: the two looks in `[appearance]` form — 79205 the
    // defaults beside his `settings.toml`, 79206 the face file's iris and
    // hair.
    let patch = read_patch(&sandbox);
    assert_eq!(
        patch.teams[0].players[&5].appearance.as_ref(),
        Some(
            &PlayerSettings::parse(toml)
                .unwrap()
                .appearance
                .resolved(PesVersion::Pes21)
        ),
        "79205's [appearance]"
    );
    assert_eq!(
        patch.teams[0].players[&6].appearance.as_ref(),
        Some(&settings.appearance.resolved(PesVersion::Pes21)),
        "79206's [appearance]"
    );
}

// TC-BIN-50
#[test]
fn a_failed_boots_task_gives_no_id_and_the_look_is_still_written() {
    let sandbox = Sandbox::new("bins_boots_failed_row");
    let export = "exports/co Full Boots";
    let folder = format!("{export}/Players/05 - A");
    // The boots task fails, and the folder's blank face still commits.
    conflicting_boots(&sandbox, &folder);
    sandbox.write(
        &format!("{folder}/shirt.dds"),
        &tracer_player_file("shirt.dds"),
    );
    let toml =
        "[appearance]\nskin_color = \"medium\"\n[appearance.motion]\nhunching_dribbling = 5\n";
    sandbox.write(&format!("{folder}/settings.toml"), toml.as_bytes());
    // Slot 06's face compiles.
    sandbox.write(
        &format!("{export}/Players/06 - B/face_high.fmdl"),
        &clean_model(),
    );

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert!(
        lines.iter().any(|line| line
            == "co Full Boots: Error skl_merge_conflict [DropPart] at Players/05 - A (skeleton=differs, parts=boots.fmdl, kit_boots.fmdl, part=boots)"),
        "{lines:#?}"
    );
    let authored = PlayerSettings::parse(toml).unwrap();
    // The patch: his whole look, whatever the failed task's outcome, and no
    // `boots_id`, so the save keeps his 7.
    let patch = read_patch(&sandbox);
    let player = &patch.teams[0].players[&5];
    assert_eq!(
        player.boots_id, None,
        "the failed task's ID reaches no patch"
    );
    assert_eq!(
        player.appearance,
        Some(authored.appearance.resolved(PesVersion::Pes21))
    );
}

// TC-SAV-21
#[test]
fn an_invalid_settings_toml_is_reported_and_gives_no_patch_entry() {
    let sandbox = Sandbox::new("bins_settings_invalid_row");
    let export = "exports/co Full Settings";
    sandbox.write(
        &format!("{export}/Players/05 - A/face_high.fmdl"),
        &clean_model(),
    );
    // `name` takes `true` or a string.
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"name = 5\n",
    );

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert!(
        lines.iter().any(|line| line
            == "co Full Settings: Error settings_toml_invalid [DropFile] at \
                Players/05 - A/settings.toml (file=settings.toml, error=name: expected true or a string)"),
        "{lines:#?}"
    );
    // The patch: the dropped file holds his whole look back, and with
    // nothing else of his to write he gets no `[teams.players.NN]` at all.
    assert!(
        !patch_teams(&sandbox)
            .iter()
            .any(|team| team.players.contains_key(&5)),
        "no entry for a refused file with nothing else"
    );
}

// TC-BIN-55
#[test]
fn an_fpc_on_player_gets_the_hide_preset_with_the_interference_reported() {
    let sandbox = Sandbox::new("bins_fpc_strip");
    let export = "exports/co Full Fpc";
    // Slot 05: `fpc_on`; his `sleeves` and `socks` are the keys the preset sets that he set
    // otherwise.
    let toml = "[appearance.strip]\nsleeves = \"short\"\nsocks = \"long\"\ninners = \"normal\"\n\
        undershorts = \"short\"\nankle_taping = true\n";
    sandbox.write(&format!("{export}/Players/05 - A/fpc_on"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        toml.as_bytes(),
    );
    // Slot 06: no marker, the gloves checkbox on and no gloves model.
    sandbox.write(
        &format!("{export}/Players/06 - B/face_high.fmdl"),
        &clean_model(),
    );
    sandbox.write(
        &format!("{export}/Players/06 - B/settings.toml"),
        b"[appearance.strip]\ngloves = true\n",
    );
    sandbox.complete(export);

    // A `settings.toml` finding: `check` and `compile` report it alike.
    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        let fpc: Vec<&str> = lines
            .iter()
            .filter(|line| {
                [
                    "fpc_strip_conflict",
                    "fpc_inners_break_hiding",
                    "fpc_undershorts_break_hiding",
                    "fpc_taping_shows_pieces",
                    "fpc_gloves_checkbox_winter_gloves",
                ]
                .iter()
                .any(|code| line.contains(code))
            })
            .map(String::as_str)
            .collect();
        assert_eq!(
            fpc,
            [
                "co Full Fpc: Warning fpc_strip_conflict [Keep] at Players/05 - A \
                 (key=appearance.strip.sleeves)",
                "co Full Fpc: Warning fpc_strip_conflict [Keep] at Players/05 - A \
                 (key=appearance.strip.socks)",
                "co Full Fpc: Warning fpc_inners_break_hiding [Keep] at Players/05 - A ()",
                "co Full Fpc: Warning fpc_undershorts_break_hiding [Keep] at Players/05 - A ()",
                "co Full Fpc: Info fpc_taping_shows_pieces [Keep] at Players/05 - A ()",
                "co Full Fpc: Warning fpc_gloves_checkbox_winter_gloves [Keep] at \
                 Players/06 - B ()",
            ],
            "{args:?}"
        );
    }
    // The preset's sleeves win; the inners, undershorts and taping are as authored.
    let mut expected = PlayerSettings::parse(toml).unwrap();
    expected.apply_fpc_preset(&fpc::preset(fpc::Preset::Hide, fpc::HideIds::CONVENTION));
    assert_eq!(
        expected.get(SettingKey::Sleeves),
        Some(2),
        "the preset's long"
    );
    // The patch: the same resolved look in `[appearance]` form, the preset's
    // sleeves winning over his and the inners, undershorts and taping as authored.
    let patch = read_patch(&sandbox);
    assert_eq!(
        patch.teams[0].players[&5].appearance.as_ref(),
        Some(&expected.appearance.resolved(PesVersion::Pes21)),
        "71405's [appearance]"
    );
}

// TC-BIN-55
#[test]
fn a_midcup_markerless_player_is_not_checked_for_the_gloves_rule() {
    let sandbox = Sandbox::new("bins_fpc_midcup_gloves");
    // No marker, `gloves = true` and no gloves model: under a `Midcup` export his
    // ID resolves to none, the save keeping his own, so the gloves rule does not run.
    let export = "exports/co Midcup Gloves";
    sandbox.write(
        &format!("{export}/Players/05 - A/face_high.fmdl"),
        &clean_model(),
    );
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"[appearance.strip]\ngloves = true\n",
    );
    sandbox.complete(export);

    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("fpc_gloves_checkbox_winter_gloves")),
            "{args:?}: {lines:#?}"
        );
    }
}

/// Team 714's record of which shared folder took which of its block's shared IDs, at a path
/// no game reads.
pub(crate) const SHARED_IDS_714: &str = "unlimited-tool-works/shared_ids/714.toml";

/// The record file's text for `boots` (shared ID, folder name); the `[gloves]` table is
/// always written, here empty.
pub(crate) fn record(boots: &[(u16, &str)]) -> Vec<u8> {
    let mut text = "# Written by the Compiler; do not edit.\n[boots]\n".to_owned();
    for (id, name) in boots {
        text.push_str(&format!("{id} = \"{name}\"\n"));
    }
    (text + "[gloves]\n").into_bytes()
}

// TC-BIN-56
#[test]
fn a_full_export_s_shared_ids_are_numbered_alphabetically_and_recorded() {
    let sandbox = Sandbox::new("bins_shared_ids_full");
    let export = "exports/co Full Shared";
    for folder in ["adidas", "Birk", "Crocs"] {
        sandbox.write(
            &format!("{export}/Boots/{folder}/boots.fmdl"),
            &clean_model(),
        );
    }
    sandbox.write(&format!("{export}/Players/05 - A/Crocs.boots"), b"");
    sandbox.write(&format!("{export}/Players/07 - C/Crocs.boots"), b"");
    sandbox.write(&format!("{export}/Players/06 - B/adidas.boots"), b"");
    sandbox.write(&format!("{export}/Players/08 - D/adidas.boots"), b"");
    // Birk, which slot 09 alone links, takes his exclusive id and is not recorded.
    sandbox.write(&format!("{export}/Players/09 - E/Birk.boots"), b"");
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert_eq!(
        entries[SHARED_IDS_714],
        record(&[(644, "adidas"), (645, "Crocs")]),
        "the CPK records which folder took which shared ID"
    );
    // The patch: the same boots IDs in the five entries, Birk under slot 09's own.
    let patch = read_patch(&sandbox);
    for (slot, id) in [(5u8, 645u16), (6, 644), (7, 645), (8, 644), (9, 629)] {
        assert_eq!(
            patch.teams[0].players[&slot].boots_id,
            Some(id),
            "slot {slot:02}'s boots_id"
        );
    }
}

// TC-BIN-57
#[test]
fn a_midcup_export_keeps_the_installed_shared_ids_for_the_folders_it_resends() {
    let sandbox = Sandbox::new("bins_shared_ids_midcup");
    let installed = record(&[(644, "adidas"), (645, "Crocs")]);
    install_bins(&sandbox, &[(SHARED_IDS_714, installed.as_slice())]);
    let export = "exports/co Midcup Shared";
    for folder in ["Birk", "crocs"] {
        sandbox.write(
            &format!("{export}/Boots/{folder}/boots.fmdl"),
            &clean_model(),
        );
    }
    sandbox.write(&format!("{export}/Players/05 - A/Birk.boots"), b"");
    sandbox.write(&format!("{export}/Players/07 - C/Birk.boots"), b"");
    sandbox.write(&format!("{export}/Players/06 - B/crocs.boots"), b"");
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("shared_ids_unrecorded")),
        "{lines:#?}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert_eq!(
        entries[SHARED_IDS_714],
        record(&[(644, "adidas"), (645, "crocs"), (646, "Birk")]),
        "the installed entries kept, the Midcup's folders under their own spellings"
    );
    // The patch: the same three boots IDs in the entries.
    let patch = read_patch(&sandbox);
    for (slot, id) in [(5u8, 646u16), (6, 645), (7, 646)] {
        assert_eq!(
            patch.teams[0].players[&slot].boots_id,
            Some(id),
            "slot {slot:02}'s boots_id"
        );
    }
}

// TC-BIN-58
#[test]
fn a_midcup_export_with_no_installed_record_is_warned_and_records_its_own() {
    // The sandbox's own name must not hold the code it greps for.
    let sandbox = Sandbox::new("bins_no_installed_record");
    let export = "exports/co Midcup Shared";
    sandbox.write(&format!("{export}/Boots/Birk/boots.fmdl"), &clean_model());
    sandbox.write(&format!("{export}/Players/05 - A/Birk.boots"), b"");
    sandbox.write(&format!("{export}/Players/06 - B/Birk.boots"), b"");
    sandbox.complete(export);

    // `check` reports the missing record as `compile` does.
    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert!(
            lines
                .iter()
                .any(|line| line
                    == "co Midcup Shared: Warning shared_ids_unrecorded [Keep] (team=714)"),
            "{args:?}: {lines:#?}"
        );
    }
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert_eq!(entries[SHARED_IDS_714], record(&[(644, "Birk")]));
    // The patch: 644 in both wearers' entries.
    let patch = read_patch(&sandbox);
    for slot in [5u8, 6] {
        assert_eq!(
            patch.teams[0].players[&slot].boots_id,
            Some(644),
            "slot {slot:02}'s boots_id"
        );
    }

    // Slot 06's link removed, Birk's one wearer is slot 05: it takes his exclusive id, and
    // no folder taking a shared id means no record and no warning.
    fs::remove_file(
        sandbox
            .root
            .join(format!("{export}/Players/06 - B/Birk.boots")),
    )
    .unwrap();
    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("shared_ids_unrecorded")),
        "{lines:#?}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(
        !entries.contains_key(SHARED_IDS_714),
        "{:?}",
        entries.keys()
    );
    // The patch: slot 05's own ID, the shared folder's one wearer.
    assert_eq!(
        read_patch(&sandbox).teams[0].players[&5].boots_id,
        Some(625)
    );
}

// TC-BIN-39
#[test]
fn a_midcup_export_with_nothing_to_record_writes_no_shared_ids_record() {
    let sandbox = Sandbox::new("bins_shared_ids_none");
    // A settings-only player folder: no shared folder of either kind takes an ID, so there
    // is no record to write and none to warn about.
    let export = "exports/co Midcup Settings";
    sandbox.write(&format!("{export}/Players/05 - A/ingame_face.toml"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"boots_id = 12\n",
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("shared_ids_unrecorded")),
        "{lines:#?}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(
        !entries.contains_key(SHARED_IDS_714),
        "an empty record would read to the next Midcup as \"no shared folders\""
    );
}

// TC-BIN-40
#[test]
fn a_midcup_export_with_nothing_to_record_rewrites_the_installed_one() {
    let sandbox = Sandbox::new("bins_shared_ids_empty");
    let installed = record(&[]);
    install_bins(&sandbox, &[(SHARED_IDS_714, installed.as_slice())]);
    // The same settings-only export as the no-record case: it carries the record it
    // inherited, even an empty one (a `Full` export with no shared folder writes one).
    let export = "exports/co Midcup Settings";
    sandbox.write(&format!("{export}/Players/05 - A/ingame_face.toml"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"boots_id = 12\n",
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("shared_ids_unrecorded")),
        "{lines:#?}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert_eq!(entries[SHARED_IDS_714], installed);
}

// TC-BIN-40
#[test]
fn a_full_export_with_nothing_to_record_writes_an_empty_one() {
    let sandbox = Sandbox::new("bins_shared_ids_full_empty");
    // A `Full` export's record means "no shared folders": it writes it even empty.
    let export = "exports/co Full Settings";
    sandbox.write(&format!("{export}/Players/05 - A/ingame_face.toml"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"boots_id = 12\n",
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("shared_ids_unrecorded")),
        "{lines:#?}"
    );
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert_eq!(entries[SHARED_IDS_714], record(&[]));
}

// TC-BIN-55
#[test]
fn a_face_link_feeding_the_own_package_is_no_gloves_id_for_the_checkbox_rule() {
    let sandbox = Sandbox::new("bins_face_link_gloves_rule");
    let export = "exports/co Full Face Link";
    // A shared face feeds his own package always, but it is no gloves ID: the gloves
    // checkbox with no gloves warns as it does without a link.
    sandbox.write(&format!("{export}/Players/05 - A/Round.face"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        b"[appearance.strip]\ngloves = true\n",
    );
    sandbox.write(
        &format!("{export}/Faces/Round/face_high.fmdl"),
        &clean_model(),
    );
    sandbox.complete(export);

    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().any(|line| line
                == "co Full Face Link: Warning fpc_gloves_checkbox_winter_gloves [Keep] at \
                    Players/05 - A ()"),
            "{args:?}: {lines:#?}"
        );
    }
}
