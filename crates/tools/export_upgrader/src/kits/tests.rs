use super::*;

use std::path::Path;

use studio_core::Severity;

const CONFIG_1ST: &[u8] =
    include_bytes!("../../tests/fixtures/kit_configs/4CCG VGL26/XXX_DEF_1st_realUni.bin");

const CONFIG_2ND: &[u8] =
    include_bytes!("../../tests/fixtures/kit_configs/4CCG VGL26/XXX_DEF_2nd_realUni.bin");

const CONFIG_GK1ST: &[u8] =
    include_bytes!("../../tests/fixtures/kit_configs/4CCG VGL26/XXX_DEF_GK1st_realUni.bin");

const MGGG_1ST: &[u8] =
    include_bytes!("../../tests/fixtures/kit_configs/MGGG VGL26/XXX_DEF_1st_realUni.bin");

const MGGG_2ND: &[u8] =
    include_bytes!("../../tests/fixtures/kit_configs/MGGG VGL26/XXX_DEF_2nd_realUni.bin");

const MGGG_GK1ST: &[u8] =
    include_bytes!("../../tests/fixtures/kit_configs/MGGG VGL26/XXX_DEF_GK1st_realUni.bin");

/// `bytes` decoded and converted the way `kit_folders` writes it.
fn expected_toml(bytes: &[u8]) -> Vec<u8> {
    let mut config = KitConfig::decode(bytes, PesVersion::Pes21).unwrap();
    config.source_texture_names = None;
    config.to_toml().into_bytes()
}

/// `kit_folders` over `listing`, each file's bytes behind `read`; a
/// listed path without bytes is a test bug, so it panics rather than
/// failing a read. Not a Full export (no empty kits for the hoist).
fn plan(listing: &[&str], bytes: &[(&str, &[u8])]) -> KitFolders {
    plan_full(listing, bytes, false)
}

/// `plan` with `full` as the caller gives it.
fn plan_full(listing: &[&str], bytes: &[(&str, &[u8])], full: bool) -> KitFolders {
    let bytes: BTreeMap<&str, &[u8]> = bytes.iter().copied().collect();
    let files: Vec<String> = listing.iter().map(|file| (*file).to_owned()).collect();
    kit_folders(&files, PesVersion::Pes21, None, full, |path| {
        bytes
            .get(path)
            .map(|bytes| Ok(bytes.to_vec()))
            .unwrap_or_else(|| panic!("a listed file has no bytes: {path}"))
    })
}

/// `plan` with the Note's path and text.
fn plan_note(listing: &[&str], bytes: &[(&str, &[u8])], note: (&str, &str)) -> KitFolders {
    let bytes: BTreeMap<&str, &[u8]> = bytes.iter().copied().collect();
    let files: Vec<String> = listing.iter().map(|file| (*file).to_owned()).collect();
    kit_folders(&files, PesVersion::Pes21, Some(note), false, |path| {
        bytes
            .get(path)
            .map(|bytes| Ok(bytes.to_vec()))
            .unwrap_or_else(|| panic!("a listed file has no bytes: {path}"))
    })
}

/// A `.ftex` the texture pass converts pairs its input with the `.dds` it
/// writes, as a decoded config pairs its `config.toml`: the kit cell's
/// From reads `converted`.
#[test]
fn a_converted_texture_pairs_its_input_with_its_dds() {
    let ftex = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libs/dds_convert/tests/fixtures/bc7.pes21.ftex"),
    )
    .unwrap();
    let plan = plan(
        &[
            "Kit Configs/XXX_DEF_1st_realUni.bin",
            "Kit Textures/u0XXXp1.ftex",
        ],
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", CONFIG_1ST),
            ("Kit Textures/u0XXXp1.ftex", ftex.as_slice()),
        ],
    );
    // The premise: the `.ftex` converted to `Kits/p1/kit.dds`.
    assert!(
        plan.written
            .iter()
            .any(|(output, _)| output == "Kits/p1/kit.dds"),
        "premise: the DDS is written under Kits/p1: {:?}",
        plan.written
            .iter()
            .map(|(output, _)| output)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        plan.converted,
        vec![
            (
                "Kit Configs/XXX_DEF_1st_realUni.bin".to_owned(),
                "Kits/p1/config.toml".to_owned()
            ),
            (
                "Kit Textures/u0XXXp1.ftex".to_owned(),
                "Kits/p1/kit.dds".to_owned()
            ),
        ]
    );
}

mod configs;
mod copies;
mod hoist;
mod textures;
