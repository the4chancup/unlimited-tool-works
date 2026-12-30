//! The run cells' outcomes through a real compile: the window's Compile click, the
//! run's events placed on the grid's cells once the check after the run delivers
//! its rows.

use super::detail::pin_cell;
use super::grid::codes;
use super::run_cells::{label_look, look};
use super::*;

/// `test`'s sandbox with `build`'s exports added, its PES installed, the window's first
/// check ended and the frame after it drawn: the state a Compile click starts from.
fn checked_window(
    test: &str,
    build: impl FnOnce(&Path),
) -> (
    ScratchFolder,
    ToolContext,
    Tool,
    Headless,
    Vec<egui::accesskit::Node>,
) {
    let temp = sandbox(test);
    let root = temp.path();
    install_pes(root);
    build(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    (temp, ctx, tool, window, nodes)
}

/// The Compile click on `nodes`, its run polled to its end and the check that end starts
/// finished: the state the run's outcomes are read from.
fn compile(
    window: &mut Headless,
    nodes: &[egui::accesskit::Node],
    tool: &mut Tool,
    ctx: &ToolContext,
) {
    click_labeled(window, nodes, "Compile", tool, ctx);
    answer_click(tool, ctx);
    assert!(tool.run_log.is_running(), "the Compile click started a run");
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
}

// TC-GUI-12
#[test]
fn a_compile_clicked_before_the_first_check_ends_keeps_its_outcomes() {
    let temp = sandbox("run_compile_before_check");
    let root = temp.path();
    install_pes(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    // The window's first check held until the test releases it: the Compile click lands
    // while it runs, and the run's end asks for the check after it.
    let (release_check, until_check) = unbounded();
    tool.live_check = LiveCheck::in_flight(until_check, Vec::new());
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));

    click_labeled(&mut window, &nodes, "Compile", &mut tool, &ctx);
    answer_click(&mut tool, &ctx);
    assert!(tool.run_log.is_running(), "the Compile click started a run");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    release_check.send(()).unwrap();
    finish_check(&mut tool, &ctx);

    let rows = tool.rows();
    assert_eq!(
        look(player(row(rows, "/egg/"), 5).unwrap()),
        (CellState::Done, None),
        "the outcomes the run's events queued land once the check after it delivers rows"
    );
}

// TC-GUI-12
#[test]
fn a_packed_exports_deep_finding_is_listed_once_after_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_deep_finding", |root| {
            list_teams(root);
            fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/deep/co Midcup Far.7z"),
                root.join("exports/co Midcup Far.7z"),
            )
            .unwrap();
        });
    let before = {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 5).unwrap();
        assert_eq!(
            cell.messages
                .iter()
                .filter(|message| { message.code.code.as_ref() == "vertex_too_far_from_origin" })
                .count(),
            1,
            "premise: the check listed the deep finding once"
        );
        look(cell)
    };
    compile(&mut window, &nodes, &mut tool, &ctx);

    let rows = tool.rows();
    let cell = player(row(rows, "/co/"), 5).unwrap();
    let far = cell
        .messages
        .iter()
        .filter(|message| message.code.code.as_ref() == "vertex_too_far_from_origin")
        .count();
    assert_eq!(
        far,
        1,
        "the check's and the compile's same deep finding are listed once: {:?}",
        cell.messages
            .iter()
            .map(|message| message.code.code.as_ref())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        look(cell),
        (before.0, Some(Outline::Error)),
        "the cell keeps its check state under an Error ring"
    );
}

