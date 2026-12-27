//! The geometry and paint tests: the screen's spot mapping and its snap,
//! the turf and the lines, the markers' badge, position, name, portrait
//! and corners, the rows' coloured names.

use pes_savefile::model::instruction::Instruction;
use pes_savefile::schema::fields::InstructionSide;
use pes_savefile::schema::instruction;
use pes_version::PesVersion;

use super::drops::badge_texts;
use super::*;
use crate::tactics::{FieldedMark, Medal};
use crate::test_support::{
    Headless, centre, entry, fixture_rows, fixture_tactics, is_selection, last_rect_fill,
    painted_color, pointer_at, roster_rows,
};
use crate::violations::CROSS;

/// An outfield slot at (`x`, `y`), for the pure mapping tests.
fn outfield(x: u8, y: u8) -> FormationSlot {
    FormationSlot { position: 1, x, y }
}

// The bottom penalty box's right line ends, on its outer side, at the
// canvas' centre 160 plus half the box's width plus half the 2-point
// stroke: PES 2017's box is 130 wide, PES 2021's 160.
#[test]
fn the_penalty_box_right_line_s_outer_edge_is_half_the_box_and_half_a_stroke_past_the_centre() {
    assert_eq!(penalty_box_right(PesVersion::Pes17), 226.0);
    assert_eq!(penalty_box_right(PesVersion::Pes21), 241.0);
}

// The formation screen's own slot-to-spot mapping: x 0 to 104 across
// the canvas' width, y 24 at canvas 200.8, just below the halfway line
// drawn at 192 (y 25.3), the attack end up; the keeper sits on the goal
// area's line whatever his stored spot.
#[test]
fn the_badge_centre_is_the_screens_spot_mapping() {
    let origin = egui::pos2(40.0, 80.0);
    near(
        badge_centre(origin, outfield(52, 24)),
        origin + egui::vec2(159.8, 200.8),
        0.05,
    );
    near(
        badge_centre(origin, outfield(0, 0)),
        origin + egui::vec2(12.8, 363.8),
        0.05,
    );
    near(
        badge_centre(origin, outfield(104, 48)),
        origin + egui::vec2(306.8, 37.7),
        0.05,
    );
    for (x, y) in [(52, 3), (10, 40)] {
        near(
            badge_centre(origin, FormationSlot { position: 0, x, y }),
            origin + egui::vec2(160.0, 358.5),
            0.05,
        );
    }
}

// `snap` is the mapping's inverse: every stored (x, y) inside the
// movable range round-trips, one outside it snaps to the range's edge,
// and under a ruleset that allows illegal formations the whole stored
// grid round-trips.
#[test]
fn snap_inverts_the_mapping_and_clamps_to_the_spot_range() {
    let origin = egui::pos2(40.0, 80.0);
    for x in 0..=GRID_X {
        for y in 0..=GRID_Y {
            let slot = outfield(x, y);
            assert_eq!(
                snap(badge_centre(origin, slot), origin, &outfield_range(false)),
                (
                    x.clamp(*MOVABLE_X.start(), *MOVABLE_X.end()),
                    y.clamp(*MOVABLE_Y.start(), *MOVABLE_Y.end())
                ),
                "({x}, {y}), the flag off"
            );
            assert_eq!(
                snap(badge_centre(origin, slot), origin, &outfield_range(true)),
                (x, y),
                "({x}, {y}), the flag on"
            );
        }
    }
    assert_eq!(
        snap(
            origin + egui::vec2(500.0, 200.0),
            origin,
            &outfield_range(false)
        ),
        (99, 24),
        "past the right edge"
    );
    assert_eq!(
        snap(
            origin + egui::vec2(160.0, 500.0),
            origin,
            &outfield_range(false)
        ),
        (52, 4),
        "past the near edge"
    );
    assert_eq!(
        snap(
            origin + egui::vec2(-50.0, -50.0),
            origin,
            &outfield_range(false)
        ),
        (5, 47),
        "past the far corner"
    );
}

// The marker's whole box: the badge's width, the portrait's top to the
// name's bottom, the badge centre clamped so it stays inside the canvas.
#[test]
fn the_marker_box_centres_on_the_badge_and_stays_inside() {
    let origin = egui::pos2(40.0, 80.0);
    let canvas = egui::Rect::from_min_size(origin, PITCH);
    let rect = marker_rect(badge_centre(origin, outfield(52, 24)), canvas, true);
    near(rect.min, origin + egui::vec2(134.8, 143.8), 0.05);
    near(rect.max, origin + egui::vec2(184.8, 220.8), 0.05);
    let bare = marker_rect(badge_centre(origin, outfield(52, 24)), canvas, false);
    near(bare.min, origin + egui::vec2(134.8, 193.8), 0.05);
    assert_eq!(
        bare.max, rect.max,
        "with the portraits off only the top differs, at the badge's"
    );
    assert_eq!(
        marker_rect(origin + egui::vec2(-30.0, 200.0), canvas, true).left(),
        canvas.left(),
        "a centre past the left edge clamps to it"
    );
    assert_eq!(
        marker_rect(origin + egui::vec2(350.0, 200.0), canvas, true).right(),
        canvas.right(),
        "a centre past the right edge clamps to it"
    );
    assert_eq!(
        marker_rect(origin + egui::vec2(160.0, -30.0), canvas, true).top(),
        canvas.top(),
        "a centre past the top clamps to it"
    );
    assert_eq!(
        marker_rect(origin + egui::vec2(160.0, 410.0), canvas, true).bottom(),
        canvas.bottom(),
        "a centre past the bottom clamps to it"
    );
}

// The turf: the game texture's own size, each screen's horizontal bands
// dark at both ends over its two greens, the grain a fixed noise of its
// luma deviation, deterministic. PES 2017's seven bands, `#1f4b17` and
// `#2c5d24`, grain 6.8: the inner five 80 texture rows tall, the middle
// one light and centred on the halfway line; PES 2021's eleven equal
// bands, `#2d571d` and `#35602a`, grain 3.5. A version not measured yet
// (PES 2019) paints PES 2021's.
#[test]
fn the_turf_is_each_screens_bands_with_its_grain() {
    let pes_2021_starts: &[usize] = &[53, 105, 158, 210, 262, 315, 367, 419, 472, 524];
    for (version, starts, dark, light, grain) in [
        (
            PesVersion::Pes17,
            &[87, 167, 248, 327, 407, 488][..],
            [0x1f, 0x4b, 0x17],
            [0x2c, 0x5d, 0x24],
            6.8,
        ),
        (
            PesVersion::Pes21,
            pes_2021_starts,
            [0x2d, 0x57, 0x1d],
            [0x35, 0x60, 0x2a],
            3.5,
        ),
        (
            PesVersion::Pes19,
            pes_2021_starts,
            [0x2d, 0x57, 0x1d],
            [0x35, 0x60, 0x2a],
            3.5,
        ),
    ] {
        let image = turf_image(pitch_look(version), false);
        assert_eq!(image.size, TURF_SIZE);
        // A row's or band's mean channel.
        let mean = |rows: &[usize], channel: usize| {
            let (mut sum, mut n) = (0.0f64, 0usize);
            for &y in rows {
                for x in 0..image.width() {
                    sum += f64::from(image.pixels[y * image.width() + x][channel]);
                    n += 1;
                }
            }
            sum / n as f64
        };
        // Band `band`'s rows: from its start (0 for the first) to the
        // next one's (the texture's height for the last).
        let rows_of = |band: usize| {
            let top = if band == 0 { 0 } else { starts[band - 1] };
            let bottom = starts.get(band).copied().unwrap_or(image.height());
            (top..bottom).collect::<Vec<usize>>()
        };
        for band in 0..=starts.len() {
            let base = if band % 2 == 0 { dark } else { light };
            let rows = rows_of(band);
            for (channel, &base) in base.iter().enumerate() {
                assert!(
                    (mean(&rows, channel) - f64::from(base)).abs() <= 1.0,
                    "{version:?} band {band} channel {channel}"
                );
                // Its first and last row alone too: a boundary one row
                // off puts one of them in the neighbouring band.
                for row in [rows[0], rows[rows.len() - 1]] {
                    assert!(
                        (mean(&[row], channel) - f64::from(base)).abs() <= 2.0,
                        "{version:?} band {band} row {row} channel {channel}"
                    );
                }
            }
        }
        // Dark at both ends, light in the middle.
        for (row, base) in [(0usize, dark), (575, dark), (288, light)] {
            for (channel, &base) in base.iter().enumerate() {
                assert!(
                    (mean(&[row], channel) - f64::from(base)).abs() <= 1.0,
                    "{version:?} row {row} channel {channel}"
                );
            }
        }
        // The grain, away from band 1's edges.
        let lumas: Vec<f64> = (starts[0] + 1..starts[1] - 1)
            .flat_map(|y| (0..image.width()).map(move |x| (y, x)))
            .map(|(y, x)| f64::from(image.pixels[y * image.width() + x].intensity()) * 255.0)
            .collect();
        let mean_luma = lumas.iter().sum::<f64>() / lumas.len() as f64;
        let std = (lumas.iter().map(|l| (l - mean_luma).powi(2)).sum::<f64>() / lumas.len() as f64)
            .sqrt();
        assert!(
            (grain - 0.5..=grain + 0.5).contains(&std),
            "{version:?}: the grain's luma deviation {std}"
        );
        assert_eq!(
            turf_image(pitch_look(version), false).pixels,
            image.pixels,
            "{version:?}: deterministic"
        );
    }
}

// The grain itself, pixel-exact on row 0's dark band of PES 2021's
// look: the fixed-seed xorshift32's known answer.
#[test]
fn the_turf_grain_is_the_fixed_seed_xorshift() {
    let image = turf_image(pitch_look(PesVersion::Pes21), false);
    for (x, expected) in [
        egui::Color32::from_rgb(43, 85, 27),
        egui::Color32::from_rgb(50, 92, 34),
        egui::Color32::from_rgb(45, 87, 29),
        egui::Color32::from_rgb(39, 81, 23),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(image.pixels[x], expected, "pixel {x}");
    }
}

// The flat turf a picture may ask for: the grained turf's bands, each
// one colour throughout, with no grain.
#[test]
fn the_flat_turf_is_the_bands_without_the_grain() {
    for (version, starts, dark, light) in [
        (
            PesVersion::Pes17,
            &[87, 167, 248, 327, 407, 488][..],
            egui::Color32::from_rgb(0x1f, 0x4b, 0x17),
            egui::Color32::from_rgb(0x2c, 0x5d, 0x24),
        ),
        (
            PesVersion::Pes21,
            &[53, 105, 158, 210, 262, 315, 367, 419, 472, 524][..],
            egui::Color32::from_rgb(0x2d, 0x57, 0x1d),
            egui::Color32::from_rgb(0x35, 0x60, 0x2a),
        ),
    ] {
        let image = turf_image(pitch_look(version), true);
        for y in 0..image.height() {
            let band = starts.iter().filter(|&&start| start <= y).count();
            let expected = if band % 2 == 0 { dark } else { light };
            for x in 0..image.width() {
                assert_eq!(
                    image.pixels[y * image.width() + x],
                    expected,
                    "{version:?} ({x}, {y})"
                );
            }
        }
    }
}

// The lines `pitch` paints for each version, read off the painted shapes
// in canvas-relative coordinates: the halfway line, the centre circle,
// the two penalty boxes and goal areas as segments, the two arcs as
// paths; every stroke white at 20%, 2 px wide. PES 2017's screen: goal
// lines at 0 and 382, the halfway line at 191, circle 29, box 130 by
// 52.3, goal area 62 by 15.7, arc 28.5 about the spot 38 from the goal
// line. PES 2021's: 0 and 384, 192, 37, 160 by 66, 74 by 22, 36 about
// 44. A version not measured yet (PES 2019) paints PES 2021's.
#[test]
fn the_painted_lines_are_each_screens_markings() {
    type Segment = ((f32, f32), (f32, f32));
    let pes_2021: [Segment; 13] = [
        ((80.0, 0.0), (80.0, 66.0)),
        ((123.0, 0.0), (123.0, 22.0)),
        ((197.0, 0.0), (197.0, 22.0)),
        ((240.0, 0.0), (240.0, 66.0)),
        ((123.0, 22.0), (197.0, 22.0)),
        ((80.0, 66.0), (240.0, 66.0)),
        ((0.0, 192.0), (320.0, 192.0)),
        ((80.0, 318.0), (240.0, 318.0)),
        ((80.0, 318.0), (80.0, 384.0)),
        ((240.0, 318.0), (240.0, 384.0)),
        ((123.0, 362.0), (197.0, 362.0)),
        ((123.0, 362.0), (123.0, 384.0)),
        ((197.0, 362.0), (197.0, 384.0)),
    ];
    let pes_2017: [Segment; 13] = [
        ((95.0, 0.0), (95.0, 52.3)),
        ((129.0, 0.0), (129.0, 15.7)),
        ((191.0, 0.0), (191.0, 15.7)),
        ((225.0, 0.0), (225.0, 52.3)),
        ((129.0, 15.7), (191.0, 15.7)),
        ((95.0, 52.3), (225.0, 52.3)),
        ((0.0, 191.0), (320.0, 191.0)),
        ((95.0, 329.7), (225.0, 329.7)),
        ((95.0, 329.7), (95.0, 382.0)),
        ((225.0, 329.7), (225.0, 382.0)),
        ((129.0, 366.3), (191.0, 366.3)),
        ((129.0, 366.3), (129.0, 382.0)),
        ((191.0, 366.3), (191.0, 382.0)),
    ];
    // Per version: the box segments with the halfway line, the halfway
    // line's y and the circle's radius, the arc's radius, its two spots'
    // y and the box's depth.
    for (version, expected, halfway, circle, radius, spots, box_depth) in [
        (
            PesVersion::Pes17,
            pes_2017,
            191.0,
            29.0,
            28.5,
            [38.0, 344.0],
            52.3,
        ),
        (
            PesVersion::Pes21,
            pes_2021,
            192.0,
            37.0,
            36.0,
            [44.0, 340.0],
            66.0,
        ),
        (
            PesVersion::Pes19,
            pes_2021,
            192.0,
            37.0,
            36.0,
            [44.0, 340.0],
            66.0,
        ),
    ] {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);

        let (nodes, shapes) = window.pitch_paint(version, &mut tactics, &mut view, &roster);
        let canvas = canvas_rect(&nodes);
        let at = |x: f32, y: f32| canvas.min + egui::vec2(x, y);
        let mut segments: Vec<egui::Rect> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.color == Palette::DARK.pitch_lines =>
                {
                    assert_eq!(stroke.width, 2.0, "every line 2 px");
                    Some(egui::Rect::from_two_pos(points[0], points[1]))
                }
                _ => None,
            })
            .collect();
        segments.sort_by(|a, b| {
            (a.min.y, a.min.x, a.max.y, a.max.x)
                .partial_cmp(&(b.min.y, b.min.x, b.max.y, b.max.x))
                .expect("ordered bounds")
        });
        assert_eq!(
            segments.len(),
            13,
            "{version:?}: the halfway line and the twelve box segments"
        );
        for (segment, (a, b)) in segments.iter().zip(expected) {
            let rect = egui::Rect::from_two_pos(at(a.0, a.1), at(b.0, b.1));
            assert!(
                segment.min.distance(rect.min) <= 0.01 && segment.max.distance(rect.max) <= 0.01,
                "{version:?}: {segment:?} is {rect:?}"
            );
        }
        let circles: Vec<(egui::Pos2, f32)> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(shape) if shape.stroke.color == Palette::DARK.pitch_lines => {
                    assert_eq!(shape.stroke.width, 2.0);
                    Some((shape.center, shape.radius))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            circles,
            [(at(160.0, halfway), circle)],
            "{version:?}: the centre circle"
        );
        let mut arcs: Vec<Vec<egui::Pos2>> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Path(shape)
                    if matches!(
                        shape.stroke.color,
                        egui::epaint::ColorMode::Solid(color) if color == Palette::DARK.pitch_lines
                    ) =>
                {
                    assert_eq!(shape.stroke.width, 2.0);
                    assert!(!shape.closed, "the arc is an open path");
                    Some(shape.points.clone())
                }
                _ => None,
            })
            .collect();
        arcs.sort_by(|a, b| a[0].y.partial_cmp(&b[0].y).expect("ordered arcs"));
        assert_eq!(arcs.len(), 2, "{version:?}: one arc per end");
        // Each arc: 17 points on its radius about the spot, only the part
        // beyond the box's far edge (the box's depth less the spot's, the
        // top spot being as far from its goal line at 0), its two ends on
        // that edge.
        let beyond = box_depth - spots[0];
        for (points, spot, into_field) in [
            (arcs[0].as_slice(), at(160.0, spots[0]), 1.0),
            (arcs[1].as_slice(), at(160.0, spots[1]), -1.0),
        ] {
            assert_eq!(points.len(), 17, "the arc's points");
            let edge = spot.y + into_field * beyond;
            for point in points {
                assert!(
                    (point.distance(spot) - radius).abs() <= 0.01,
                    "{version:?}: {point:?} on the circle"
                );
                assert!(
                    into_field * (point.y - edge) >= -0.01,
                    "{version:?}: {point:?} beyond the box's far edge"
                );
            }
            for end in [points[0], points[16]] {
                assert!(
                    (end.y - edge).abs() <= 0.01,
                    "{version:?}: the arc's end {end:?} on the box's far edge"
                );
            }
        }
    }
}

