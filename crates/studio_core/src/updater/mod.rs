//! The update check: whether a newer release is out, and what the offer keeps
//! of it. The window checks when it starts and again every `CHECK_PERIOD`
//! while it stays open, and a tool command once per run, taking the reply
//! when its run is over. Each check runs on a thread of its own, so no frame
//! and no command's work waits on the network (`start_check`). The check
//! reads the newest release by semver out of the fetched body
//! (`newest_release`), and offers it when it is newer than the built version
//! and not the skipped one (`offers`). The `Release` the offer
//! keeps (notes, page URL and assets) feeds the Details dialog and the
//! download. "Update now" is `install`: it downloads the release's archive,
//! checks it, unpacks it and swaps it in (`install` and `swap`). Native only:
//! the browser build has no binary to swap and no settings file.

mod install;
mod swap;

#[cfg(test)]
pub(crate) use install::test_bundle;
pub(crate) use install::{InstallError, OpenUrl, ProgramStamp, Progress, install};
#[cfg(test)]
pub(crate) use swap::SwapStep;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, bounded};
use semver::Version;
use serde::Deserialize;
use thiserror::Error;

use crate::shell::version_label_of;

/// The releases list the check reads: `per_page=100`, GitHub's most per page.
/// The page mixes every release line, so the other lines' releases (the side
/// line's `pes14-v` tags) and any release whose tag is not this line's can push
/// this line's newest release off it.
const RELEASES_URL: &str =
    "https://api.github.com/repos/the4chancup/unlimited-tool-works/releases?per_page=100";

/// The prefix every release tag of this line carries before its semver
/// (`v0.0.2` on main). A side line sets its own, so the check offers each
/// build only its own line's releases; the rest is `docs/RUNBOOK.md`
/// "Releasing a side line".
pub const TAG_PREFIX: &str = "v";

/// The environment variable that replaces `RELEASES_URL`: the end-to-end
/// test's hook, so a test build reads a list served from this PC or a test
/// repository instead of the releases members read.
const RELEASES_URL_VARIABLE: &str = "UTW_RELEASES_URL";

/// The whole check's budget: a list unanswered within it is a failed check,
/// which shows nothing.
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

/// A release's downloadable file: its name, the URL it downloads from and its
/// size in bytes.
#[derive(Debug)]
struct ReleaseAsset {
    /// The asset's file name, which the download picks the platform's archive by.
    name: String,
    /// The URL the file downloads from.
    download_url: String,
    /// The file's size in bytes.
    size: u64,
}

/// A release from the repository's releases list: its version parsed out of
/// the tag (`TAG_PREFIX` and a semver), its notes (`body`), its page URL and
/// its assets. The offer keeps it whole: the Details dialog shows the notes
/// and opens the page, the download picks an asset.
#[derive(Debug)]
pub struct Release {
    /// The tag's semver, its `TAG_PREFIX` stripped.
    pub version: Version,
    /// The release's notes, shown as Markdown in the Details dialog.
    pub(crate) notes: String,
    /// The release's page on GitHub, the "Open release page" target.
    pub(crate) page_url: String,
    /// Its downloadable files.
    assets: Vec<ReleaseAsset>,
}

/// The releases list's entries as GitHub returns them: every field but the
/// tag passes through to `Release` unchanged.
#[derive(Deserialize)]
struct RawRelease {
    /// The git tag the release was published from: `TAG_PREFIX` and a semver
    /// for this line's releases (`v0.0.2` on main), another shape for the rest
    /// (`nightly`).
    tag_name: String,
    /// The release's notes; GitHub writes `null` for a release without any.
    body: Option<String>,
    /// The release's page on GitHub.
    html_url: String,
    /// Its downloadable files.
    assets: Vec<RawAsset>,
}

/// One asset of `RawRelease`, named as GitHub names it.
#[derive(Deserialize)]
struct RawAsset {
    /// The file's name.
    name: String,
    /// The URL it downloads from.
    browser_download_url: String,
    /// Its size in bytes.
    size: u64,
}

