// SPDX-License-Identifier: GPL-3.0-or-later
//! The Zorya mark (`assets/brand/icon.svg`): a large four-pointed star
//! with two smaller companions over a horizon arc, on a deep navy tile
//! with a teal-to-indigo gradient. Drawn in code at any pixel size: the
//! tray, window and toast icons at runtime, and the executable's icon at
//! build time (`build.rs` includes this file), so every size is sharp
//! without bitmap assets.
//!
//! Zorya is a fork of Zorya; this mark replaces the upstream mark.

/// Tile gradient stops (top-left, middle, bottom-right), the star
/// gradient (bottom-left to top-right) and the horizon arc, from
/// `assets/brand/icon.svg`.
const TILE_A: [f32; 3] = rgb(0x06, 0x33, 0x3A);
const TILE_B: [f32; 3] = rgb(0x0D, 0x17, 0x38);
const TILE_C: [f32; 3] = rgb(0x1D, 0x11, 0x45);
const STAR_A: [f32; 3] = rgb(0x1F, 0xD6, 0xC1);
const STAR_B: [f32; 3] = rgb(0x3F, 0xD2, 0xE8);
const ARC: [f32; 3] = rgb(0x37, 0xD8, 0xCF);
/// The bright point at the main star's centre.
const CORE: [f32; 3] = rgb(0xF0, 0xFF, 0xFC);

/// The three stars in a 100×100 design grid: (centre x, centre y, radius).
const STARS: [(f32, f32, f32); 3] = [(50.0, 42.0, 30.0), (76.0, 24.0, 9.0), (26.0, 66.0, 7.0)];
/// The horizon arc: part of a circle of radius [`ARC_RADIUS`] centred at
/// (50, [`ARC_CENTRE_Y`]), drawn [`ARC_STROKE`] wide at [`ARC_ALPHA`]. It
/// meets the tile's sides at y = 86, past both edges.
const ARC_RADIUS: f32 = 62.0;
const ARC_CENTRE_Y: f32 = 101.62;
const ARC_STROKE: f32 = 3.0;
const ARC_ALPHA: f32 = 0.55;
/// The bright point at the main star's centre, and its radius.
const CORE_RADIUS: f32 = 3.2;

/// The one-colour glyph's stars are scaled up from the tile's and
/// recentred on their own bounds (the tile composition sits high), so
/// without the tile they fill the square like other tray icons.
const GLYPH_SCALE: f32 = 1.18;
const GLYPH_CENTRE: (f32, f32) = (52.0, 42.5);
/// Kept for the callers that pick a glyph form by size; the star glyph is
/// the same at every size.
#[allow(dead_code)]
pub const KNOCKOUT_FROM: usize = 32;

/// Supersampling grid per pixel (SS×SS samples) for smooth edges.
const SS: usize = 4;

const fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32, g as f32, b as f32]
}

/// Whether (x, y) is inside a four-pointed star (an astroid):
/// (|dx|/r)^(2/3) + (|dy|/r)^(2/3) <= 1.
fn in_star(x: f32, y: f32, star: (f32, f32, f32)) -> bool {
    let (cx, cy, r) = star;
    let dx = ((x - cx) / r).abs();
    let dy = ((y - cy) / r).abs();
    if dx > 1.0 || dy > 1.0 {
        return false;
    }
    dx.powf(2.0 / 3.0) + dy.powf(2.0 / 3.0) <= 1.0
}

fn in_any_star(x: f32, y: f32) -> bool {
    STARS.iter().any(|&s| in_star(x, y, s))
}

/// Whether (x, y) is on the horizon arc.
fn on_arc(x: f32, y: f32) -> bool {
    let (dx, dy) = (x - 50.0, y - ARC_CENTRE_Y);
    let d = (dx * dx + dy * dy).sqrt();
    y <= 86.0 && (d - ARC_RADIUS).abs() <= ARC_STROKE / 2.0
}

/// Whether (x, y) is in the bright point at the main star's centre.
fn in_core(x: f32, y: f32) -> bool {
    let (dx, dy) = (x - STARS[0].0, y - STARS[0].1);
    dx * dx + dy * dy <= CORE_RADIUS * CORE_RADIUS
}

/// The tile's diagonal gradient at (x, y).
fn tile_color(x: f32, y: f32) -> [f32; 3] {
    let t = ((x + y) / 200.0).clamp(0.0, 1.0);
    if t < 0.5 { mix(TILE_A, TILE_B, t / 0.5) } else { mix(TILE_B, TILE_C, (t - 0.5) / 0.5) }
}

fn star_color(x: f32, y: f32) -> [f32; 3] {
    let t = ((x + (100.0 - y)) / 200.0).clamp(0.0, 1.0);
    mix(STAR_A, STAR_B, t)
}

