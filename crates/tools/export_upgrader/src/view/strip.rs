//! The toolbar strip's parts: the counts the last read's rows give before a
//! run, the live line while one goes, and the run's line with the counts it
//! leaves out after it.

use std::time::Duration;

use export_grid::{Cell, Row, RowBody, cell_places};
use studio_core::widgets::{StripCount, StripPart, counts as strip_counts};
use studio_core::{LogFilter, Severity, elapsed_text};

use crate::Tool;
use crate::reads::Reads;

/// `elapsed`'s line while a run goes: `Upgrading · mm:ss`.
fn live_line(elapsed: Duration) -> String {
    format!("Upgrading · {}", elapsed_text(elapsed))
}

/// The run's line once it ends: `Upgrade finished in mm:ss · N written to
/// exports`, `written` the exports the run wrote, `0` included.
pub(crate) fn run_line(elapsed: Duration, written: usize) -> String {
    format!(
        "Upgrade finished in {} · {written} written to exports",
        elapsed_text(elapsed)
    )
}

/// The run's line once Cancel stopped it: `Cancelled after mm:ss · N written
/// to exports`, `written` the exports the run wrote, `0` included.
pub(crate) fn cancelled_line(elapsed: Duration, written: usize) -> String {
    format!(
        "Cancelled after {} · {written} written to exports",
        elapsed_text(elapsed)
    )
}

/// `cell`'s worst finding's severity: its most severe message's.
fn worst(cell: &Cell) -> Option<Severity> {
    cell.messages.iter().map(|message| message.severity).max()
}

/// Whether `row`'s label or one of its cells has a worst finding `wanted`
/// takes, read as the Compiler's summary reads a cell's.
fn having(row: &Row, wanted: impl Fn(Severity) -> bool) -> bool {
    cell_places(row).any(|(_, cell)| worst(cell).is_some_and(&wanted))
}

/// The strip's counts over the last read's rows and readiness, in the order
/// the strip shows them: every row an old export, the ready ones, the rows
/// with errors, the rows that cannot be read, the ready rows with warnings.
/// An unread row (the Save field reads no team export) counts in `old exports`
/// alone. A row whose body is messages — a refused or stopped read, or an
/// upgraded folder that already exists or is another export's too — counts in
/// `cannot be read` and never in `with errors` or `with warnings`. A row with
/// errors is one read and not ready, so it never counts in `with warnings`
/// either.
fn counts(reads: &Reads) -> Vec<StripCount> {
    let rows = reads.rows();
    let ready = reads.ready();
    let errors_link = Some((LogFilter::Errors, "Show only the errors in the log"));
    let warnings_link = Some((
        LogFilter::Warnings,
        "Show only the warnings and errors in the log",
    ));
    let with_errors = rows
        .iter()
        .zip(ready)
        .filter(|&(row, &ready)| {
            !ready && matches!(&row.body, RowBody::Lines(lines) if !lines.is_empty())
        })
        .count();
    let cannot_be_read = rows
        .iter()
        .filter(|&row| matches!(row.body, RowBody::Messages(_)))
        .count();
    let with_warnings = rows
        .iter()
        .zip(ready)
        .filter(|&(row, &ready)| ready && having(row, |w| w == Severity::Warning))
        .count();
    vec![
        StripCount {
            count: rows.len(),
            one: "old export",
            many: "old exports",
            link: None,
        },
        StripCount {
            count: ready.iter().filter(|ready| **ready).count(),
            one: "ready",
            many: "ready",
            link: None,
        },
        StripCount {
            count: with_errors,
            one: "with errors",
            many: "with errors",
            link: errors_link,
        },
        StripCount {
            count: cannot_be_read,
            one: "cannot be read",
            many: "cannot be read",
            link: errors_link,
        },
        StripCount {
            count: with_warnings,
            one: "with warnings",
            many: "with warnings",
            link: warnings_link,
        },
    ]
}

/// The strip's parts at this frame:
/// - while a run goes, its live line alone;
/// - else, while a dropped export is copied, the line naming it, alone;
/// - after a run, until the next read, the run's line, then ` · ` and the counts
///   without `old exports` and `ready`, which the line's count of exports
///   written takes the place of; the line alone when no count is left;
/// - before any run, the counts alone.
pub(crate) fn parts(tool: &Tool) -> Vec<StripPart> {
    if tool.run.is_some() {
        return vec![StripPart::plain(live_line(tool.run_started.elapsed()))];
    }
    if let Some(line) = tool.exports_drop.strip_line() {
        return vec![StripPart::plain(line)];
    }
    let counts = counts(&tool.reads);
    let Some(line) = &tool.run_line else {
        return strip_counts(&counts);
    };
    let rest = strip_counts(&counts[2..]);
    if rest.is_empty() {
        return vec![StripPart::plain(line.clone())];
    }
    let mut parts = vec![StripPart::plain(line.clone()), StripPart::plain(" · ")];
    parts.extend(rest);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_live_line_and_the_run_s_line_read_the_time_and_the_exports_written() {
        assert_eq!(live_line(Duration::from_secs(75)), "Upgrading · 01:15");
        assert_eq!(
            run_line(Duration::from_secs(75), 2),
            "Upgrade finished in 01:15 · 2 written to exports"
        );
        assert!(
            run_line(Duration::from_secs(3), 0).ends_with("· 0 written to exports"),
            "{}",
            run_line(Duration::from_secs(3), 0)
        );
        assert_eq!(
            cancelled_line(Duration::from_secs(75), 2),
            "Cancelled after 01:15 · 2 written to exports"
        );
        assert!(
            cancelled_line(Duration::from_secs(3), 0).ends_with("· 0 written to exports"),
            "{}",
            cancelled_line(Duration::from_secs(3), 0)
        );
    }
}
