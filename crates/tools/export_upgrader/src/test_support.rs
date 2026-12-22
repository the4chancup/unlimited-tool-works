//! Helpers the unit tests of several modules share.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use studio_core::{AppPaths, PipelineEvent, PipelineEventEnvelope, Settings, ToolContext};

/// A fresh, empty scratch folder for `name` under the test binary's build
/// folder (`target/<profile>/export_upgrader_tests/<name>`): per checkout, so
/// a mutation run's copy has its own. [`test_scratch::fresh`] says when the
/// folder is removed and what `name` must be.
pub(crate) fn scratch(name: &str) -> PathBuf {
    test_scratch::fresh(
        &test_scratch::build_folder().join("export_upgrader_tests"),
        name,
    )
}

/// Writes into the old export at `export` the files it still lacks for its
/// upgrade to be clean (`test_exports::complete_old`). A test writes the files
/// it is about first.
pub(crate) fn complete_old(export: &Path) {
    crate::test_exports::complete_old(export, &[]);
}

/// `complete_old` for the window's tests, but for the kit a `Full` export then lacks: a kit is
/// content, and without it an export that has none gets a player's face folder, whose cell they
/// act on.
pub(crate) fn complete_old_with_a_face(export: &Path) {
    let without = [crate::test_exports::OldRequirement::Kits];
    crate::test_exports::complete_old(export, &without);
}

/// The files below `folder`, counted; a folder itself is no file.
pub(crate) fn file_count(folder: &Path) -> usize {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            if path.is_dir() { file_count(&path) } else { 1 }
        })
        .sum()
}

/// The `(processed, total)` of the run's `Progress` events, in order.
pub(crate) fn progress_events(
    events_rx: &crossbeam_channel::Receiver<PipelineEventEnvelope>,
) -> Vec<(usize, usize)> {
    events_rx
        .iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Progress { processed, total } => Some((processed, total)),
            _ => None,
        })
        .collect()
}

/// A `ToolContext` whose events land on the returned receiver; the
/// upgrader reads no data directory of its own, so none is given.
pub(crate) fn test_ctx() -> (
    ToolContext,
    crossbeam_channel::Receiver<PipelineEventEnvelope>,
) {
    let (events_tx, events_rx) = crossbeam_channel::unbounded();
    let (requests_tx, _requests_rx) = crossbeam_channel::unbounded();
    (
        ToolContext::new(
            Arc::new(Mutex::new(Settings::default())),
            AppPaths {
                exe_dir: PathBuf::new(),
                data_dir: None,
            },
            events_tx,
            requests_tx,
        ),
        events_rx,
    )
}