// The draft's `.pitch` has `border-radius: 2px`, the browser clipping
// the turf to the border's inner curve: the border is stroked at the
// widgets' 2-point radius around the canvas and its 1-point side, over
// the turf, whose round is the border's less its width. Painted over the
// border, that round shows a green pixel past it; a wider one leaves the
// panel's grey inside it.
#[test]
fn the_pitchs_border_and_turf_round_their_corners() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let rects: Vec<&egui::epaint::RectShape> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => Some(shape),
            _ => None,
        })
        .collect();
    let radius = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .widgets
        .noninteractive
        .corner_radius;
    let border = rects
        .iter()
        .position(|shape| shape.rect == canvas.expand(1.0) && !shape.stroke.is_empty())
        .expect("the border stroked around the canvas and its 1-point side");
    assert_eq!(rects[border].corner_radius, radius, "the border's radius");
    let turf = rects
        .iter()
        .position(|shape| shape.fill_texture_id() != egui::TextureId::default())
        .expect("the turf, a textured rect");
    assert_eq!(rects[turf].rect, canvas, "the turf fills the canvas");
    assert_eq!(
        rects[turf].corner_radius,
        radius - 1,
        "the turf takes the border's inner round"
    );
    assert!(turf < border, "the border is painted over the turf");
}

// The turf is cached per look: one context drawing the pitch for PES
// 2017, then PES 2021, then PES 2017 again paints two textures, the
// second PES 2017 frame reusing the first one's.
#[test]
fn each_version_paints_its_own_cached_turf() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    // The texture of the turf, the frame's one textured rect.
    let mut turf_texture = |version: PesVersion| {
        let (_, shapes) = window.pitch_paint(version, &mut tactics, &mut view, &roster);
        let textures: Vec<egui::TextureId> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill_texture_id() != egui::TextureId::default() =>
                {
                    Some(shape.fill_texture_id())
                }
                _ => None,
            })
            .collect();
        match textures.as_slice() {
            [texture] => *texture,
            textures => panic!("{version:?}: one textured rect, the turf: {textures:?}"),
        }
    };

    let pes_2017 = turf_texture(PesVersion::Pes17);
    let pes_2021 = turf_texture(PesVersion::Pes21);
    assert_ne!(pes_2017, pes_2021, "each version paints its own turf");
    assert_eq!(
        turf_texture(PesVersion::Pes17),
        pes_2017,
        "PES 2017's turf is the one loaded for its first frame"
    );
    let textures = window.ctx.tex_manager();
    let textures = textures.read();
    let loaded = |id| textures.meta(id).expect("the turf is loaded").name.as_str();
    assert_eq!(
        [loaded(pes_2017), loaded(pes_2021)],
        [PesVersion::Pes17, PesVersion::Pes21].map(|version| pitch_look(version).name),
        "each is the grained one"
    );
}

// PES 2018's Formation screen is PES 2017's, so its pitch draws PES
// 2017's turf; PES 2015's and PES 2016's screens, unmeasured, draw it
// too, the nearer of the two built. PES 2020's, unmeasured, draws PES
// 2021's as PES 2019's own is.
#[test]
fn each_version_draws_its_screens_turf() {
    let turf = |version: PesVersion| turf_image(pitch_look(version), false).pixels;
    for version in [PesVersion::Pes15, PesVersion::Pes16, PesVersion::Pes18] {
        assert_eq!(
            turf(version),
            turf(PesVersion::Pes17),
            "{version:?} draws PES 2017's"
        );
        assert_ne!(
            turf(version),
            turf(PesVersion::Pes21),
            "{version:?} is not PES 2021's"
        );
    }
    for version in [PesVersion::Pes19, PesVersion::Pes20] {
        assert_eq!(
            turf(version),
            turf(PesVersion::Pes21),
            "{version:?} draws PES 2021's"
        );
    }
}

// The badge's position-text colours are the game's groups: forwards,
// midfielders, defenders and the keeper in their own colours, a
// position past the table white.
#[test]
fn the_position_colours_follow_the_game_s_groups() {
    assert_eq!(
        position_colour(&Palette::DARK, 0),
        egui::Color32::from_rgb(0xff, 0xde, 0x00),
        "GK"
    );
    for position in 1..=3 {
        assert_eq!(
            position_colour(&Palette::DARK, position),
            egui::Color32::from_rgb(0x00, 0xd2, 0xff),
            "{position} a defender"
        );
    }
    for position in 4..=8 {
        assert_eq!(
            position_colour(&Palette::DARK, position),
            egui::Color32::from_rgb(0x57, 0xe4, 0x2b),
            "{position} a midfielder"
        );
    }
    for position in 9..=12 {
        assert_eq!(
            position_colour(&Palette::DARK, position),
            egui::Color32::from_rgb(0xff, 0x2c, 0x77),
            "{position} a forward"
        );
    }
    assert_eq!(
        position_colour(&Palette::DARK, 13),
        egui::Color32::WHITE,
        "past the table"
    );
}

// The markers on the fixture's formation: a 50 x 14 badge of `#242b2d`
// centred on the slot's clamped centre (the keeper's the
// screen's spot), the position's abbreviation in its group's colour, the
// captain's mark on his marker alone, a row's portrait drawn when the
// host hands one.
#[test]
fn the_markers_paint_badge_position_captain_and_portrait() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    let texture = window.ctx.load_texture(
        "a portrait",
        egui::ColorImage::new([4, 4], vec![egui::Color32::RED; 16]),
        egui::TextureOptions::LINEAR,
    );
    // A non-identity eleven: a portrait or captaincy looked up by the
    // marker's index rather than its roster slot would look right on
    // the fixture's [0, 1, ...].
    tactics.starting_eleven.swap(4, 9);
    tactics.starting_eleven.swap(2, 8);
    assert_ne!(
        tactics.starting_eleven[4], 4,
        "premise: the portrait's slot and index differ"
    );
    assert_ne!(
        tactics.starting_eleven[2], 2,
        "premise: the captain's slot and index differ"
    );
    let portrait_slot = usize::from(tactics.starting_eleven[4]);
    roster[portrait_slot].portrait = Some(texture.id());
    tactics.set_pieces.captain = tactics.starting_eleven[2];
    let players = tactics.presets[0].formations[0].players;
    let keeper = players
        .iter()
        .position(|slot| slot.position == 0)
        .expect("the fixture has a keeper slot");

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    assert_eq!(
        centres[keeper],
        canvas.min + egui::vec2(160.0, 358.5),
        "the keeper sits at the screen's keeper spot"
    );
    for (index, slot) in players.iter().enumerate() {
        let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
        let rect = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.rect == badge => Some(shape),
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("no badge for marker {index}"));
        assert_eq!(
            rect.fill,
            egui::Color32::from_rgb(0x24, 0x2b, 0x2d),
            "marker {index}'s badge"
        );
        // The position's abbreviation at the badge's left, in the
        // position's group's colour.
        let label = position_label(slot.position);
        let text = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape)
                    if shape.galley.job.text == label
                        && (shape.pos.x - (badge.left() + 2.0)).abs() <= 0.01
                        && (shape.visual_bounding_rect().center().y - badge.center().y).abs()
                            <= 2.0 =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("no position text for marker {index}"));
        assert_eq!(
            painted_color(text),
            position_colour(&Palette::DARK, slot.position),
            "marker {index}'s {label} in its group's colour"
        );
    }
    // The captain's mark on the captain's marker alone: the white box
    // and the badge-coloured outline under it.
    let badge2 = egui::Rect::from_center_size(centres[2], egui::vec2(50.0, 14.0));
    let marks = |fill: egui::Color32, size: egui::Vec2| {
        shapes
            .iter()
            .enumerate()
            .filter_map(|(index, clipped)| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill == fill && shape.rect.size() == size => {
                    Some((index, shape.rect))
                }
                _ => None,
            })
            .collect::<Vec<(usize, egui::Rect)>>()
    };
    let outlines = marks(Palette::DARK.badge_fill, egui::vec2(14.0, 13.0));
    let [(outline_at, outline)] = outlines.as_slice() else {
        panic!("the badge-coloured outline above the captain's badge alone")
    };
    assert_eq!(
        *outline,
        egui::Rect::from_min_max(
            egui::pos2(badge2.left() + 1.0, badge2.top() - 17.0),
            egui::pos2(badge2.left() + 15.0, badge2.top() - 4.0),
        ),
        "the outline a pixel out of the white box"
    );
    let whites = marks(egui::Color32::WHITE, egui::vec2(12.0, 11.0));
    let [(white_at, white)] = whites.as_slice() else {
        panic!("the white mark above the captain's badge alone")
    };
    assert_eq!(
        *white,
        egui::Rect::from_min_max(
            egui::pos2(badge2.left() + 2.0, badge2.top() - 16.0),
            egui::pos2(badge2.left() + 14.0, badge2.top() - 5.0),
        ),
        "the white box"
    );
    assert!(
        outline_at < white_at,
        "the outline paints before the white box"
    );
    // The portrait: the whole texture over the badge of the row that
    // hands one, no other image but the turf (a textured rect, for its
    // rounded corners).
    let images: Vec<&egui::epaint::ClippedShape> = shapes
        .iter()
        .filter(|clipped| matches!(clipped.shape, egui::Shape::Mesh(_)))
        .collect();
    assert_eq!(images.len(), 1, "the one portrait");
    let textured_rects = shapes
        .iter()
        .filter(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(shape)
                if shape.fill_texture_id() != egui::TextureId::default())
        })
        .count();
    assert_eq!(textured_rects, 1, "the turf");
    let portrait = images
        .iter()
        .find(|clipped| clipped.shape.texture_id() == texture.id())
        .expect("the portrait's image shape");
    let badge4 = egui::Rect::from_center_size(centres[4], egui::vec2(50.0, 14.0));
    assert_eq!(
        portrait.shape.visual_bounding_rect(),
        egui::Rect::from_min_size(
            egui::pos2(badge4.left(), badge4.top() - 50.0),
            egui::vec2(50.0, 50.0),
        ),
        "the 50 x 50 portrait standing on the badge"
    );
}

// The still pitch, which a picture of the Tactics screen paints, puts each
// marker's badge where the pitch itself does on the same canvas.
#[test]
fn the_still_pitch_paints_each_badge_where_the_pitch_does() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let (nodes, _) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let (_, shapes) = window.frame(vec![], |ui| {
        crate::pitch::still_pitch(
            ui.painter(),
            canvas,
            PesVersion::Pes21,
            &tactics,
            &view,
            &roster,
            false,
        );
    });
    let players = tactics.presets[0].formations[0].players;
    for (index, centre) in centres_of(canvas, &players).into_iter().enumerate() {
        let badge = egui::Rect::from_center_size(centre, egui::vec2(50.0, 14.0));
        assert!(
            shapes.iter().any(
                |clipped| matches!(&clipped.shape, egui::Shape::Rect(shape) if shape.rect == badge)
            ),
            "marker {index}'s badge"
        );
    }
}

// The still pitch is a picture: a view with a popover open, a role armed and names
// scrolling paints as one with none of these, even for a name so long that its scroll
// has begun by the clock's first moment.
#[test]
fn the_still_pitch_paints_none_of_the_pitch_s_states() {
    let mut window = Headless::sized(600.0, 450.0);
    let tactics = fixture_tactics(PesVersion::Pes21);
    let mut rows = fixture_rows(PesVersion::Pes21);
    let long = "W".repeat(61);
    rows[usize::from(tactics.starting_eleven[4])].1 = long.clone();
    let roster = roster_rows(&rows);
    let canvas = egui::Rect::from_min_size(egui::pos2(40.0, 20.0), PITCH);
    let mut paint = |view: &TacticsView| {
        let (_, shapes) = window.frame(vec![], |ui| {
            crate::pitch::still_pitch(
                ui.painter(),
                canvas,
                PesVersion::Pes21,
                &tactics,
                view,
                &roster,
                false,
            );
        });
        shapes
    };
    let plain = TacticsView {
        scroll_names: false,
        ..TacticsView::default()
    };
    let still = paint(&plain);
    let name = name_galleys(&still, &long)[0];
    assert!(
        name_scroll(name.galley.size().x, 0.0) > 1.0,
        "premise: a scrolling name has moved by then"
    );
    let centres = centres_of(canvas, &tactics.presets[0].formations[0].players);
    assert!(
        (name.pos.x - (centres[4].x - 25.0)).abs() <= 0.5,
        "the name rests at its badge's left edge"
    );
    let open = OpenSlot {
        scope: egui::Id::unique("the open slot's"),
        preset: 0,
        formation: 0,
        slot: 3,
        at: egui::Vec2::ZERO,
    };
    for (state, view) in [
        (
            "a popover open",
            TacticsView {
                popover: Some(open),
                ..plain
            },
        ),
        (
            "a role armed",
            TacticsView {
                assign: Some(Assign::Role(0)),
                ..plain
            },
        ),
        (
            "names scrolling",
            TacticsView {
                scroll_names: true,
                ..plain
            },
        ),
    ] {
        assert!(paint(&view) == still, "{state} paints as the plain view");
    }
}

// The turf's corners are one point tighter than a panel's.
#[test]
fn the_still_pitch_paints_tighter_corners() {
    let mut window = Headless::sized(600.0, 450.0);
    let tactics = fixture_tactics(PesVersion::Pes21);
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let canvas = egui::Rect::from_min_size(egui::pos2(40.0, 20.0), PITCH);
    let (_, shapes) = window.frame(vec![], |ui| {
        crate::pitch::still_pitch(
            ui.painter(),
            canvas,
            PesVersion::Pes21,
            &tactics,
            &TacticsView::default(),
            &roster,
            false,
        );
    });
    let turf_radius = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.rect == canvas => Some(shape.corner_radius),
            _ => None,
        })
        .expect("the turf over the canvas");
    let style = window.ctx.style_of(egui::Theme::Dark);
    let panel_radius = style.visuals.widgets.noninteractive.corner_radius;
    assert_eq!(turf_radius, panel_radius - 1);
}

// The name below the badge is drawn in its colour codes' colours, white
// where it has none.
#[test]
fn a_markers_name_keeps_its_colour_codes_colours() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    rows[usize::from(tactics.starting_eleven[4])].1 = "\u{11}cff0000ffRED\u{11}d NAME".to_owned();
    let roster = roster_rows(&rows);

    let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let galley = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "RED NAME" => {
                Some(shape.galley.job.clone())
            }
            _ => None,
        })
        .next()
        .expect("the marker's name galley");
    let colours: Vec<egui::Color32> = galley
        .sections
        .iter()
        .map(|section| section.format.color)
        .collect();
    assert_eq!(
        colours,
        [egui::Color32::from_rgb(255, 0, 0), egui::Color32::WHITE,],
        "the coded run red, the plain run white"
    );
}

// On the light theme the name keeps its code's colour all the same: it
// sits on the turf both themes draw alike, not on the panel a pale code
// would vanish against.
#[test]
fn a_markers_name_keeps_its_white_code_on_the_light_theme() {
    let mut window = Headless::sized(600.0, 450.0);
    window.ctx.set_theme(egui::Theme::Light);
    assert!(
        !window.ctx.style_of(egui::Theme::Light).visuals.dark_mode,
        "premise: the light theme"
    );
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    rows[usize::from(tactics.starting_eleven[4])].1 = "\u{11}cffffffffWHITE\u{11}d NAME".to_owned();
    let roster = roster_rows(&rows);

    let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let galley = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "WHITE NAME" => {
                Some(shape.galley.job.clone())
            }
            _ => None,
        })
        .next()
        .expect("the marker's name galley");
    assert!(
        galley
            .sections
            .iter()
            .all(|section| section.format.color == egui::Color32::WHITE),
        "every run white: {:?}",
        galley
            .sections
            .iter()
            .map(|section| section.format.color)
            .collect::<Vec<_>>()
    );
}

