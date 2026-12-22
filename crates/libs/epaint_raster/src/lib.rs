//! The rasterizer of the Save editor's formation pictures: the
//! triangles epaint tessellates a frame into, filled into an RGBA
//! image as egui's GPU renderers fill a window. Each pixel whose centre
//! a triangle covers takes the triangle's interpolated colour times its
//! texture's texel, blended over what is already there, all in
//! premultiplied alpha and in the bytes' own (gamma) space. It is a
//! crate of its own so that test builds compile it optimized.

use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ClippedPrimitive, ImageData, Primitive, Vertex};
use egui::{ColorImage, TextureOptions};
use image::RgbaImage;

/// `primitives`, tessellated at one pixel per point, filled into a
/// `width` by `height` image. `textures` is the frame's texture changes:
/// every `set` delta is applied in order (whole images, then the patches
/// on them, the font atlas among them), and the delta is left empty.
/// Every texture must have `TextureOptions::LINEAR`, as the font atlas and
/// all that a picture loads do; any other options panic.
///
/// The image starts transparent and holds premultiplied alpha, which
/// equals plain alpha wherever the pixels are opaque: a picture paints
/// its opaque background first, so all of it is.
pub fn rasterize(
    width: u32,
    height: u32,
    primitives: &[ClippedPrimitive],
    textures: &mut TexturesDelta,
) -> RgbaImage {
    let textures = apply(textures);
    let mut target = RgbaImage::new(width, height);
    for primitive in primitives {
        let mesh = match &primitive.primitive {
            Primitive::Mesh(mesh) => mesh,
            Primitive::Callback(_) => {
                unreachable!("a formation picture paints no custom-painted shape")
            }
        };
        let texture = textures
            .get(&mesh.texture_id)
            .expect("every texture a frame paints with is in its deltas");
        // The scissor rect as the renderers round it: whole pixels, inside
        // the image.
        let clip = primitive.clip_rect;
        let clip = [
            clip.min.x.round().clamp(0.0, width as f32) as u32,
            clip.min.y.round().clamp(0.0, height as f32) as u32,
            clip.max.x.round().clamp(0.0, width as f32) as u32,
            clip.max.y.round().clamp(0.0, height as f32) as u32,
        ];
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let corners = triangle.map(|index| &mesh.vertices[index as usize]);
            fill_triangle(&mut target, clip, texture, corners);
        }
    }
    target
}

/// Every texture `delta` sets, by id, its deltas applied in order; the
/// delta is left empty.
fn apply(delta: &mut TexturesDelta) -> HashMap<egui::TextureId, ColorImage> {
    let mut textures: HashMap<egui::TextureId, ColorImage> = HashMap::new();
    for (id, deltas) in std::mem::take(&mut delta.set) {
        for delta in deltas {
            assert_eq!(
                delta.options,
                TextureOptions::LINEAR,
                "a picture's textures are all sampled linearly"
            );
            let ImageData::Color(image) = delta.image;
            match delta.pos {
                None => {
                    textures.insert(id, Arc::unwrap_or_clone(image));
                }
                Some([left, top]) => {
                    let texture = textures
                        .get_mut(&id)
                        .expect("a fresh context's first delta of a texture is its whole image");
                    let width = texture.size[0];
                    for (row, patch_row) in image.pixels.chunks_exact(image.size[0]).enumerate() {
                        let start = (top + row) * width + left;
                        texture.pixels[start..start + patch_row.len()].copy_from_slice(patch_row);
                    }
                }
            }
        }
    }
    // The textures the frame freed are freed with the context, which the
    // picture drops.
    delta.clear();
    textures
}

