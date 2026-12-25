//! The Sizes colouring: the legend's Status | Sizes toggle repaints each measured
//! cell green to red by its size in the picked unit, the button staying under the
//! pointer, and a cell's window gives its sizes.

use egui::Color32;

use super::detail::pin_cell;
use super::*;

// The Sizes colouring end to end: a player folder grown by a sparse
// 40 MB file the check lists but never opens (`big.bin` is no format the check
// reads, so `set_len` alone makes it; a texture or model would be parsed) turns
// its cell `grid_size_large` under Sizes, a small player's `grid_size_small`,
// the legend shows the size guide in place of the states, and the `Sizes` button
// keeps its rect across the click.
#[test]
fn the_sizes_colouring_recolours_the_measured_cells() {
    let temp = sandbox("view_grid_sizes");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Sizes", "01 - A");
    add_player(root, "co Midcup Sizes", "03 - B");
    add_sparse_file(root, "co Midcup Sizes/Players/01 - A/big.bin", 40);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let sizes_button = button(&nodes, "Sizes");
    let before = node_rect(sizes_button).expect("the Sizes button has bounds");
    let status_fill = painted_fill(&window, cell_rect(&nodes, "01"));
    // One entry of each legend: the states' and the size guide's.
    let legends = |nodes: &[accesskit::Node]| {
        ["Checking", "Not measured yet"].map(|entry| shows_text(nodes, entry))
    };
    assert_eq!(legends(&nodes), [true, false], "the states' legend");

    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    assert_eq!(legends(&nodes), [false, true], "the size guide's legend");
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

    // Back on Status the cells take their state's fill again.
    let nodes = click_labeled(&mut window, &nodes, "Status", &mut tool, &ctx);
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        status_fill,
        "01 back in its state's fill"
    );
    assert_eq!(legends(&nodes), [true, false], "the states' legend again");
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
    add_png_copies(root, "co Midcup VRAM", "01 - A", "vram", 6);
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

    // Under Sizes, Disk first, then a click on VRAM, then back on Disk.
    let nodes = click_labeled(&mut window, &nodes, "VRAM", &mut tool, &ctx);
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        Color32::from_rgb(0xf8, 0x51, 0x49),
        "grid_size_large: six textures over 32 MB in VRAM"
    );
    let nodes = click_labeled(&mut window, &nodes, "Disk", &mut tool, &ctx);
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        Color32::from_rgb(0x3f, 0xb9, 0x50),
        "grid_size_small: the click on Disk took the unit back"
    );
}