// TC-GUI-14
#[test]
fn a_dropped_export_stays_blocked_through_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_cells_dropped_export", |root| {
            add_player(root, "v Midcup Map", "03 - B");
            add_kit(root, "v Midcup Map", "g1");
        });
    let (v_cells, v_label) = {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        (
            [player(v, 3), portraits(v), kit(v, 0)].map(|cell| look(cell.unwrap())),
            label_look(v),
        )
    };
    assert_eq!(
        v_cells,
        [(CellState::Blocked, None); 3],
        "premise: /v/ is dropped, its player, portraits and kit cells blocked"
    );

    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        let egg = row(rows, "/egg/");
        assert_eq!(look(player(egg, 5).unwrap()), (CellState::Done, None));
        assert_eq!(look(kit(egg, 0).unwrap()), (CellState::Done, None));
        assert_eq!(
            [player(v, 3), portraits(v), kit(v, 0)].map(|cell| look(cell.unwrap())),
            v_cells,
            "/v/ stays blocked: no task of it ran"
        );
        assert_eq!(label_look(v), v_label, "/v/'s label keeps its look");
    }

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let cell = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("03"))
        .expect("/v/'s player 03 cell");
    let nodes = click_on(&mut window, cell, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
    assert!(
        shows_text(
            &nodes,
            "Blocked: this export is skipped (team_name_unknown)"
        ),
        "the detail window names the export-level cause"
    );
}

// TC-GUI-14
#[test]
fn a_folder_with_a_drop_file_finding_ends_done_with_errors_through_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) = checked_window("run_cells_drop_file", |root| {
        add_player(root, "egg Midcup Tracer", "07 - B");
        add_file(
            root,
            "egg Midcup Tracer/Players/05 - The Chad Stormworks Player/settings.toml",
            b"name = 5\n",
        );
    });
    let code = {
        let rows = tool.rows();
        let cell = player(row(rows, "/egg/"), 5).unwrap();
        let dropped: Vec<&Message> = cell
            .messages
            .iter()
            .filter(|message| message.disposition == Disposition::DropFile)
            .collect();
        assert_eq!(
            dropped.len(),
            1,
            "premise: the check listed the drop-file finding once: {:?}",
            cell.messages
                .iter()
                .map(|message| message.code.code.as_ref())
                .collect::<Vec<_>>()
        );
        dropped[0].code.code.clone()
    };
    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let egg = row(rows, "/egg/");
        assert_eq!(
            look(player(egg, 5).unwrap()),
            (CellState::DoneWithErrors, None)
        );
        assert_eq!(look(player(egg, 7).unwrap()), (CellState::Done, None));
        assert_eq!(look(kit(egg, 0).unwrap()), (CellState::Done, None));
        assert_eq!(label_look(egg), (CellState::DoneWithErrors, None));
    }

    // The check's and the run's same finding are listed once on the cell.
    let rows = tool.rows();
    let cell = player(row(rows, "/egg/"), 5).unwrap();
    let listed = cell
        .messages
        .iter()
        .filter(|message| message.code.code.as_ref() == code.as_ref())
        .count();
    assert_eq!(
        listed,
        1,
        "the drop-file finding is listed once, not once per check and run: {:?}",
        cell.messages
            .iter()
            .map(|message| message.code.code.as_ref())
            .collect::<Vec<_>>()
    );

    let occurrences = |nodes: &[accesskit::Node]| {
        nodes
            .iter()
            .filter(|node| {
                node.value()
                    .is_some_and(|text| text.contains(code.as_ref()))
            })
            .count()
    };
    // The log reaches its end on the frame after its lines arrive, and the text of a line scrolled
    // out of view is in no node: counted on the first frame, the finding's line may be gone by the
    // click.
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let before_click = occurrences(&nodes);
    let cell_node = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("05"))
        .expect("player 05's cell");
    let nodes = click_on(&mut window, cell_node, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
    // The log holds the code too, so only a window opened by the click raises the count.
    assert!(
        occurrences(&nodes) > before_click,
        "the detail window shows the finding"
    );
}

