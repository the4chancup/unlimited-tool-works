//! The status bar's typed items, which `shell/status_bar.rs` draws in its three slots. A tool
//! returns a `ToolActivity` and publishes `Notice`s; conditions are the shell's alone. There is
//! no free-text status API, on purpose.

use std::path::PathBuf;
use std::time::Duration;

use pes_version::PesVersion;

use crate::help::HelpTarget;

/// A persistent environment state the shell computes itself (left slot). Shown while it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShellCondition {
    /// The settings file could not be written; the session keeps working in memory.
    SettingsSaveFailed {
        /// The save's own error text.
        error: String,
    },
    /// A newer release exists.
    UpdateAvailable {
        /// The version available.
        version: String,
    },
    /// The offer's release is installed and waits for a restart: the offer
    /// becomes this reminder, its Details opening `Update ready` again.
    UpdateReady {
        /// The version installed.
        version: String,
    },
}

impl ShellCondition {
    /// The icon font's glyph shown beside the text (the draft's `CONDITION_DEFS`).
    pub(crate) fn icon(&self) -> &'static str {
        match self {
            ShellCondition::SettingsSaveFailed { .. } => crate::icons::WARNING,
            ShellCondition::UpdateAvailable { .. } | ShellCondition::UpdateReady { .. } => {
                crate::icons::DOWNLOAD_SIMPLE
            }
        }
    }

    /// The bar's one-line text for the condition.
    pub(crate) fn text(&self) -> String {
        match self {
            ShellCondition::SettingsSaveFailed { .. } => "Settings could not be saved".to_owned(),
            ShellCondition::UpdateAvailable { version } => {
                format!("Update available: v{version}")
            }
            ShellCondition::UpdateReady { version } => format!("Update ready: v{version}"),
        }
    }

    /// The bar's tooltip while the condition holds.
    pub(crate) fn tooltip(&self) -> String {
        match self {
            ShellCondition::SettingsSaveFailed { error } => format!(
                "The settings file could not be written: {error}. Changes are kept for this \
                 session and tried again at the next save."
            ),
            ShellCondition::UpdateAvailable { version } => format!(
                "{} {} is out.",
                crate::APP_NAME,
                crate::shell::version_label_of(version, false)
            ),
            ShellCondition::UpdateReady { version } => format!(
                "{} {} is installed. Restart to start using it.",
                crate::APP_NAME,
                crate::shell::version_label_of(version, false)
            ),
        }
    }

    /// The one action a condition may carry beside its text and tooltip: the
    /// offer's Details opens the update dialog. A condition without one draws
    /// text only.
    pub(crate) fn action(&self) -> Option<NoticeAction> {
        match self {
            ShellCondition::UpdateAvailable { .. } | ShellCondition::UpdateReady { .. } => {
                Some(NoticeAction {
                    label: "Details".to_owned(),
                    effect: ActionEffect::OpenUpdateDetails,
                })
            }
            ShellCondition::SettingsSaveFailed { .. } => None,
        }
    }
}

/// What a tool is doing in the background (right slot), shown while a different tool's view is
/// on screen, and in the window title for every tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolActivity {
    /// The tool's label (`The Compiler`).
    pub tool_label: &'static str,
    /// `(done, total)` when the work has a countable size.
    pub progress: Option<(usize, usize)>,
    /// Time since the work started.
    pub elapsed: Duration,
    /// Whether the work has stopped at a question that the tool's view asks.
    pub waiting: bool,
}

impl ToolActivity {
    /// `The Compiler · 12/48 · 01:12`, or `The Compiler · 01:12` with no progress, the time
    /// as [`elapsed_text`] spells it (the draft's `activityText`); `The Compiler · waiting for you`
    /// while the work waits. The status bar's right slot and the window title share this line.
    pub(crate) fn text(&self) -> String {
        if self.waiting {
            return format!("{} · waiting for you", self.tool_label);
        }
        let clock = elapsed_text(self.elapsed);
        match self.progress {
            Some((done, total)) => format!("{} · {done}/{total} · {clock}", self.tool_label),
            None => format!("{} · {clock}", self.tool_label),
        }
    }
}

/// `elapsed` as `mm:ss` in whole seconds, the minutes not capped at 59 (`62:05`).
pub fn elapsed_text(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// How long after `elapsed` its next whole second comes, when [`elapsed_text`] changes: a
/// whole second, never zero, when `elapsed` is one.
pub fn until_next_second(elapsed: Duration) -> Duration {
    Duration::from_secs(1) - Duration::from_nanos(u64::from(elapsed.subsec_nanos()))
}

/// A one-off event (middle slot): text plus at most one action. Only the most recent is shown;
/// an event worth keeping is also a finding in a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// What happened (`Compiled 48 exports`).
    pub text: String,
    /// The notice's kind, set by its publisher: it picks the bright colour the
    /// text is drawn in (`theme::notice_color`), so every publisher says one.
    pub kind: NoticeKind,
    /// The one thing the user can do about it.
    pub action: Option<NoticeAction>,
}