/// `raw` as a `Release`, or `None` when its tag is not `TAG_PREFIX` followed
/// by a semver: `v0.0.2` parses on main, `nightly` does not.
fn release(raw: RawRelease) -> Option<Release> {
    let version = raw
        .tag_name
        .strip_prefix(TAG_PREFIX)?
        .parse::<Version>()
        .ok()?;
    Some(Release {
        version,
        notes: raw.body.unwrap_or_default(),
        page_url: raw.html_url,
        assets: raw
            .assets
            .into_iter()
            .map(|asset| ReleaseAsset {
                name: asset.name,
                download_url: asset.browser_download_url,
                size: asset.size,
            })
            .collect(),
    })
}

/// Why a check failed: the releases list could not be fetched, or a fetched
/// body did not parse. A failed check shows nothing; the shell logs it.
#[derive(Debug, Error)]
pub enum UpdateError {
    /// The GET failed (offline, rate-limited, a refused certificate) or the
    /// body could not be read.
    #[error("the releases list could not be fetched: {0}")]
    Fetch(#[from] ureq::Error),
    /// The fetched body was not the releases list's JSON.
    #[error("the releases list did not parse: {0}")]
    Parse(#[from] serde_json::Error),
}

/// What the check asks the network for: the releases list's body.
/// `fetch_releases` is the real one; a test hands its own.
pub type Fetch = dyn Fn() -> Result<String, UpdateError> + Send + Sync;

/// The newest release in a fetched releases list: the highest tag of the
/// `TAG_PREFIX`-and-semver shape, pre-releases ordered as semver orders them
/// (`0.0.1-rc.2` under `0.0.1`). A tag of another shape is passed over;
/// `releases/latest` would skip a release marked Pre-release, which a 0.0.x
/// may be. `None` comes back when no tag parses.
///
/// Errors when `body` is not the list's JSON: a failed check, same as a
/// failed fetch.
pub fn newest_release(body: &str) -> Result<Option<Release>, UpdateError> {
    let releases: Vec<RawRelease> = serde_json::from_str(body)?;
    Ok(releases
        .into_iter()
        .filter_map(release)
        .max_by(|left, right| left.version.cmp(&right.version)))
}

/// Whether the offer is made for `release`: it is newer than `own`, the
/// built-in version, and not the version the member chose to skip
/// (`skipped_version`; a value that does not parse skips nothing).
pub(crate) fn offers(release: &Release, own: &Version, skipped: Option<&str>) -> bool {
    release.version > *own
        && skipped
            .and_then(|version| version.parse::<Version>().ok())
            .as_ref()
            != Some(&release.version)
}

/// The time between two of the open window's checks: the next check may
/// start this long after the last one ended, a failed one included.
pub(crate) const CHECK_PERIOD: Duration = Duration::from_secs(5 * 60);

/// A check's reply: the newest release (`None` when the list holds no
/// `TAG_PREFIX`-and-semver tag), or the check's failure.
pub type CheckReply = Result<Option<Release>, UpdateError>;

/// Starts the check on a thread of its own and returns the reply's channel:
/// `fetch`'s body parsed into the newest release (`newest_release`); one
/// send, then the thread is done. The window polls the receiver each frame
/// and passes its `egui_ctx`, which the send asks for a repaint so a finished
/// check does not wait on input. A tool command passes none: it takes the
/// reply once, when its run is over. The fetch is the caller's
/// (`fetch_releases` in the program, a fixture in the tests), so the check's
/// whole path runs in tests without the network.
pub fn start_check(fetch: Arc<Fetch>, egui_ctx: Option<&egui::Context>) -> Receiver<CheckReply> {
    let (tx, rx) = bounded(1);
    let repaint = egui_ctx.cloned();
    std::thread::spawn(move || {
        let outcome = fetch().and_then(|body| newest_release(&body));
        // One send, then the thread is done: a caller that dropped the
        // receiver (a window closed, a command over) left mid-check, and the
        // reply goes with it.
        if tx.send(outcome).is_ok() {
            if let Some(repaint) = repaint {
                repaint.request_repaint();
            }
        } else {
            log::debug!("the update check's reply had no receiver left");
        }
    });
    rx
}

/// The program's own version, the one a release must be newer than.
fn own_version() -> Version {
    env!("CARGO_PKG_VERSION")
        .parse()
        .expect("CARGO_PKG_VERSION is a semver triple; the workspace cannot build without one")
}

/// The line a tool command prints when its check found a release to offer
/// (`offers`, against the program's own version and `skipped`), or `None`
/// when it found none. A member who only runs commands in a terminal never sees
/// the status bar's offer, so the line tells them where to find it.
pub fn command_line_notice(newest: Option<&Release>, skipped: Option<&str>) -> Option<String> {
    notice_line(newest, &own_version(), skipped)
}

/// `command_line_notice` with the program's version given, so a test can set it.
fn notice_line(newest: Option<&Release>, own: &Version, skipped: Option<&str>) -> Option<String> {
    let release = newest.filter(|release| offers(release, own, skipped))?;
    Some(format!(
        "{} {} is out (you have {}). Start the program and click Update available to get it.",
        crate::APP_NAME,
        version_label_of(&release.version.to_string(), false),
        version_label_of(&own.to_string(), false),
    ))
}

/// The HTTP settings the check and the download share: rustls on `ring` as
/// the crypto provider, the system's certificate store and a `User-Agent`
/// GitHub answers to. Each caller adds its own timeouts.
fn agent_config() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::Rustls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .unversioned_rustls_crypto_provider(Arc::new(
                    rustls::crypto::ring::default_provider(),
                ))
                .build(),
        )
        .user_agent(concat!("unlimited-tool-works/", env!("CARGO_PKG_VERSION")))
}