// TC-GUI-12
#[test]
fn an_export_copied_in_after_the_last_check_keeps_its_outcomes() {
    let (temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_late_export", list_teams);
    let root = temp.path();
    {
        let rows = tool.rows();
        assert!(
            !rows.iter().any(|row| row.label.text == "/co/"),
            "premise: the check has no /co/ row before the late export"
        );
        assert!(
            !tool.live_check.layouts().is_empty(),
            "premise: the last check's layouts are what the run's events are placed through"
        );
    }
    add_player(root, "co Midcup Late", "05 - A");
    add_kit(root, "co Midcup Late", "g1");
    complete(&root.join("exports/co Midcup Late"), PesVersion::Pes21, &[]);

    compile(&mut window, &nodes, &mut tool, &ctx);

    let rows = tool.rows();
    let co = row(rows, "/co/");
    assert_eq!(
        look(player(co, 5).unwrap()),
        (CellState::Done, None),
        "the late export's player cell shows its compile's outcome"
    );
    assert_eq!(
        look(kit(co, 0).unwrap()),
        (CellState::Done, None),
        "the late export's kit cell shows its compile's outcome"
    );
    assert_eq!(
        label_look(co),
        (CellState::Done, None),
        "the late export's label shows its compile's outcome"
    );
}

// TC-GUI-12
#[test]
fn a_player_folder_added_or_re_slotted_after_the_last_check_shows_its_outcome() {
    let (temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_new_slots", |root| {
            add_player(root, "egg Midcup Tracer", "07 - B");
        });
    {
        let rows = tool.rows();
        let egg = row(rows, "/egg/");
        assert!(player(egg, 7).is_some(), "premise: 07 has a cell");
        assert!(
            player(egg, 8).is_none() && player(egg, 9).is_none(),
            "premise: 08 and 09 have none"
        );
    }
    // The folder the last check saw moves to another slot, and a new one joins, after it.
    let players = temp.path().join("exports/egg Midcup Tracer/Players");
    fs::rename(players.join("07 - B"), players.join("08 - D")).unwrap();
    add_player(temp.path(), "egg Midcup Tracer", "09 - C");

    compile(&mut window, &nodes, &mut tool, &ctx);

    let rows = tool.rows();
    let egg = row(rows, "/egg/");
    for slot in [5, 8, 9] {
        assert_eq!(
            look(player(egg, slot).unwrap()),
            (CellState::Done, None),
            "player {slot}'s cell shows its compile's outcome"
        );
    }
    assert_eq!(
        label_look(egg),
        (CellState::Done, None),
        "the label takes the export's outcome"
    );
}

// TC-GUI-12
#[test]
fn a_packed_exports_cell_shows_its_compile_s_outcome() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_packed_export", |root| {
            list_teams(root);
            fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures/sources/egg Midcup Tracer.zip"),
                root.join("exports/co Midcup Tracer.zip"),
            )
            .unwrap();
        });
    {
        let rows = tool.rows();
        assert_ne!(
            look(player(row(rows, "/co/"), 5).unwrap()),
            (CellState::Done, None),
            "premise: /co/'s player 05 is not Done before the compile"
        );
    }

    compile(&mut window, &nodes, &mut tool, &ctx);

    let rows = tool.rows();
    assert_eq!(
        look(player(row(rows, "/co/"), 5).unwrap()),
        (CellState::Done, None),
        "the packed export's player cell shows its compile's outcome"
    );
}

/// A PNG of one colour with an alpha channel, `alpha` in every pixel of it.
fn picture(width: u32, height: u32, alpha: u8) -> Vec<u8> {
    let pixels = [200, 30, 40, alpha].repeat((width * height) as usize);
    dds_convert::encode_png(&pixels, width, height).unwrap()
}

/// The size in VRAM of the cell `cell` of the row labelled `/co/`, and how many textures it
/// counts as DXT5 without knowing.
fn in_vram(tool: &mut Tool, cell: impl Fn(&Row) -> Option<&Cell>) -> (u64, usize) {
    let cell = cell(row(tool.rows(), "/co/")).unwrap();
    let vram = cell.size.unwrap().vram.unwrap();
    (vram, cell.size_detail.assumed_dxt5)
}

