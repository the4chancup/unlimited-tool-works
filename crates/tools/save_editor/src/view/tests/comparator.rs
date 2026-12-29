//! The comparator panel's tests (SE-GUI-13): the pick and its refusals, the
//! rows in the views' terms, the scope toggles and the team filter, the
//! only-in heads, the click's selection, the `Comparing…` mark and
//! Export.

use std::path::PathBuf;

use pes_savefile::ops::compare::DiffScope;

use super::*;

use crate::test_support::{
    TEST_SALT, assert_write_refused, assert_wrote_and_kept, cli_stdout, steps_with,
};
use crate::view::comparator::Line;

/// The PES 17 fixture with `edit` applied, written under `dir` as `name`:
/// the picked save the dialog stub returns.
pub(super) fn picked_save(dir: &Path, name: &str, edit: impl FnOnce(&mut EditFile)) -> PathBuf {
    let mut file =
        EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).expect("the fixture loads");
    edit(&mut file);
    let path = dir.join(name);
    std::fs::write(&path, file.to_bytes(&TEST_SALT).expect("the save writes")).unwrap();
    path
}

/// The test's scratch folder: the one the open save was written to.
pub(super) fn scratch_of(view: &SaveView) -> PathBuf {
    view.session
        .as_ref()
        .expect("an open save")
        .path()
        .parent()
        .expect("the scratch dir")
        .to_path_buf()
}

/// The comparator opened from the toolbar's Savefile menu: the
/// "Comparator…" item clicked, the next frame's node pairs returned.
fn open_comparator(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let nodes = draw(window, view);
    click(
        window,
        node_labeled(&nodes, Role::Button, &menu_label("Savefile")),
        view,
    );
    let nodes = draw(window, view);
    click(
        window,
        node_labeled(&nodes, Role::Button, "Comparator\u{2026}"),
        view,
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    pairs
}

/// One frame of the view, its node pairs.
fn draw_pairs(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    pairs
}

/// The Second save dropdown: the comparator window's topmost combo box, the
/// Team combo standing under it.
fn second_save_combo(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> &accesskit::Node {
    comparator_nodes(pairs)
        .into_iter()
        .filter(|node| node.role() == Role::ComboBox)
        .min_by(|a, b| {
            let top = |node: &&accesskit::Node| node.bounds().map_or(f64::MAX, |r| r.y0);
            top(a).partial_cmp(&top(b)).expect("ordered bounds")
        })
        .expect("the Second save dropdown")
}

/// The closed Second save dropdown's text.
fn second_save_text(window: &mut Headless, view: &mut SaveView) -> String {
    let pairs = draw_pairs(window, view);
    second_save_combo(&pairs)
        .value()
        .expect("the dropdown reads its pick")
        .to_owned()
}

/// The Team filter combo: the ComboBox sharing the ` Team ` caption's row —
/// the window's other combo is the Second save dropdown above it.
fn team_combo<'a>(nodes: &[&'a accesskit::Node]) -> &'a accesskit::Node {
    let caption = only(
        nodes
            .iter()
            .copied()
            .filter(|node| {
                node.role() == Role::Label
                    && node.value().is_some_and(|value| value.trim() == "Team")
            })
            .collect(),
        "the Team caption",
    );
    let row = caption.bounds().expect("the caption's bounds");
    only(
        nodes
            .iter()
            .copied()
            .filter(|node| {
                node.role() == Role::ComboBox
                    && node
                        .bounds()
                        .is_some_and(|bounds| bounds.y0 < row.y1 && bounds.y1 > row.y0)
            })
            .collect(),
        "the Team combo",
    )
}

/// The Second save list opened: its dropdown clicked, the next frame's
/// node pairs.
fn open_second_list(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let pairs = draw_pairs(window, view);
    let combo = second_save_combo(&pairs).clone();
    click(window, &combo, view);
    let pairs = draw_pairs(window, view);
    assert!(
        !popup_rows(&pairs).is_empty(),
        "the Second save list opened"
    );
    pairs
}

/// The Second save list's row labeled `label` clicked through AccessKit (a
/// popup row's bounds can sit outside the window, where a pointer click
/// lands on nothing), then a frame so the closing list is gone.
fn click_list_row(window: &mut Headless, view: &mut SaveView, label: &str) {
    let pairs = open_second_list(window, view);
    let (row, _) = only_borrowed(
        popup_rows(&pairs),
        |node| node.label() == Some(label),
        &format!("Second save list row {label:?}"),
    )
    .unwrap_or_else(|| panic!("no Second save list row {label:?}"));
    action_click(window, view, row);
    draw(window, view);
}