/// The address the releases list is read from, given `UTW_RELEASES_URL`'s
/// value: the value when it is set and not empty, else `RELEASES_URL`.
fn releases_url(variable: Option<&str>) -> &str {
    variable
        .filter(|value| !value.is_empty())
        .unwrap_or(RELEASES_URL)
}

/// The real fetch: one GET of the releases list, with one global timeout. The
/// body is read with ureq's default cap: a release, its notes included, is a
/// few tens of kilobytes, so a page of 100 stays well under the cap's 10 MB.
/// `UTW_RELEASES_URL` is read at each call (`releases_url`).
pub fn fetch_releases() -> Result<String, UpdateError> {
    let agent = agent_config()
        .timeout_global(Some(FETCH_TIMEOUT))
        .build()
        .new_agent();
    let variable = std::env::var(RELEASES_URL_VARIABLE).ok();
    let mut response = agent.get(releases_url(variable.as_deref())).call()?;
    Ok(response.body_mut().read_to_string()?)
}

/// The bundle's program in the program's folder `bundle`: what an update
/// puts there, and what Restart now starts.
pub(crate) fn program_path(bundle: &Path) -> PathBuf {
    bundle.join(swap::exe_file_name())
}

/// The real download stream: one GET of `url`, its body read as it arrives.
/// The body is unbounded, where ureq's convenience readers stop at 10 MB,
/// under a release archive's size. No global timeout: a slow line takes
/// longer than `FETCH_TIMEOUT` over a whole archive, so the timeouts bound
/// the server's name lookup, the connection and each read instead, and a
/// download that stalls that long fails.
pub(crate) fn open_url(url: &str) -> Result<Box<dyn Read + Send>, ureq::Error> {
    let agent = agent_config()
        .timeout_resolve(Some(FETCH_TIMEOUT))
        .timeout_connect(Some(FETCH_TIMEOUT))
        .timeout_per_read(Some(FETCH_TIMEOUT))
        .build()
        .new_agent();
    let response = agent.get(url).call()?;
    Ok(Box::new(response.into_body().into_reader()))
}

