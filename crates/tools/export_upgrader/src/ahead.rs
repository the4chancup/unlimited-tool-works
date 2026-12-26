//! Old exports read a few at a time and taken one by one in their order: by a run, which
//! writes each before it takes the next, and by the window's read of the list.

use std::collections::VecDeque;
use std::ops::ControlFlow;

/// The most exports held at once, the one being taken included. Reading an export takes
/// longer than writing it, so with three read during a write the next is mostly ready when
/// its turn comes. It stays small because a `.7z` is held in memory whole, decompressed.
const HELD: usize = 4;

/// Reads each of `exports` with `read`, each on a thread of its own and at most [`HELD`] at
/// once, and gives `take` each export with its result, in the order of `exports`. When `take`
/// breaks, no other export is taken or begun, and this returns once the reads already begun
/// have ended. A read's panic goes on in the caller.
pub(crate) fn read_ahead<E: Sync, T: Send>(
    exports: &[E],
    read: impl Fn(&E) -> T + Sync,
    mut take: impl FnMut(&E, T) -> ControlFlow<()>,
) {
    let read = &read;
    std::thread::scope(|scope| {
        let mut waiting = exports.iter();
        let mut held = VecDeque::with_capacity(HELD);
        loop {
            while held.len() < HELD
                && let Some(export) = waiting.next()
            {
                held.push_back((export, scope.spawn(move || read(export))));
            }
            let Some((export, reading)) = held.pop_front() else {
                return;
            };
            let result = reading
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            if take(export, result).is_break() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    /// `count` paths named by their place, `"0"` first.
    fn numbered(count: usize) -> Vec<PathBuf> {
        (0..count)
            .map(|number| PathBuf::from(number.to_string()))
            .collect()
    }

    #[test]
    fn four_are_read_at_once_and_taken_in_order_though_the_later_ones_end_first() {
        let (later_ends, first_waits) = crossbeam_channel::bounded(3);
        let mut taken = Vec::new();
        read_ahead(
            &numbered(9),
            |path| {
                let result = format!("read {}", path.display());
                match path.to_str() {
                    Some("0") => {
                        for _ in 0..3 {
                            first_waits
                                .recv_timeout(Duration::from_secs(120))
                                .expect("three others are read while the first still is");
                        }
                    }
                    Some("1" | "2" | "3") => later_ends.send(()).expect("the first read waits"),
                    _ => {}
                }
                result
            },
            |path, result| {
                taken.push((path.to_path_buf(), result));
                ControlFlow::Continue(())
            },
        );
        let expected: Vec<_> = numbered(9)
            .into_iter()
            .map(|path| {
                let result = format!("read {}", path.display());
                (path, result)
            })
            .collect();
        assert_eq!(taken, expected);
    }

    #[test]
    fn a_break_takes_no_other_export_and_leaves_three_read_past_it() {
        let begun = AtomicUsize::new(0);
        let mut taken = 0;
        read_ahead(
            &numbered(9),
            |_| begun.fetch_add(1, Ordering::SeqCst),
            |_, _| {
                taken += 1;
                if taken == 2 {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            },
        );
        assert_eq!((taken, begun.into_inner()), (2, 5));
    }

    #[test]
    #[should_panic(expected = "the third export's read")]
    fn a_read_s_panic_goes_on_in_the_caller() {
        read_ahead(
            &numbered(4),
            |path| assert_ne!(path, Path::new("2"), "the third export's read"),
            |_, ()| ControlFlow::Continue(()),
        );
    }
}