/// `path` stubbed as the Browse dialog's choice; the list's `Browse…` row
/// clicked.
fn browse(window: &mut Headless, view: &mut SaveView, path: PathBuf) {
    view.open_save_dialog = Box::new(move || Some(path.clone()));
    click_list_row(window, view, "Browse\u{2026}");
}

/// `browse` with discovery finding nothing, the list holding only what the
/// test's own recents add.
pub(super) fn pick(window: &mut Headless, view: &mut SaveView, path: PathBuf) {
    view.discover = Box::new(|_| Vec::new());
    browse(window, view, path);
}

/// `name` picked in the comparator's Team combo: the combo clicked, its
/// popup's `name` item picked through the AccessKit action — a popup
/// item's bounds sit outside the window, where a pointer click lands on
/// nothing.
fn pick_comparator_team(window: &mut Headless, view: &mut SaveView, name: &str) {
    // A pick's popup can still be open on the next call's first frame
    // (its close lands a frame after the item's action): click the combo
    // only until `name`'s item is drawn — clicking while it is open
    // closes it. Bounded, so a missing item fails rather than hangs.
    for _ in 0..10 {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        if let Some((item, _)) = only_pair(
            &pairs,
            |node| node.role() == Role::Button && node.label() == Some(name),
            &format!("the {name:?} team item"),
        ) {
            action_click(window, view, item);
            return;
        }
        let nodes = comparator_nodes(&pairs);
        click(window, team_combo(&nodes), view);
    }
    panic!("the Team combo never showed {name:?}")
}

/// Frames until the comparison's result lands, keyed to the session's
/// current revision, the picked session's and the scope. The run in
/// flight is taken, its reply — `comparator::compare` on this thread —
/// sent on a channel the test holds (`worker::Pending::held`, the AATF
/// checks' seam), so the test never waits on the worker's real thread,
/// which a loaded machine can starve past any bound. Only the run's
/// start is awaited, and a start is a frame's own work: a comparison
/// that never starts fails ("the comparison never ran") rather than
/// hangs, and one whose delivered reply never lands fails the same way
/// ("the comparison's reply never landed"). Returns the landing frame's
/// node pairs.
pub(super) fn compared(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let mut delivered = false;
    for _ in 0..30 {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let session = view.session.as_ref().expect("an open save");
        let key = crate::view::comparator::CompareKey {
            revision: session.revision(),
            picked: view
                .comparator
                .picked
                .as_ref()
                .expect("a picked save")
                .1
                .revision(),
            scope: view.comparator.scope,
        };
        let comparison = &view.comparator.comparison;
        if comparison.pending.is_none()
            && comparison
                .result
                .as_ref()
                .is_some_and(|(held, _)| *held == key)
        {
            return pairs;
        }
        if comparison
            .pending
            .as_ref()
            .is_some_and(|pending| pending.key == key)
        {
            delivered = true;
            let real = view
                .comparator
                .comparison
                .pending
                .take()
                .expect("pending above");
            let (held, sender) = worker::Pending::held(real.key.clone());
            let reply = crate::view::comparator::compare(
                view.comparator
                    .picked
                    .as_ref()
                    .expect("a picked save")
                    .1
                    .file(),
                session.file(),
                real.key.scope,
            );
            view.comparator.comparison.pending = Some(held);
            sender
                .send((real.key, reply))
                .expect("the held channel is open");
        }
    }
    if delivered {
        panic!("the comparison's reply never landed")
    }
    panic!("the comparison never ran")
}