// The formation screen's selection marks, reused for the editor's
// states: the open popover's marker gets the selected corners, no other
// does. Every marker gets the candidates' while an assignment mode is
// armed, and a join member's badge is `Palette::DARK.join_fill` under the armed join
// mode.
#[test]
fn the_corners_and_the_join_fill_mark_the_states() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let index = 3;
    // A non-identity eleven: a join fill looked up by the marker's index
    // rather than its roster slot would look right on the fixture's
    // [0, 1, ...].
    tactics.starting_eleven.swap(index, 9);
    assert_ne!(
        tactics.starting_eleven[index], index as u8,
        "premise: the joining player's slot and index differ"
    );

    // The open popover's marker.
    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    window.click_pitch(
        marker_point(&nodes, &players, index),
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
    );
    assert_eq!(view.popover.map(|open| open.slot), Some(index));
    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
    let portrait_box = egui::Rect::from_min_size(
        egui::pos2(badge.left(), badge.top() - 50.0),
        egui::vec2(50.0, 50.0),
    );
    let corners = |shapes: &[egui::epaint::ClippedShape], colour: egui::Color32| {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, stroke } if stroke.color == colour => {
                    Some(*points)
                }
                _ => None,
            })
            .collect::<Vec<[egui::Pos2; 2]>>()
    };
    // Each of `segments` is a 9 px arm, one end a `portrait_box` corner.
    let assert_corner_arms = |segments: &[[egui::Pos2; 2]], portrait_box: egui::Rect| {
        let box_corners = [
            portrait_box.left_top(),
            portrait_box.right_top(),
            portrait_box.left_bottom(),
            portrait_box.right_bottom(),
        ];
        for points in segments {
            assert!(
                (points[0].distance(points[1]) - 9.0).abs() <= 0.01,
                "a 9 px arm"
            );
            assert!(
                box_corners.iter().any(|corner| points.contains(corner)),
                "{points:?} ends on a portrait-box corner"
            );
        }
    };
    let selected = corners(&shapes, Palette::DARK.selected_corners);
    assert_eq!(selected.len(), 8, "the open marker's four corner arms");
    assert_corner_arms(&selected, portrait_box);
    for points in selected {
        for point in points {
            assert!(
                portrait_box.expand(1.0).contains(point),
                "{point:?} on the marker's portrait box"
            );
        }
    }
    assert_eq!(
        corners(&shapes, Palette::DARK.candidate_corners).len(),
        0,
        "no candidate corners with nothing armed"
    );

    // An armed mode: the candidates' corners on every marker (marker
    // `index`'s own checked the same way, the box read off the new
    // frame's canvas).
    view.popover = None;
    view.assign = Some(Assign::Role(5));
    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let candidates = corners(&shapes, Palette::DARK.candidate_corners);
    assert_eq!(
        candidates.len(),
        88,
        "the candidates' corners on all eleven"
    );
    assert_eq!(corners(&shapes, Palette::DARK.selected_corners).len(), 0);
    let canvas = canvas_rect(&nodes);
    let badge =
        egui::Rect::from_center_size(centres_of(canvas, &players)[index], egui::vec2(50.0, 14.0));
    let portrait_box = egui::Rect::from_min_size(
        egui::pos2(badge.left(), badge.top() - 50.0),
        egui::vec2(50.0, 50.0),
    );
    let own: Vec<[egui::Pos2; 2]> = candidates
        .iter()
        .copied()
        .filter(|points| {
            [
                portrait_box.left_top(),
                portrait_box.right_top(),
                portrait_box.left_bottom(),
                portrait_box.right_bottom(),
            ]
            .iter()
            .any(|corner| points.contains(corner))
        })
        .collect();
    assert_eq!(own.len(), 8, "the marker's own four corner arms");
    assert_corner_arms(&own, portrait_box);

    // Join armed: a member's badge fills Palette::DARK.join_fill, a non-member's
    // stays Palette::DARK.badge_fill.
    view.assign = Some(Assign::Join);
    tactics.players_to_join_attack = [tactics.starting_eleven[3], u8::MAX, u8::MAX];
    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let fill_of = |index: usize| {
        let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.rect == badge => Some(shape.fill),
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("no badge for marker {index}"))
    };
    assert_eq!(fill_of(3), Palette::DARK.join_fill, "the member's badge");
    assert_eq!(fill_of(4), Palette::DARK.badge_fill, "a non-member's badge");
    // The list has room, so every starter is a candidate: the member a
    // click removes, the others a click adds.
    assert_eq!(
        corners(&shapes, Palette::DARK.candidate_corners).len(),
        88,
        "the candidates' corners on all eleven"
    );

    // Nothing armed: no corners at all.
    view.assign = None;
    let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(corners(&shapes, Palette::DARK.candidate_corners).len(), 0);
    assert_eq!(corners(&shapes, Palette::DARK.selected_corners).len(), 0);
}

// An armed Counter Target pick marks the ten outfield players alone:
// the keeper's marker gets no candidates' corners (his click writes
// nothing). Defensive's pick marks all eleven, the keeper's among them.
// SE-GUI-112
#[test]
fn a_counter_target_pick_marks_the_outfield_players_alone() {
    let mut window = Headless::sized(600.0, 450.0);
    let version = PesVersion::Pes21;
    let mut tactics = fixture_tactics(version);
    let mut view = TacticsView::default();
    let rows = fixture_rows(version);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let keeper = players
        .iter()
        .position(|slot| slot.position == 0)
        .expect("the fixture fields a keeper");
    // A Make GK between the keeper's starter and an outfielder's, as the
    // popover does: the keeper's roster slot and the GK formation slot's
    // index then differ, so an impl passing the index where the slot
    // belongs marks the wrong marker.
    let outfielder = 5;
    assert_ne!(outfielder, keeper, "premise: an outfield slot");
    tactics.starting_eleven.swap(keeper, outfielder);
    assert_ne!(
        tactics.starting_eleven[keeper], keeper as u8,
        "premise: the keeper's roster slot is not his slot's index"
    );
    let encode = |inst| instruction::encode(version, inst).expect("PES 21 stores it");
    tactics.presets[0]
        .defence_instructions
        .as_mut()
        .expect("instructions")[0]
        .instruction = encode(Instruction::CounterTarget);
    tactics.presets[0]
        .attack_instructions
        .as_mut()
        .expect("instructions")[0]
        .instruction = encode(Instruction::Defensive);
    // The candidate arms on each marker's portrait box.
    let arms_at =
        |shapes: &[egui::epaint::ClippedShape], centres: &[egui::Pos2; 11], index: usize| {
            let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
            let portrait_box = egui::Rect::from_min_size(
                egui::pos2(badge.left(), badge.top() - 50.0),
                egui::vec2(50.0, 50.0),
            );
            let box_corners = [
                portrait_box.left_top(),
                portrait_box.right_top(),
                portrait_box.left_bottom(),
                portrait_box.right_bottom(),
            ];
            shapes
                .iter()
                .filter(|clipped| match &clipped.shape {
                    egui::Shape::LineSegment { points, stroke } => {
                        stroke.color == Palette::DARK.candidate_corners
                            && box_corners.iter().any(|corner| points.contains(corner))
                    }
                    _ => false,
                })
                .count()
        };

    view.assign = Some(Assign::Target {
        side: InstructionSide::Defence,
        index: 0,
    });
    let (nodes, shapes) = window.pitch_paint(version, &mut tactics, &mut view, &roster);
    let centres = centres_of(canvas_rect(&nodes), &players);
    let arms: Vec<usize> = (0..11)
        .map(|index| arms_at(&shapes, &centres, index))
        .collect();
    assert_eq!(
        arms.iter().filter(|&&count| count > 0).count(),
        10,
        "every marker but the keeper's: {arms:?}"
    );
    assert_eq!(arms[keeper], 0, "the keeper's marker carries none");
    assert_eq!(
        arms[outfielder], 8,
        "the swapped-out outfielder's marker carries them"
    );
    assert!(
        arms.iter().all(|&count| count == 0 || count == 8),
        "four corner arms a marker: {arms:?}"
    );

    view.assign = Some(Assign::Target {
        side: InstructionSide::Attack,
        index: 0,
    });
    let (nodes, shapes) = window.pitch_paint(version, &mut tactics, &mut view, &roster);
    let centres = centres_of(canvas_rect(&nodes), &players);
    let arms: Vec<usize> = (0..11)
        .map(|index| arms_at(&shapes, &centres, index))
        .collect();
    assert_eq!(arms, vec![8; 11], "Defensive marks all eleven");
}

// The candidates' corners follow what a click would write: a pick whose
// instruction was changed while armed to one that takes no player marks
// no marker.
#[test]
fn a_pick_whose_instruction_takes_no_player_marks_no_marker() {
    let mut window = Headless::sized(600.0, 450.0);
    let version = PesVersion::Pes21;
    let mut tactics = fixture_tactics(version);
    let mut view = TacticsView::default();
    let rows = fixture_rows(version);
    let roster = roster_rows(&rows);
    let encode = |inst| instruction::encode(version, inst).expect("PES 21 stores it");
    tactics.presets[0]
        .defence_instructions
        .as_mut()
        .expect("instructions")[0]
        .instruction = encode(Instruction::CounterTarget);
    view.assign = Some(Assign::Target {
        side: InstructionSide::Defence,
        index: 0,
    });
    let marked = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .filter(|clipped| {
                matches!(
                    &clipped.shape,
                    egui::Shape::LineSegment { stroke, .. }
                        if stroke.color == Palette::DARK.candidate_corners
                )
            })
            .count()
    };
    let (_, shapes) = window.pitch_paint(version, &mut tactics, &mut view, &roster);
    assert_eq!(marked(&shapes), 80, "premise: the ten outfield markers");

    // Changed while armed to an instruction that takes no player.
    tactics.presets[0]
        .defence_instructions
        .as_mut()
        .expect("instructions")[0]
        .instruction = encode(Instruction::Gegenpress);
    let (_, shapes) = window.pitch_paint(version, &mut tactics, &mut view, &roster);
    assert_eq!(
        marked(&shapes),
        0,
        "a pick that cannot write marks no marker"
    );
}

// The selected marker's corner brackets frame his portrait's box with
// the portraits on and his badge with them off — the upright arms cut
// to 5 to fit its 14 points, the across arms still 9 — never a box of
// turf over him.
// SE-GUI-81
#[test]
fn the_selected_corners_frame_the_portrait_or_the_badge() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let index = 3;
    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    window.click_pitch(
        marker_point(&nodes, &players, index),
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
    );
    assert_eq!(
        view.popover.map(|open| open.slot),
        Some(index),
        "premise: his popover is open"
    );

    for portraits in [true, false] {
        view.portraits = portraits;
        let (nodes, shapes) =
            window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
        let canvas = canvas_rect(&nodes);
        let badge = egui::Rect::from_center_size(
            centres_of(canvas, &players)[index],
            egui::vec2(BADGE_W, BADGE_H),
        );
        let frame = if portraits {
            portrait_rect(badge)
        } else {
            badge
        };
        let box_corners = [
            frame.left_top(),
            frame.right_top(),
            frame.left_bottom(),
            frame.right_bottom(),
        ];
        let arms = selected_arms(&shapes);
        assert_eq!(
            arms.len(),
            8,
            "the four corner arms (portraits {portraits})"
        );
        for points in arms {
            assert!(
                box_corners.iter().any(|corner| points.contains(corner)),
                "{points:?} ends on a frame corner (portraits {portraits})"
            );
            let upright = (points[0].x - points[1].x).abs() <= 0.01;
            let arm = if portraits || !upright { 9.0 } else { 5.0 };
            assert!(
                (points[0].distance(points[1]) - arm).abs() <= 0.01,
                "a {arm} px arm: {points:?} (portraits {portraits})"
            );
        }
    }
}

// With three players joining the attack, a click on a fourth writes
// nothing, so under the armed join mode only the three members, whom a
// click removes, get the candidates' corners.
#[test]
fn a_full_join_list_marks_only_its_members_as_candidates() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let eleven = tactics.starting_eleven;
    tactics.players_to_join_attack = [eleven[3], eleven[4], eleven[5]];
    view.assign = Some(Assign::Join);
    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let centres = centres_of(canvas_rect(&nodes), &players);
    let arms_at = |index: usize| {
        let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
        let portrait_box = egui::Rect::from_min_size(
            egui::pos2(badge.left(), badge.top() - 50.0),
            egui::vec2(50.0, 50.0),
        );
        let box_corners = [
            portrait_box.left_top(),
            portrait_box.right_top(),
            portrait_box.left_bottom(),
            portrait_box.right_bottom(),
        ];
        shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, stroke } => {
                    stroke.color == Palette::DARK.candidate_corners
                        && box_corners.iter().any(|corner| points.contains(corner))
                }
                _ => false,
            })
            .count()
    };
    let arms: Vec<usize> = (0..11).map(arms_at).collect();
    assert_eq!(
        arms,
        [0, 0, 0, 8, 8, 8, 0, 0, 0, 0, 0],
        "the members' four corner arms each, no one else's"
    );
}

// The markers are drawn from the top of the canvas down, and a press or
// a drop hits the marker drawn on top: of two slots on top of each
// other, the lower one's badge paints after the upper's and a press
// inside both boxes opens the lower one's popover.
#[test]
fn the_lower_marker_paints_last_and_takes_the_press() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let (a, b) = (5usize, 3usize);
    // A above (y 20), B below (y 17) on the same x; B's lower index makes
    // an index-order paint put it under A, so only the draw order wins.
    assert!(
        tactics.presets[0].formations[0].players[a].position != 0
            && tactics.presets[0].formations[0].players[b].position != 0,
        "premise: two outfield slots"
    );
    tactics.presets[0].formations[0].players[a].x = 52;
    tactics.presets[0].formations[0].players[a].y = 20;
    tactics.presets[0].formations[0].players[b].x = 52;
    tactics.presets[0].formations[0].players[b].y = 17;
    let players = tactics.presets[0].formations[0].players;

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let badge_index = |index: usize| {
        let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
        shapes
            .iter()
            .position(
                |clipped| matches!(&clipped.shape, egui::Shape::Rect(shape) if shape.rect == badge),
            )
            .unwrap_or_else(|| panic!("no badge for marker {index}"))
    };
    assert!(
        badge_index(b) > badge_index(a),
        "the lower marker's badge paints after the upper's"
    );
    // A point inside both boxes: A's badge centre, 20 px above B's.
    assert!(
        marker_rect(centres[b], canvas, true).contains(centres[a]),
        "premise: the press is inside both boxes"
    );
    window.click_pitch(
        centres[a],
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
    );
    assert_eq!(
        view.popover.map(|open| open.slot),
        Some(b),
        "the press hits the marker drawn on top"
    );
}

/// The frame's badge rects (`Palette::DARK.badge_fill`, badge-sized) in paint order.
pub(super) fn badge_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Rect> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == Palette::DARK.badge_fill
                    && (shape.rect.width() - BADGE_W).abs() <= 0.5
                    && (shape.rect.height() - BADGE_H).abs() <= 0.5 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect()
}

/// `a` is off `b`, the negation of `near`'s per-coordinate 0.5.
fn off(a: egui::Pos2, b: egui::Pos2) -> bool {
    (a.x - b.x).abs() > 0.5 || (a.y - b.y).abs() > 0.5
}

// While a marker is dragged he paints last, his badge centred on the
// spot under the pointer less the press's offset — eleven badges as
// ever, the last where a release would put him and none left at his own
// centre.
#[test]
fn a_dragged_marker_paints_last_at_the_pointer() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;

    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let order = draw_order(&centres);
    // `index` is an outfield marker painted after the first outfield in
    // the order (the first is what a dragged lookup without its
    // `dragged` half would find); `onto` is a grass point — over a
    // marker the drag would dim him for the swap instead.
    let first_outfield = order
        .iter()
        .copied()
        .find(|&i| players[i].position != 0)
        .expect("the formation has outfield slots");
    let index = order
        .iter()
        .copied()
        .find(|&i| players[i].position != 0 && i != first_outfield)
        .expect("a second outfield slot");
    let onto = grass_point(canvas, &players, egui::Rect::NOTHING);
    let from = marker_point(&nodes, &players, index);
    assert!(
        off(
            held_centre(canvas, players[index], from, onto, false),
            centres[index]
        ),
        "premise: the drop point is off his own centre"
    );

    window.pitch(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(from, true),
    );
    let (_, shapes) = window.frame(vec![egui::Event::PointerMoved(onto)], |ui| {
        pitch(
            ui,
            "pitch",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            false,
        );
    });
    let badges = badge_rects(&shapes);
    assert_eq!(badges.len(), 11, "eleven badges, the dragged one's moved");
    near(
        badges.last().expect("eleven badges").center(),
        held_centre(canvas, players[index], from, onto, false),
        0.5,
    );
    assert!(
        badges
            .iter()
            .all(|badge| off(badge.center(), centres[index])),
        "no badge left at the dragged marker's own centre"
    );
}

