//! The question that a click on Compile gets when its compile would write over changes made in PES
//! that the member can still keep (the draft's `bringEdits` with `then`): the table of those
//! changes, to bring them in first, to compile without them, or to start nothing.

use std::path::PathBuf;

use studio_core::widgets::add_enabled;

use super::pes_edits::EditsTable;
use crate::cli::Mode;

/// A click on Compile, or on a row's Compile only this export.
pub(crate) struct CompileClick {
    pub(crate) mode: Mode,
    /// The exports it compiles; empty for every export of the exports folder.
    pub(crate) exports: Vec<PathBuf>,
}

/// The open question.
pub(crate) struct CompileQuestion {
    /// The click that waits for the answer.
    pub(crate) click: CompileClick,
    /// The changes that its compile would write over.
    pub(crate) table: EditsTable,
}

/// What the member answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Cancel, Esc or a click outside.
    Cancel,
    CompileWithoutThem,
    /// Bring in and compile, for the changes ticked in the table.
    BringInAndCompile,
}

impl CompileQuestion {
    /// Draws the question. The answer once one is given.
    pub(super) fn show(&mut self, ui: &egui::Ui) -> Option<Answer> {
        let any_box = self.table.any_box();
        let sentence = if any_box {
            "This compile would write over these changes. Tick the ones to keep:"
        } else {
            "This compile would write over these changes:"
        };
        let id = egui::Id::unique("compiler_compile_question");
        // Laid out from the right, so Bring in and compile ends the row.
        let response = self.table.show(ui, id, sentence, |ui, any_ticked| {
            let bring = any_box
                && add_enabled(ui, any_ticked, egui::Button::new("Bring in and compile")).clicked();
            let without = ui.button("Compile without them").clicked();
            let cancel = ui.button("Cancel").clicked();
            if bring {
                Some(Answer::BringInAndCompile)
            } else if without {
                Some(Answer::CompileWithoutThem)
            } else {
                cancel.then_some(Answer::Cancel)
            }
        });
        let closed = response.should_close().then_some(Answer::Cancel);
        response.inner.or(closed)
    }
}