/// Renders the mark as straight-alpha RGBA, row by row, `size`×`size`.
pub fn render(size: usize) -> Vec<u8> {
    let unit = 100.0 / size as f32;
    // Small sizes: the tile fills more of the square.
    let (inset, corner) = if size <= 32 { (2.0, 20.0) } else { (0.0, 22.0) };
    let mut out = vec![0u8; size * size * 4];
    for py in 0..size {
        for px in 0..size {
            let mut color = [0f32; 3];
            let mut covered = 0usize;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) * unit;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) * unit;
                    if rounded_square_distance(x, y, inset, corner) > 0.0 {
                        continue;
                    }
                    covered += 1;
                    let paint = if in_core(x, y) {
                        CORE
                    } else if in_any_star(x, y) {
                        star_color(x, y)
                    } else if on_arc(x, y) {
                        mix(tile_color(x, y), ARC, ARC_ALPHA)
                    } else {
                        tile_color(x, y)
                    };
                    for c in 0..3 {
                        color[c] += paint[c];
                    }
                }
            }
            if covered == 0 {
                continue;
            }
            let i = (py * size + px) * 4;
            for c in 0..3 {
                out[i + c] = (color[c] / covered as f32).round() as u8;
            }
            out[i + 3] = ((covered as f32 / (SS * SS) as f32) * 255.0).round() as u8;
        }
    }
    out
}

/// The mark in one colour, for the tray: the three stars only, no tile or
/// horizon arc, a little larger and recentred so it fills the square like
/// other tray icons. Straight-alpha RGBA, `size`×`size`.
// Only the Windows tray and the macOS menu bar draw it; the build script and
// the other systems compile this file too.
#[allow(dead_code)]
pub fn render_glyph(size: usize, color: [u8; 3]) -> Vec<u8> {
    let unit = 100.0 / size as f32;
    let mut out = vec![0u8; size * size * 4];
    for py in 0..size {
        for px in 0..size {
            let mut inside = 0usize;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) * unit;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) * unit;
                    // Back into the design grid.
                    let (gx, gy) = (
                        GLYPH_CENTRE.0 + (x - 50.0) / GLYPH_SCALE,
                        GLYPH_CENTRE.1 + (y - 50.0) / GLYPH_SCALE,
                    );
                    if in_any_star(gx, gy) {
                        inside += 1;
                    }
                }
            }
            if inside == 0 {
                continue;
            }
            let i = (py * size + px) * 4;
            out[i..i + 3].copy_from_slice(&color);
            out[i + 3] = ((inside as f32 / (SS * SS) as f32) * 255.0).round() as u8;
        }
    }
    out
}

/// The one-colour glyph as closed outlines in the 100×100 grid (y down),
/// scaled as [`render_glyph`] draws it, for vector uses: the Linux symbolic
/// icon and the app's own mark (`cargo xtask icons` writes both). `large`
/// is accepted for compatibility; the star glyph is one form at every
/// size. Every outline winds the same way, so a nonzero fill unites them.
#[allow(dead_code)]
pub fn glyph_outlines(_large: bool) -> Vec<Vec<(f32, f32)>> {
    STARS
        .iter()
        .map(|&(cx, cy, r)| {
            // Astroid parametrisation: x = r·cos³t, y = r·sin³t.
            let mut outline: Vec<(f32, f32)> = (0..128)
                .map(|i| {
                    let t = std::f32::consts::TAU * i as f32 / 128.0;
                    let (sin, cos) = t.sin_cos();
                    let x = cx + r * cos * cos * cos;
                    let y = cy + r * sin * sin * sin;
                    (50.0 + (x - GLYPH_CENTRE.0) * GLYPH_SCALE, 50.0 + (y - GLYPH_CENTRE.1) * GLYPH_SCALE)
                })
                .collect();
            if signed_area(&outline) < 0.0 {
                outline.reverse();
            }
            outline
        })
        .collect()
}

/// The outlines as SVG path data, scaled from the 100-unit grid to `grid`
/// units, with two decimals.
#[allow(dead_code)]
pub fn svg_path(outlines: &[Vec<(f32, f32)>], grid: f32) -> String {
    let scale = grid / 100.0;
    let mut d = String::new();
    for outline in outlines {
        for (i, p) in outline.iter().enumerate() {
            let command = if i == 0 { "M" } else { "L" };
            let x = number(p.0 * scale);
            let y = number(p.1 * scale);
            d.push_str(&format!("{command}{x} {y}"));
        }
        d.push('Z');
    }
    d
}

