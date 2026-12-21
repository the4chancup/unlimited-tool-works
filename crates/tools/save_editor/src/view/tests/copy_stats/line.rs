//! The Copy/swap stats window's line under its grid (SE-GUI-78): until
//! the first Copy or Swap it says what they move, weak, wrapping at the
//! grid's width — never widening the window — and a result replaces it,
//! the buttons kept where they were.

use super::*;

/// The sentence the line reads before the first Copy or Swap.
const EXPLAINER: &str = "Copies height, weight, stats, positions, playing style, stronger foot and hand, skills and COM styles.";

/// `EXPLAINER` on a version whose player record has no stronger hand.
const EXPLAINER_NO_HAND: &str =
    "Copies height, weight, stats, positions, playing style, stronger foot, skills and COM styles.";

/// The Label node whose text starts `prefix`.
fn label_node<'a>(nodes: &'a [accesskit::Node], prefix: &str) -> &'a accesskit::Node {
    only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Label
                    && node.value().is_some_and(|value| value.starts_with(prefix))
            })
            .collect(),
        &format!("label starting {prefix:?}"),
    )
}

/// A PES 2021 save, `mark_copy_players`' two players marked, on which the
/// line wraps: the grid is as wide as the combos' widest option, so every
/// team and every player but the two marked is renamed short, and the
/// sentence's one-line width is past the grid's.
fn wrapping_save(test: &str) -> std::path::PathBuf {
    let path = fixture(PesVersion::Pes21, test);
    mark_copy_players(&path, PesVersion::Pes21);
    let mut file = EditFile::load(&path).unwrap();
    for team in file.teams_mut() {
        team.name = "T".to_owned();
    }
    for player in file.players_mut() {
        if ![70101, 70102].contains(&player.id) {
            player.name = "A".to_owned();
        }
    }
    file.save(&path).unwrap();
    path
}

// SE-GUI-78
#[test]
fn the_line_says_what_copy_and_swap_move_until_the_first_and_wraps() {
    let path = wrapping_save("copy_window_line");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);

    let nodes = open_window(&mut window, &mut view);
    let (one_line, _, _) = window.frame(Vec::new(), |ui| {
        ui.painter()
            .layout_no_wrap(
                EXPLAINER.to_owned(),
                egui::TextStyle::Body.resolve(ui.style()),
                egui::Color32::PLACEHOLDER,
            )
            .size()
            .x
    });
    let (line_height, _, _) = window.frame(Vec::new(), |ui| {
        ui.text_style_height(&egui::TextStyle::Body)
    });
    // The grid's width: its left edge the row labels' x, its right the
    // widest combo's.
    let grid = {
        let left = ["Source", "Destination"]
            .iter()
            .map(|label| label_bounds(&nodes, label).x0)
            .fold(f64::MAX, f64::min);
        let right = [
            row_combos(&nodes, "Source"),
            row_combos(&nodes, "Destination"),
        ]
        .concat()
        .iter()
        .map(|combo| combo.bounds().expect("a combo's bounds").x1)
        .fold(f64::MIN, f64::max);
        right - left
    };
    // Premise: the sentence on one line is wider than the grid the line
    // wraps at.
    let line = label_node(&nodes, "Copies height");
    let bounds = line.bounds().expect("the line's bounds");
    assert!(
        f64::from(one_line) > grid,
        "premise: the sentence's one-line width ({one_line}) past the grid's ({grid})"
    );
    assert!(
        label_value(&nodes, EXPLAINER),
        "the explainer before any copy"
    );
    let (_, same_frame, shapes) =
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        painted_label_color(&same_frame, &shapes, EXPLAINER),
        window.ctx.global_style().visuals.weak_text_color(),
        "the line is weak"
    );
    assert!(
        bounds.height() >= 2.0 * f64::from(line_height) - 0.5,
        "the line wraps to at least two lines: {bounds:?}"
    );
    let window_and_copy = |nodes: &[accesskit::Node]| {
        (
            window_bounds(nodes),
            node_labeled(nodes, Role::Button, "Copy")
                .bounds()
                .expect("Copy's bounds"),
        )
    };
    let before = window_and_copy(&nodes);

    // A Copy: the result replaces the sentence, on fewer lines, and the
    // window and Copy stay where they were.
    let b_before = player_entry(&view, 70102);
    let nodes = draw(&mut window, &mut view);
    pick_option(
        &mut window,
        &mut view,
        row_combos(&nodes, "Source")[1],
        &slot_label(&b_before, 1),
    );
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Copy"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    let a_before = player_entry(&view, 70101);
    let result = format!(
        "Copied {}'s stats to {}.",
        display_name(&b_before.name),
        display_name(&a_before.name)
    );
    assert!(label_value(&nodes, &result), "the result after one copy");
    assert!(!label_value(&nodes, EXPLAINER), "the sentence is gone");
    let result_bounds = label_node(&nodes, "Copied")
        .bounds()
        .expect("the result's bounds");
    assert!(
        result_bounds.height() < bounds.height(),
        "premise: the result takes fewer lines than the sentence ({result_bounds:?}, {bounds:?})"
    );
    assert_eq!(
        window_and_copy(&nodes),
        before,
        "the window and Copy where they were before the first copy"
    );
}

// SE-GUI-78
#[test]
fn the_line_names_the_stronger_hand_only_where_the_save_stores_one() {
    for (version, sentence) in [
        (PesVersion::Pes19, EXPLAINER_NO_HAND),
        (PesVersion::Pes20, EXPLAINER),
    ] {
        let path = fixture(version, &format!("copy_window_hand_{}", version.number()));
        mark_copy_players(&path, version);
        let mut view = SaveView::new();
        view.open(&path);
        let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
        let nodes = open_window(&mut window, &mut view);
        assert!(label_value(&nodes, sentence), "{version:?}: {sentence}");
    }
}

// The window's first frame is egui's invisible sizing pass, where the
// grid packs its columns tight and the line wraps to more rows than it
// takes once the grid is sized: the line's kept height leaves that out.
// SE-GUI-78
#[test]
fn a_first_opening_keeps_no_more_room_than_a_reopening() {
    let path = wrapping_save("copy_window_first_opening");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    let offset = |nodes: &[accesskit::Node]| {
        let frame = window_bounds(nodes);
        let copy = node_labeled(nodes, Role::Button, "Copy")
            .bounds()
            .expect("Copy's bounds");
        let line = label_node(nodes, "Copies height")
            .bounds()
            .expect("the line's bounds");
        (copy.y0 - frame.y0, frame.height(), line.height())
    };
    let first = offset(&open_window(&mut window, &mut view));
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Close"),
        &mut view,
    );
    draw(&mut window, &mut view);
    assert!(view.copy_swap.is_none(), "premise: closed");
    let again = offset(&open_window(&mut window, &mut view));
    assert_eq!(
        first, again,
        "Copy's place, the window's height and the line's, first opened and opened again"
    );
}