// On the release frame the dropped marker already paints at the snapped
// drop point (a drop on the grass reaches it at once): his badge's
// centre is the written slot's, not his pre-drag spot's.
#[test]
fn the_released_marker_paints_at_the_drop_point() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let index = 4;

    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let from = marker_point(&nodes, &players, index);
    let onto = grass_point(canvas, &players, egui::Rect::NOTHING);
    let (x, y) = snap(onto, canvas.min, &outfield_range(false));
    assert_ne!(
        (players[index].x, players[index].y),
        (x, y),
        "premise: a real move"
    );

    window.pitch(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(from, true),
    );
    window.pitch(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        vec![egui::Event::PointerMoved(onto)],
    );
    let (_, shapes) = window.frame(pointer_at(onto, false), |ui| {
        pitch(
            ui,
            "pitch",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            false,
        );
    });
    let dropped = clamp_centre(
        badge_centre(canvas.min, tactics.presets[0].formations[0].players[index]),
        canvas,
    );
    let badges = badge_rects(&shapes);
    assert_eq!(badges.len(), 11, "eleven badges");
    assert!(
        badges.iter().any(|badge| !off(badge.center(), dropped)),
        "his badge at the drop's snapped centre"
    );
    assert!(
        badges
            .iter()
            .all(|badge| off(badge.center(), centres[index])),
        "none left at his pre-drag spot"
    );
}

// The keeper's slot is fixed: pressed and dragged, his marker paints at
// his own spot — the dragged repaint skips him — and no badge sits at
// the pointer.
#[test]
fn a_pressed_keeper_paints_at_his_spot() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let keeper = players
        .iter()
        .position(|slot| slot.position == 0)
        .expect("the fixture has a keeper slot");

    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let point = marker_point(&nodes, &players, keeper);
    assert!(
        centres
            .iter()
            .enumerate()
            .all(|(i, _)| i == keeper || !marker_rect(centres[i], canvas, true).contains(point)),
        "premise: no other marker covers the press"
    );
    // A grass point off every marker, whose clamped centre is off every
    // marker's centre too.
    let onto = (0..=GRID_X)
        .flat_map(|x| (0..=GRID_Y).map(move |y| (x, y)))
        .map(|(x, y)| badge_centre(canvas.min, outfield(x, y)))
        .find(|point| {
            centres
                .iter()
                .all(|centre| !marker_rect(*centre, canvas, true).contains(*point))
                && centres
                    .iter()
                    .all(|centre| off(*centre, clamp_centre(*point, canvas)))
        })
        .expect("a grass point off every marker and centre");

    window.pitch(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(point, true),
    );
    let (_, shapes) = window.frame(vec![egui::Event::PointerMoved(onto)], |ui| {
        pitch(
            ui,
            "pitch",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            false,
        );
    });
    let badges = badge_rects(&shapes);
    assert_eq!(badges.len(), 11, "eleven badges");
    assert!(
        badges.iter().any(|badge| {
            let c = badge.center();
            (c.x - (canvas.min.x + KEEPER_X)).abs() <= 0.5
                && (c.y - (canvas.min.y + KEEPER_Y)).abs() <= 0.5
        }),
        "his badge still centred on his spot"
    );
    assert!(
        badges
            .iter()
            .all(|badge| off(badge.center(), clamp_centre(onto, canvas))),
        "no badge at the pointer"
    );
}

// `name_fits`: a name no wider than the badge is centred and never
// moves; a hair wider scrolls.
#[test]
fn a_name_as_wide_as_the_badge_fits() {
    assert!(name_fits(50.0), "the badge's own width fits");
    assert!(!name_fits(50.01), "a hair wider scrolls");
    assert!(name_fits(12.0), "a narrow one fits");
}

// `name_scroll`, the scroll measured on the game's screen: a wide name
// holds still `NAME_PERIOD` less its `width + NAME_GAP` loop at
// `NAME_SPEED`, then moves one loop a period, ending where it began.
#[test]
fn name_scroll_rolls_one_loop_a_period() {
    for (seconds, want) in [
        (0.0, 0.0),
        (10.4, 0.0),
        (11.5, 40.0),
        (13.4, 116.0),
        (13.5, 0.0),
        (25.0, 40.0),
    ] {
        assert!(
            (name_scroll(104.0, seconds) - want).abs() <= 1e-3,
            "{seconds} s"
        );
    }
}

// `name_still_for` answers how long until the name next moves: the rest
// of its still phase, 0 while it moves.
#[test]
fn name_still_for_says_when_it_next_moves() {
    for (seconds, want) in [(0.0, 10.5), (11.0, 0.0), (13.5, 10.5)] {
        assert!(
            (name_still_for(104.0, seconds) - want).abs() <= 1e-3,
            "{seconds} s"
        );
    }
}

// The frame's text shapes with the galley `text`, in `pos.x` order.
fn name_galleys<'a>(
    shapes: &'a [egui::epaint::ClippedShape],
    text: &str,
) -> Vec<&'a egui::epaint::TextShape> {
    let mut galleys: Vec<&egui::epaint::TextShape> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == text => Some(shape),
            _ => None,
        })
        .collect();
    galleys.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
    galleys
}

// A name wider than its badge scrolls as the game's does: two copies a
// loop apart, the first `name_scroll` left of the badge's left edge,
// clocked from the pitch's first frame; a name that fits stays centred,
// unmoved.
#[test]
fn a_wide_name_scrolls_two_copies_from_the_pitchs_first_frame() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    let index = 4;
    rows[usize::from(tactics.starting_eleven[index])].1 = "3DSMAX HAS STOPPED WORKING".to_owned();
    rows[usize::from(tactics.starting_eleven[3])].1 = "SHORT".to_owned();
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;

    // The clock starts at the pitch's first frame, 100.0.
    window.pitch_paint_at(100.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let (nodes, shapes) =
        window.pitch_paint_at(111.5, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let badge_left = centres[index].x - 25.0;
    let galleys = name_galleys(&shapes, "3DSMAX HAS STOPPED WORKING");
    assert_eq!(galleys.len(), 2, "the name and its repeat a loop apart");
    let width = galleys[0].galley.size().x;
    assert!(width > 50.0, "premise: the name is wider than the badge");
    assert!(
        (galleys[0].pos.x - (badge_left - name_scroll(width, 11.5))).abs() <= 0.5,
        "the first copy scrolled left of the badge"
    );
    assert!(
        (galleys[1].pos.x - (galleys[0].pos.x + width + NAME_GAP)).abs() <= 0.5,
        "its repeat a loop to the right"
    );

    // A name that fits stays centred on its badge, unmoved.
    let short_galleys = name_galleys(&shapes, "SHORT");
    assert_eq!(short_galleys.len(), 1, "a fitting name paints once");
    let short = short_galleys[0];
    assert!(
        (short.pos.x - (centres[3].x - short.galley.size().x / 2.0)).abs() <= 0.5
            && (short.pos.y - (centres[3].y + NAME_DY - short.galley.size().y / 2.0)).abs() <= 0.5,
        "the short name still centred under its badge"
    );
}

// The clock restarts when a frame passed without the pitch: a frame at
// 105 without it and the 111.5 frame's offset is the fresh start's 0.
#[test]
fn the_scrolls_clock_restarts_when_a_frame_skipped_the_pitch() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    let index = 4;
    rows[usize::from(tactics.starting_eleven[index])].1 = "3DSMAX HAS STOPPED WORKING".to_owned();
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;

    window.pitch_paint_at(100.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    window.frame_at(Some(105.0), vec![], |_ui| {});
    let (nodes, shapes) =
        window.pitch_paint_at(111.5, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let badge_left = centres[index].x - 25.0;
    let galleys = name_galleys(&shapes, "3DSMAX HAS STOPPED WORKING");
    assert_eq!(galleys.len(), 2, "the name and its repeat a loop apart");
    assert!(
        (galleys[0].pos.x - badge_left).abs() <= 0.5,
        "the restarted clock's offset is 0"
    );
}

// The same frame can run the pitch more than once when a widget asks
// for a discard pass (a `Grid`'s, a `Resize`'s sizing pass):
// `cumulative_frame_nr` counts frames, not passes, so the second pass
// meets `last == frame_nr` and must keep `started`, not restart it.
#[test]
fn the_scrolls_clock_survives_a_discarded_pass() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    let index = 4;
    rows[usize::from(tactics.starting_eleven[index])].1 = "3DSMAX HAS STOPPED WORKING".to_owned();
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;

    // The clock starts at the pitch's first frame, 100.0.
    window.pitch_paint_at(100.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let passes_before = window.ctx.cumulative_pass_nr();
    let (nodes, shapes) = window.frame_at(Some(111.5), vec![], |ui| {
        if ui.ctx().current_pass_index() == 0 {
            ui.ctx().request_discard("test");
        }
        pitch(
            ui,
            "pitch",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            false,
        );
    });
    assert_eq!(
        window.ctx.cumulative_pass_nr() - passes_before,
        2,
        "premise: the frame ran two passes"
    );
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let badge_left = centres[index].x - 25.0;
    let galleys = name_galleys(&shapes, "3DSMAX HAS STOPPED WORKING");
    assert_eq!(galleys.len(), 2, "the name and its repeat a loop apart");
    let width = galleys[0].galley.size().x;
    assert!(
        (galleys[0].pos.x - (badge_left - name_scroll(width, 11.5))).abs() <= 0.5,
        "the second pass kept the clock's start"
    );
}

// While a shown name is wide the pitch asks a repaint when it next
// moves: its still time while still, at once while it moves; with no
// wide name it asks nothing. (egui forces the context's first frame and
// every frame after an immediate repaint to delay 0, so the still
// measure runs on the third pitch frame and the no-request check on the
// frame after the carry-over drains.)
#[test]
fn the_pitch_repaints_when_the_next_name_moves() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    rows[usize::from(tactics.starting_eleven[4])].1 = "3DSMAX HAS STOPPED WORKING".to_owned();
    let roster = roster_rows(&rows);

    // The clock's first frame, at 100.0; the next drains the carry-over
    // frame-1 repaint egui always makes (the texture and font uploads).
    window.pitch_paint_at(100.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    window.pitch_paint_at(105.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let (_, shapes) =
        window.pitch_paint_at(105.1, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let width = name_galleys(&shapes, "3DSMAX HAS STOPPED WORKING")[0]
        .galley
        .size()
        .x;
    let still = name_still_for(width, 5.1);
    assert!(
        (window.repaint_delay().as_secs_f32() - still).abs() <= 0.05,
        "the still name's repaint in its still time ({} vs {still})",
        window.repaint_delay().as_secs_f32()
    );

    // 12 s in, the name moves: the repaint is at once.
    window.pitch_paint_at(112.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert!(
        window.repaint_delay().as_secs_f32() <= 0.05,
        "the moving name's repaint at once ({:?})",
        window.repaint_delay()
    );

    // No wide name (the fixture's own names are all wide too): the
    // pitch requests nothing (the immediate request's carry-over frame
    // drains first).
    let mut rows = fixture_rows(PesVersion::Pes21);
    for slot in tactics.starting_eleven {
        rows[usize::from(slot)].1 = "P".to_owned();
    }
    let roster = roster_rows(&rows);
    window.pitch_paint_at(113.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    window.pitch_paint_at(114.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(
        window.repaint_delay(),
        std::time::Duration::MAX,
        "nothing requested without a wide name"
    );
}

// `TacticsView::scroll_names` (the formation bar's checkbox): on, a
// name wider than its badge moves as the game's; off, every wide name is
// still at its badge's left — the scroll's resting phase, no repaint to
// ask for either.
#[test]
fn scroll_names_off_holds_wide_names_still_at_the_badges_left() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    let index = 4;
    rows[usize::from(tactics.starting_eleven[index])].1 = "3DSMAX HAS STOPPED WORKING".to_owned();
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let x_of = |shapes: &[egui::epaint::ClippedShape]| {
        name_galleys(shapes, "3DSMAX HAS STOPPED WORKING")[0].pos.x
    };

    // The clock starts at the pitch's first frame, 100.0; the name moves
    // in the last seconds of its 13.5 s period.
    window.pitch_paint_at(100.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let (nodes, moving_a) =
        window.pitch_paint_at(111.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let (_, moving_b) =
        window.pitch_paint_at(112.5, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_ne!(
        x_of(&moving_a),
        x_of(&moving_b),
        "the wide name moves between frames while names scroll"
    );
    let canvas = canvas_rect(&nodes);
    let badge_left = centres_of(canvas, &players)[index].x - 25.0;

    view.scroll_names = false;
    let (_, still_a) =
        window.pitch_paint_at(111.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let (_, still_b) =
        window.pitch_paint_at(112.5, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(
        x_of(&still_a),
        x_of(&still_b),
        "the same frames hold the name still with Scroll names off"
    );
    assert!(
        (x_of(&still_a) - badge_left).abs() <= 0.5,
        "at the badge's left ({} vs {badge_left})",
        x_of(&still_a)
    );
    // No name will ever move: the pitch asks no repaint (the carry-over
    // frames drained above).
    window.pitch_paint_at(113.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(
        window.repaint_delay(),
        std::time::Duration::MAX,
        "Scroll names off: nothing is requested"
    );
}

// `TacticsView::portraits` (the formation bar's checkbox): off, a
// starter is his badge and name alone — no portrait paints, nor a
// placeholder — his badge and name standing where they do with the
// portraits on, the captain's mark on his badge's top edge at its left
// end, Live AATF's cross standing on the badge, centred, its lower ends
// touching it. (Both frames run at the same clock, so a scrolling
// name's offset is 0 on each and the positions compare equal.)
// SE-GUI-81
#[test]
fn portraits_off_leaves_a_marker_his_badge_and_name_alone() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    let texture = window.ctx.load_texture(
        "a portrait",
        egui::ColorImage::new([4, 4], vec![egui::Color32::RED; 16]),
        egui::TextureOptions::LINEAR,
    );
    // A non-identity eleven: a portrait, captaincy or mark looked up by
    // the marker's index rather than its roster slot would look right
    // on the fixture's [0, 1, ...].
    tactics.starting_eleven.swap(4, 9);
    tactics.starting_eleven.swap(2, 8);
    let slot4 = usize::from(tactics.starting_eleven[4]);
    roster[slot4].portrait = Some(texture.id());
    tactics.set_pieces.captain = tactics.starting_eleven[2];
    let players = tactics.presets[0].formations[0].players;
    let marks = [fielded(
        0,
        players[4].position,
        true,
        "FieldedNotA: fielded at AMF in preset 1 without an A rating",
    )];
    roster[slot4].fielded = &marks;

    let (nodes, shapes_on) =
        window.pitch_paint_at(100.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    view.portraits = false;
    let (_, shapes_off) =
        window.pitch_paint_at(100.0, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);

    // The portrait image (a mesh; the turf is a textured rect, not one).
    let images = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .filter(|clipped| matches!(clipped.shape, egui::Shape::Mesh(_)))
            .count()
    };
    assert_eq!(images(&shapes_on), 1, "premise: his portrait paints");
    assert_eq!(
        images(&shapes_off),
        0,
        "Portraits off: no portrait, and no placeholder either"
    );

    // The badge and the name stand where they do with the portraits on.
    let badges = |shapes: &[egui::epaint::ClippedShape]| {
        let mut rects: Vec<egui::Rect> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill == Palette::DARK.badge_fill
                        && shape.rect.size() == egui::vec2(50.0, 14.0) =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect();
        rects.sort_by(|a, b| {
            a.min
                .y
                .total_cmp(&b.min.y)
                .then(a.min.x.total_cmp(&b.min.x))
        });
        rects
    };
    assert_eq!(
        badges(&shapes_off),
        badges(&shapes_on),
        "every badge where it stands with the portraits on"
    );
    let texts = |shapes: &[egui::epaint::ClippedShape]| {
        // The captain's "C" excluded: his mark moves. His badge texts,
        // the names and the formation's name stay.
        let mut found: Vec<(String, egui::Pos2)> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.job.text != "C" => {
                    Some((shape.galley.job.text.clone(), shape.pos))
                }
                _ => None,
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.x.total_cmp(&b.1.x)));
        found
    };
    assert_eq!(
        texts(&shapes_off),
        texts(&shapes_on),
        "every name where it stands with the portraits on"
    );

    // The captain's mark: the badge-coloured outer box's left and bottom
    // at the badge's left and top with the portraits off (a pixel in
    // and 4 above with them on), same size either way.
    let badge2 = egui::Rect::from_center_size(centres[2], egui::vec2(50.0, 14.0));
    let outer_box = |shapes: &[egui::epaint::ClippedShape]| {
        let boxes: Vec<egui::Rect> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill == Palette::DARK.badge_fill
                        && shape.rect.size() == egui::vec2(14.0, 13.0) =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect();
        let [outer] = boxes.as_slice() else {
            panic!("the captain's badge-coloured outer box alone")
        };
        *outer
    };
    assert_eq!(
        outer_box(&shapes_on),
        egui::Rect::from_min_max(
            egui::pos2(badge2.left() + 1.0, badge2.top() - 17.0),
            egui::pos2(badge2.left() + 15.0, badge2.top() - 4.0),
        ),
        "premise: the mark over the portrait, as the game's"
    );
    assert_eq!(
        outer_box(&shapes_off),
        egui::Rect::from_min_max(
            egui::pos2(badge2.left(), badge2.top() - 13.0),
            egui::pos2(badge2.left() + 14.0, badge2.top()),
        ),
        "the mark on the badge's top edge at its left end"
    );

    // The white mark inside it, a pixel in from its left and top, and
    // the "C" at its centre.
    let white_box = |shapes: &[egui::epaint::ClippedShape]| {
        let boxes: Vec<egui::Rect> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill == Palette::DARK.captain_fill
                        && shape.rect.size() == egui::vec2(12.0, 11.0) =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect();
        let [white] = boxes.as_slice() else {
            panic!("the captain's white mark alone")
        };
        *white
    };
    let mark_off = white_box(&shapes_off);
    assert_eq!(
        mark_off,
        egui::Rect::from_min_max(
            egui::pos2(badge2.left() + 1.0, badge2.top() - 12.0),
            egui::pos2(badge2.left() + 13.0, badge2.top() - 1.0),
        ),
        "the white mark inside the outer box"
    );
    let c = shapes_off
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "C" => Some(shape),
            _ => None,
        })
        .next()
        .expect("the captain's C paints");
    near(c.visual_bounding_rect().center(), mark_off.center(), 1.0);

    // Live AATF's cross keeps its size, centred over the badge with its
    // lower ends touching the badge's top.
    let badge4 = egui::Rect::from_center_size(centres[4], egui::vec2(50.0, 14.0));
    let r = BADGE_W / 2.0 - CROSS_INSET;
    let cross_centre = egui::pos2(
        badge4.center().x,
        badge4.top() - r - CROSS_WIDTH / 2.0 - CROSS_OUTLINE,
    );
    let strokes = cross_strokes(&shapes_off);
    assert_eq!(strokes.len(), 4, "the one cross's four strokes");
    let mut lowest = f32::MIN;
    for (_, points, stroke) in &strokes {
        let mid = (points[0].to_vec2() + points[1].to_vec2()) / 2.0;
        near(egui::pos2(mid.x, mid.y), cross_centre, 0.01);
        // The painted reach of a stroke's end: the point plus the round
        // cap's disc, half the stroke's width.
        lowest = lowest.max(points.iter().map(|p| p.y).fold(0.0, f32::max) + stroke.width / 2.0);
    }
    assert!(
        lowest <= badge4.top() + 0.01,
        "the cross's lowest painted point not below the badge's top ({lowest} vs {})",
        badge4.top()
    );
    assert!(
        (lowest - badge4.top()).abs() <= 0.01,
        "its lower ends touching the badge ({lowest} vs {})",
        badge4.top()
    );
}

// The draft's `nameSpans`: the eleven rows, the bench rows and the
// popover header draw the name with its colour codes.
#[test]
fn the_rows_and_the_popover_header_draw_the_names_colours() {
    let mut window = Headless::sized(900.0, 1100.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    rows[5] = (
        "PEPSI MAN".to_owned(),
        "\u{11}cC9002BFFPEP\u{11}cFFFFFFFFSI \u{11}c004B93FFMAN".to_owned(),
        Some(5),
    );
    let roster = roster_rows(&rows);
    // Slot 5 is in the fixture's eleven: swap so it shows once. The swap
    // also makes the eleven non-identity, so a name read by the formation
    // index rather than the roster slot lands on marker and row 5, not 3.
    tactics.starting_eleven.swap(3, 5);
    assert_eq!(
        tactics.starting_eleven[3], 5,
        "premise: starter 3's roster slot is not his index"
    );
    tactics.bench_order[0] = 5;

    // The color of each painted "PEPSI MAN" galley's section covering
    // `run`'s first byte.
    let run_colors = |shapes: &[egui::epaint::ClippedShape], run: &str| {
        let start = "PEPSI MAN".find(run).expect("the run's offset");
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.job.text == "PEPSI MAN" => Some(
                    shape
                        .galley
                        .job
                        .sections
                        .iter()
                        .find(|section| {
                            section.byte_range.start.0 <= start && start < section.byte_range.end.0
                        })
                        .unwrap_or_else(|| panic!("no section covering {run:?}"))
                        .format
                        .color,
                ),
                _ => None,
            })
            .collect::<Vec<egui::Color32>>()
    };

    // On both themes: the light one draws a code as it is too, the
    // in-game look, so SI's white keeps its colour on the light panel.
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        window.ctx.set_theme(theme);
        let (nodes, shapes) =
            window.lineup_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
        assert_eq!(
            lineup_rows(&nodes)[3].last().and_then(|name| name.value()),
            Some("PEPSI MAN"),
            "the eleven's row 3 names its roster slot's player"
        );
        let colors = run_colors(&shapes, "PEP");
        assert_eq!(colors.len(), 2, "the eleven row's and the bench row's name");
        for color in colors {
            assert_eq!(
                color,
                egui::Color32::from_rgb(0xc9, 0x00, 0x2b),
                "PEP's run keeps its code's colour on {theme:?}"
            );
        }
        for color in run_colors(&shapes, "SI ") {
            assert_eq!(
                color,
                egui::Color32::from_rgb(0xff, 0xff, 0xff),
                "SI's run keeps its code's colour on {theme:?}"
            );
        }
        for color in run_colors(&shapes, "MAN") {
            assert_eq!(
                color,
                egui::Color32::from_rgb(0x00, 0x4b, 0x93),
                "MAN's run keeps its code's colour on {theme:?}"
            );
        }
    }
    window.ctx.set_theme(egui::Theme::Dark);

    // The popover header's — and the marker's, which draws the same
    // coloured name below the badge (wider than the badge: two copies).
    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    let formation = tactics.presets[0].formations[0].clone();
    let at = marker_point(&nodes, &formation.players, 3);
    window.click_pitch(at, PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centre3 = centres_of(canvas, &formation.players)[3];
    let badge3 = egui::Rect::from_center_size(centre3, egui::vec2(BADGE_W, BADGE_H));
    // Marker 3's own label and the two copies of the name painted under
    // its badge (clipped to the badge's width, a name's height below it).
    let labeled: Vec<egui::Pos2> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node
                    .label()
                    .is_some_and(|label| label.ends_with(" PEPSI MAN"))
        })
        .map(centre)
        .collect();
    assert_eq!(labeled.len(), 1, "one marker is labeled with the name");
    let marker3 = marker_rect(centre3, canvas, true).center();
    assert!(
        labeled[0].distance(marker3) <= 0.5,
        "the label is marker 3's ({:?}, marker 3 at {marker3:?})",
        labeled[0]
    );
    let under_badge = shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "PEPSI MAN" => {
                let clip = clipped.clip_rect;
                (clip.left() - badge3.left()).abs() <= 0.5
                    && (clip.right() - badge3.right()).abs() <= 0.5
                    && (shape.pos.y - (centre3.y + NAME_DY - shape.galley.size().y / 2.0)).abs()
                        <= 0.5
            }
            _ => false,
        })
        .count();
    assert_eq!(
        under_badge, 2,
        "the name's two copies under marker 3's badge"
    );
    let colors = run_colors(&shapes, "PEP");
    assert_eq!(
        colors.len(),
        3,
        "the marker's two copies (\"PEPSI MAN\" is wide) and the popover header's name"
    );
    for color in colors {
        assert_eq!(
            color,
            egui::Color32::from_rgb(0xc9, 0x00, 0x2b),
            "PEP's run keeps its code's colour"
        );
    }
}

// The two lists share the span the host gives them (the draft's
// `#tac-lists`): each half of it less the 8-point gap, the eleven at its
// left, the bench ending at its right; the space `lineup` claims in the
// host runs from its top-left to that right edge and the lists' bottom.
// The host's cell starts away from the screen's origin, so a span or a
// height measured from the origin instead of the cell's top-left fails.
#[test]
fn the_lists_halve_the_span_and_the_lineup_claims_their_height() {
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let mut window = Headless::sized(800.0, 900.0);
    let cell = egui::Rect::from_min_max(egui::pos2(40.0, 30.0), egui::pos2(760.0, 880.0));
    let mut claimed = None;
    let (_, shapes) = window.frame(vec![], |ui| {
        let mut host = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(cell)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        super::lineup(
            &mut host,
            "lineup",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
        );
        claimed = Some(host.min_rect());
    });
    let claimed = claimed.expect("the widget ran");
    // The lists' frames: the stroked rects taller than a row.
    let mut lists: Vec<egui::Rect> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if !shape.stroke.is_empty() && shape.rect.height() > 100.0 => {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect();
    lists.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
    let [eleven, bench] = lists.as_slice() else {
        panic!("expected the two lists' frames, got {lists:?}")
    };
    let half = (cell.width() - 8.0) / 2.0;
    assert!(
        (eleven.min.x - cell.min.x).abs() <= 0.5,
        "the eleven at the span's left ({eleven:?})"
    );
    for (name, list) in [("eleven", eleven), ("bench", bench)] {
        assert!(
            (list.width() - half).abs() <= 0.5,
            "the {name} half of the span less the gap ({list:?}, half {half})"
        );
    }
    assert!(
        (bench.min.x - eleven.max.x - 8.0).abs() <= 0.5,
        "the lists 8 apart ({eleven:?}, {bench:?})"
    );
    assert!(
        (bench.max.x - cell.max.x).abs() <= 0.5,
        "the bench ends at the span's right ({bench:?})"
    );
    let lists_bottom = eleven.max.y.max(bench.max.y);
    assert_eq!(
        claimed.min, cell.min,
        "the claim starts at the cell's top-left"
    );
    assert!(
        (claimed.max.x - cell.max.x).abs() <= 0.5,
        "the claim spans to the cell's right ({claimed:?})"
    );
    assert!(
        (claimed.max.y - lists_bottom).abs() <= 0.5,
        "the claim ends at the lists' bottom ({claimed:?}, lists end at {lists_bottom})"
    );
}

// The lists keep the fixed width the host gives them beside the pitch: a
// name longer than the row ends cut at the list's edge, not drawn over the
// settings column at its right. "3DSMAX HAS STOPPED WORKING" is a /3/
// starter's name in the maintainer's PES 2021 save, which ran 50 points
// past the lists at the default window.
#[test]
fn a_long_name_is_cut_at_the_lists_width() {
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let mut rows = fixture_rows(PesVersion::Pes21);
    let slot = usize::from(tactics.starting_eleven[2]);
    rows[slot].1 = "3DSMAX HAS STOPPED WORKING".to_owned();
    let roster = roster_rows(&rows);
    let mut window = Headless::sized(200.0, 900.0);
    let (nodes, shapes) = window.lineup_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);

    let row = &lineup_rows(&nodes)[2];
    let name = row.last().expect("the row's name label");
    assert_eq!(
        name.value(),
        Some("3DSMAX HAS STOPPED WORKING"),
        "premise: the third starter's row names him"
    );
    // The starting eleven's list ends where its half of the width does,
    // 6 points before the bench's framed box (the right of the two
    // stroked rects taller than a row), which sits there whatever the
    // eleven's rows hold; a frame grown by a name could not bound it.
    let bench_left = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if !shape.stroke.is_empty() && shape.rect.height() > 100.0 => {
                Some(shape.rect.min.x)
            }
            _ => None,
        })
        .max_by(f32::total_cmp)
        .expect("the bench's frame");
    let list_right = bench_left - 6.0;
    assert!(
        list_right < 150.0,
        "premise: the eleven's list ends well inside the window ({list_right})"
    );
    let bounds = name.bounds().expect("name bounds");
    assert!(
        bounds.x1 <= f64::from(list_right),
        "the name ends inside the eleven's list ({bounds:?}, list ends at {list_right})"
    );
}