/// A coordinate with at most two decimals and no trailing zeros.
fn number(v: f32) -> String {
    let text = format!("{v:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// The Linux symbolic icon (`desktop/packaging/linux/zorya-symbolic.svg`):
/// the three stars, since panels draw it at 16 to 24 px, as a fill that
/// panels recolor (GNOME by its #bebebe, KDE Plasma by `ColorScheme-Text`).
#[allow(dead_code)]
pub fn symbolic_svg() -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\" viewBox=\"0 0 100 100\">\n\
         \x20 <style type=\"text/css\" id=\"current-color-scheme\">.ColorScheme-Text {{ color: #bebebe; }}</style>\n\
         \x20 <path class=\"ColorScheme-Text\" fill=\"currentColor\" d=\"{}\"/>\n\
         </svg>\n",
        svg_path(&glyph_outlines(false), 100.0)
    )
}

/// Twice the signed area (positive: clockwise on a y-down screen).
fn signed_area(points: &[(f32, f32)]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

/// The mark as a PNG at `size` (zlib-compressed RGBA): the `.exe` icon's
/// 256 px frame and the Linux packages' hicolor icons.
#[allow(dead_code)]
pub fn render_png(size: usize) -> Vec<u8> {
    encode_png(&render(size), size)
}

/// Straight-alpha RGBA rows as a PNG.
#[allow(dead_code)]
pub fn encode_png(rgba: &[u8], size: usize) -> Vec<u8> {
    let side = u32::try_from(size).expect("an icon size");
    let mut raw = Vec::with_capacity((size * 4 + 1) * size);
    for row in rgba.chunks_exact(size * 4) {
        // Filter type 0: the row as is.
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&side.to_be_bytes());
    ihdr.extend_from_slice(&side.to_be_bytes());
    // 8 bits per channel, RGBA, deflate, no filter variants, not interlaced.
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [
        (b"IHDR", ihdr),
        (b"IDAT", miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9)),
        (b"IEND", Vec::new()),
    ] {
        png.extend_from_slice(&u32::try_from(data.len()).expect("small").to_be_bytes());
        let start = png.len();
        png.extend_from_slice(kind);
        png.extend_from_slice(&data);
        let crc = crc32(&png[start..]);
        png.extend_from_slice(&crc.to_be_bytes());
    }
    png
}

