//! The run's own checks: an Upgrade click the argument parser refuses
//! still reaches the log.

use pes_version::PesVersion;
use studio_core::Severity;

use super::{draw_empty, old_export, open, replace_save};

// EU-GUI-01
#[test]
fn an_upgrade_the_parser_refuses_is_an_error_line_in_the_log() {
    let mut w = open("run_parse_error", PesVersion::Pes21);
    old_export(&w, "co Spring");
    draw_empty(&mut w);
    // `--savefile` followed by another flag: the parse fails before the
    // run starts, and the member reads why in the log.
    replace_save(&mut w, "--loose");
    w.tool.upgrade(&w.ctx);
    assert!(w.tool.run.is_none(), "the refused parse starts no run");
    assert!(
        w.tool
            .lines
            .iter()
            .any(|line| line.severity == Severity::Error),
        "the parse error is a log line: {:?}",
        w.tool.lines
    );
}
