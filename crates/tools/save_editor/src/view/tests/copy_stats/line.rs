//! The Copy/swap stats window's line under its grid (SE-GUI-78): until
//! the first Copy or Swap it says what they move, weak, wrapping at the
//! grid's width — never widening the window — and a result replaces it,
//! the buttons kept where they were.

use super::*;

/// The sentence the line reads before the first Copy or Swap.
const EXPLAINER: &str = "Copies height, weight, stats, positions, playing style, stronger foot and hand, skills and COM styles.";

/// The Label node whose text starts `prefix`.
fn label_node<'a>(nodes: &'a [accesskit::Node], prefix: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| {
            node.role() == Role::Label
                && node.value().is_some_and(|value| value.starts_with(prefix))
        })
        .unwrap_or_else(|| panic!("no label starting {prefix:?}"))
}

// SE-GUI-78
#[test]
fn the_line_says_what_copy_and_swap_move_until_the_first_and_wraps() {
    let path = fixture(PesVersion::Pes21, "copy_window_line");
    mark_copy_players(&path, PesVersion::Pes21);
    // The grid is as wide as the combos' widest option: every team and
    // every player but the two marked renamed short, so the sentence's
    // one-line width is past it and the line wraps.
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