/// CRC-32 (ISO 3309), as PNG chunks use.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// How far (x, y) is outside the rounded square from `inset` to
/// `100 - inset` with corner radius `r` (negative inside).
fn rounded_square_distance(x: f32, y: f32, inset: f32, r: f32) -> f32 {
    let (lo, hi) = (inset + r, 100.0 - inset - r);
    let qx = (x.clamp(lo, hi) - x).abs();
    let qy = (y.clamp(lo, hi) - y).abs();
    if x > lo && x < hi || y > lo && y < hi {
        // Along a straight side.
        let to_x = (x - inset).min(100.0 - inset - x);
        let to_y = (y - inset).min(100.0 - inset - y);
        return -to_x.min(to_y);
    }
    (qx * qx + qy * qy).sqrt() - r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(img: &[u8], size: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * size + x) * 4;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    }

    #[test]
    fn corners_are_transparent_and_the_star_sits_in_the_middle() {
        let size = 64;
        let img = render(size);
        assert_eq!(img.len(), size * size * 4);
        assert_eq!(pixel(&img, size, 0, 0)[3], 0, "rounded corner");
        let middle = pixel(&img, size, 32, 32);
        assert_eq!(middle[3], 255);
        assert!(middle[1] > 0xA0 && middle[2] > 0xA0, "teal star centre: {middle:?}");
        // Near the top edge, away from the stars: the dark tile.
        let tile = pixel(&img, size, 32, 4);
        assert!(tile[0] < 0x40 && tile[3] == 255, "{tile:?}");
    }

    #[test]
    fn all_three_stars_are_drawn() {
        let size = 128;
        let img = render(size);
        let teal = |p: [u8; 4]| p[1] > 0xA0 && p[3] == 255;
        // Companion stars: top-right and bottom-left of the main star.
        assert!(teal(pixel(&img, size, 97, 31)), "top-right companion");
        assert!(teal(pixel(&img, size, 33, 84)), "bottom-left companion");
        // The bright point at the main star's centre (50, 42).
        let core = pixel(&img, size, 64, 54);
        assert!(core[0] > 0xE0 && core[1] > 0xE0, "bright core: {core:?}");
        // The horizon arc low on the left side, away from the stars.
        let arc = pixel(&img, size, 6, 75);
        assert!(arc[1] > 0x60 && arc[3] == 255, "horizon arc: {arc:?}");
    }

    #[test]
    fn the_glyph_is_one_colour_on_nothing() {
        for size in [16, 20, 24, 32] {
            let img = render_glyph(size, [255, 255, 255]);
            assert_eq!(pixel(&img, size, 0, 0)[3], 0, "corner at {size}");
            let c = size / 2;
            assert_eq!(pixel(&img, size, c, c), [255, 255, 255, 255], "star at {size}");
            assert!(img.chunks(4).all(|p| p[3] == 0 || p[..3] == [255, 255, 255]));
            let drawn =
                |x0: usize, x1: usize| (0..size).any(|y| (x0..x1).any(|x| pixel(&img, size, x, y)[3] > 128));
            assert!(drawn(0, size / 3) && drawn(size * 2 / 3, size), "stars at {size}");
        }
    }

    /// Whether `p` is inside `outline` (even-odd).
    fn contains(outline: &[(f32, f32)], p: (f32, f32)) -> bool {
        let mut inside = false;
        for i in 0..outline.len() {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                inside = !inside;
            }
        }
        inside
    }

    /// How far `p` is from `outline`'s nearest edge.
    fn edge_distance(outline: &[(f32, f32)], p: (f32, f32)) -> f32 {
        (0..outline.len())
            .map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                let (abx, aby) = (b.0 - a.0, b.1 - a.1);
                let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
                let (dx, dy) = (p.0 - (a.0 + abx * t), p.1 - (a.1 + aby * t));
                (dx * dx + dy * dy).sqrt()
            })
            .fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn the_outlines_cover_what_the_raster_glyph_fills() {
        for (large, size) in [(false, 24), (true, 64)] {
            let outlines = glyph_outlines(large);
            assert_eq!(outlines.len(), 3, "three stars");
            assert!(outlines.iter().all(|o| signed_area(o) > 0.0), "one winding");
            let img = render_glyph(size, [255, 255, 255]);
            let unit = 100.0 / size as f32;
            for y in 0..size {
                for x in 0..size {
                    let p = ((x as f32 + 0.5) * unit, (y as f32 + 0.5) * unit);
                    let filled = outlines.iter().any(|o| contains(o, p));
                    let alpha = pixel(&img, size, x, y)[3];
                    if alpha == 255 {
                        assert!(filled, "({x}, {y}) at {size}: raster ink, no outline");
                    } else if alpha == 0 {
                        // A star's tip can cross a pixel's centre between the
                        // raster's samples; what must not happen is an outline
                        // covering a sample the raster left empty.
                        // The polygon's chords sit a hair outside the
                        // astroid's concave sides, so a sample just inside
                        // an edge is not a mismatch either.
                        let sampled = (0..SS).any(|sy| {
                            (0..SS).any(|sx| {
                                let q = (
                                    (x as f32 + (sx as f32 + 0.5) / SS as f32) * unit,
                                    (y as f32 + (sy as f32 + 0.5) / SS as f32) * unit,
                                );
                                outlines.iter().any(|o| contains(o, q) && edge_distance(o, q) > 0.35)
                            })
                        });
                        assert!(!sampled, "({x}, {y}) at {size}: outline, no raster ink");
                    }
                }
            }
        }
    }

    #[test]
    fn the_symbolic_icon_is_a_recolourable_fill() {
        let svg = symbolic_svg();
        assert!(svg.contains("ColorScheme-Text") && svg.contains("#bebebe") && svg.contains("currentColor"));
        assert!(!svg.contains("stroke"));
        assert_eq!(svg.matches('Z').count(), 3);
        // The checked-in copy (packages and the Linux tray use it) is current;
        // `cargo xtask icons` rewrites it.
        let checked_in = include_str!("../../packaging/linux/zorya-symbolic.svg");
        assert_eq!(checked_in.replace("\r\n", "\n"), svg, "run `cargo xtask icons`");
    }

    #[test]
    fn the_png_holds_the_rendered_pixels() {
        let size = 48;
        let png = render_png(size);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 48);
        let mut at = 8;
        let mut data = Vec::new();
        while at < png.len() {
            let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            let body = &png[at + 4..at + 8 + len];
            let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(crc32(body), crc);
            if &body[..4] == b"IDAT" {
                data.extend_from_slice(&body[4..]);
            }
            at += 12 + len;
        }
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&data).unwrap();
        let rgba = render(size);
        assert_eq!(raw.len(), (size * 4 + 1) * size);
        for (row, pixels) in raw.chunks(size * 4 + 1).zip(rgba.chunks(size * 4)) {
            assert_eq!(row[0], 0);
            assert_eq!(&row[1..], pixels);
        }
    }

    #[test]
    fn renders_every_tray_size() {
        for size in [16, 20, 24, 32, 48, 64, 256] {
            let img = render(size);
            assert!(img.chunks(4).any(|p| p[3] == 255), "{size}px has an opaque tile");
        }
    }
}