/// Twice the signed area of the triangle `a`, `b`, `p`: positive when `p`
/// lies on the left of the edge from `a` to `b` (y pointing down).
fn edge(a: egui::Pos2, b: egui::Pos2, p: egui::Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// Whether the edge from `from` to `to` of a triangle wound with a
/// positive `edge` is a top or a left one, which owns the pixel centres
/// lying exactly on it: two triangles sharing an edge then fill each such
/// pixel once, not twice (a half-transparent shape would show the seam).
fn owns_its_centres(from: egui::Pos2, to: egui::Pos2) -> bool {
    let d = to - from;
    (d.y == 0.0 && d.x > 0.0) || d.y < 0.0
}

/// The pixels, from `first` up to `end` excluded, that a triangle whose
/// corners lie at `coordinates` along one axis may cover.
fn covered(coordinates: [f32; 3], first: u32, end: u32) -> std::ops::Range<u32> {
    let least = coordinates.into_iter().fold(f32::INFINITY, f32::min);
    let most = coordinates.into_iter().fold(f32::NEG_INFINITY, f32::max);
    // `as` saturates: a coordinate left of or above the image is pixel 0.
    (least.floor() as u32).max(first)..(most.ceil() as u32).min(end)
}

/// One triangle filled into `target`, inside `clip` (left, top, right,
/// bottom, the right and bottom excluded).
fn fill_triangle(
    target: &mut RgbaImage,
    clip: [u32; 4],
    texture: &ColorImage,
    vertices: [&Vertex; 3],
) {
    let [a, mut b, mut c] = vertices;
    let mut area = edge(a.pos, b.pos, c.pos);
    if area == 0.0 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
        area = -area;
    }
    let rows = covered([a.pos.y, b.pos.y, c.pos.y], clip[1], clip[3]);
    let columns = covered([a.pos.x, b.pos.x, c.pos.x], clip[0], clip[2]);
    let width = target.width();
    let pixels: &mut [u8] = target.as_mut();
    for y in rows {
        for x in columns.clone() {
            let centre = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            // Each corner's weight is the edge facing it, seen from the
            // centre.
            let weights = [
                (edge(b.pos, c.pos, centre), b.pos, c.pos),
                (edge(c.pos, a.pos, centre), c.pos, a.pos),
                (edge(a.pos, b.pos, centre), a.pos, b.pos),
            ];
            let inside = weights.iter().all(|&(weight, from, to)| {
                weight > 0.0 || (weight == 0.0 && owns_its_centres(from, to))
            });
            if !inside {
                continue;
            }
            let [wa, wb, wc] = weights.map(|(weight, _, _)| weight / area);
            let colour = [a, b, c]
                .map(|vertex| vertex.color.to_array().map(f32::from))
                .into_iter()
                .zip([wa, wb, wc])
                .fold([0.0f32; 4], |sum, (colour, weight)| {
                    std::array::from_fn(|channel| sum[channel] + colour[channel] * weight)
                });
            let uv = egui::pos2(
                a.uv.x * wa + b.uv.x * wb + c.uv.x * wc,
                a.uv.y * wa + b.uv.y * wb + c.uv.y * wc,
            );
            let texel = sample(texture, uv);
            let source: [f32; 4] =
                std::array::from_fn(|channel| colour[channel] * texel[channel] / 255.0);
            let at = ((y * width + x) * 4) as usize;
            let pixel = &mut pixels[at..at + 4];
            let keep = 1.0 - source[3] / 255.0;
            for (channel, byte) in pixel.iter_mut().enumerate() {
                *byte = (source[channel] + f32::from(*byte) * keep)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// `texture` sampled at `uv`: the four nearest texel centres weighted by
/// distance. A texel past an edge takes the colour of the edge's own.
fn sample(texture: &ColorImage, uv: egui::Pos2) -> [f32; 4] {
    let [width, height] = texture.size;
    let texel = |x: f32, y: f32| {
        let x = x.clamp(0.0, width as f32 - 1.0) as usize;
        let y = y.clamp(0.0, height as f32 - 1.0) as usize;
        texture.pixels[y * width + x].to_array().map(f32::from)
    };
    let x = uv.x * width as f32 - 0.5;
    let y = uv.y * height as f32 - 0.5;
    let (left, top) = (x.floor(), y.floor());
    let (across, down) = (x - left, y - top);
    let lerp = |from: [f32; 4], to: [f32; 4], t: f32| -> [f32; 4] {
        std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * t)
    };
    lerp(
        lerp(texel(left, top), texel(left + 1.0, top), across),
        lerp(texel(left, top + 1.0), texel(left + 1.0, top + 1.0), across),
        down,
    )
}

#[cfg(test)]
mod tests {
    use egui::epaint::{ImageDelta, Mesh};
    use egui::{Color32, Pos2, Rect, TextureId, pos2};

    use super::*;

    /// The id of a 1 x 1 white texture, which a plain fill samples.
    const WHITE: TextureId = TextureId::User(0);
    /// The id of a textured test's own texture.
    const TEXTURED: TextureId = TextureId::User(1);
    /// An opaque background colour, under the blending tests.
    const GROUND: Color32 = Color32::from_rgb(40, 80, 120);

    /// The frame's deltas: `WHITE`, and `image` as `TEXTURED`.
    fn textures(image: ColorImage) -> TexturesDelta {
        let mut delta = TexturesDelta::default();
        let white = ColorImage::new([1, 1], vec![Color32::WHITE]);
        delta.push(WHITE, ImageDelta::full(white, TextureOptions::LINEAR));
        delta.push(TEXTURED, ImageDelta::full(image, TextureOptions::LINEAR));
        delta
    }

    /// A 2 x 2 texture: red, green over blue, white.
    fn checker() -> ColorImage {
        let texels = vec![Color32::RED, Color32::GREEN, Color32::BLUE, Color32::WHITE];
        ColorImage::new([2, 2], texels)
    }

    /// A 4 x 5 texture: each texel's red is 60 times its column, its green
    /// 40 times its row.
    fn ramp() -> ColorImage {
        let texels = (0..5).flat_map(|y| (0..4).map(move |x| Color32::from_rgb(60 * x, 40 * y, 0)));
        ColorImage::new([4, 5], texels.collect())
    }

    /// `rect` filled in `colour` over the part `uv` of `texture`, unclipped.
    fn rect_over(rect: Rect, colour: Color32, texture: TextureId, uv: Rect) -> ClippedPrimitive {
        let mut mesh = Mesh::with_texture(texture);
        mesh.add_rect_with_uv(rect, uv, colour);
        ClippedPrimitive {
            clip_rect: Rect::EVERYTHING,
            primitive: Primitive::Mesh(mesh),
        }
    }

    /// `rect` filled in `colour` over `texture`, all of it from corner to
    /// corner, unclipped.
    fn rect(rect: Rect, colour: Color32, texture: TextureId) -> ClippedPrimitive {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        rect_over(rect, colour, texture, whole)
    }

    /// Triangles over `WHITE`, by their corners' indices into `corners`,
    /// each a position and its colour.
    fn triangles(corners: &[(Pos2, Color32)], indices: &[[u32; 3]]) -> ClippedPrimitive {
        let mut mesh = Mesh::with_texture(WHITE);
        for &(pos, color) in corners {
            mesh.vertices.push(Vertex {
                pos,
                uv: pos2(0.5, 0.5),
                color,
            });
        }
        for &[a, b, c] in indices {
            mesh.add_triangle(a, b, c);
        }
        ClippedPrimitive {
            clip_rect: Rect::EVERYTHING,
            primitive: Primitive::Mesh(mesh),
        }
    }

    /// `primitives` filled into an 8 x 8 image, `TEXTURED` the checker.
    fn draw(primitives: &[ClippedPrimitive]) -> RgbaImage {
        rasterize(8, 8, primitives, &mut textures(checker()))
    }

    /// A rect's pixels are exactly its colour, and the ones around it keep
    /// the image's transparent start. With its edges through pixel centres,
    /// the centres on the top and left edges are the rect's and the ones on
    /// the right and bottom edges are not.
    #[test]
    fn a_filled_rect_is_its_colour_and_nothing_else() {
        let colour = Color32::from_rgb(200, 100, 50);
        for (case, min, max) in [
            ("edges between pixels", pos2(2.0, 2.0), pos2(5.0, 6.0)),
            ("edges through centres", pos2(2.5, 2.5), pos2(5.5, 6.5)),
        ] {
            let image = draw(&[rect(Rect::from_min_max(min, max), colour, WHITE)]);
            for (x, y, pixel) in image.enumerate_pixels() {
                let expected = if (2..5).contains(&x) && (2..6).contains(&y) {
                    colour.to_array()
                } else {
                    [0; 4]
                };
                assert_eq!(pixel.0, expected, "{case}: ({x}, {y})");
            }
        }
    }

    /// A half-transparent rect blends as the renderers blend:
    /// premultiplied source plus the ground times one minus its alpha.
    #[test]
    fn a_half_transparent_rect_blends_over_the_ground() {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(8.0, 8.0));
        let veil = Color32::from_rgba_premultiplied(100, 50, 0, 128);
        let image = draw(&[rect(whole, GROUND, WHITE), rect(whole, veil, WHITE)]);
        // 100 + 40 x 127/255, 50 + 80 x 127/255, 0 + 120 x 127/255,
        // 128 + 255 x 127/255.
        assert_eq!(image.get_pixel(3, 3).0, [120, 90, 60, 255]);
    }

    /// A textured quad takes the four nearest texel centres weighted by
    /// distance, magnified or shrunk; past the outermost centres it takes
    /// the edge texel alone.
    #[test]
    fn a_textured_quad_samples_its_texture() {
        let quad = Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 4.0));
        let point = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for (case, drawn, x, y, expected) in [
            ("top left corner", quad, 0, 0, [255, 0, 0, 255]),
            ("top right corner", quad, 3, 0, [0, 255, 0, 255]),
            ("bottom left corner", quad, 0, 3, [0, 0, 255, 255]),
            ("bottom right corner", quad, 3, 3, [255; 4]),
            ("inner", quad, 1, 1, [159, 64, 64, 255]),
            ("right of centre", quad, 2, 1, [96, 191, 64, 255]),
            ("shrunk", point, 0, 0, [128, 128, 128, 255]),
        ] {
            let image = draw(&[rect(drawn, Color32::WHITE, TEXTURED)]);
            assert_eq!(image.get_pixel(x, y).0, expected, "{case}");
        }
    }

    /// A quad over a part of its texture, as a glyph's over the font atlas,
    /// samples that part alone.
    #[test]
    fn a_quad_over_part_of_a_texture_samples_that_part() {
        let quad = Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 4.0));
        let part = Rect::from_min_max(pos2(0.25, 0.1), pos2(0.75, 0.9));
        let image = rasterize(
            4,
            4,
            &[rect_over(quad, Color32::WHITE, TEXTURED, part)],
            &mut textures(ramp()),
        );
        // The part is 2 texels wide from column 1 and 4 tall from row 0.5:
        // pixel 0's centre stands 0.75 columns and 0.5 rows from the first
        // texel's centre, and each pixel after it half a column or a row on.
        for (x, y, pixel) in image.enumerate_pixels() {
            let expected = [[45, 75, 105, 135][x as usize], 20 + 40 * y as u8, 0, 255];
            assert_eq!(pixel.0, expected, "({x}, {y})");
        }
    }

    /// A patch, as the font atlas gets when a frame adds glyphs to it,
    /// replaces the texels under it and no others.
    #[test]
    fn a_patch_replaces_the_texels_under_it() {
        let patch = [10, 20, 30, 40].map(|blue| Color32::from_rgb(0, 0, blue));
        let mut delta = textures(ramp());
        delta.push(
            TEXTURED,
            ImageDelta::partial(
                [1, 2],
                ColorImage::new([2, 2], patch.to_vec()),
                TextureOptions::LINEAR,
            ),
        );
        // One pixel a texel, so each pixel is its texel.
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 5.0));
        let image = rasterize(4, 5, &[rect(whole, Color32::WHITE, TEXTURED)], &mut delta);
        let mut expected = ramp();
        for (at, texel) in [
            (9, patch[0]),
            (10, patch[1]),
            (13, patch[2]),
            (14, patch[3]),
        ] {
            expected.pixels[at] = texel;
        }
        let painted: Vec<[u8; 4]> = image.pixels().map(|pixel| pixel.0).collect();
        let expected: Vec<[u8; 4]> = expected.pixels.iter().map(Color32::to_array).collect();
        assert_eq!(painted, expected);
    }

    /// The delta is left empty, its list of freed textures included: epaint
    /// panics in a debug build when a delta still holding any is dropped.
    #[test]
    fn the_delta_is_left_empty() {
        let mut delta = textures(checker());
        delta.free(TEXTURED);
        rasterize(1, 1, &[], &mut delta);
        let empty = delta.is_empty();
        delta.clear();
        assert!(empty);
    }

    /// A texture with any options but the linear ones is refused, since it
    /// would be sampled linearly all the same.
    #[test]
    #[should_panic(expected = "a picture's textures are all sampled linearly")]
    fn a_texture_that_is_not_linear_is_refused() {
        let mut delta = TexturesDelta::default();
        delta.push(
            TEXTURED,
            ImageDelta::full(checker(), TextureOptions::NEAREST),
        );
        rasterize(1, 1, &[], &mut delta);
    }

    /// A triangle's corners in either order fill the same pixels, each the
    /// corners' colours mixed by how near they are.
    #[test]
    fn a_triangle_fills_the_same_wound_either_way() {
        let corners = [
            (pos2(0.0, 0.0), Color32::RED),
            (pos2(8.0, 0.0), Color32::GREEN),
            (pos2(0.0, 8.0), Color32::BLUE),
        ];
        for order in [[0, 1, 2], [0, 2, 1]] {
            let image = draw(&[triangles(&corners, &[order])]);
            // The centre (2.5, 1.5) is 2.5/8 of the way to green and 1.5/8
            // of the way to blue.
            assert_eq!(image.get_pixel(2, 1).0, [128, 80, 48, 255], "{order:?}");
            assert_eq!(image.get_pixel(7, 7).0, [0; 4], "{order:?}");
        }
    }

    /// A pixel is the triangle's when its centre is inside: one the edge
    /// crosses with its centre outside stays as it was. Two triangles
    /// sharing an edge fill the centres on it once, so a half-transparent
    /// square split along its diagonal blends every pixel once.
    #[test]
    fn a_triangle_fills_the_pixels_whose_centre_it_covers() {
        let corners = [pos2(0.0, 0.0), pos2(8.0, 0.0), pos2(0.0, 4.0)];
        let corners = corners.map(|pos| (pos, Color32::WHITE));
        let image = draw(&[triangles(&corners, &[[0, 1, 2]])]);
        // The edge is x + 2y = 8: pixel (4, 1)'s centre gives 7.5, (5, 1)'s
        // 8.5 although its top-left corner, 7, is inside.
        assert_eq!(image.get_pixel(4, 1).0, [255; 4], "centre inside");
        assert_eq!(image.get_pixel(5, 1).0, [0; 4], "centre outside");

        let veil = Color32::from_rgba_premultiplied(100, 50, 0, 128);
        let corners = [
            pos2(2.0, 2.0),
            pos2(6.0, 2.0),
            pos2(6.0, 6.0),
            pos2(2.0, 6.0),
        ];
        let square = triangles(&corners.map(|pos| (pos, veil)), &[[0, 1, 2], [0, 2, 3]]);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(8.0, 8.0));
        let image = draw(&[rect(whole, GROUND, WHITE), square]);
        for (x, y, pixel) in image.enumerate_pixels() {
            let expected = if (2..6).contains(&x) && (2..6).contains(&y) {
                [120, 90, 60, 255]
            } else {
                GROUND.to_array()
            };
            assert_eq!(pixel.0, expected, "({x}, {y})");
        }
    }
}
