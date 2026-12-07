use super::*;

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

mod configs;
mod copies;
mod hoist;
mod textures;