/// How a notice's text is coloured: a notice is seen, not found.
/// There is no `Default`: the publisher knows which reading fits its event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// Something asked for is done: a file written (`settings.toml written`), a compile
    /// finished (`Compiled 48 exports`). Drawn in the palette's `success`, the draft's green.
    Success,
    /// A change of state to know about, neither finished nor broken: `Switched to PES
    /// 2021, which is running`, `Updated to v1.4.0`. Drawn in the theme's link blue.
    Info,
    /// Something the member should look at: `Teams list is read-only`, a switch whose
    /// `Fix PES path` action points at another folder's exe. Drawn in the theme's
    /// warning amber.
    Warning,
    /// Something asked for failed: a file that could not be written, a run that
    /// stopped on an error. Drawn in the theme's error red
    /// (`Visuals::error_fg_color`).
    Error,
}

/// The clickable part of a notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeAction {
    /// Button label (`Open output`).
    pub label: String,
    /// What clicking does.
    pub effect: ActionEffect,
}

/// The closed set of things a notice action can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionEffect {
    /// Open a folder in the system file browser.
    OpenFolder(PathBuf),
    /// Open the help window at a target.
    OpenHelp(HelpTarget),
    /// Make another tool the active view. The notice leaves once that tool is shown, since its
    /// button has nothing left to do.
    SwitchTool(String),
    /// Make a tool the active view and have it open what the notice is about
    /// ([`StudioTool::notice_followed`](crate::StudioTool::notice_followed)). The notice stays
    /// while the tool is shown, since its button still has that to open.
    ShowInTool(String),
    /// Open the update offer's Details dialog: the shell's own action, as
    /// `FixPesPath` is (the release it shows is the shell's state, so no tool
    /// has a reason to publish it).
    OpenUpdateDetails,
    /// Point the PES folder at the folder a running PES exe lives in, the main row or the
    /// version's own entry once any exists (the shell's own action — no tool has a reason
    /// to publish it): the sidebar's auto-switch notice offers it when the running game
    /// sits outside the configured folder.
    FixPesPath {
        /// The running exe's folder.
        folder: PathBuf,
        /// The version the notice was raised for — the running game's. A pick can change the
        /// selection while the notice is up, so the click must not read it back.
        version: PesVersion,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    // ST-TTL-01
    #[test]
    fn an_activity_that_waits_for_the_member_says_so_and_no_count_or_time() {
        let mut activity = ToolActivity {
            tool_label: "The Compiler",
            progress: Some((48, 48)),
            elapsed: Duration::from_secs(72),
            waiting: true,
        };
        assert_eq!(activity.text(), "The Compiler · waiting for you");
        activity.waiting = false;
        assert_eq!(activity.text(), "The Compiler · 48/48 · 01:12");
    }

    #[test]
    fn a_run_past_an_hour_goes_on_in_minutes() {
        assert_eq!(elapsed_text(Duration::from_secs(62 * 60 + 5)), "62:05");
    }

    #[test]
    fn the_clock_asks_for_a_frame_at_the_next_whole_second_never_at_once() {
        for (elapsed, delay) in [(72_300, 700), (72_000, 1000)] {
            assert_eq!(
                until_next_second(Duration::from_millis(elapsed)),
                Duration::from_millis(delay),
                "{elapsed} ms"
            );
        }
    }

    #[test]
    fn an_installed_update_reads_as_ready_with_the_offers_icon_and_details() {
        let ready = ShellCondition::UpdateReady {
            version: "0.0.2".to_owned(),
        };
        let offer = ShellCondition::UpdateAvailable {
            version: "0.0.2".to_owned(),
        };
        assert_eq!(ready.text(), "Update ready: v0.0.2");
        assert_eq!(
            ready.tooltip(),
            "Unlimited Tool Works v0.0.2 pre-alpha is installed. Restart to start using it."
        );
        assert_eq!(ready.icon(), offer.icon());
        assert!(
            offer.action().is_some(),
            "the premise: the offer has Details"
        );
        assert_eq!(ready.action(), offer.action());
    }

    #[test]
    fn the_offers_tooltip_names_the_app_and_the_version() {
        let offer = ShellCondition::UpdateAvailable {
            version: "0.0.2".to_owned(),
        };
        assert_eq!(
            offer.tooltip(),
            "Unlimited Tool Works v0.0.2 pre-alpha is out."
        );
    }
}
