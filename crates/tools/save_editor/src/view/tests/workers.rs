//! The view's workers: each hands its answer over on its own thread, while
//! the window may be idle.

use super::comparator::pick;
use super::*;

// A worker that has its answer asks for a frame, and that frame takes the
// answer: without it an idle window would show it only at the next move of
// the pointer. The three are started one after the other on one save, a
// player's Cards used, his team's medals and the Comparator's comparison.
#[test]
fn a_workers_answer_asks_for_the_frame_that_takes_it() {
    let (mut view, mut window) = open_734_with("workers_wake", &[73401], 183);
    // The requests made on a worker's thread: the window's own frames ask
    // for others.
    let (asked, asks) = crossbeam_channel::unbounded();
    let window_thread = std::thread::current().id();
    window.ctx.set_repaint_observer(move |_| {
        if std::thread::current().id() != window_thread {
            asked.send(()).expect("the test holds the receiver");
        }
    });
    let answered = |window: &mut Headless,
                    view: &mut SaveView,
                    what: &str,
                    landed: &dyn Fn(&SaveView) -> bool| {
        asks.recv_timeout(Duration::from_secs(120))
            .unwrap_or_else(|_| panic!("{what}: the worker asked for no frame"));
        draw(window, view);
        assert!(landed(view), "{what}: the frame asked for took no answer");
        assert!(asks.is_empty(), "premise: no other worker is running");
    };

    draw(&mut window, &mut view);
    answered(&mut window, &mut view, "Cards used", &|view| {
        view.cards.pending.is_none() && view.cards.result.is_some()
    });

    open_team_view(&mut window, &mut view, 734);
    answered(&mut window, &mut view, "the medals", &|view| {
        view.medals.pending.is_none() && view.medals.result.is_some()
    });

    view.panel = Some(Panel::Comparator);
    draw(&mut window, &mut view);
    let second = fixture(PesVersion::Pes17, "workers_wake_second");
    pick(&mut window, &mut view, second);
    answered(&mut window, &mut view, "the comparison", &|view| {
        let comparison = &view.comparator.comparison;
        comparison.pending.is_none() && comparison.result.is_some()
    });
}