/// The arms painted in the selected corners' colour, each a segment's two
/// ends.
pub(super) fn selected_arms(shapes: &[egui::epaint::ClippedShape]) -> Vec<[egui::Pos2; 2]> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == Palette::DARK.selected_corners =>
            {
                Some(*points)
            }
            _ => None,
        })
        .collect()
}

/// `shapes` carry the swap mark on the marker whose badge is centred at
/// `centre`, and on no other: eight 9 px arms in the selected corners'
/// colour, each ending on a corner of his portrait box.
#[track_caller]
pub(super) fn assert_swap_mark_on(shapes: &[egui::epaint::ClippedShape], centre: egui::Pos2) {
    let badge = egui::Rect::from_center_size(centre, egui::vec2(50.0, 14.0));
    let portrait = egui::Rect::from_min_size(
        egui::pos2(badge.left(), badge.top() - 50.0),
        egui::vec2(50.0, 50.0),
    );
    let arms = selected_arms(shapes);
    assert_eq!(arms.len(), 8, "the swap mark's eight corner arms");
    let box_corners = [
        portrait.left_top(),
        portrait.right_top(),
        portrait.left_bottom(),
        portrait.right_bottom(),
    ];
    for points in &arms {
        assert!(
            (points[0].distance(points[1]) - 9.0).abs() <= 0.01,
            "a 9 px arm"
        );
        assert!(
            box_corners.iter().any(|corner| points.contains(corner)),
            "{points:?} ends on the marked player's portrait box"
        );
    }
}

/// A lineup row pressed at `row` and held over each of `points` in turn,
/// over the pitch and the lists: the shapes painted with the pointer at
/// each. Each point gets a move and then a still frame, the one read:
/// the pitch is drawn before the lists, so on the frame a drag starts,
/// the row's payload is set after the pitch has run.
fn hold_row(
    window: &mut Headless,
    row: egui::Pos2,
    points: &[egui::Pos2],
    tactics: &mut TeamTactics,
    view: &mut TacticsView,
    roster: &[RosterRow<'_>],
) -> Vec<Vec<egui::epaint::ClippedShape>> {
    window.pitch_and_lineup(
        PesVersion::Pes21,
        tactics,
        view,
        roster,
        pointer_at(row, true),
    );
    points
        .iter()
        .map(|&point| {
            window.pitch_and_lineup(
                PesVersion::Pes21,
                tactics,
                view,
                roster,
                vec![egui::Event::PointerMoved(point)],
            );
            let (_, shapes, changed) =
                window.pitch_and_lineup_paint(PesVersion::Pes21, tactics, view, roster, vec![]);
            assert!(!changed, "a held row writes nothing");
            shapes
        })
        .collect()
}

// The swap mark. A pitch player dropped on another swaps the two slots
// in the shown formation, so while a dragged starter is held over
// another, that one carries the selected player's corner brackets drawn
// over everything and the dragged marker goes to 35% opacity: a drag
// meant only to move shows the swap before the release and can be
// steered off it. Over another marker the brackets show, painted after
// every shape of the dragged marker, and his badge fades; over the
// grass away from every teammate, neither.
#[test]
fn a_drag_over_another_marker_marks_the_swap_and_dims_the_dragged() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let (dragged, target) = (3, 6);
    assert_ne!(
        players[dragged].position, players[target].position,
        "premise: the two hold different positions, so the badge tells them apart"
    );
    // A portrait for the dragged starter, so his marker paints one the
    // brackets must cover.
    let texture = window.ctx.load_texture(
        "a portrait",
        egui::ColorImage::new([4, 4], vec![egui::Color32::RED; 16]),
        egui::TextureOptions::LINEAR,
    );
    roster[usize::from(tactics.starting_eleven[dragged])].portrait = Some(texture.id());

    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let from = marker_point(&nodes, &players, dragged);
    // `over` is on the target's marker and off the dragged one's own
    // spot; `target` is the topmost other marker there. It is two units
    // right of the target's own free point: the held marker stands at
    // the pointer less the press's offset, and from the target's point
    // he would sit exactly on the target's badge, where the two badges'
    // rects cannot be told apart.
    let over = marker_point(&nodes, &players, target) + egui::vec2(2.0 * SPOT_XS, 0.0);
    assert!(
        !marker_rect(centres[dragged], canvas, true).contains(over),
        "premise: the hold is off the dragged marker's own spot"
    );
    assert_eq!(
        marker_at(over, canvas, &centres, &draw_order(&centres), true),
        Some(target),
        "premise: the hold is on the target's marker, under no later one"
    );

    window.pitch(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(from, true),
    );
    let (_, shapes) = window.frame(vec![egui::Event::PointerMoved(over)], |ui| {
        pitch(
            ui,
            "pitch",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            false,
        );
    });
    assert_swap_mark_on(&shapes, centres[target]);
    // And the dragged marker's badge paints at 35% over him.
    let dragged_badge = egui::Rect::from_center_size(
        held_centre(canvas, players[dragged], from, over, false),
        egui::vec2(50.0, 14.0),
    );
    let fill = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.rect == dragged_badge => Some(shape.fill),
            _ => None,
        })
        .next()
        .expect("the dragged marker's badge");
    assert_eq!(
        fill,
        Palette::DARK.badge_fill.gamma_multiply(0.35),
        "the dragged badge at 35% opacity"
    );
    // And over the teammate a release would swap him with, his badge
    // reads the teammate's position — what the release gives him — not
    // his own (his text is painted last, over the teammate's where the
    // two badges overlap).
    let texts = badge_texts(&shapes, dragged_badge);
    assert_eq!(
        texts.last().map(String::as_str),
        Some(position_label(players[target].position)),
        "over the swap target his badge reads the teammate's position: {texts:?}"
    );
    // The brackets are drawn over everything: every arm after the
    // dragged marker's portrait and badge.
    let dragged_shapes: Vec<usize> = shapes
        .iter()
        .enumerate()
        .filter(|(_, clipped)| match &clipped.shape {
            egui::Shape::Rect(shape) => shape.rect == dragged_badge,
            shape @ egui::Shape::Mesh(_) => shape.texture_id() == texture.id(),
            _ => false,
        })
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        dragged_shapes.len(),
        2,
        "premise: the dragged marker's portrait and badge"
    );
    let arm_indices: Vec<usize> = shapes
        .iter()
        .enumerate()
        .filter(|(_, clipped)| {
            matches!(
                &clipped.shape,
                egui::Shape::LineSegment { stroke, .. } if stroke.color == Palette::DARK.selected_corners
            )
        })
        .map(|(index, _)| index)
        .collect();
    for arm in &arm_indices {
        assert!(
            dragged_shapes.iter().all(|shape| shape < arm),
            "arm shape {arm} painted after the dragged marker's shapes {dragged_shapes:?}"
        );
    }

    // Held over the grass instead: no brackets, full opacity.
    let grass = grass_point(canvas, &players, egui::Rect::NOTHING);
    let (x, y) = snap(
        grass - press_offset(canvas, players[dragged], from),
        canvas.min,
        &outfield_range(false),
    );
    assert!(
        players.iter().enumerate().all(|(other, slot)| {
            other == dragged
                || slot.x.abs_diff(x) > CLOSE_ACROSS
                || slot.y.abs_diff(y) > CLOSE_UP_DOWN
        }),
        "premise: he would land beside no teammate"
    );
    let (_, shapes) = window.frame(vec![egui::Event::PointerMoved(grass)], |ui| {
        pitch(
            ui,
            "pitch",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            false,
        );
    });
    assert!(
        !shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::LineSegment { stroke, .. } if stroke.color == Palette::DARK.selected_corners
        )),
        "no brackets over the grass"
    );
    let dragged_badge = egui::Rect::from_center_size(
        held_centre(canvas, players[dragged], from, grass, false),
        egui::vec2(50.0, 14.0),
    );
    let fill = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.rect == dragged_badge => Some(shape.fill),
            _ => None,
        })
        .next()
        .expect("the dragged marker's badge");
    assert_eq!(
        fill,
        Palette::DARK.badge_fill,
        "full opacity over the grass"
    );
}