/// The comparator window's nodes out of `pairs` (`frame_ids`' output).
fn comparator_nodes(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> Vec<&accesskit::Node> {
    nodes_in_window(pairs, "Comparator")
        .into_iter()
        .map(|(_, node)| node)
        .collect()
}

/// The comparator window's frame: its Window node's bounds out of `pairs`.
fn comparator_frame(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> accesskit::Rect {
    only(
        pairs
            .iter()
            .filter(|(_, node)| {
                node.role() == Role::Window
                    && node
                        .label()
                        .is_some_and(|label| label.starts_with("Comparator"))
            })
            .map(|(_, node)| node)
            .collect(),
        "the Comparator window",
    )
    .bounds()
    .expect("the Comparator window")
}

/// The `(NodeId, node)` pair of the Button labeled `label` inside the
/// comparator window (the player list's buttons share the screen); each
/// caller takes the half it needs.
pub(super) fn comparator_button<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    label: &str,
) -> (accesskit::NodeId, &'a accesskit::Node) {
    only_borrowed(
        nodes_in_window(pairs, "Comparator"),
        |node| node.role() == Role::Button && node.label() == Some(label),
        &format!("window button {label:?}"),
    )
    .unwrap_or_else(|| panic!("no window button {label:?}"))
}

// A scope button activated with no pointer press — AccessKit's Click,
// which moves no focus — while a field holds the keyboard still starts
// its run: the button gives up the field's keyboard itself (an
// `edit_settled` Held would hold the run off forever).
#[test]
fn a_scope_pick_without_a_pointer_press_still_runs() {
    let (mut view, mut window, _) = compared_73401("comparator_keyboard_pick");
    // The Name field takes the keyboard.
    let nodes = draw(&mut window, &mut view);
    click(&mut window, name_field(&nodes), &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        window.ctx.egui_wants_keyboard_input(),
        "premise: the Name field holds the keyboard"
    );

    let (gameplay, _) = comparator_button(&pairs, "Gameplay");
    action_click(&mut window, &mut view, gameplay);
    assert!(
        !window.ctx.egui_wants_keyboard_input(),
        "the pick surrendered the field's keyboard"
    );
    assert_eq!(
        view.comparator.scope,
        Some(DiffScope::Gameplay),
        "the scope pick landed"
    );
    compared(&mut window, &mut view);
}

// A Show chip is a row, not a control, but the selection blue never
// fills without its edge: the picked chip's blue is stroked in the
// fill's `edge_color` at rest. The word Show stands before the chips.
#[test]
fn the_picked_show_chip_draws_its_blue_with_its_edge() {
    let (mut view, mut window, _) = compared_73401("comparator_chip_edge");
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let blue = visuals.selection.bg_fill;
    let edge = studio_core::theme::edge_color(&visuals, blue);
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (_, all) = comparator_button(&pairs, "All");
    assert_eq!(
        all.toggled(),
        Some(accesskit::Toggled::True),
        "premise: All is the picked chip"
    );
    let bounds = all.bounds().expect("the chip's bounds");
    let nodes: Vec<accesskit::Node> = pairs.iter().map(|(_, node)| node.clone()).collect();
    let show_label = label_bounds(&nodes, "Show ");
    assert!(
        show_label.x1 <= bounds.x0 && show_label.y0 < bounds.y1 && show_label.y1 > bounds.y0,
        "Show stands before the chips it names: {show_label:?}, {bounds:?}"
    );
    let frame = rect_of_fill_at(&shapes, bounds, blue);
    assert_eq!(
        frame.stroke,
        egui::Stroke::NONE,
        "the chip's frame carries no stroke of its own"
    );
    assert_eq!(
        strokes_over(&shapes, bounds),
        [egui::Stroke::new(1.0, edge)],
        "the picked chip's edge painted over it"
    );
}

// The Comparator resizes by its edges (the patch and team-file panels'
// window shares the helper): the window reports the bottom-right
// corner's `Splitter` handle.
#[test]
fn the_comparator_window_reports_its_resize_corner() {
    let path = fixture(PesVersion::Pes17, "comparator_resizable");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::new();
    let pairs = open_comparator(&mut window, &mut view);
    let nodes: Vec<accesskit::Node> = pairs.into_iter().map(|(_, node)| node).collect();
    assert_resizable_window(&nodes, "Comparator");
}

/// A PES 21 fixture written under `dir`, for a pick of another version.
fn picked_pes21(dir: &Path) -> PathBuf {
    let path = dir.join("picked21");
    std::fs::write(&path, fixture_save(PesVersion::Pes21)).unwrap();
    path
}

/// Team 734's fixture save open with 73401's height edited to 183, the
/// fixture with `edit` picked and the comparator open: the scene the
/// comparison tests share, its comparison not yet awaited.
fn picked_73401(test: &str, edit: impl FnOnce(&mut EditFile)) -> (SaveView, Headless) {
    let (mut view, mut window) = open_734_with(test, &[73401], 183);
    let dir = scratch_of(&view);
    let picked = picked_save(&dir, "picked", edit);
    view.panel = Some(Panel::Comparator);
    pick(&mut window, &mut view, picked);
    (view, window)
}

/// `picked_73401`'s scene with the comparison's result landed: the pair
/// the row tests build on.
fn compared_73401(
    test: &str,
) -> (
    SaveView,
    Headless,
    Vec<(accesskit::NodeId, accesskit::Node)>,
) {
    let (mut view, mut window) = picked_73401(test, |_| {});
    let pairs = compared(&mut window, &mut view);
    (view, window, pairs)
}

/// `lines` flattened to one text each, so a reply asserts against a
/// comparison run on the test's own thread (`Line` carries no
/// `PartialEq`: a head's `Rostered` has none to give it).
fn texts(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|line| match line {
            Line::Heading(text) | Line::Head { text, .. } => text.clone(),
            Line::Row {
                label, old, new, ..
            } => format!("{label}: {old} -> {new}"),
            Line::Columns => "Columns".to_owned(),
        })
        .collect()
}