// The chain of a 1024 x 1024 texture takes 1,398,128 bytes as DXT5 and half that as DXT1; a
// 512 x 512 one's 349,552 as DXT5.
// TC-GUI-29
#[test]
fn a_compile_gives_each_picture_the_size_of_the_texture_it_made() {
    let opaque = "co Midcup Sizes/Players/06 - A/skin.png";
    let (temp, ctx, mut tool, mut window, nodes) = checked_window("run_compile_sizes", |root| {
        list_teams(root);
        add_file(root, opaque, &picture(1024, 1024, 255));
        add_file(
            root,
            "co Midcup Sizes/Players/07 - B/skin.png",
            &picture(1024, 1024, 128),
        );
    });
    for slot in [6, 7] {
        assert_eq!(
            in_vram(&mut tool, |row| player(row, slot)),
            (1_398_128, 1),
            "premise: before a compile player {slot}'s picture counts as DXT5"
        );
    }

    compile(&mut window, &nodes, &mut tool, &ctx);

    assert_eq!(in_vram(&mut tool, |row| player(row, 6)), (699_064, 0));
    assert_eq!(in_vram(&mut tool, |row| player(row, 7)), (1_398_128, 0));
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    let nodes = pin_cell(&mut window, &nodes, "06", &mut tool, &ctx);
    assert!(shows_text(&nodes, "In VRAM: 0.7 MB"));

    add_file(temp.path(), opaque, &picture(512, 512, 255));
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(
        in_vram(&mut tool, |row| player(row, 6)),
        (349_552, 1),
        "a picture changed since the compile counts as DXT5 again"
    );
    assert_eq!(
        in_vram(&mut tool, |row| player(row, 7)),
        (1_398_128, 0),
        "the unchanged one keeps its size, read again with its export"
    );

    let exports = temp.path().join("exports");
    let renamed = exports.join("co Midcup Renamed");
    fs::rename(exports.join("co Midcup Sizes"), &renamed).unwrap();
    let players = renamed.join("Players");
    fs::rename(players.join("07 - B"), players.join("07 - C")).unwrap();
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(row(tool.rows(), "/co/").key, "co Midcup Renamed", "premise");
    assert_eq!(
        in_vram(&mut tool, |row| player(row, 7)),
        (1_398_128, 0),
        "a picture under another path keeps its size"
    );
}

// The kit is drawn for the other engine and its number atlas is a column, so the compile
// converts a re-laid copy of each. The atlas becomes a row of 2048 x 256, whose chain is 43,697
// blocks; the main texture's is 5,463. A DXT1's block takes 8 bytes.
// TC-GUI-29
#[test]
fn a_compile_gives_a_re_laid_kit_picture_the_size_of_the_texture_it_made() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_kit_sizes", |root| {
            list_teams(root);
            for (file, bytes) in [
                ("kit.png", picture(256, 256, 255)),
                ("kit_back.png", picture(128, 2048, 255)),
                ("pre-fox", Vec::new()),
            ] {
                add_file(root, &format!("co Midcup Sizes/Kits/p1/{file}"), &bytes);
            }
        });
    assert_eq!(
        in_vram(&mut tool, |row| kit(row, 1)).1,
        2,
        "premise: before a compile both pictures count as DXT5"
    );

    compile(&mut window, &nodes, &mut tool, &ctx);

    assert_eq!(
        in_vram(&mut tool, |row| kit(row, 1)),
        ((5_463 + 43_697) * 8, 0)
    );
}

// TC-GUI-12
#[test]
fn a_finding_only_the_compile_gives_joins_its_cell() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_kit_config", |root| {
            list_teams(root);
            add_player(root, "co Full Kits", "05 - A");
            add_kit(root, "co Full Kits", "g1");
            // The p1 kit holds a main texture, menu colors and icon but no
            // `config.toml`, so only the compile can give it one.
            for file in ["kit.dds", "colors.txt", "icon_11"] {
                let bytes = fs::read(tracer().join("Kits/g1").join(file)).unwrap();
                add_file(root, &format!("co Full Kits/Kits/p1 - Home/{file}"), &bytes);
            }
            complete(&root.join("exports/co Full Kits"), PesVersion::Pes21, &[]);
        });
    {
        let rows = tool.rows();
        let cell = kit(row(rows, "/co/"), 1).unwrap();
        assert!(
            !codes(cell).contains(&"kit_config_generated"),
            "premise: the check gives the K1 cell no kit_config_generated"
        );
    }

    compile(&mut window, &nodes, &mut tool, &ctx);

    let rows = tool.rows();
    let codes = codes(kit(row(rows, "/co/"), 1).unwrap());
    assert_eq!(
        codes.last(),
        Some(&"kit_config_generated"),
        "the compile's finding is the cell's last message"
    );
    assert_eq!(
        codes
            .iter()
            .filter(|code| **code == "kit_config_generated")
            .count(),
        1,
        "the compile's finding is listed once: {codes:?}"
    );
}

