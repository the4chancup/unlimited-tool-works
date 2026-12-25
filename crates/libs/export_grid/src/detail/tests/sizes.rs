use super::*;
use crate::cells::{CellSize, NamedSize, SizeDetail, SizeKind};
use crate::testing::text_shape;

const MB: u64 = 1_048_576;

/// `names` with their sizes in MB.
fn named(names: &[(&str, u64)]) -> Vec<NamedSize> {
    names
        .iter()
        .map(|(name, megabytes)| NamedSize {
            name: (*name).to_owned(),
            disk: megabytes * MB,
        })
        .collect()
}

/// `kind`'s cell of 54 MB on disk and 60 in VRAM, its text `text`, saying `size_detail` of them.
fn sized(text: &str, kind: SizeKind, size_detail: SizeDetail) -> Cell {
    Cell {
        size: Some(CellSize {
            kind,
            disk: 54 * MB,
            vram: Some(60 * MB),
        }),
        size_detail,
        ..cell(text, "", Vec::new())
    }
}

/// The player's cell of the draft: a shared folder, and two files of the ones in it.
fn full_cell() -> Cell {
    let detail = SizeDetail {
        assumed_dxt5: 3,
        shared: named(&[("Boots/Kaiju", 22), ("Faces/Round", 2)]),
        largest: named(&[("Boots/Kaiju/boots.dds", 18), ("face.dds", 14)]),
    };
    sized("p1", SizeKind::Player, detail)
}

/// A scene in the Sizes colouring whose one row holds `cells`.
fn sizes_scene(cells: Vec<Cell>) -> Scene {
    let mut scene = Scene::new();
    scene.rows = vec![look_row(cells)];
    scene.colouring = Colouring::Sizes;
    scene
}

/// The frame with `text`'s window pinned.
fn pinned(scene: &mut Scene, text: &str) -> Drawn {
    let at = scene.settled().one(text).center();
    scene.click(at).1
}

/// The lines the open window shows between its state and its findings, top to bottom, the texts
/// of one line joined by ` | ` from left to right.
fn block_lines(drawn: &Drawn) -> Vec<String> {
    let top = drawn.one("Checked").bottom();
    let bottom = drawn.one("No findings.").top();
    let window = window_rect(drawn);
    let mut texts: Vec<(Rect, &str)> = drawn
        .nodes
        .iter()
        .filter(|node| node.role() == egui::accesskit::Role::Label)
        .filter_map(|node| Some((crate::testing::bounds(node), node.value()?)))
        .filter(|(rect, _)| window.contains(rect.center()))
        .filter(|(rect, _)| top < rect.center().y && rect.center().y < bottom)
        .collect();
    texts.sort_by(|a, b| a.0.center().y.total_cmp(&b.0.center().y));
    let mut lines: Vec<Vec<(Rect, &str)>> = Vec::new();
    for (rect, text) in texts {
        match lines.last_mut() {
            Some(line) if rect.center().y - line[0].0.center().y < 4.0 => line.push((rect, text)),
            _ => lines.push(vec![(rect, text)]),
        }
    }
    lines
        .into_iter()
        .map(|mut line| {
            line.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
            let texts: Vec<&str> = line.into_iter().map(|(_, text)| text).collect();
            texts.join(" | ")
        })
        .collect()
}

#[test]
fn the_window_gives_a_cell_s_sizes_in_the_sizes_colouring_alone() {
    let mut scene = sizes_scene(vec![full_cell()]);
    let drawn = pinned(&mut scene, "p1");
    assert_eq!(
        block_lines(&drawn),
        [
            "On disk: 54 MB",
            "In VRAM: 60 MB (3 textures counted as DXT5 until a compile)",
            "Includes Boots/Kaiju, 22 MB, a shared folder he links to",
            "Includes Faces/Round, 2.0 MB, a shared folder he links to",
            "Largest files, on disk",
            "Boots/Kaiju/boots.dds | 18 MB",
            "face.dds | 14 MB",
        ]
    );
    let monospace = |text: &str| {
        let font = &text_shape(&drawn, text).galley.job.sections[0]
            .format
            .font_id;
        font.family == egui::FontFamily::Monospace
    };
    assert!(monospace("face.dds") && !monospace("14 MB"));
    let weak = dark().weak_text_color();
    for (text, is_weak) in [
        ("On disk: 54 MB", false),
        (
            "Includes Faces/Round, 2.0 MB, a shared folder he links to",
            true,
        ),
        ("Largest files, on disk", true),
        ("face.dds", false),
    ] {
        let colour = text_shape(&drawn, text).galley.job.sections[0].format.color;
        assert_eq!(colour == weak, is_weak, "{text} in the weak colour");
    }

    scene.colouring = Colouring::Status;
    assert_eq!(block_lines(&scene.settled()), Vec::<String>::new());
}

