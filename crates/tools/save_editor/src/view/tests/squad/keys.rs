//! The Squad table's keys and presses that meet in one frame, or that end a
//! block.

use super::boxes::{captain, gd_cards, holders};
use super::clear::frame;
use super::typing::pick_block;
use super::*;

/// Down and Space pressed in one frame, as two quick presses can come.
fn down_and_space(window: &mut Headless, view: &mut SaveView) -> Vec<egui::epaint::ClippedShape> {
    let keys = [egui::Key::ArrowDown, egui::Key::Space];
    let keys = keys.map(|which| key(which, egui::Modifiers::NONE, true));
    let (_, _, shapes) = window.frame(keys.into(), |ui| show(ui, view, &|| Vec::new()));
    shapes
}

// A move key and Space in one frame: the box flipped is the one moved to, a
// card's or the captain's, and that cell is the one drawn active.
#[test]
fn space_after_a_move_in_one_frame_flips_the_box_moved_to() {
    let (mut view, mut window) = gd_cards("squad_keys_space", &[72210]);
    assert_eq!(captain(&view), 72201, "premise: the captain");
    let visuals = window.ctx.global_style().visuals.clone();
    // Beside each box, so that the press selects the cell alone.
    let nodes = draw(&mut window, &mut view);
    let card = cell_in_row(&nodes, "P72204", "Heading", Role::CheckBox);
    let card = centre(card) - egui::vec2(8.0, 0.0);
    let radio = heading_bounds(&nodes, "Captain").x0 as f32 + 2.0;
    let radio = egui::pos2(radio, card.y);
    for (heading, from, holding) in [("Heading", card, 1), ("Captain", radio, 2)] {
        press_release(&mut window, from, |ui| show(ui, &mut view, &|| Vec::new()));
        assert_eq!(
            view.squad_cell.slot,
            slot_of(&view, 722, 72204),
            "premise: 72204's {heading} is the active cell"
        );
        assert_eq!(
            (holders(&view).len(), captain(&view)),
            (holding, 72201),
            "premise: the press flipped nothing"
        );
        let shapes = down_and_space(&mut window, &mut view);
        let (_, edged) = selection_paint(&shapes, &visuals);
        assert_eq!(edged.len(), 1, "one active cell");
        assert!(
            edged[0].contains(from + egui::vec2(0.0, 20.0)),
            "drawn a row down in the keys' own frame"
        );
    }
    assert_eq!(holders(&view), [72205, 72210], "72205's Heading alone");
    assert_eq!(captain(&view), 72205, "72205 is the captain");
}

// A heading's click ends the block even when the sort moves no row, every
// player having the same value: the active cell alone stays selected, and the
// next text typed reaches its player alone.
#[test]
fn a_sort_that_moves_no_row_ends_the_block() {
    let (mut view, mut window) = squad_selection_window("squad_keys_tied", 1600.0, DEFAULT_PANE.y);
    let finishing = stat_name(PesVersion::Pes21, "finishing");
    let values: std::collections::BTreeSet<u8> = {
        let file = view.session.as_ref().unwrap().file();
        let ids = gd_ids(file).into_iter();
        ids.map(|id| typing::player(&view, id).stats.finishing)
            .collect()
    };
    assert_eq!(values.len(), 1, "premise: every Finishing is the same");
    pick_block(
        &mut window,
        &mut view,
        ("P72203", &finishing),
        ("P72206", &finishing),
    );
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let before = squad_rows(&nodes);
    assert_eq!(
        selection_paint(&shapes, &visuals).0.len(),
        4,
        "premise: the block"
    );

    click(&mut window, heading_node(&nodes, &finishing), &mut view);
    let (nodes, shapes) = frame(&mut window, &mut view);
    assert!(view.squad_sort.is_some(), "premise: sorted");
    assert_eq!(squad_rows(&nodes), before, "premise: no row moved");
    let (washed, _) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 1, "the active cell alone");
    let active = table_cell_bounds(&nodes, "P72206", &finishing);
    assert!(painted_cell(washed[0], active), "72206's Finishing");
}