// Under a ruleset that allows illegal formations a marker dropped on
// another swaps nothing, so a dragged starter held over another shows
// no swap: no corner brackets on him, the dragged badge at full opacity
// and reading the dragged starter's own position, not the other's.
#[test]
fn under_illegal_formations_a_drag_over_another_marker_marks_no_swap() {
    let mut window = Headless::sized(600.0, 450.0);
    window.illegal_formations = true;
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let players = tactics.presets[0].formations[0].players;
    let (dragged, target) = (3, 6);
    assert_ne!(
        players[dragged].position, players[target].position,
        "premise: the two hold different positions, so the badge tells them apart"
    );

    let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    let from = marker_point(&nodes, &players, dragged);
    // Two units right of the target's free point, as
    // `a_drag_over_another_marker_marks_the_swap_and_dims_the_dragged`
    // holds it, so the two badges' rects differ.
    let over = marker_point(&nodes, &players, target) + egui::vec2(2.0 * SPOT_XS, 0.0);
    assert_eq!(
        marker_at(over, canvas, &centres, &draw_order(&centres), true),
        Some(target),
        "premise: with the flag off the hold would mark the target"
    );

    window.pitch(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(from, true),
    );
    let (shapes, changed) = window.pitch_shapes(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        vec![egui::Event::PointerMoved(over)],
    );
    assert!(!changed, "a held frame writes nothing");
    assert!(
        !shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::LineSegment { stroke, .. } if stroke.color == Palette::DARK.selected_corners
        )),
        "no brackets on the teammate"
    );
    let dragged_badge = egui::Rect::from_center_size(
        held_centre(canvas, players[dragged], from, over, true),
        egui::vec2(50.0, 14.0),
    );
    let fill = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.rect == dragged_badge => Some(shape.fill),
            _ => None,
        })
        .next()
        .expect("the dragged marker's badge");
    assert_eq!(
        fill,
        Palette::DARK.badge_fill,
        "the dragged badge at full opacity"
    );
    // The teammate's badge text overlaps his; his is painted last (the
    // fixture's rows carry no overalls, so a badge paints its position
    // alone).
    let texts = badge_texts(&shapes, dragged_badge);
    assert_eq!(
        texts.last().map(String::as_str),
        Some(position_label(players[dragged].position)),
        "the dragged badge reads his own position: {texts:?}"
    );
}

// A bench row held over the pitch marks the player its release would
// swap out with the swap mark's brackets: an outfielder, or the keeper,
// whom a row's drop swaps out too. Over the grass no one is marked. A
// ruleset that allows illegal formations changes none of it, since a
// row's drop still swaps the player under it.
// SE-GUI-59
#[test]
fn a_bench_row_held_over_a_marker_marks_the_player_it_swaps_out() {
    for illegal_formations in [false, true] {
        let mut window = Headless::sized(600.0, 1100.0);
        window.illegal_formations = illegal_formations;
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let players = tactics.presets[0].formations[0].players;
        let (outfielder, keeper) = (5, 0);
        assert_eq!(players[keeper].position, 0, "premise: slot 0 is the keeper");
        assert_ne!(players[outfielder].position, 0, "premise: an outfielder");
        let (nodes, shapes, _) = window.pitch_and_lineup_paint(
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            vec![],
        );
        assert!(
            view.popover.is_none() && view.assign.is_none() && selected_arms(&shapes).is_empty(),
            "premise: no popover, no assign mode, no selected corners before the hold"
        );
        let canvas = canvas_rect(&nodes);
        let centres = centres_of(canvas, &players);

        let held = hold_row(
            &mut window,
            row_centre(&nodes, 11),
            &[
                marker_point(&nodes, &players, outfielder),
                grass_point(canvas, &players, egui::Rect::NOTHING),
                marker_point(&nodes, &players, keeper),
            ],
            &mut tactics,
            &mut view,
            &roster,
        );
        assert_swap_mark_on(&held[0], centres[outfielder]);
        assert!(
            selected_arms(&held[1]).is_empty(),
            "no one marked over the grass (illegal formations {illegal_formations})"
        );
        assert_swap_mark_on(&held[2], centres[keeper]);
    }
}

// Where two markers overlap, a bench row held over both marks the one
// drawn on top, and its release there swaps that one out: the mark and
// the drop pick the same player.
// SE-GUI-59
#[test]
fn over_two_overlapping_markers_a_bench_row_marks_and_swaps_out_the_top_one() {
    let mut window = Headless::sized(600.0, 1100.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    // A above (y 20), B below (y 17) on the same x, as in
    // `the_lower_marker_paints_last_and_takes_the_press`: B's lower index
    // would put it under A in index order, so only the draw order picks B.
    let (a, b) = (5usize, 3usize);
    let formation = &mut tactics.presets[0].formations[0];
    assert!(
        formation.players[a].position != 0 && formation.players[b].position != 0,
        "premise: two outfield slots"
    );
    formation.players[a].x = 52;
    formation.players[a].y = 20;
    formation.players[b].x = 52;
    formation.players[b].y = 17;
    let players = formation.players;
    let (out, inn) = (tactics.starting_eleven[b], tactics.bench_order[0]);
    assert_ne!(out, inn, "premise: two different slots");
    let (nodes, _) =
        window.pitch_and_lineup(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    // A point inside both boxes: A's badge centre, 20 px above B's.
    let over = centres[a];
    assert!(
        marker_rect(centres[a], canvas, true).contains(over)
            && marker_rect(centres[b], canvas, true).contains(over),
        "premise: the hold is inside both boxes"
    );

    let held = hold_row(
        &mut window,
        row_centre(&nodes, 11),
        &[over],
        &mut tactics,
        &mut view,
        &roster,
    );
    assert_swap_mark_on(&held[0], centres[b]);
    let (_, changed) = window.pitch_and_lineup(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(over, false),
    );
    assert!(changed, "the release swapped");
    assert_eq!(
        tactics.starting_eleven[b], inn,
        "the marked player is the one swapped out"
    );
    assert_eq!(tactics.bench_order[0], out, "and he sits");
}

// A starter's row held over his own marker marks no one, since its
// release there changes nothing; held over another starter's marker, it
// marks him, whom the release exchanges with.
// SE-GUI-59
#[test]
fn a_starter_row_held_over_a_marker_marks_him_unless_he_is_its_own() {
    let mut window = Headless::sized(600.0, 1100.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let (starter, other) = (2, 5);
    // A non-identity eleven: a mark comparing the row with the marker's
    // roster slot rather than his index would look right on the
    // fixture's [0, 1, ...].
    tactics.starting_eleven.swap(starter, 9);
    assert_ne!(
        usize::from(tactics.starting_eleven[starter]),
        starter,
        "premise: slot and index differ"
    );
    let players = tactics.presets[0].formations[0].players;
    let (nodes, shapes, _) =
        window.pitch_and_lineup_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    assert!(
        view.popover.is_none() && view.assign.is_none() && selected_arms(&shapes).is_empty(),
        "premise: no popover, no assign mode, no selected corners before the hold"
    );
    let centres = centres_of(canvas_rect(&nodes), &players);

    let held = hold_row(
        &mut window,
        row_centre(&nodes, starter),
        &[
            marker_point(&nodes, &players, starter),
            marker_point(&nodes, &players, other),
        ],
        &mut tactics,
        &mut view,
        &roster,
    );
    assert!(
        selected_arms(&held[0]).is_empty(),
        "no one marked over his own marker"
    );
    assert_swap_mark_on(&held[1], centres[other]);
}

// A starter's badge carries his medal tier as a 1.5-point outline
// inside the badge's edge, in the tier's colour — a gold `#cc9900`,
// a silver `#c0c0c0`, a bronze `#8c4a20`; a slot with no medal draws
// none, and no letter is painted.
#[test]
fn a_medal_outlines_the_badge_in_its_tiers_colour() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    // A non-identity eleven: a medal keyed by the marker's index rather
    // than its roster slot would look right on the fixture's [0, 1, ...].
    tactics.starting_eleven.swap(4, 9);
    assert_ne!(
        tactics.starting_eleven[4], 4,
        "premise: slot and index differ"
    );
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    let medals = [
        (
            4usize,
            Medal::Gold,
            egui::Color32::from_rgb(0xcc, 0x99, 0x00),
        ),
        (5, Medal::Silver, egui::Color32::from_rgb(0xc0, 0xc0, 0xc0)),
        (6, Medal::Bronze, egui::Color32::from_rgb(0x8c, 0x4a, 0x20)),
    ];
    for (index, medal, _) in medals {
        roster[usize::from(tactics.starting_eleven[index])].medal = Some(medal);
    }
    let players = tactics.presets[0].formations[0].players;

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    /// The stroked rect covering `badge` (within 0.5), `None` when
    /// none was painted.
    fn outline_at(
        shapes: &[egui::epaint::ClippedShape],
        badge: egui::Rect,
    ) -> Option<&egui::epaint::RectShape> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if !shape.stroke.is_empty()
                        && (shape.rect.left() - badge.left()).abs() <= 0.5
                        && (shape.rect.right() - badge.right()).abs() <= 0.5
                        && (shape.rect.top() - badge.top()).abs() <= 0.5
                        && (shape.rect.bottom() - badge.bottom()).abs() <= 0.5 =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .next()
    }
    for (index, _) in players.iter().enumerate() {
        let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
        match medals.iter().find(|(slot, _, _)| *slot == index) {
            Some((_, _, colour)) => {
                let outline = outline_at(&shapes, badge)
                    .unwrap_or_else(|| panic!("no outline over marker {index}'s badge"));
                assert_eq!(outline.stroke.width, 1.5, "the outline's width");
                assert_eq!(
                    outline.stroke_kind,
                    egui::StrokeKind::Inside,
                    "the outline inside the badge's edge"
                );
                assert_eq!(
                    outline.stroke.color, *colour,
                    "marker {index}'s outline in its tier's colour"
                );
            }
            None => assert!(
                outline_at(&shapes, badge).is_none(),
                "marker {index} has no medal: no outline"
            ),
        }
    }
    // The tiers paint no letter.
    assert_eq!(
        shapes
            .iter()
            .filter(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(shape)
                    if matches!(shape.galley.job.text.as_str(), "G" | "S" | "B")
                        && canvas.contains(shape.visual_bounding_rect().center())
            ))
            .count(),
        0,
        "no medal letter is painted"
    );
}

// The badge's right end shows the starter's overall at his slot's
// position: the row's `overalls` entry the position byte indexes,
// painted white at 11.5 with its galley's right edge 2 in. A row
// holding none paints no number, and a position change paints the new
// position's entry on the next frame.
#[test]
fn the_badge_paints_the_overall_at_the_slots_position() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    // A non-identity eleven: an overall keyed by the marker's index
    // rather than its roster slot would look right on the fixture's
    // [0, 1, ...].
    tactics.starting_eleven.swap(4, 9);
    assert_ne!(
        tactics.starting_eleven[4], 4,
        "premise: slot and index differ"
    );
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    // Each starter's thirteen, an entry per position distinct per slot
    // (synthetic numbers: they are a widget input, not a record); the
    // starter at index 3's row holds none.
    for (index, &roster_slot) in tactics.starting_eleven.iter().enumerate() {
        if index == 3 {
            continue;
        }
        let base = 40 + roster_slot;
        let mut overalls = [0; 13];
        for (position, overall) in overalls.iter_mut().enumerate() {
            *overall = base + u8::try_from(position).expect("thirteen positions");
        }
        roster[usize::from(roster_slot)].overalls = Some(overalls);
    }
    let players = tactics.presets[0].formations[0].players;
    // The text shapes painted at `badge`'s right end: a galley's right
    // edge 2 in, centred on the badge.
    fn number_at(
        shapes: &[egui::epaint::ClippedShape],
        badge: egui::Rect,
    ) -> Vec<&egui::epaint::TextShape> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape)
                    if (shape.pos.x + shape.galley.size().x - (badge.right() - 2.0)).abs()
                        <= 0.5
                        && (shape.pos.y + shape.galley.size().y / 2.0 - badge.center().y).abs()
                            <= 0.5 =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .collect()
    }

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let centres = centres_of(canvas, &players);
    for (index, slot) in players.iter().enumerate() {
        let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
        let found = number_at(&shapes, badge);
        match roster[usize::from(tactics.starting_eleven[index])].overalls {
            Some(overalls) => {
                let [number] = found.as_slice() else {
                    panic!("one number at marker {index}'s badge, got {}", found.len())
                };
                assert_eq!(
                    number.galley.job.text,
                    overalls[usize::from(slot.position)].to_string(),
                    "marker {index}'s overall at his slot's position"
                );
                assert_eq!(
                    painted_color(number),
                    egui::Color32::WHITE,
                    "marker {index}'s overall white as the game's"
                );
                assert_eq!(
                    number.galley.job.sections[0].format.font_id,
                    egui::FontId::proportional(11.5),
                    "marker {index}'s overall at the badge texts' size"
                );
            }
            None => assert!(
                found.is_empty(),
                "marker {index} holds no overalls: no number"
            ),
        }
    }

    // A position change paints the new position's entry on the next
    // frame.
    let index = 4;
    let position = players[index].position;
    let new_position = (1..13)
        .find(|p| *p != position)
        .expect("another outfield position");
    tactics.presets[0].formations[0].players[index].position = new_position;
    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let players = tactics.presets[0].formations[0].players;
    let centres = centres_of(canvas, &players);
    let badge = egui::Rect::from_center_size(centres[index], egui::vec2(50.0, 14.0));
    let found = number_at(&shapes, badge);
    let [number] = found.as_slice() else {
        panic!("the moved starter's number at the new position")
    };
    let overalls = roster[usize::from(tactics.starting_eleven[index])]
        .overalls
        .expect("starter 4's overalls");
    assert_eq!(
        number.galley.job.text,
        overalls[usize::from(new_position)].to_string(),
        "his number follows the slot's new position"
    );
}

