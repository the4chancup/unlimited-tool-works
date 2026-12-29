//! Watching a folder, or one file: a tool that lists a folder's exports lists them again once the
//! folder has changed and the changes have stopped.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};

/// How long a changed folder must stay unchanged before it is read again. Copying an export in
/// or unpacking one makes a long run of changes, and a read in the middle finds half of it.
const QUIET: Duration = Duration::from_secs(1);

/// What has happened in a watched folder since its watch began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderChange {
    /// Nothing has changed.
    None,
    /// Something changed under a second ago. The folder is [`FolderChange::Settled`] after this
    /// long, unless it changes again.
    Settling(Duration),
    /// Something changed, and nothing has for a second since: the folder is ready to be read.
    Settled,
}

/// A watch over a folder and everything under it, the folder's own making, removal or renaming
/// included, or over one file ([`FolderWatch::of_file`]).
/// It tells that something changed and not what, since its caller reads the folder again. Files
/// being read count as no change, or reading the folder would ask for another read.
///
/// The watch ends when it is dropped. To forget the changes seen so far, a caller about to read
/// the folder makes a new watch first, so a change made during the read is seen by that one.
pub struct FolderWatch {
    /// When the last change was seen; `None` before the first.
    last_change: Arc<Mutex<Option<Instant>>>,
    /// Holds the system's watch open.
    _watcher: RecommendedWatcher,
}

/// What cannot be watched: a folder when neither it nor its parent exists, a file when its folder
/// does not, and either when the system refused the watch.
#[derive(Debug, thiserror::Error)]
#[error("cannot watch {}: {source}", path.display())]
pub struct WatchError {
    path: PathBuf,
    source: notify::Error,
}

impl FolderWatch {
    /// Watches `folder`. While it is missing, its making is the one change seen, and the caller
    /// then makes a new watch as after any other. `wake` is called at each change, on a thread of
    /// the watch's own, so that a window asleep until its next input asks
    /// [`FolderWatch::change`] again.
    pub fn new(folder: &Path, wake: impl Fn() + Send + 'static) -> Result<FolderWatch, WatchError> {
        FolderWatch::start(folder, is_beside, wake, |watcher| {
            // Windows reports a folder's renaming to its parent's watch alone, and a folder
            // sent to the Recycle Bin is renamed into it. A parent that cannot be watched
            // costs that one change. It comes first, so that a missing folder made
            // while this runs is seen.
            let parent_watched = folder.parent().is_some_and(|parent| {
                let watched = watcher.watch(parent, RecursiveMode::NonRecursive);
                watched.is_ok()
            });
            match watcher.watch(folder, RecursiveMode::Recursive) {
                Err(_) if parent_watched && !folder.exists() => Ok(()),
                watched => watched,
            }
        })
    }

    /// Watches `file` alone, `wake` called as for a folder's: its making when it is missing, a
    /// change of what it holds, its removal, another file renamed onto it. Its folder has to be
    /// there, and what else that folder holds counts for nothing.
    pub fn of_file(
        file: &Path,
        wake: impl Fn() + Send + 'static,
    ) -> Result<FolderWatch, WatchError> {
        // Not the file itself, whose watch would stay on the one that a rename replaced.
        let folder = file.parent().unwrap_or(file);
        FolderWatch::start(file, is_of_others, wake, |watcher| {
            watcher.watch(folder, RecursiveMode::NonRecursive)
        })
    }

