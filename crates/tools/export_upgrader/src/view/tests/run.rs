//! The run's own checks: an Upgrade click the argument parser refuses
//! still reaches the log.

use std::fs;

use pes_version::PesVersion;

use super::{button, click, draw_empty, open, painted, read_to_end, replace_save};
use crate::test_support::complete_old;

// EU-GUI-01
#[test]
fn an_upgrade_the_parser_refuses_is_an_error_line_in_the_log() {
    let mut w = open("run_parse_error", PesVersion::Pes21);
    // A referee export reads no save, so it stays ready whatever the Save
    // field holds and the member can click Upgrade.
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    complete_old(&refs);
    draw_empty(&mut w);
    // `--savefile` followed by another flag: the parse fails before the
    // run starts, and the member reads why in the log.
    replace_save(&mut w, "--loose");
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    let upgrade = button(&nodes, "Upgrade");
    assert!(
        !upgrade.is_disabled(),
        "premise: the referee export is ready"
    );
    click(&mut w, upgrade);
    assert!(w.tool.run.is_none(), "the refused parse starts no run");
    // The log paints a line's head and its body apart.
    let texts = painted(&w);
    assert!(
        texts.iter().any(|text| text == "Error - ")
            && texts.iter().any(|text| text.contains("'--savefile")),
        "the log paints the parse error: {texts:?}"
    );
}
