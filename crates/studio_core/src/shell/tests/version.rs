//! The version label the shell shows in its four places: it names the
//! package's own version.

use super::*;

/// The label starts with `v` and the package's version, so a member can
/// match what the bar, the About block, `--version` and the log's first
/// line say to the release they run.
#[test]
fn the_version_label_starts_with_the_package_version() {
    let label = version_label();
    assert!(
        label.starts_with(&format!("v{}", env!("CARGO_PKG_VERSION"))),
        "the label starts with v and the package version: {label}"
    );
}