/// A `FieldedMark` on `preset` (0-based) at `position` byte, its severity
/// and tooltip line.
fn fielded(preset: usize, position: u8, error: bool, line: &str) -> FieldedMark {
    FieldedMark {
        preset,
        position,
        error,
        line: line.to_owned(),
    }
}

/// The frame's line segments 5 or more wide, in paint order, with their
/// index in `shapes`: the pitch crosses' strokes (the pitch's lines and
/// corners are 2 wide), four a cross, its two black outlines then its two
/// coloured strokes.
fn cross_strokes(
    shapes: &[egui::epaint::ClippedShape],
) -> Vec<(usize, [egui::Pos2; 2], egui::Stroke)> {
    shapes
        .iter()
        .enumerate()
        .filter_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke } if stroke.width >= 5.0 => {
                Some((index, *points, *stroke))
            }
            _ => None,
        })
        .collect()
}

/// The frame's pitch crosses: their coloured strokes' colour, one entry
/// a cross.
fn crosses(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Color32> {
    cross_strokes(shapes)
        .chunks(4)
        .map(|cross| cross[3].2.color)
        .collect()
}

/// The portrait box above the badge centred at `centre`: 50 square, its
/// bottom on the badge's top.
fn portrait_at(centre: egui::Pos2) -> egui::Rect {
    let badge = egui::Rect::from_center_size(centre, egui::vec2(50.0, 14.0));
    egui::Rect::from_min_max(
        egui::pos2(badge.left(), badge.top() - 50.0),
        egui::pos2(badge.right(), badge.top()),
    )
}

// Live AATF's `FieldedNotA` cross: a starter whose row's `fielded` marks
// his spot on the shown formation carries an X over his whole portrait,
// corner to corner 6 in, its two 5-wide strokes in the error colour when
// one mark there is an Error over the same strokes in black 7 wide, a
// disc half a stroke's width in its colour rounding each of its four
// ends. It is painted after every marker, so a marker drawn later cannot
// cover it, and no `✖` glyph is drawn.
#[test]
fn a_fielded_mark_paints_an_x_over_the_starters_portrait() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    assert_eq!(
        tactics.presets[0].style.fluid,
        Some(false),
        "premise: the shown preset is not fluid"
    );
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    let index = 4;
    // A non-identity eleven: marks looked up by the marker's index rather
    // than its roster slot would look right on the fixture's [0, 1, ...].
    tactics.starting_eleven.swap(index, 9);
    assert_ne!(
        usize::from(tactics.starting_eleven[index]),
        index,
        "premise: the starter's slot and index differ"
    );
    let slot = usize::from(tactics.starting_eleven[index]);
    let position = tactics.presets[0].formations[0].players[index].position;
    let marks = [fielded(
        0,
        position,
        true,
        "FieldedNotA: fielded at AMF in preset 1 without an A rating",
    )];
    roster[slot].fielded = &marks;
    let players = tactics.presets[0].formations[0].players;

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let portrait = portrait_at(centres_of(canvas, &players)[index]);
    let strokes = cross_strokes(&shapes);
    let [black_a, black_b, red_a, red_b] = strokes.as_slice() else {
        panic!("expected one cross's four strokes, got {}", strokes.len())
    };
    let error = theme::palette(&window.ctx.style_of(window.ctx.theme()).visuals).pitch_error;
    // The two diagonals, corner to corner of the portrait 6 in.
    let inner = portrait.shrink(6.0);
    let diagonals = [
        [inner.left_top(), inner.right_bottom()],
        [inner.right_top(), inner.left_bottom()],
    ];
    for ((_, points, stroke), (color, width)) in [black_a, black_b, red_a, red_b].into_iter().zip([
        (egui::Color32::BLACK, 7.0),
        (egui::Color32::BLACK, 7.0),
        (error, 5.0),
        (error, 5.0),
    ]) {
        assert_eq!(
            (stroke.color, stroke.width),
            (color, width),
            "black under, the coloured strokes over"
        );
        assert!(
            diagonals.iter().any(|diagonal| diagonal
                .iter()
                .zip(points)
                .all(|(want, got)| (*want - *got).length() <= 0.01)),
            "a stroke from {points:?} is no diagonal of the portrait {portrait:?} 6 in"
        );
    }
    // A disc half the stroke's width in its colour rounds each of the
    // four ends (the round caps), two ends a stroke.
    let discs: Vec<&egui::epaint::CircleShape> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Circle(shape) => Some(shape),
            _ => None,
        })
        .collect();
    for (_, points, stroke) in [black_a, black_b, red_a, red_b] {
        for end in points {
            assert!(
                discs.iter().any(|disc| {
                    disc.center.distance(*end) <= 0.01
                        && (disc.radius - stroke.width / 2.0).abs() <= 0.01
                        && disc.fill == stroke.color
                }),
                "a {stroke:?} stroke's end {end:?} carries no disc half its width in its colour"
            );
        }
    }
    assert!(
        !shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(shape) if shape.galley.job.text == CROSS.to_string())
        }),
        "no `✖` glyph"
    );

    // The cross's shapes come after every marker's shapes in the
    // frame's list (every marker paints a badge, so after the last
    // badge is after every marker).
    let cross_index = black_a.0;
    let last_badge = shapes
        .iter()
        .rposition(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(shape) if shape.fill == Palette::DARK.badge_fill)
        })
        .expect("a badge shape");
    assert!(
        cross_index > last_badge,
        "the cross paints after every marker"
    );
}

// The cross draws only while the shown formation is one the shown
// preset fields and the mark names the slot's position there: a
// non-fluid preset fields its kick-off formation alone (its other two
// carry none, as does another preset's whole pitch); a fluid preset
// fields all three, so a mark at the position only formation 3 puts
// him at crosses on formation 3 alone.
#[test]
fn the_cross_draws_only_on_a_formation_the_preset_fields() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    assert_eq!(
        tactics.presets[0].style.fluid,
        Some(false),
        "premise: preset 1 is not fluid"
    );
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    let index = 4;
    let slot = usize::from(tactics.starting_eleven[index]);
    let position = tactics.presets[0].formations[0].players[index].position;
    let marks = [fielded(
        0,
        position,
        true,
        "FieldedNotA: fielded at AMF in preset 1 without an A rating",
    )];
    roster[slot].fielded = &marks;

    // The kick-off formation carries it; the same preset's second
    // formation is never shown, the pitch going back to Kick-off and its
    // cross; another preset's pitch carries none.
    let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(crosses(&shapes).len(), 1, "the kick-off formation's cross");
    view.formation = 1;
    let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(view.formation, 0, "a non-fluid preset shows Kick-off alone");
    assert_eq!(crosses(&shapes).len(), 1, "and Kick-off's cross");
    view.preset = 1;
    view.formation = 0;
    let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert!(
        crosses(&shapes).is_empty(),
        "another preset's pitch carries none"
    );

    // A fluid preset fields all three: the mark at the position only
    // formation 3 puts him at crosses there alone.
    view.preset = 0;
    tactics.presets[0].style.fluid = Some(true);
    let pos0 = tactics.presets[0].formations[0].players[index].position;
    let pos1 = tactics.presets[0].formations[1].players[index].position;
    let pos2 = (0..13)
        .find(|p| *p != pos0 && *p != pos1)
        .expect("a position not his in the other two");
    tactics.presets[0].formations[2].players[index].position = pos2;
    let marks = [fielded(
        0,
        pos2,
        true,
        "FieldedNotA: fielded at GK in preset 1 without an A rating",
    )];
    roster[slot].fielded = &marks;
    for (formation, want) in [(0usize, 0usize), (1, 0), (2, 1)] {
        view.formation = formation;
        let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
        assert_eq!(
            crosses(&shapes).len(),
            want,
            "formation {formation}'s crosses"
        );
    }
}

// A mark that is only a Warning paints the pitch's warning colour (the
// severity's colour is the highest among the spot's marks): the dark
// theme's amber on both themes, since the turf under it is the same in
// both, where the light theme's own warning colour is darkened for its panel.
#[test]
fn a_warning_only_mark_paints_the_pitchs_warn_colour_on_both_themes() {
    let light_warn = Headless::sized(600.0, 450.0)
        .ctx
        .style_of(egui::Theme::Light)
        .visuals
        .warn_fg_color;
    assert_ne!(
        Palette::LIGHT.pitch_warn,
        light_warn,
        "premise: the light theme's own warning colour is not the pitch's"
    );
    for (theme, palette) in [
        (egui::Theme::Dark, &Palette::DARK),
        (egui::Theme::Light, &Palette::LIGHT),
    ] {
        let mut window = Headless::sized(600.0, 450.0);
        window.ctx.set_theme(theme);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let mut roster = roster_rows(&rows);
        let index = 4;
        let slot = usize::from(tactics.starting_eleven[index]);
        let position = tactics.presets[0].formations[0].players[index].position;
        let marks = [fielded(
            0,
            position,
            false,
            "FieldedNotA: fielded at AMF in preset 1 without an A rating",
        )];
        roster[slot].fielded = &marks;

        let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
        let found = crosses(&shapes);
        let [color] = found.as_slice() else {
            panic!(
                "expected one cross on the {theme:?} theme, got {}",
                found.len()
            )
        };
        assert_eq!(
            *color, palette.pitch_warn,
            "the pitch's warning colour on the {theme:?} theme"
        );
        assert_eq!(
            *color,
            egui::Color32::from_rgb(0xD2, 0x99, 0x22),
            "the dark theme's amber on the {theme:?} theme"
        );
    }
}

// A mark whose highest severity is an Error paints the pitch's error
// colour: the dark theme's red on both themes, since the turf under it
// is the same in both, where the light theme's own error colour is
// darkened for its panel.
#[test]
fn an_error_mark_paints_the_pitchs_error_colour_on_both_themes() {
    let light_error = Headless::sized(600.0, 450.0)
        .ctx
        .style_of(egui::Theme::Light)
        .visuals
        .error_fg_color;
    assert_ne!(
        Palette::LIGHT.pitch_error,
        light_error,
        "premise: the light theme's own error colour is not the pitch's"
    );
    for (theme, palette) in [
        (egui::Theme::Dark, &Palette::DARK),
        (egui::Theme::Light, &Palette::LIGHT),
    ] {
        let mut window = Headless::sized(600.0, 450.0);
        window.ctx.set_theme(theme);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let mut roster = roster_rows(&rows);
        let index = 4;
        let slot = usize::from(tactics.starting_eleven[index]);
        let position = tactics.presets[0].formations[0].players[index].position;
        let marks = [fielded(
            0,
            position,
            true,
            "FieldedNotA: fielded at AMF in preset 1 without an A rating",
        )];
        roster[slot].fielded = &marks;

        let (_, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
        let found = crosses(&shapes);
        let [color] = found.as_slice() else {
            panic!(
                "expected one cross on the {theme:?} theme, got {}",
                found.len()
            )
        };
        assert_eq!(
            *color, palette.pitch_error,
            "the pitch's error colour on the {theme:?} theme"
        );
        assert_eq!(
            *color,
            egui::Color32::from_rgb(0xF8, 0x51, 0x49),
            "the dark theme's red on the {theme:?} theme"
        );
    }
}

// The hover over the crossed portrait shows the marks' `line`s, one per
// line, as a field mark's tooltip shows the violations' lines; a press on
// it still takes the marker (the tooltip senses hover alone).
#[test]
fn the_crosss_hover_shows_the_marks_lines() {
    let mut window = Headless::sized(600.0, 450.0);
    window
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let mut roster = roster_rows(&rows);
    let index = 4;
    let slot = usize::from(tactics.starting_eleven[index]);
    let position = tactics.presets[0].formations[0].players[index].position;
    let line = "FieldedNotA: fielded at AMF in preset 1 without an A rating";
    let marks = [
        fielded(0, position, true, line),
        fielded(0, position, false, line),
    ];
    roster[slot].fielded = &marks;

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(crosses(&shapes).len(), 1, "premise: the cross is drawn");
    let players = tactics.presets[0].formations[0].players;
    // Off the strokes' crossing, still on the portrait.
    let on_portrait = portrait_at(centres_of(canvas_rect(&nodes), &players)[index]).center()
        + egui::vec2(0.0, 12.0);
    let tip = window.pitch_tooltip(
        on_portrait,
        "FieldedNotA",
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
    );
    assert_eq!(
        tip.as_deref(),
        Some(format!("{line}\n{line}").as_str()),
        "the marks' lines, one per line"
    );
    assert_eq!(view.popover, None, "premise: no popover open");
    window.click_pitch(
        on_portrait,
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
    );
    assert_eq!(
        view.popover.map(|open| open.slot),
        Some(index),
        "a press on the crossed portrait takes his marker"
    );
}

/// A formation of eleven `(position, x, y)` slots, the position by its
/// label.
fn formation_of(slots: [(&str, u8, u8); 11]) -> Formation {
    Formation {
        players: slots.map(|(label, x, y)| FormationSlot {
            position: POSITIONS
                .iter()
                .position(|name| *name == label)
                .and_then(|index| u8::try_from(index).ok())
                .unwrap_or_else(|| panic!("{label} is a position")),
            x,
            y,
        }),
    }
}

/// The eight formations PES 2021's formation screen was read on
/// (2026-10-27), as the draft's PES 21 sample save holds them, with the
/// name the screen wrote: /3/'s (701) Kick-off, /f/'s (718) preset 1's
/// three, /gd/'s (722) presets 1 to 3, /o/'s (739).
fn captured_formations() -> [(&'static str, Formation, &'static str); 8] {
    [
        (
            "/3/ Kick-off",
            formation_of([
                ("GK", 52, 3),
                ("CB", 51, 8),
                ("CB", 29, 8),
                ("CB", 74, 8),
                ("DMF", 53, 17),
                ("CMF", 77, 24),
                ("CMF", 27, 24),
                ("SS", 69, 44),
                ("SS", 50, 36),
                ("AMF", 52, 27),
                ("CF", 37, 45),
            ]),
            "3-3-1-3",
        ),
        (
            "/f/ preset 1 Kick-off",
            formation_of([
                ("GK", 52, 3),
                ("SS", 69, 35),
                ("CMF", 53, 26),
                ("DMF", 66, 17),
                ("CB", 32, 6),
                ("CB", 72, 6),
                ("CB", 52, 7),
                ("RMF", 84, 27),
                ("LMF", 20, 26),
                ("DMF", 42, 17),
                ("CF", 42, 41),
            ]),
            "3-3-2-2",
        ),
        (
            "/f/ preset 1 In possession",
            formation_of([
                ("GK", 52, 3),
                ("SS", 65, 38),
                ("CMF", 54, 26),
                ("DMF", 76, 25),
                ("CB", 32, 6),
                ("CB", 72, 6),
                ("CB", 52, 7),
                ("RWF", 87, 35),
                ("LWF", 18, 35),
                ("DMF", 32, 25),
                ("CF", 44, 40),
            ]),
            "3-3-4",
        ),
        (
            "/f/ preset 1 Out of possession",
            formation_of([
                ("GK", 52, 3),
                ("CMF", 63, 26),
                ("CMF", 43, 26),
                ("DMF", 65, 16),
                ("CB", 32, 6),
                ("CB", 72, 6),
                ("CB", 52, 7),
                ("RMF", 84, 27),
                ("LMF", 20, 26),
                ("DMF", 42, 16),
                ("CF", 43, 40),
            ]),
            "3-4-2-1",
        ),
        (
            "/gd/ preset 1",
            formation_of([
                ("GK", 52, 3),
                ("CB", 64, 11),
                ("CB", 40, 11),
                ("RB", 88, 13),
                ("LB", 16, 13),
                ("CMF", 69, 24),
                ("SS", 70, 42),
                ("DMF", 41, 21),
                ("AMF", 53, 33),
                ("SS", 35, 42),
                ("CF", 53, 46),
            ]),
            "4-2-1-3",
        ),
        (
            "/gd/ preset 2",
            formation_of([
                ("GK", 52, 3),
                ("CB", 64, 11),
                ("CB", 40, 11),
                ("RB", 88, 13),
                ("LB", 16, 13),
                ("CMF", 32, 25),
                ("CMF", 73, 25),
                ("DMF", 52, 19),
                ("AMF", 52, 32),
                ("SS", 40, 43),
                ("CF", 65, 45),
            ]),
            "4-3-1-2",
        ),
        (
            "/gd/ preset 3",
            formation_of([
                ("GK", 52, 3),
                ("CB", 64, 11),
                ("CB", 40, 11),
                ("RB", 88, 13),
                ("LB", 16, 13),
                ("CMF", 28, 25),
                ("CMF", 77, 25),
                ("DMF", 52, 19),
                ("AMF", 65, 34),
                ("AMF", 42, 34),
                ("CF", 53, 45),
            ]),
            "4-3-2-1",
        ),
        (
            "/o/ preset 1",
            formation_of([
                ("GK", 52, 3),
                ("CB", 52, 9),
                ("CB", 72, 9),
                ("CMF", 71, 19),
                ("CB", 32, 9),
                ("AMF", 51, 33),
                ("AMF", 73, 31),
                ("CMF", 33, 19),
                ("AMF", 30, 31),
                ("CMF", 52, 21),
                ("CF", 52, 43),
            ]),
            "3-3-3-1",
        ),
    ]
}

// The formation's name: the eight formations read off PES 2021's
// formation screen get the name the screen wrote (/f/'s In
// possession, no wide or attacking midfielder, leaves its empty row out:
// `3-3-4`).
#[test]
fn the_formation_name_counts_the_positions_grids_rows_back_to_front() {
    for (what, formation, name) in captured_formations() {
        assert_eq!(formation_name(&formation), name, "{what}");
    }
}

// The position counts, not the spot: /3/'s AMF given CMF at his own spot
// reads `3-4-3` (the screen's capture c3_11); the keeper never counts,
// wherever he stands.
#[test]
fn the_formation_name_follows_the_position_and_never_counts_the_keeper() {
    let (_, mut formation, name) = captured_formations()[0].clone();
    assert_eq!(name, "3-3-1-3", "premise: /3/'s Kick-off");
    let amf = formation
        .players
        .iter()
        .position(|slot| position_label(slot.position) == "AMF")
        .expect("premise: /3/ fields an AMF");
    formation.players[amf].position = 5;
    assert_eq!(position_label(5), "CMF", "premise: 5 is CMF");
    assert_eq!(formation_name(&formation), "3-4-3");
    let keeper = formation
        .players
        .iter()
        .position(|slot| slot.position == 0)
        .expect("premise: a keeper slot");
    formation.players[keeper].x = 52;
    formation.players[keeper].y = 40;
    assert_eq!(
        formation_name(&formation),
        "3-4-3",
        "the keeper's spot plays no part"
    );
}

// The shown formation's name sits in the canvas' bottom-left corner,
// white, in the `label` family at 20.5 pt, its text origin 6.5 in from
// the canvas' left edge and its baseline 6 above the bottom edge (the
// draft's `fillText` at `PITCH.h - 6`, alphabetic baseline), painted
// after every marker so a low one never covers it.
#[test]
fn the_formation_name_sits_in_the_bottom_left_corner_after_the_markers() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let (_, formation, name) = captured_formations()[0].clone();
    tactics.presets[0].formations[0] = formation;

    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    let canvas = canvas_rect(&nodes);
    let (index, shape) = shapes
        .iter()
        .enumerate()
        .find_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == name => Some((index, shape)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no painted {name:?}"));
    let row = &shape.galley.rows[0];
    let glyph = row.glyphs.first().expect("the name's first glyph");
    let origin = shape.pos + row.pos.to_vec2() + glyph.pos.to_vec2();
    assert!(
        (origin.x - (canvas.left() + 6.5)).abs() <= 0.01,
        "the text origin 6.5 in from the left edge ({origin:?}, canvas {canvas:?})"
    );
    assert!(
        (origin.y - (canvas.bottom() - 6.0)).abs() <= 0.01,
        "the baseline 6 above the bottom edge ({origin:?}, canvas {canvas:?})"
    );
    assert_eq!(painted_color(shape), egui::Color32::WHITE, "white");
    assert_eq!(
        shape.galley.job.sections[0].format.font_id,
        egui::FontId::new(20.5, egui::FontFamily::Name("label".into())),
        "the label family at 20.5 pt"
    );
    let last_badge = shapes
        .iter()
        .rposition(
            |clipped| matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == Palette::DARK.badge_fill),
        )
        .expect("the markers' badges");
    assert!(
        index > last_badge,
        "the name paints after every marker ({index} vs badge {last_badge})"
    );
}