    /// The watch over `path` that `begin` begins, an event being none of its changes when
    /// `is_other` says so.
    fn start(
        path: &Path,
        is_other: fn(&Event, &Path) -> bool,
        wake: impl Fn() + Send + 'static,
        begin: impl FnOnce(&mut RecommendedWatcher) -> notify::Result<()>,
    ) -> Result<FolderWatch, WatchError> {
        let last_change = Arc::new(Mutex::new(None));
        let seen = Arc::clone(&last_change);
        let watched = path.to_owned();
        let on_event = move |reported: notify::Result<Event>| {
            if is_change(&reported, &watched, is_other) {
                *seen.lock().unwrap() = Some(Instant::now());
                wake();
            }
        };
        // `CORE` leaves out the events of files being opened, read and closed.
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        RecommendedWatcher::new(on_event, config)
            .and_then(|mut watcher| {
                begin(&mut watcher)?;
                Ok(FolderWatch {
                    last_change,
                    _watcher: watcher,
                })
            })
            .map_err(|source| WatchError {
                path: path.to_owned(),
                source,
            })
    }

    /// What has happened in the folder, as of `now`.
    pub fn change(&self, now: Instant) -> FolderChange {
        FolderWatch::change_of_any(std::slice::from_ref(self), now)
    }

    /// What has happened, as of `now`, in all that `watches` watch: a change to any of it starts
    /// the second again.
    pub fn change_of_any(watches: &[FolderWatch], now: Instant) -> FolderChange {
        let changes = watches
            .iter()
            .filter_map(|watch| *watch.last_change.lock().unwrap());
        let last = changes.max();
        last.map_or(FolderChange::None, |last| settled(last, now))
    }
}

/// Whether what the system reported is a change of `watched`, a folder or a file: `is_other` says
/// which events are about what stands beside it. An error counts as a change: it says that some
/// may have been missed.
fn is_change(
    reported: &notify::Result<Event>,
    watched: &Path,
    is_other: fn(&Event, &Path) -> bool,
) -> bool {
    reported.as_ref().map_or(true, |event| {
        !is_folder_update(event) && !is_other(event, watched)
    })
}

/// Whether `event` is an update of a folder itself, its modified time above all, and no rename.
/// What changed inside the folder is reported by itself, and Windows may report the folder's new
/// time only once something lists the folder. Counted as a change, reading a folder just
/// written would ask for it to be read again.
fn is_folder_update(event: &Event) -> bool {
    match event.kind {
        EventKind::Modify(ModifyKind::Name(_)) => false,
        EventKind::Modify(_) => event.paths.iter().any(|path| path.is_dir()),
        _ => false,
    }
}

/// Whether `event` is only about what stands beside `folder` in its parent, which is watched for
/// `folder` itself. An event that names no path is about the watch: it may have missed changes.
fn is_beside(event: &Event, folder: &Path) -> bool {
    let beside = |path: &PathBuf| path != folder && path.parent() == folder.parent();
    !event.paths.is_empty() && event.paths.iter().all(beside)
}

/// Whether `event` is only about what stands beside `file` in its folder, which is watched for
/// `file` alone. Only the names are compared, since there is one folder, and whatever their case:
/// a setting may spell the name another way than the disk does. An event that names no path is
/// about the watch, as in [`is_beside`].
fn is_of_others(event: &Event, file: &Path) -> bool {
    let name = file.file_name().unwrap_or(OsStr::new(""));
    let is_file = |path: &PathBuf| {
        path.file_name()
            .is_some_and(|other| other.eq_ignore_ascii_case(name))
    };
    !event.paths.is_empty() && !event.paths.iter().any(is_file)
}