/// `root`'s texture `path`, a DDS of `width` by `height` and one level whose payload is sparse:
/// as DXT5 it takes a byte a pixel, after a header of 128.
fn add_sparse_dds(root: &Path, path: &str, [width, height]: [u32; 2]) {
    let mut header = [0; 128];
    header[..4].copy_from_slice(b"DDS ");
    // The header's length, its flags (caps, height, width, pixel format), the sides, the pixel
    // format's length and flags (a FourCC), then the caps (a texture).
    for (at, value) in [
        (4, 124),
        (8, 0x1007),
        (12, height),
        (16, width),
        (76, 32),
        (80, 4),
        (108, 0x1000),
    ] {
        header[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    header[84..88].copy_from_slice(b"DXT5");
    add_file(root, path, &header);
    let path = root.join("exports").join(path);
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_len(128 + u64::from(width) * u64::from(height))
        .unwrap();
}

/// Checks that the labels `texts` are each shown once, the first above the second and so on.
fn stand_in_order(nodes: &[accesskit::Node], texts: &[&str]) {
    let tops: Vec<f32> = texts
        .iter()
        .map(|text| cell_rect(nodes, text).top())
        .collect();
    assert!(tops.is_sorted_by(|a, b| a < b), "{texts:?} at {tops:?}");
}

// TC-GUI-28
#[test]
fn a_player_s_window_names_the_shared_folder_his_size_takes_in() {
    let temp = sandbox("view_window_shared_size");
    let root = temp.path();
    list_teams(root);
    add_sparse_dds(
        root,
        "co Midcup Sizes/Players/06 - A/face.dds",
        [4096, 2560],
    );
    add_file(root, "co Midcup Sizes/Players/06 - A/Kaiju.boots", b"");
    add_sparse_dds(root, "co Midcup Sizes/Boots/Kaiju/boots.dds", [4096, 3840]);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    let nodes = pin_cell(&mut window, &nodes, "06", &mut tool, &ctx);
    stand_in_order(
        &nodes,
        &[
            "On disk: 25 MB",
            "Includes Boots/Kaiju, 15 MB, a shared folder he links to",
        ],
    );
}

// The PNG's 1024 x 1024 chain takes 1,398,128 bytes as DXT5, the DDS its 2 MB.
// TC-GUI-29
#[test]
fn a_player_s_window_says_his_png_counts_as_dxt5() {
    let temp = sandbox("view_window_png_size");
    let root = temp.path();
    list_teams(root);
    let pixels = [200, 30, 40, 128].repeat(1024 * 1024);
    let png = dds_convert::encode_png(&pixels, 1024, 1024).unwrap();
    add_file(root, "co Midcup Sizes/Players/06 - A/skin.png", &png);
    add_sparse_dds(
        root,
        "co Midcup Sizes/Players/06 - A/face.dds",
        [2048, 1024],
    );
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    let nodes = pin_cell(&mut window, &nodes, "06", &mut tool, &ctx);
    stand_in_order(
        &nodes,
        &[
            "On disk: 2.0 MB",
            "In VRAM: 3.3 MB (a texture counted as DXT5 until a compile)",
            "face.dds",
            "skin.png",
        ],
    );
}

// Referees, since only their roster gives one folder to two of them: 01 and 35.
// TC-GUI-42
#[test]
fn the_window_lists_the_largest_files_and_the_label_s_the_largest_players() {
    let temp = sandbox("view_window_largest");
    let root = temp.path();
    add_file(
        root,
        "refs Cup/players.txt",
        b"01 Heron\n02 Crane\n03 Stork\n04 Egret\n05 Finch\n06 Robin\n35 Heron\n",
    );
    for (path, size) in [
        ("Players/Heron/face.dds", [4096, 3072]),
        ("Players/Heron/hair.dds", [2048, 1536]),
        ("Players/Heron/skin.dds", [2048, 1024]),
        ("Players/Heron/eyes.dds", [1024, 1024]),
        ("Players/Heron/neck.dds", [1024, 512]),
        ("Players/Heron/tiny.dds", [64, 32]),
        ("Boots/Kaiju/boots.dds", [4096, 3840]),
        ("Players/Crane/face.dds", [1024, 1024]),
        ("Players/Stork/face.dds", [2048, 2048]),
        ("Players/Egret/face.dds", [2048, 1024]),
        ("Players/Finch/face.dds", [2048, 1536]),
        ("Players/Robin/face.dds", [64, 32]),
    ] {
        add_sparse_dds(root, &format!("refs Cup/{path}"), size);
    }
    add_file(root, "refs Cup/Players/Heron/Kaiju.boots", b"");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);

    let nodes = pin_cell(&mut window, &nodes, "01", &mut tool, &ctx);
    stand_in_order(
        &nodes,
        &[
            "On disk: 34 MB",
            "Largest files, on disk",
            "Boots/Kaiju/boots.dds",
            "face.dds",
            "hair.dds",
            "skin.dds",
            "eyes.dds",
        ],
    );
    assert!(!shows_text(&nodes, "neck.dds"), "five files at most");

    let nodes = pin_cell(&mut window, &nodes, "/refs/", &mut tool, &ctx);
    stand_in_order(
        &nodes,
        &[
            "Largest players, on disk",
            "Heron",
            "Stork",
            "Finch",
            "Egret",
            "Crane",
        ],
    );
    assert!(!shows_text(&nodes, "Robin"), "five players at most");

    let nodes = click_labeled(&mut window, &nodes, "Status", &mut tool, &ctx);
    for text in ["On disk: 44 MB", "Largest players, on disk", "Heron"] {
        assert!(!shows_text(&nodes, text), "{text}, in Status");
    }

    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    assert!(shows_text(&nodes, "On disk: 44 MB"), "premise: the label's");
    let nodes = pin_cell(&mut window, &nodes, "06", &mut tool, &ctx);
    assert!(shows_text(&nodes, "On disk: under 0.1 MB"));
}

// The unit pair's tooltips: greyed outside Sizes with no word of why, each says
// it is the Sizes colouring's unit there and names its measure inside.
#[test]
fn the_unit_pair_says_why_it_is_off_and_what_it_measures() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = view_frame(&ctx, &log, &mut panel, &mut detail);
    // egui styles a widget from its state on the frame before.
    frame(&mut window, Vec::new());
    let nodes = frame(&mut window, Vec::new());

    // In Status the pair is disabled, and its disabled hover still shows.
    tooltip_is(
        &mut window,
        button(&nodes, "Disk"),
        "The unit of the Sizes colouring",
        |window, events| frame(window, events),
    );
    tooltip_is(
        &mut window,
        button(&nodes, "VRAM"),
        "The unit of the Sizes colouring",
        |window, events| frame(window, events),
    );

    // In Sizes each names its own measure.
    let nodes = click_on(&mut window, button(&nodes, "Sizes"), |window, events| {
        frame(window, events)
    });
    tooltip_is(
        &mut window,
        button(&nodes, "Disk"),
        "The files' size on disk",
        |window, events| frame(window, events),
    );
    tooltip_is(
        &mut window,
        button(&nodes, "VRAM"),
        "The textures' and models' size in the game's video memory. A PNG or other picture with alpha counts as DXT5 until a compile converts it.",
        |window, events| frame(window, events),
    );
}

