//! The Sizes colouring: the legend's Status | Sizes toggle repaints each measured
//! cell green to red by its size on disk, the button staying under the pointer.

use std::fs::File;

use egui::Color32;

use super::*;

// TC-GUI-28, the Sizes colouring end to end: a player folder grown by a sparse
// 40 MB file the check lists but never opens (`big.bin` is no format the check
// reads, so `set_len` alone makes it; a texture or model would be parsed) turns
// its cell `grid_size_large` under Sizes, a small player's `grid_size_small`,
// and the `Sizes` button keeps its rect across the click.
#[test]
fn the_sizes_colouring_recolours_the_measured_cells() {
    let temp = sandbox("view_grid_sizes");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Sizes", "01 - A");
    add_player(root, "co Midcup Sizes", "03 - B");
    let big = root.join("exports/co Midcup Sizes/Players/01 - A/big.bin");
    File::create(&big).unwrap().set_len(40 * 1_048_576).unwrap();
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let sizes_button = button(&nodes, "Sizes");
    let before = node_rect(sizes_button).expect("the Sizes button has bounds");

    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    let after = node_rect(button(&nodes, "Sizes")).expect("the Sizes button has bounds");
    assert_eq!(before, after, "the Sizes button stays under the pointer");
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        Color32::from_rgb(0xf8, 0x51, 0x49),
        "grid_size_large"
    );
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "03")),
        Color32::from_rgb(0x3f, 0xb9, 0x50),
        "grid_size_small"
    );
}
