//! The Sizes colouring: the legend's Status | Sizes toggle repaints each measured
//! cell green to red by its size on disk, the button staying under the pointer.

use std::fs::File;
use std::path::Path;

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

/// One flat-colour 2048x2048 RGBA PNG: a few KB on disk, 5,592,432 bytes in
/// VRAM as the DXT5 the compile makes of it.
pub(super) fn flat_png() -> Vec<u8> {
    let pixel = [200u8, 30, 40, 128];
    let mut pixels = Vec::with_capacity(2048 * 2048 * 4);
    pixels.extend(std::iter::repeat_n(pixel, 2048 * 2048).flatten());
    dds_convert::encode_png(&pixels, 2048, 2048).unwrap()
}

/// `root`'s export `export`'s player `folder` holding `copies` of `png`, named
/// `prefix01.png` on.
fn add_png_copies(
    root: &Path,
    export: &str,
    folder: &str,
    prefix: &str,
    png: &[u8],
    copies: usize,
) {
    for index in 1..=copies {
        add_file(
            root,
            &format!("{export}/Players/{folder}/{prefix}{index:02}.png"),
            png,
        );
    }
}

// Six 2048x2048 RGBA PNGs of one flat colour — a few KB on disk,
// over 32 MB in VRAM — turn their player's cell `grid_size_large` under VRAM
// and leave it `grid_size_small` under Disk; in Status a click on the disabled
// VRAM changes nothing, Sizes still showing Disk's colour.
// TC-GUI-29
#[test]
fn the_vram_unit_recolours_the_cells() {
    let temp = sandbox("view_grid_vram");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup VRAM", "01 - A");
    add_player(root, "co Midcup VRAM", "03 - B");
    let png = flat_png();
    add_png_copies(root, "co Midcup VRAM", "01 - A", "vram", &png, 6);
    let ctx = tool_context(root, "");

    // In Status the pair is disabled: a click on VRAM changes nothing, and
    // Sizes still shows Disk's colour.
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let nodes = click_labeled(&mut window, &nodes, "VRAM", &mut tool, &ctx);
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        Color32::from_rgb(0x3f, 0xb9, 0x50),
        "grid_size_small: the unit stayed Disk"
    );

    // Under Sizes, Disk first, then a click on VRAM.
    let nodes = click_labeled(&mut window, &nodes, "VRAM", &mut tool, &ctx);
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        Color32::from_rgb(0xf8, 0x51, 0x49),
        "grid_size_large: six textures over 32 MB in VRAM"
    );
}

// In Status the held unit's button draws as a disabled button, not
// in the selection's blue — `lock_selection`'s fill.
#[test]
fn the_held_unit_draws_disabled_outside_sizes() {
    let temp = sandbox("view_grid_vram_disabled");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup VRAM", "01 - A");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    // egui styles a widget from its state on the frame before.
    let _ = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    let blue = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .selection
        .bg_fill;
    let disk = button(&nodes, "Disk");
    let bounds = disk.bounds().expect("the Disk button has bounds");
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    // The fill painted last over the button's centre: the disabled look's
    // neutral grey, where an enabled selection would paint `blue`.
    let fill = window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.rect.contains(centre) && shape.fill.a() > 0 => {
                Some(shape.fill)
            }
            _ => None,
        })
        .next_back()
        .expect("the Disk button has a fill");
    assert_ne!(fill, blue, "the held Disk button is not the selection blue");
    assert!(
        fill.r() == fill.g() && fill.g() == fill.b(),
        "the held Disk button's fill {fill:?} is neutral grey, the disabled look"
    );
}

// The legend's controls stand in three groups, a separator between each two: Status and Sizes,
// Disk and VRAM, Sort.
#[test]
fn a_separator_parts_the_legends_control_groups() {
    let temp = sandbox("view_grid_legend_separators");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let rect = |label: &str| node_rect(button(&nodes, label)).expect("drawn");
    let (status, sizes) = (rect("Status"), rect("Sizes"));
    let (disk, vram) = (rect("Disk"), rect("VRAM"));
    let sort = nodes
        .iter()
        .find(|node| node.value() == Some("Sort"))
        .and_then(node_rect)
        .expect("the Sort label is drawn");
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let lines: Vec<f32> = window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].x == points[1].x
                    && status.y_range().contains(points[0].lerp(points[1], 0.5).y) =>
            {
                Some(points[0].x)
            }
            _ => None,
        })
        .collect();
    let between = |left: egui::Rect, right: egui::Rect| {
        lines
            .iter()
            .filter(|x| left.right() < **x && **x < right.left())
            .count()
    };
    assert_eq!(
        [
            between(status, sizes),
            between(sizes, disk),
            between(disk, vram),
            between(vram, sort),
        ],
        [0, 1, 0, 1],
        "the separators at {lines:?}"
    );
}