/// The menu icon and colours of the kit `UniColor.bin` numbers `number` in the record of /co/,
/// team 714, of the CPK a compile installed under `root`.
fn written_icon(root: &Path, number: u8) -> KitIcon {
    let file = fs::File::open(root.join("PES/download/4cc_99_test.cpk")).unwrap();
    let mut cpk = cpk::CpkArchive::open(file).unwrap();
    let mut entries = cpk.entries().iter();
    let entry = entries
        .find(|entry| entry.path == crate::paths::UNI_COLOR)
        .unwrap()
        .clone();
    let bin = cpk.read(&entry).unwrap();
    // The team's ID in four bytes, the count of kits in one, then eight bytes a kit.
    let record = &bin[(714 - 100) * 85..][..85];
    let (kits, _) = record[5..].as_chunks::<8>();
    let [_, icon, r1, g1, b1, r2, g2, b2] = *kits[..usize::from(record[4])]
        .iter()
        .find(|kit| kit[0] == number)
        .unwrap();
    kit_icon(icon, [[r1, g1, b1], [r2, g2, b2]])
}

// TC-GUI-10
#[test]
fn a_kit_s_cell_shows_the_colours_a_compile_wrote_until_its_colors_txt_lists_two() {
    let colors = "co Full Kits/Kits/p1/colors.txt";
    let (temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_kit_colours", |root| {
            list_teams(root);
            add_player(root, "co Full Kits", "05 - A");
            for folder in ["g1", "p1", "p2"] {
                add_kit(root, "co Full Kits", folder);
            }
            fs::remove_file(root.join("exports").join(colors)).unwrap();
            // The check reads the whole header; the pixel data cut short fails p2's task.
            let texture = fs::read(tracer().join("Kits/g1/kit.dds")).unwrap();
            add_file(root, "co Full Kits/Kits/p2/kit.dds", &texture[..200]);
            complete(&root.join("exports/co Full Kits"), PesVersion::Pes21, &[]);
        });
    let cells = |tool: &mut Tool| [1, 2].map(|slot| kit(row(tool.rows(), "/co/"), slot).cloned());
    let icons = |tool: &mut Tool| cells(tool).map(|cell| cell.unwrap().kit_icon);
    assert_eq!(icons(&mut tool), [None, Some(tracer_icon())], "before it");

    compile(&mut window, &nodes, &mut tool, &ctx);

    let [_, p2] = cells(&mut tool);
    let ring = p2.unwrap().outline;
    assert_eq!(ring, Some(Outline::Error), "premise: p2's task failed");
    let [taken, left] = [0, 1].map(|number| written_icon(temp.path(), number));
    let missing = kit_icon(taken.number, [[255, 0, 255], [0, 0, 0]]);
    assert_ne!(taken, missing, "premise: p1's texture gives a pair");
    assert_ne!(left, tracer_icon(), "premise: p2's pair was not written");
    assert_eq!(icons(&mut tool), [Some(taken), Some(left)], "after it");

    add_file(temp.path(), colors, b"#0a1b2c\n#d4e5f6\n");
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    let listed = kit_icon(11, [[0x0a, 0x1b, 0x2c], [0xd4, 0xe5, 0xf6]]);
    assert_eq!(icons(&mut tool), [Some(listed), Some(left)], "listed since");
}