// The worker's own test: the other tests deliver `compared`'s reply
// themselves, so a `spawn_compare` whose thread sent nothing, or sent
// the wrong pair's comparison, passed them all. This one spawns the
// real worker on a key the view never makes and reads its reply — the
// key carried through, its scope included, the pair compared the right
// way round.
#[test]
fn the_comparison_worker_sends_its_pairs_comparison() {
    // The picked save carries an appearance difference (73401's base
    // copy) beside the open save's gameplay one (his height), so the
    // pair holds a row the Gameplay scope leaves out.
    let (view, window) = picked_73401("comparator_worker_sends", |file| {
        file.player_mut(73401).unwrap().appearance.base_copy_id = 73402;
    });
    let picked = view
        .comparator
        .picked
        .as_ref()
        .expect("a picked save")
        .1
        .file();
    let open = view.session.as_ref().expect("an open save").file();
    let scope = Some(DiffScope::Gameplay);
    let expected = crate::view::comparator::compare(picked, open, scope);
    let expected = texts(expected.as_ref().expect("the pair compares"));
    assert!(
        expected.iter().any(|text| text.contains(" -> ")),
        "premise: the pair's comparison holds a field row, so a swapped \
         pair cannot give equal texts"
    );
    let unscoped = crate::view::comparator::compare(picked, open, None);
    let unscoped = texts(unscoped.as_ref().expect("the pair compares"));
    assert_ne!(
        unscoped, expected,
        "premise: an unscoped comparison holds rows the Gameplay scope drops"
    );

    let key = crate::view::comparator::CompareKey {
        revision: 7,
        picked: 9,
        scope,
    };
    let pending = crate::view::comparator::spawn_compare(&window.ctx, picked, open, &key);
    let (reply_key, result) = pending
        .replies
        .recv_timeout(Duration::from_secs(120))
        .expect("the comparison worker never sent its reply");
    assert_eq!(reply_key, key, "the worker's reply carries its key");
    let lines = result.expect("the pair compares");
    assert_eq!(
        texts(&lines),
        expected,
        "the worker compared the pair it was handed"
    );
}

/// Wheels over the comparator's list until a node holding `text` (a
/// Label's value or a Button's label) is drawn — a frame draws only the
/// rows in view, so a row deep in the list is scrolled to — and returns
/// the pairs of a frame where it held still (the wheel's offset target
/// keeps animating past the found frame). Bounded: a row that never
/// shows fails rather than hangs.
pub(super) fn scroll_to(
    window: &mut Headless,
    view: &mut SaveView,
    text: &str,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let mut bounds = None;
    for _ in 0..600 {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let nodes = comparator_nodes(&pairs);
        let matches: Vec<&accesskit::Node> = nodes
            .iter()
            .copied()
            .filter(|node| node.value() == Some(text) || node.label() == Some(text))
            .collect();
        if let Some(node) = at_most_one(matches, &format!("a node holding {text:?}")) {
            let next = node.bounds();
            if next.is_some() && next == bounds {
                return pairs;
            }
            bounds = next;
            continue;
        }
        bounds = None;
        // Not in view: one notch down, the wheel over the list — just
        // left of its own scroll bar, drawn once the list overflows (the
        // window's centre while the bar is not up yet). The next settle
        // frame reads where its animation lands.
        let at = nodes
            .iter()
            .find_map(|node| {
                (node.role() == Role::ScrollBar)
                    .then(|| node.bounds())
                    .flatten()
            })
            .map(|bar| egui::pos2((bar.x0 - 8.0) as f32, ((bar.y0 + bar.y1) / 2.0) as f32))
            .unwrap_or_else(|| {
                let frame = comparator_frame(&pairs);
                egui::pos2(
                    ((frame.x0 + frame.x1) / 2.0) as f32,
                    ((frame.y0 + frame.y1) / 2.0) as f32,
                )
            });
        window.frame_ids(
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -300.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| show(ui, view, &|| Vec::new()),
        );
    }
    panic!("the list never showed {text:?}")
}

mod cup;
mod export;
mod filter;
mod rows;
mod second_save;