/// The marker boxes the frame's buttons cover: a marker's AccessKit
/// bounds are his box.
fn button_boxes(nodes: &[accesskit::Node]) -> Vec<egui::Rect> {
    nodes
        .iter()
        .filter(|node| node.role() == Role::Button)
        .filter_map(|node| node.bounds())
        .map(|b| {
            egui::Rect::from_min_max(
                egui::pos2(b.x0 as f32, b.y0 as f32),
                egui::pos2(b.x1 as f32, b.y1 as f32),
            )
        })
        .collect()
}

// The formation selector follows the formations the shown preset fields.
// On the PES 21 save's team 718, preset 1 with Fluid formation on, its
// three tabs are enabled. With Fluid formation switched off in the
// record, the next frame draws them disabled with Kick-off selected, the
// view back on Kick-off although it showed Out-of-possession, a click on
// In-possession leaves it there, and the pitch draws Kick-off's slots.
#[test]
fn the_formation_selector_is_locked_on_kick_off_while_fluid_formation_is_off() {
    let mut window = Headless::sized(900.0, 1100.0);
    window
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    let mut tactics =
        pes_savefile::EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21))
            .expect("fixture save")
            .team(718)
            .expect("team 718 is in the fixture")
            .tactics
            .clone();
    tactics.presets[0].style.fluid = Some(true);
    // Out-of-possession's slot 5 a few units off Kick-off's, so the two
    // formations' markers can be told apart.
    tactics.presets[0].formations[2].players[5].x += 6;
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);
    let tabs = |nodes: &[accesskit::Node]| {
        FORMATIONS.map(|label| entry(nodes, Role::Button, label).is_disabled())
    };

    let (nodes, _) =
        window.pitch_and_lineup(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    assert_eq!(tabs(&nodes), [false; 3], "Fluid formation on: three tabs");
    let in_possession = centre(entry(&nodes, Role::Button, "In-possession"));
    let enabled_tip = window.tooltip(in_possession, "formations 2 and 3", |window, events| {
        window
            .pitch_and_lineup(PesVersion::Pes21, &mut tactics, &mut view, &roster, events)
            .0
    });
    assert_eq!(
        enabled_tip.as_deref(),
        Some("The game uses formations 2 and 3 only while the preset's fluid formation is on"),
        "the enabled selector's hover"
    );

    tactics.presets[0].style.fluid = Some(false);
    view.formation = 2;
    let (nodes, _) =
        window.pitch_and_lineup(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    assert_eq!(tabs(&nodes), [true; 3], "Fluid formation off: locked");
    let locked_tip = window.tooltip(in_possession, "Formations 2 and 3", |window, events| {
        window
            .pitch_and_lineup(PesVersion::Pes21, &mut tactics, &mut view, &roster, events)
            .0
    });
    assert_eq!(
        locked_tip.as_deref(),
        Some("Formations 2 and 3 are used only while Fluid formation is on"),
        "the locked selector's hover"
    );
    view.formation = 2;
    let (nodes, _) =
        window.pitch_and_lineup(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
    assert_eq!(view.formation, 0, "the view is back on Kick-off");
    assert_eq!(
        FORMATIONS.map(|label| entry(&nodes, Role::Button, label).toggled()),
        [
            Some(accesskit::Toggled::True),
            Some(accesskit::Toggled::False),
            Some(accesskit::Toggled::False),
        ],
        "Kick-off is selected"
    );
    let canvas = canvas_rect(&nodes);
    let boxes = button_boxes(&nodes);
    let shown = |formation: usize| {
        let slot = tactics.presets[0].formations[formation].players[5];
        let marker = marker_rect(badge_centre(canvas.min, slot), canvas, true);
        boxes.iter().any(|b| (b.min - marker.min).length() <= 0.5)
    };
    assert!(shown(0), "Kick-off's slot 5 is on the pitch");
    assert!(!shown(2), "Out-of-possession's is not");

    let at = centre(entry(&nodes, Role::Button, "In-possession"));
    window.pitch_and_lineup(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(at, true),
    );
    window.pitch_and_lineup(
        PesVersion::Pes21,
        &mut tactics,
        &mut view,
        &roster,
        pointer_at(at, false),
    );
    assert_eq!(
        view.formation, 0,
        "a click on In-possession changes nothing"
    );
}

// The locked selector's Kick-off, the choice it stays on, reads as the
// locked numbers choices do: on the quiet grey a locked choice carries,
// not the selection's blue a disabled scope fades but a member still
// reads as live. With Fluid formation on, Kick-off is the selection's
// blue again and no locked grey is painted.
#[test]
fn the_locked_formation_selector_marks_kick_off_on_grey() {
    let mut window = Headless::sized(900.0, 1100.0);
    let visuals = window.ctx.global_style().visuals.clone();
    let (grey, blue) = (
        visuals.disable(visuals.widgets.inactive.weak_bg_fill),
        visuals.selection.bg_fill,
    );
    let rect_of = |node: &accesskit::Node| {
        let b = node.bounds().expect("choice bounds");
        egui::Rect::from_min_max(
            egui::pos2(b.x0 as f32, b.y0 as f32),
            egui::pos2(b.x1 as f32, b.y1 as f32),
        )
    };
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();

    // Fluid formation off: the three disabled, Kick-off picked and on
    // the quiet grey.
    tactics.presets[0].style.fluid = Some(false);
    let (nodes, shapes) = window.frame(vec![], |ui| {
        formation_selector(ui, &tactics, &mut view);
    });
    for label in FORMATIONS {
        let node = entry(&nodes, Role::Button, label);
        assert!(node.is_disabled(), "{label} is disabled");
        let rect = rect_of(node);
        assert!(
            !shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::Shape::Rect(shape)
                    if is_selection(shape.fill, blue) && shape.rect.intersects(rect))),
            "{label}: no selection blue on it"
        );
    }
    let kick_off = entry(&nodes, Role::Button, "Kick-off");
    assert_eq!(
        kick_off.toggled(),
        Some(accesskit::Toggled::True),
        "Kick-off stays picked"
    );
    assert_eq!(
        last_rect_fill(&shapes, rect_of(kick_off).center()),
        Some(grey),
        "Kick-off reads on the quiet grey"
    );

    // Fluid formation on: Kick-off on the selection's blue, the grey
    // rectangle gone.
    tactics.presets[0].style.fluid = Some(true);
    let (nodes, shapes) = window.frame(vec![], |ui| {
        formation_selector(ui, &tactics, &mut view);
    });
    let kick_off = entry(&nodes, Role::Button, "Kick-off");
    assert!(!kick_off.is_disabled(), "enabled: Kick-off is live");
    assert_eq!(
        last_rect_fill(&shapes, rect_of(kick_off).center()),
        Some(blue),
        "the picked choice on the selection's blue"
    );
    assert!(
        !shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(shape) if shape.fill == grey)),
        "no locked grey painted"
    );
}

// PES 2015 has no Fluid formation: its selector is always locked.
#[test]
fn the_formation_selector_is_locked_on_pes_15() {
    let mut window = Headless::sized(900.0, 1100.0);
    let mut tactics = fixture_tactics(PesVersion::Pes15);
    assert_eq!(
        tactics.presets[0].style.fluid, None,
        "premise: PES 2015 stores no Fluid formation"
    );
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes15);
    let roster = roster_rows(&rows);
    let (nodes, _) =
        window.pitch_and_lineup(PesVersion::Pes15, &mut tactics, &mut view, &roster, vec![]);
    for label in FORMATIONS {
        assert!(
            entry(&nodes, Role::Button, label).is_disabled(),
            "{label} is disabled"
        );
    }
}

// The wheel over any of the formation selector's choices steps the
// shown formation, down to the right (Kick-off, In-possession,
// Out-of-possession) and up to the left, wrapping round past either
// end; locked on Kick-off while the preset fields it alone it does not
// step. The selector writes `view.formation`, never the record.
// SE-GUI-58
#[test]
fn the_wheel_steps_the_formation_selector_wrapping_round() {
    /// One wheel notch over the selector with the pointer at `pos`,
    /// `up` or down, then a few frames, in case a notch stepped more
    /// than once.
    fn notch(
        window: &mut Headless,
        pos: egui::Pos2,
        up: bool,
        tactics: &mut TeamTactics,
        view: &mut TacticsView,
    ) {
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, if up { 1.0 } else { -1.0 }),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::default(),
        };
        let events = vec![egui::Event::PointerMoved(pos), wheel];
        window.frame(events, |ui| {
            formation_selector(ui, tactics, view);
        });
        for _ in 0..3 {
            window.frame(vec![], |ui| {
                formation_selector(ui, tactics, view);
            });
        }
    }

    let mut window = Headless::sized(900.0, 1100.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    // Fluid formation on, so the preset's three formations can be shown.
    tactics.presets[0].style.fluid = Some(true);
    let before = tactics.clone();
    let mut view = TacticsView::default();
    let (nodes, _) = window.frame(vec![], |ui| {
        formation_selector(ui, &tactics, &mut view);
    });
    assert_eq!(view.formation, 0, "premise: the view opens on Kick-off");
    let at = |label: &str| centre(entry(&nodes, Role::Button, label));

    for (hover, up, formation, what) in [
        ("Kick-off", false, 1, "a notch down takes In-possession"),
        (
            "In-possession",
            false,
            2,
            "a notch down takes Out-of-possession",
        ),
        (
            "Out-of-possession",
            false,
            0,
            "a notch down on Out-of-possession wraps to Kick-off",
        ),
        (
            "Kick-off",
            true,
            2,
            "a notch up on Kick-off wraps to Out-of-possession",
        ),
        (
            "Out-of-possession",
            true,
            1,
            "a notch up takes In-possession",
        ),
        ("In-possession", true, 0, "a notch up takes Kick-off"),
    ] {
        notch(&mut window, at(hover), up, &mut tactics, &mut view);
        assert_eq!(view.formation, formation, "{what}");
        assert_eq!(tactics, before, "{what}: the record is untouched");
    }

    // Locked on Kick-off (Fluid formation off) the selector is disabled:
    // a notch over it does not step.
    tactics.presets[0].style.fluid = Some(false);
    let before = tactics.clone();
    notch(
        &mut window,
        at("In-possession"),
        true,
        &mut tactics,
        &mut view,
    );
    assert_eq!(view.formation, 0, "the locked selector does not step");
    assert_eq!(tactics, before, "the record is untouched");
}

// SE-GUI-110
#[test]
fn the_install_s_pitch_texture_replaces_the_painted_turf_and_lines() {
    let mut window = Headless::sized(600.0, 450.0);
    let mut tactics = fixture_tactics(PesVersion::Pes21);
    let mut view = TacticsView::default();
    let rows = fixture_rows(PesVersion::Pes21);
    let roster = roster_rows(&rows);

    // The painted lines' count, the premise that they stand without a texture.
    let painted_lines = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { stroke, .. }
                | egui::Shape::Circle(egui::epaint::CircleShape { stroke, .. }) => {
                    stroke.color == Palette::DARK.pitch_lines
                }
                egui::Shape::Path(shape) => matches!(
                    shape.stroke.color,
                    egui::epaint::ColorMode::Solid(color) if color == Palette::DARK.pitch_lines
                ),
                _ => false,
            })
            .count()
    };
    let (_, plain) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert!(
        painted_lines(&plain) > 0,
        "premise: the painted lines stand"
    );

    // The install's texture uploaded on the context, set as `view.turf`.
    let image = egui::ColorImage::new([4, 4], vec![egui::Color32::RED; 16]);
    let handle = window
        .ctx
        .load_texture("game pitch", image, egui::TextureOptions::LINEAR);
    view.turf = Some(handle.id());

    // Where the game's texture is drawn.
    let textured = |shapes: &[egui::epaint::ClippedShape]| -> Vec<egui::Rect> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill_texture_id() == handle.id() => {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect()
    };
    let (nodes, shapes) = window.pitch_paint(PesVersion::Pes21, &mut tactics, &mut view, &roster);
    assert_eq!(
        textured(&shapes),
        [canvas_rect(&nodes)],
        "the game's texture once, over the whole canvas"
    );
    assert_eq!(
        painted_lines(&shapes),
        0,
        "the texture carries the lines: none painted"
    );

    // A picture draws the same, and with `flat` on keeps the painted bands
    // and lines: the grain box's meaning.
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, PITCH);
    let mut still = |flat: bool| {
        let (_, shapes) = window.frame(vec![], |ui| {
            still_pitch(
                ui.painter(),
                canvas,
                PesVersion::Pes21,
                &tactics,
                &view,
                &roster,
                flat,
            );
        });
        shapes
    };
    let grained = still(false);
    assert_eq!(textured(&grained), [canvas], "a picture's texture");
    assert_eq!(painted_lines(&grained), 0, "a picture's lines");
    let flat = still(true);
    assert!(textured(&flat).is_empty(), "flat draws no texture");
    assert!(
        painted_lines(&flat) > 0,
        "flat paints the lines even with the texture set"
    );
}
