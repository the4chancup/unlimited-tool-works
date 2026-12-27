//! The view's workers: each hands its answer over on its own thread, while
//! the window may be idle.

use super::comparator::pick;
use super::*;

/// The frames asked for on a worker's thread, from now on: the window's own
/// frames ask for others.
fn workers_asks(window: &Headless) -> crossbeam_channel::Receiver<()> {
    let (asked, asks) = crossbeam_channel::unbounded();
    let window_thread = std::thread::current().id();
    window.ctx.set_repaint_observer(move |_| {
        if std::thread::current().id() != window_thread {
            asked.send(()).expect("the test holds the receiver");
        }
    });
    asks
}

/// Waits for `what`'s worker to ask for its frame.
fn wait_for_ask(asks: &crossbeam_channel::Receiver<()>, what: &str) {
    asks.recv_timeout(Duration::from_secs(120))
        .unwrap_or_else(|_| panic!("{what}: the worker asked for no frame"));
}

// A worker that has its answer asks for a frame, and that frame takes the
// answer: without it an idle window would show it only at the next move of
// the pointer. The three are started one after the other on one save, a
// player's Cards used, his team's medals and the Comparator's comparison.
#[test]
fn a_workers_answer_asks_for_the_frame_that_takes_it() {
    let (mut view, mut window) = open_734_with("workers_wake", &[73401], 183);
    let asks = workers_asks(&window);
    let answered = |window: &mut Headless,
                    view: &mut SaveView,
                    what: &str,
                    landed: &dyn Fn(&SaveView) -> bool| {
        wait_for_ask(&asks, what);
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

// The same of the Live AATF check and of the portraits. The portraits are
// asked for as the pitch asks, but outside it: drawn, it would ask for the
// game's own images too.
#[test]
fn live_aatf_and_a_portrait_ask_for_the_frame_that_shows_them() {
    let (mut view, mut window) = open_734_with("workers_wake_live", &[73401], 183);
    let asks = workers_asks(&window);

    // Appearance, which starts no worker of its own.
    view.page = PlayerScreen::Appearance;
    view.live_aatf = true;
    draw(&mut window, &mut view);
    wait_for_ask(&asks, "Live AATF");
    draw(&mut window, &mut view);
    assert!(
        view.live.check.pending.is_none() && view.live.check.result.is_some(),
        "the frame asked for took the check's answer"
    );
    assert!(asks.is_empty(), "premise: no other worker is running");

    let folder = crate::test_support::scratch("workers_wake_portrait");
    super::tactics::game_portraits(&folder, 73401);
    view.select_portraits(&window.ctx, &folder, PesVersion::Pes17);
    view.portraits.textures(&window.ctx, &[Some(73401)]);
    wait_for_ask(&asks, "the portrait");
    view.portraits.textures(&window.ctx, &[Some(73401)]);
    assert!(
        matches!(view.portraits.answered(73401), Some(Some(_))),
        "the frame asked for took the portrait"
    );
}