/// Whether a folder last changed at `last` has been quiet for long enough at `now`.
fn settled(last: Instant, now: Instant) -> FolderChange {
    match QUIET.saturating_sub(now.saturating_duration_since(last)) {
        Duration::ZERO => FolderChange::Settled,
        left => FolderChange::Settling(left),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::{Receiver, channel};

    use super::*;

    /// How long a test waits for the system to report a change, only so that it cannot hang.
    const REPORTED: Duration = Duration::from_secs(120);

    /// An exports folder of the test's own, holding one export with one file in a player's
    /// folder.
    fn exports_folder(name: &str) -> PathBuf {
        let folder = test_scratch::fresh(&test_scratch::build_folder(), name);
        fs::create_dir_all(folder.join("co Full/Players/05 - Hibiki")).unwrap();
        fs::write(folder.join(FILE), "before").unwrap();
        folder
    }

    const FILE: &str = "co Full/Players/05 - Hibiki/face.dds";

    /// A watch over `folder`, and what receives a message at each of its wakes.
    fn watched(folder: &Path) -> (FolderWatch, Receiver<()>) {
        let (wake, wakes) = waker();
        (FolderWatch::new(folder, wake).unwrap(), wakes)
    }

    /// A watch's wake, and what receives a message at each call of it.
    fn waker() -> (impl Fn() + Send + 'static, Receiver<()>) {
        let (woken, wakes) = channel();
        let wake = move || {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "a late report may come once the test and its receiver are gone"
            )]
            let _ = woken.send(());
        };
        (wake, wakes)
    }

    #[test]
    fn a_folder_settles_one_second_after_its_last_change() {
        let last = Instant::now();
        let after = |millis| settled(last, last + Duration::from_millis(millis));
        assert_eq!(after(0), FolderChange::Settling(Duration::from_secs(1)));
        assert_eq!(after(999), FolderChange::Settling(Duration::from_millis(1)));
        assert_eq!(after(1000), FolderChange::Settled);
        assert_eq!(after(5000), FolderChange::Settled);
    }

    /// A folder's own update is told from what changed inside it, whatever system reports it.
    #[test]
    fn a_folder_s_own_update_alone_is_set_apart() {
        use notify::event::{CreateKind, DataChange, MetadataKind, RenameMode};
        let folder = exports_folder("folder_watch_update");
        let time = ModifyKind::Metadata(MetadataKind::WriteTime);
        let rename = ModifyKind::Name(RenameMode::To);
        for (kind, at, expected) in [
            (EventKind::Modify(ModifyKind::Any), "co Full", true),
            (EventKind::Modify(time), "co Full", true),
            (EventKind::Modify(ModifyKind::Any), FILE, false),
            (
                EventKind::Modify(ModifyKind::Data(DataChange::Any)),
                FILE,
                false,
            ),
            (EventKind::Modify(rename), "co Full", false),
            (EventKind::Create(CreateKind::Folder), "co Full", false),
        ] {
            let event = Event::new(kind).add_path(folder.join(at));
            assert_eq!(is_folder_update(&event), expected, "{kind:?}, {at}");
        }
    }

    /// The watch's thread may see a change after its caller took the time.
    #[test]
    fn a_change_seen_after_now_is_settling() {
        let now = Instant::now();
        assert_eq!(
            settled(now + Duration::from_millis(5), now),
            FolderChange::Settling(QUIET)
        );
    }

    #[test]
    fn each_kind_of_change_deep_in_the_folder_wakes_and_settles() {
        type Change = fn(&Path);
        let changes: [(&str, Change); 7] = [
            ("written", |folder| {
                fs::write(folder.join(FILE), "after").unwrap();
            }),
            ("added", |folder| {
                fs::write(folder.join("co Full/Players/05 - Hibiki/boots.dds"), "new").unwrap();
            }),
            ("renamed", |folder| {
                fs::rename(folder.join("co Full"), folder.join("co Midcup")).unwrap();
            }),
            ("deleted", |folder| {
                fs::remove_file(folder.join(FILE)).unwrap();
            }),
            ("folder_added", |folder| {
                fs::create_dir(folder.join("co Full/Kits")).unwrap();
            }),
            ("itself_deleted", |folder| {
                fs::remove_dir_all(folder).unwrap();
            }),
            ("itself_moved", |folder| {
                let bin = test_scratch::fresh(&test_scratch::build_folder(), "folder_watch_bin");
                fs::rename(folder, bin.join("exports")).unwrap();
            }),
        ];
        for (name, change) in changes {
            let folder = exports_folder(&format!("folder_watch_{name}"));
            let (watch, wakes) = watched(&folder);
            let before = Instant::now();
            assert_eq!(watch.change(before), FolderChange::None, "{name}");
            change(&folder);
            wakes
                .recv_timeout(REPORTED)
                .unwrap_or_else(|_| panic!("{name}: the change was never reported"));
            let settling = FolderChange::Settling(QUIET);
            assert_eq!(watch.change(before), settling, "{name}");
            // Any later report of the same change comes long before this.
            let later = before + Duration::from_secs(3600);
            assert_eq!(watch.change(later), FolderChange::Settled, "{name}");
        }
    }

    /// An export being copied in is one change after another.
    #[test]
    fn the_quiet_second_starts_again_at_each_change() {
        let folder = exports_folder("folder_watch_again");
        let (watch, wakes) = watched(&folder);
        fs::write(folder.join(FILE), "after").unwrap();
        wakes
            .recv_timeout(REPORTED)
            .expect("the first change was never reported");
        let between = Instant::now();
        fs::write(folder.join("co Full/Players/05 - Hibiki/boots.dds"), "new").unwrap();
        // The whole second is left as of `between` only once a change after it has counted.
        while watch.change(between) != FolderChange::Settling(QUIET) {
            wakes
                .recv_timeout(REPORTED)
                .expect("the second change never counted");
        }
    }

    #[test]
    fn the_quiet_second_of_two_watches_starts_at_the_last_change_to_either() {
        let folder = exports_folder("folder_watch_either");
        let watches = ["co Full", "co Full/Players"].map(|at| watched(&folder.join(at)).0);
        let first = Instant::now();
        let last = first + Duration::from_millis(600);
        let at =
            |millis| FolderWatch::change_of_any(&watches, first + Duration::from_millis(millis));
        assert_eq!(at(0), FolderChange::None);
        for (one, other) in [(Some(first), Some(last)), (Some(last), Some(first))] {
            *watches[0].last_change.lock().unwrap() = one;
            *watches[1].last_change.lock().unwrap() = other;
            assert_eq!(at(1500), FolderChange::Settling(Duration::from_millis(100)));
            assert_eq!(at(1600), FolderChange::Settled);
        }
        *watches[1].last_change.lock().unwrap() = None;
        assert_eq!(at(1600), FolderChange::Settled, "the other never changed");
    }

    #[test]
    fn a_file_s_watch_sees_it_made_changed_replaced_and_deleted() {
        type Change = fn(&Path);
        let changes: [(&str, bool, Change); 4] = [
            ("made", false, |file| fs::write(file, "new").unwrap()),
            ("changed", true, |file| fs::write(file, "after").unwrap()),
            ("replaced", true, |file| {
                let beside = file.with_file_name(".teams_list.txt-1.tmp");
                fs::write(&beside, "after").unwrap();
                fs::rename(&beside, file).unwrap();
            }),
            ("deleted", true, |file| fs::remove_file(file).unwrap()),
        ];
        for (name, is_there, change) in changes {
            let folder = exports_folder(&format!("file_watch_{name}"));
            let file = folder.join("teams_list.txt");
            if is_there {
                fs::write(&file, "before").unwrap();
            }
            // The setting may spell the name another way than the disk does.
            let (wake, wakes) = waker();
            let watch = FolderWatch::of_file(&folder.join("Teams_List.txt"), wake).unwrap();
            assert_eq!(watch.change(Instant::now()), FolderChange::None, "{name}");
            change(&file);
            wakes
                .recv_timeout(REPORTED)
                .unwrap_or_else(|_| panic!("{name}: the change was never reported"));
            assert_ne!(watch.change(Instant::now()), FolderChange::None, "{name}");
        }
    }

    #[test]
    fn what_stands_beside_a_watched_file_and_reading_it_count_for_nothing() {
        let folder = exports_folder("file_watch_beside");
        let file = folder.join("teams_list.txt");
        fs::write(&file, "before").unwrap();
        let (wake, wakes) = waker();
        let watch = FolderWatch::of_file(&file, wake).unwrap();
        let beside = folder.join(".teams_list.txt-1.tmp");
        fs::write(&beside, "").unwrap();
        fs::remove_file(&beside).unwrap();
        fs::write(folder.join("settings.toml"), "written").unwrap();
        fs::write(folder.join(FILE), "after").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"before");
        // waitbound: a window in which no wake must come; a report takes milliseconds.
        assert!(wakes.recv_timeout(Duration::from_millis(500)).is_err());
        assert_eq!(watch.change(Instant::now()), FolderChange::None);
        assert!(!is_of_others(&Event::new(EventKind::Other), &file));
    }

    #[test]
    fn an_error_of_the_system_s_watch_is_a_change() {
        let missed = Err(notify::Error::generic("the watch's queue is full"));
        assert!(is_change(&missed, Path::new("exports"), is_beside));
    }

    /// The folder was written just before, as when a change has the exports read again.
    #[test]
    fn reading_the_folder_is_no_change() {
        let folder = exports_folder("folder_watch_read");
        let (watch, wakes) = watched(&folder);
        for listed in [
            "",
            "co Full",
            "co Full/Players",
            "co Full/Players/05 - Hibiki",
        ] {
            let entries = fs::read_dir(folder.join(listed)).unwrap();
            assert_eq!(entries.count(), 1, "{listed}");
        }
        assert_eq!(fs::read(folder.join(FILE)).unwrap(), b"before");
        // waitbound: a window in which no wake must come; a report takes milliseconds.
        assert!(wakes.recv_timeout(Duration::from_millis(500)).is_err());
        assert_eq!(watch.change(Instant::now()), FolderChange::None);
    }

    #[test]
    fn a_change_beside_the_folder_is_no_change() {
        let folder = exports_folder("folder_watch_beside").join("co Full");
        let other = folder.with_file_name("rr Full");
        fs::create_dir(&other).unwrap();
        let (watch, wakes) = watched(&folder);
        fs::write(folder.with_file_name("settings.toml"), "written").unwrap();
        fs::write(other.join("settings.toml"), "written").unwrap();
        fs::rename(&other, folder.with_file_name("rr Midcup")).unwrap();
        // waitbound: a window in which no wake must come; a report takes milliseconds.
        assert!(wakes.recv_timeout(Duration::from_millis(500)).is_err());
        assert_eq!(watch.change(Instant::now()), FolderChange::None);
        let missed_some = Event::new(EventKind::Other);
        let of_the_folder = missed_some.clone().add_path(folder.clone());
        assert!(!is_beside(&missed_some, &folder) && !is_beside(&of_the_folder, &folder));
        // Linux also reports a rename in place as one event that names both.
        let renamed = of_the_folder.add_path(folder.with_file_name("co Midcup"));
        assert!(!is_beside(&renamed, &folder));
    }

    #[test]
    fn a_missing_folder_is_watched_for_being_made() {
        let parent = exports_folder("folder_watch_to_make");
        let missing = parent.join("old_exports");
        let (watch, wakes) = watched(&missing);
        fs::create_dir(parent.join("exports")).unwrap();
        // waitbound: a window in which no wake must come; a report takes milliseconds.
        assert!(wakes.recv_timeout(Duration::from_millis(500)).is_err());
        assert_eq!(watch.change(Instant::now()), FolderChange::None);

        fs::create_dir(&missing).unwrap();
        wakes
            .recv_timeout(REPORTED)
            .expect("the folder's making was never reported");
        assert_ne!(watch.change(Instant::now()), FolderChange::None);
    }

    #[test]
    fn a_folder_missing_with_its_parent_is_refused_by_name() {
        let missing = exports_folder("folder_watch_missing").join("gone/exports");
        let error = FolderWatch::new(&missing, || {}).err().unwrap();
        let shown = error.to_string();
        let named = format!("cannot watch {}: ", missing.display());
        assert!(shown.starts_with(&named), "{shown}");
    }
}