// What differs from a cell to the next: the note on the textures, the heading, the sizes missing.
#[test]
fn the_sizes_say_what_was_measured_of_each_cell() {
    let assumed = |text: &str, assumed_dxt5: usize| {
        let detail = SizeDetail {
            assumed_dxt5,
            ..SizeDetail::default()
        };
        sized(text, SizeKind::Kit, detail)
    };
    let with_a_file = |text: &str, kind: SizeKind| {
        let detail = SizeDetail {
            largest: named(&[("05.dds", 54)]),
            ..SizeDetail::default()
        };
        sized(text, kind, detail)
    };
    let mut no_vram = assumed("p3", 0);
    no_vram.size.as_mut().unwrap().vram = None;
    let mut scene = sizes_scene(vec![
        assumed("p1", 0),
        assumed("p2", 1),
        no_vram,
        cell("p4", "", Vec::new()),
        with_a_file("p5", SizeKind::Portraits),
        with_a_file("p6", SizeKind::Kit),
    ]);
    scene.rows[0].label = sized(
        "/t/",
        SizeKind::Export,
        SizeDetail {
            largest: named(&[("05 - Kaiju", 54)]),
            ..SizeDetail::default()
        },
    );
    let files: &[&str] = &[
        "On disk: 54 MB",
        "In VRAM: 60 MB",
        "Largest files, on disk",
        "05.dds | 54 MB",
    ];
    for (text, lines) in [
        ("p1", &["On disk: 54 MB", "In VRAM: 60 MB"] as &[&str]),
        (
            "p2",
            &[
                "On disk: 54 MB",
                "In VRAM: 60 MB (a texture counted as DXT5 until a compile)",
            ],
        ),
        ("p3", &["On disk: 54 MB", "In VRAM: not measured"]),
        ("p4", &["Not measured yet"]),
        ("p5", files),
        ("p6", files),
        (
            "/t/",
            &[
                "On disk: 54 MB",
                "In VRAM: 60 MB",
                "Largest players, on disk",
                "05 - Kaiju | 54 MB",
            ],
        ),
    ] {
        assert_eq!(block_lines(&pinned(&mut scene, text)), lines, "{text}");
    }
}

#[test]
fn a_long_name_is_cut_and_moves_neither_its_size_nor_the_window_s_edge() {
    let long = "hair_".repeat(20);
    let detail = SizeDetail {
        largest: named(&[(&long, 18), ("face.dds", 14)]),
        ..SizeDetail::default()
    };
    let mut scene = sizes_scene(vec![
        sized("p1", SizeKind::Player, detail),
        cell("p2", "", Vec::new()),
    ]);
    let width = window_rect(&pinned(&mut scene, "p2")).width();
    let drawn = pinned(&mut scene, "p1");
    let window = window_rect(&drawn);
    assert_eq!(window.width(), width, "as wide as a window with no name");
    let size = drawn.one("18 MB");
    let edge = window.right() - 1.0 - f32::from(BODY_MARGIN);
    assert!(
        (size.right() - edge).abs() <= 0.5,
        "{size:?} ends at {edge}"
    );
    assert_eq!(drawn.one("14 MB").right(), size.right());
    assert!(text_shape(&drawn, &long).galley.elided, "cut short");
    assert!(drawn.one(&long).right() <= size.left());
}

#[test]
fn the_sizes_stand_apart_from_the_state_and_the_findings() {
    let mut scene = sizes_scene(vec![full_cell(), cell("p2", "", Vec::new())]);
    let drawn = pinned(&mut scene, "p2");
    assert_gaps(
        &drawn,
        &[
            ("Checked", "Not measured yet", 6.0),
            ("Not measured yet", "No findings.", 6.0),
        ],
    );
    let drawn = pinned(&mut scene, "p1");
    let (kaiju, round) = (
        "Includes Boots/Kaiju, 22 MB, a shared folder he links to",
        "Includes Faces/Round, 2.0 MB, a shared folder he links to",
    );
    assert_gaps(
        &drawn,
        &[
            (kaiju, round, 0.0),
            (round, "Largest files, on disk", 4.0),
            ("Largest files, on disk", "18 MB", 0.0),
            ("18 MB", "14 MB", 0.0),
        ],
    );
}

#[test]
fn the_findings_scroll_under_the_sizes() {
    let mut player = full_cell();
    player.messages = (1..=30)
        .map(|slot| {
            finding(
                "file_not_used",
                Severity::Warning,
                folder("Players/01 - A"),
                &[("slot", &format!("{slot:02}"))],
            )
        })
        .collect();
    let mut scene = sizes_scene(vec![player]);
    let drawn = pinned(&mut scene, "p1");
    let (sizes, first) = (drawn.one("On disk: 54 MB"), drawn.one("slot=01"));
    scene.frame(wheel(first.center(), vec2(0.0, -200.0)));
    scene.wait(1.0);
    scene.idle();
    let drawn = scene.idle();
    assert!(
        drawn.all("slot=01").first().map(Rect::top) != Some(first.top()),
        "premise: the findings scrolled"
    );
    assert_eq!(drawn.one("On disk: 54 MB"), sizes, "the sizes stay");
    let button = drawn.one("Open folder");
    assert!(button.bottom() <= scene.window.screen.y, "{button:?}");
}