/// The releases list the updater's and the shell's tests share: the `0.0.1`
/// release first, then `0.0.2` (GitHub's `prerelease` flag on, which
/// `releases/latest` would skip) and a `nightly` tag that is no semver last,
/// so the newest by semver is neither the first nor the last entry. The
/// release tags carry `TAG_PREFIX` (`v0.0.1`, `v0.0.2` on main).
#[cfg(test)]
pub(crate) fn releases_fixture() -> String {
    format!(
        r#"[
    {{
        "tag_name": "{TAG_PREFIX}0.0.1",
        "prerelease": false,
        "body": "The preview.\n",
        "html_url": "https://github.com/the4chancup/unlimited-tool-works/releases/tag/v0.0.1",
        "assets": []
    }},
    {{
        "tag_name": "{TAG_PREFIX}0.0.2",
        "prerelease": true,
        "body": "Fixes and **polish**.\n",
        "html_url": "https://github.com/the4chancup/unlimited-tool-works/releases/tag/v0.0.2",
        "assets": [
            {{
                "name": "unlimited-tool-works-0.0.2-windows.7z",
                "browser_download_url": "https://github.com/the4chancup/unlimited-tool-works/releases/download/v0.0.2/unlimited-tool-works-0.0.2-windows.7z",
                "size": 11234567
            }},
            {{
                "name": "unlimited-tool-works-0.0.2-linux.tar.gz",
                "browser_download_url": "https://github.com/the4chancup/unlimited-tool-works/releases/download/v0.0.2/unlimited-tool-works-0.0.2-linux.tar.gz",
                "size": 12345678
            }},
            {{
                "name": "SHA256SUMS.txt",
                "browser_download_url": "https://github.com/the4chancup/unlimited-tool-works/releases/download/v0.0.2/SHA256SUMS.txt",
                "size": 123
            }}
        ]
    }},
    {{
        "tag_name": "nightly",
        "prerelease": false,
        "body": null,
        "html_url": "https://github.com/the4chancup/unlimited-tool-works/releases/tag/nightly",
        "assets": []
    }}
]"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // ST-UPD-01
    #[test]
    fn the_newest_release_is_the_highest_semver_tag() {
        let release = newest_release(&releases_fixture())
            .expect("the fixture parses")
            .expect("a release is found");
        assert_eq!(release.version, Version::new(0, 0, 2));
        assert_eq!(release.notes, "Fixes and **polish**.\n");
        assert_eq!(
            release.page_url,
            "https://github.com/the4chancup/unlimited-tool-works/releases/tag/v0.0.2"
        );
        assert_eq!(release.assets.len(), 3);
        assert_eq!(
            release.assets[0].name,
            "unlimited-tool-works-0.0.2-windows.7z"
        );
        assert_eq!(
            release.assets[0].download_url,
            "https://github.com/the4chancup/unlimited-tool-works/releases/download/v0.0.2/unlimited-tool-works-0.0.2-windows.7z"
        );
        assert_eq!(release.assets[0].size, 11234567);
        assert_eq!(
            release.assets[1].name,
            "unlimited-tool-works-0.0.2-linux.tar.gz"
        );
        assert_eq!(release.assets[2].name, "SHA256SUMS.txt");
    }

    // ST-UPD-01
    #[test]
    fn another_lines_tags_are_passed_over() {
        let release = newest_release(&format!(
            r#"[
                {{"tag_name": "side-{TAG_PREFIX}9.9.9", "body": null, "html_url": "u", "assets": []}},
                {{"tag_name": "{TAG_PREFIX}0.0.2", "body": null, "html_url": "u", "assets": []}}
            ]"#
        ))
        .expect("the fixture parses")
        .expect("a release is found");
        assert_eq!(release.version, Version::new(0, 0, 2));
    }

    // ST-UPD-01
    #[test]
    fn the_offer_is_refused_for_the_skipped_version() {
        let release = newest_release(&releases_fixture())
            .expect("the fixture parses")
            .expect("a release is found");
        let own = Version::new(0, 0, 1);
        assert!(offers(&release, &own, None));
        assert!(
            offers(&release, &own, Some("0.0.3")),
            "a skip of another version still offers"
        );
        assert!(
            offers(&release, &own, Some("v0.0.2")),
            "a skip that does not parse skips nothing"
        );
        assert!(
            offers(&release, &own, Some("")),
            "an empty skip does not parse and skips nothing"
        );
        assert!(!offers(&release, &own, Some("0.0.2")));
    }

    // ST-UPD-01
    #[test]
    fn a_release_no_newer_than_the_build_is_not_offered() {
        let body = format!(
            r#"[{{"tag_name": "{TAG_PREFIX}0.0.1", "body": null, "html_url": "u", "assets": []}}]"#
        );
        let release = newest_release(&body)
            .expect("the fixture parses")
            .expect("a release is found");
        assert_eq!(release.version, Version::new(0, 0, 1), "the premise");
        assert!(!offers(&release, &Version::new(0, 0, 1), None));
    }

    // ST-UPD-01
    #[test]
    fn pre_releases_order_as_semver_orders_them() {
        let release = newest_release(&format!(
            r#"[
                {{"tag_name": "{TAG_PREFIX}0.0.1-rc.2", "body": null, "html_url": "u", "assets": []}},
                {{"tag_name": "{TAG_PREFIX}0.0.1-rc.1", "body": null, "html_url": "u", "assets": []}}
            ]"#
        ))
        .expect("the fixture parses")
        .expect("a release is found");
        assert_eq!(release.version.to_string(), "0.0.1-rc.2");

        let release = newest_release(&format!(
            r#"[
                {{"tag_name": "{TAG_PREFIX}0.0.1-rc.2", "body": null, "html_url": "u", "assets": []}},
                {{"tag_name": "{TAG_PREFIX}0.0.1", "body": null, "html_url": "u", "assets": []}}
            ]"#
        ))
        .expect("the fixture parses")
        .expect("a release is found");
        assert_eq!(
            release.version,
            Version::new(0, 0, 1),
            "a pre-release ranks under its release"
        );
    }

    // ST-CLI-05
    #[test]
    fn the_command_line_notice_names_a_release_the_offer_is_made_for() {
        let release = |version: &str| {
            newest_release(&format!(
                r#"[{{"tag_name": "{TAG_PREFIX}{version}", "body": null, "html_url": "u", "assets": []}}]"#
            ))
            .expect("the list parses")
        };
        let own = Version::new(0, 0, 2);
        for (case, newest, skipped, expected) in [
            (
                "newer",
                release("0.0.3"),
                None,
                Some(
                    "Unlimited Tool Works v0.0.3 pre-alpha is out (you have v0.0.2 pre-alpha). \
                     Start the program and click Update available to get it.",
                ),
            ),
            ("the same", release("0.0.2"), None, None),
            ("older", release("0.0.1"), None, None),
            ("skipped", release("0.0.3"), Some("0.0.3"), None),
            ("no release", None, None, None),
        ] {
            assert_eq!(
                notice_line(newest.as_ref(), &own, skipped).as_deref(),
                expected,
                "{case}"
            );
        }
        // The command's own form measures against the program's version: a release past any
        // version this crate will carry is offered, in the line `notice_line` gives for it.
        let far = release("999.0.0");
        let line = command_line_notice(far.as_ref(), None);
        assert_eq!(line, notice_line(far.as_ref(), &own_version(), None));
        assert!(
            line.is_some_and(|line| line.contains("v999.0.0")),
            "the line names the release"
        );
        assert_eq!(command_line_notice(None, None), None, "no release");
    }

    #[test]
    fn the_releases_list_is_read_from_the_variable_when_it_is_set() {
        for value in [None, Some("")] {
            assert_eq!(releases_url(value), RELEASES_URL, "{value:?}: the default");
        }
        assert!(
            RELEASES_URL.contains("per_page=100"),
            "the default URL asks for GitHub's most releases per page: {RELEASES_URL}"
        );
        assert_eq!(
            releases_url(Some("http://127.0.0.1:8000/releases.json")),
            "http://127.0.0.1:8000/releases.json",
            "set"
        );
    }
}