// In Status the held unit's button draws as a disabled button, not
// in the selection's blue — `lock_selection`'s fill — and in Sizes in that blue.
// Drawn over no rows, as the toolbar's paint tests are.
#[test]
fn the_held_unit_draws_disabled_outside_sizes_and_selected_in_it() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = view_frame(&ctx, &log, &mut panel, &mut detail);
    // egui styles a widget from its state on the frame before.
    frame(&mut window, Vec::new());
    let nodes = frame(&mut window, Vec::new());
    let blue = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .selection
        .bg_fill;
    // The fill painted last over the Disk button's centre.
    let disk_fill = |window: &Headless, nodes: &[accesskit::Node]| {
        let at = centre(button(nodes, "Disk"));
        window
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.rect.contains(at) && shape.fill.a() > 0 => {
                    Some(shape.fill)
                }
                _ => None,
            })
            .next_back()
            .expect("the Disk button has a fill")
    };
    let fill = disk_fill(&window, &nodes);
    assert_ne!(fill, blue, "the held Disk button is not the selection blue");
    assert!(
        fill.r() == fill.g() && fill.g() == fill.b(),
        "the held Disk button's fill {fill:?} is neutral grey, the disabled look"
    );

    let nodes = click_on(&mut window, button(&nodes, "Sizes"), |window, events| {
        frame(window, events)
    });
    assert_eq!(
        disk_fill(&window, &nodes),
        blue,
        "in Sizes the held Disk button is the selection's"
    );
}

// The legend's controls stand in three groups, a short line between each two: Status and
// Sizes, Disk and VRAM, Sort. Each line stands as far from the group before it as from the one
// after, and the Sort label is parted from its list.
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
    let lines: Vec<[egui::Pos2; 2]> = panel_lines(&window)
        .into_iter()
        .filter(|[top, bottom]| {
            let middle = top.lerp(*bottom, 0.5).y;
            top.x == bottom.x && (middle - status.center().y).abs() <= 0.5
        })
        .collect();
    // Each line between two controls: its height, and the room at its left and its right.
    let between = |left: egui::Rect, right: egui::Rect| -> Vec<[f32; 3]> {
        lines
            .iter()
            .filter(|[top, _]| left.right() < top.x && top.x < right.left())
            .map(|[top, bottom]| {
                [
                    (bottom.y - top.y).abs(),
                    top.x - left.right(),
                    right.left() - top.x,
                ]
            })
            .collect()
    };
    assert_eq!(between(status, sizes), Vec::<[f32; 3]>::new());
    assert_eq!(between(disk, vram), Vec::<[f32; 3]>::new());
    for (left, right) in [(sizes, disk), (vram, sort)] {
        let drawn = between(left, right);
        assert_eq!(drawn.len(), 1, "the lines at {lines:?}");
        for (measured, expected) in drawn[0].into_iter().zip([14.0, 8.5, 8.5]) {
            assert!((measured - expected).abs() <= 0.25, "{drawn:?}");
        }
    }
    let list = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::ComboBox)
        .and_then(node_rect)
        .expect("the Sort list is drawn");
    let gap = list.left() - sort.right();
    assert!((gap - 6.0).abs() <= 0.5, "the Sort label's gap: {gap}");
}
