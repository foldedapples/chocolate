//! Chocolate Menu's lettering: condensed, squared capitals drawn from
//! strokes, so they are as sharp at 4K as at 1080p. Chocolate's own
//! design. A letter is polylines on a grid four units wide and seven high
//! (y down, the baseline at 7); small letters are drawn as capitals.

/// The cap height in grid units.
pub(super) const CAP: f32 = 7.0;
/// Half a stroke's width in grid units.
const HALF: f32 = 0.7;
/// The space after a letter, in grid units.
const GAP: f32 = 0.9;

type Strokes = &'static [&'static [(f32, f32)]];

const O: &[(f32, f32)] = &[(1.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 6.0), (3.0, 7.0), (1.0, 7.0), (0.0, 6.0), (0.0, 1.0), (1.0, 0.0)];
const P: &[(f32, f32)] = &[(0.0, 7.0), (0.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 3.0), (3.0, 4.0), (0.0, 4.0)];
const S: &[(f32, f32)] = &[
    (4.0, 1.5),
    (4.0, 1.0),
    (3.0, 0.0),
    (1.0, 0.0),
    (0.0, 1.0),
    (0.0, 2.5),
    (1.0, 3.5),
    (3.0, 3.5),
    (4.0, 4.5),
    (4.0, 6.0),
    (3.0, 7.0),
    (1.0, 7.0),
    (0.0, 6.0),
    (0.0, 5.5),
];

/// A letter's width in grid units and its strokes; `None` for one the
/// lettering does not have.
fn glyph(c: char) -> Option<(f32, Strokes)> {
    Some(match c.to_ascii_uppercase() {
        ' ' => (1.5, &[]),
        'A' => (4.0, &[&[(0.0, 7.0), (0.0, 1.0), (1.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 7.0)], &[(0.0, 4.3), (4.0, 4.3)]]),
        'B' => (
            4.0,
            &[
                &[(0.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 2.5), (3.0, 3.5), (4.0, 4.5), (4.0, 6.0), (3.0, 7.0), (0.0, 7.0), (0.0, 0.0)],
                &[(0.0, 3.5), (3.0, 3.5)],
            ],
        ),
        'C' => (4.0, &[&[(4.0, 1.6), (4.0, 1.0), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 6.0), (1.0, 7.0), (3.0, 7.0), (4.0, 6.0), (4.0, 5.4)]]),
        'D' => (4.0, &[&[(0.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 6.0), (3.0, 7.0), (0.0, 7.0), (0.0, 0.0)]]),
        'E' => (3.6, &[&[(3.6, 0.0), (0.0, 0.0), (0.0, 7.0), (3.6, 7.0)], &[(0.0, 3.5), (3.0, 3.5)]]),
        'F' => (3.6, &[&[(3.6, 0.0), (0.0, 0.0), (0.0, 7.0)], &[(0.0, 3.5), (3.0, 3.5)]]),
        'G' => (
            4.0,
            &[&[(4.0, 1.6), (4.0, 1.0), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 6.0), (1.0, 7.0), (3.0, 7.0), (4.0, 6.0), (4.0, 3.8), (2.3, 3.8)]],
        ),
        'H' => (4.0, &[&[(0.0, 0.0), (0.0, 7.0)], &[(4.0, 0.0), (4.0, 7.0)], &[(0.0, 3.5), (4.0, 3.5)]]),
        'I' => (0.0, &[&[(0.0, 0.0), (0.0, 7.0)]]),
        'J' => (3.4, &[&[(3.4, 0.0), (3.4, 6.0), (2.4, 7.0), (1.0, 7.0), (0.0, 6.0), (0.0, 5.2)]]),
        'K' => (4.0, &[&[(0.0, 0.0), (0.0, 7.0)], &[(4.0, 0.0), (0.0, 4.4)], &[(1.6, 2.9), (4.0, 7.0)]]),
        'L' => (3.4, &[&[(0.0, 0.0), (0.0, 7.0), (3.4, 7.0)]]),
        'M' => (5.0, &[&[(0.0, 7.0), (0.0, 0.0), (2.5, 4.2), (5.0, 0.0), (5.0, 7.0)]]),
        'N' => (4.0, &[&[(0.0, 7.0), (0.0, 0.0), (4.0, 7.0), (4.0, 0.0)]]),
        'O' | '0' => (4.0, &[O]),
        'P' => (4.0, &[P]),
        'Q' => (4.0, &[O, &[(2.6, 5.4), (4.3, 7.7)]]),
        'R' => (4.0, &[P, &[(2.2, 4.0), (4.0, 7.0)]]),
        'S' => (4.0, &[S]),
        'T' => (4.0, &[&[(0.0, 0.0), (4.0, 0.0)], &[(2.0, 0.0), (2.0, 7.0)]]),
        'U' => (4.0, &[&[(0.0, 0.0), (0.0, 6.0), (1.0, 7.0), (3.0, 7.0), (4.0, 6.0), (4.0, 0.0)]]),
        'V' => (4.2, &[&[(0.0, 0.0), (2.1, 7.0), (4.2, 0.0)]]),
        'W' => (5.6, &[&[(0.0, 0.0), (1.3, 7.0), (2.8, 1.8), (4.3, 7.0), (5.6, 0.0)]]),
        'X' => (4.0, &[&[(0.0, 0.0), (4.0, 7.0)], &[(4.0, 0.0), (0.0, 7.0)]]),
        'Y' => (4.0, &[&[(0.0, 0.0), (2.0, 3.8), (4.0, 0.0)], &[(2.0, 3.8), (2.0, 7.0)]]),
        'Z' => (4.0, &[&[(0.0, 0.0), (4.0, 0.0), (0.0, 7.0), (4.0, 7.0)]]),
        '1' => (1.8, &[&[(0.0, 1.6), (1.8, 0.0), (1.8, 7.0)]]),
        '2' => (4.0, &[&[(0.0, 1.6), (0.0, 1.0), (1.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 2.8), (0.0, 7.0), (4.0, 7.0)]]),
        '3' => (
            4.0,
            &[
                &[(0.0, 1.2), (1.0, 0.0), (3.0, 0.0), (4.0, 1.0), (4.0, 2.5), (3.0, 3.5), (1.6, 3.5)],
                &[(3.0, 3.5), (4.0, 4.5), (4.0, 6.0), (3.0, 7.0), (1.0, 7.0), (0.0, 5.8)],
            ],
        ),
        '4' => (4.0, &[&[(3.1, 7.0), (3.1, 0.0), (0.0, 4.9), (4.0, 4.9)]]),
        '5' => (4.0, &[&[(3.8, 0.0), (0.0, 0.0), (0.0, 3.0), (3.0, 3.0), (4.0, 4.0), (4.0, 6.0), (3.0, 7.0), (1.0, 7.0), (0.0, 5.8)]]),
        '6' => (
            4.0,
            &[&[(3.8, 0.8), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 6.0), (1.0, 7.0), (3.0, 7.0), (4.0, 6.0), (4.0, 4.3), (3.0, 3.3), (0.0, 3.3)]],
        ),
        '7' => (4.0, &[&[(0.0, 0.0), (4.0, 0.0), (1.4, 7.0)]]),
        '8' => (
            4.0,
            &[
                &[
                    (1.0, 0.0),
                    (3.0, 0.0),
                    (4.0, 1.0),
                    (4.0, 2.5),
                    (3.0, 3.5),
                    (4.0, 4.5),
                    (4.0, 6.0),
                    (3.0, 7.0),
                    (1.0, 7.0),
                    (0.0, 6.0),
                    (0.0, 4.5),
                    (1.0, 3.5),
                    (0.0, 2.5),
                    (0.0, 1.0),
                    (1.0, 0.0),
                ],
                &[(1.0, 3.5), (3.0, 3.5)],
            ],
        ),
        '9' => (
            4.0,
            &[&[(0.2, 6.2), (1.0, 7.0), (3.0, 7.0), (4.0, 6.0), (4.0, 1.0), (3.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 2.7), (1.0, 3.7), (4.0, 3.7)]],
        ),
        '.' => (0.0, &[&[(0.0, 6.7), (0.0, 7.0)]]),
        ',' => (0.4, &[&[(0.4, 6.6), (0.0, 8.0)]]),
        ':' => (0.0, &[&[(0.0, 2.4), (0.0, 2.7)], &[(0.0, 6.7), (0.0, 7.0)]]),
        ';' => (0.4, &[&[(0.4, 2.4), (0.4, 2.7)], &[(0.4, 6.6), (0.0, 8.0)]]),
        '!' => (0.0, &[&[(0.0, 0.0), (0.0, 4.7)], &[(0.0, 6.7), (0.0, 7.0)]]),
        '?' => (3.4, &[&[(0.0, 1.2), (1.0, 0.0), (2.4, 0.0), (3.4, 1.0), (3.4, 2.4), (1.7, 4.0), (1.7, 4.8)], &[(1.7, 6.7), (1.7, 7.0)]]),
        '-' => (2.2, &[&[(0.0, 3.8), (2.2, 3.8)]]),
        '_' => (3.6, &[&[(0.0, 7.6), (3.6, 7.6)]]),
        '+' => (3.4, &[&[(0.0, 3.8), (3.4, 3.8)], &[(1.7, 2.1), (1.7, 5.5)]]),
        '=' => (3.4, &[&[(0.0, 2.8), (3.4, 2.8)], &[(0.0, 4.8), (3.4, 4.8)]]),
        '/' => (2.6, &[&[(0.0, 7.4), (2.6, -0.2)]]),
        '\\' => (2.6, &[&[(0.0, -0.2), (2.6, 7.4)]]),
        '(' | '{' => (1.3, &[&[(1.3, -0.4), (0.0, 1.2), (0.0, 5.8), (1.3, 7.4)]]),
        ')' | '}' => (1.3, &[&[(0.0, -0.4), (1.3, 1.2), (1.3, 5.8), (0.0, 7.4)]]),
        '[' => (1.3, &[&[(1.3, -0.3), (0.0, -0.3), (0.0, 7.3), (1.3, 7.3)]]),
        ']' => (1.3, &[&[(0.0, -0.3), (1.3, -0.3), (1.3, 7.3), (0.0, 7.3)]]),
        '<' => (2.8, &[&[(2.8, 1.2), (0.0, 3.8), (2.8, 6.4)]]),
        '>' => (2.8, &[&[(0.0, 1.2), (2.8, 3.8), (0.0, 6.4)]]),
        '&' => (
            4.2,
            &[&[(4.2, 7.0), (0.8, 2.3), (0.8, 1.0), (1.6, 0.0), (2.4, 0.0), (3.1, 1.0), (3.1, 2.0), (0.0, 4.7), (0.0, 6.0), (1.0, 7.0), (2.3, 7.0), (4.2, 4.6)]],
        ),
        '$' => (4.0, &[S, &[(2.0, -0.9), (2.0, 0.0)], &[(2.0, 7.0), (2.0, 7.9)]]),
        '%' => (4.0, &[&[(0.3, 7.0), (3.7, 0.0)], &[(0.3, 0.3), (0.3, 1.5)], &[(3.7, 5.5), (3.7, 6.7)]]),
        '#' => (4.0, &[&[(1.3, 0.5), (0.9, 6.5)], &[(3.1, 0.5), (2.7, 6.5)], &[(0.0, 2.4), (4.0, 2.4)], &[(0.0, 4.8), (4.0, 4.8)]]),
        '\'' | '`' => (0.0, &[&[(0.0, 0.0), (0.0, 1.5)]]),
        '"' => (1.5, &[&[(0.0, 0.0), (0.0, 1.5)], &[(1.5, 0.0), (1.5, 1.5)]]),
        '*' => (3.0, &[&[(1.5, 0.6), (1.5, 3.6)], &[(0.0, 1.3), (3.0, 2.9)], &[(3.0, 1.3), (0.0, 2.9)]]),
        '@' => (4.0, &[O, &[(2.0, 2.6), (2.0, 4.4)]]),
        '^' => (3.0, &[&[(0.0, 2.5), (1.5, 0.0), (3.0, 2.5)]]),
        '~' => (3.2, &[&[(0.0, 4.2), (1.0, 3.3), (2.2, 4.3), (3.2, 3.4)]]),
        '|' => (0.0, &[&[(0.0, -0.4), (0.0, 7.6)]]),
        // A bullet between words.
        '\u{2022}' => (1.0, &[&[(0.0, 3.0), (1.0, 3.0)], &[(0.0, 3.6), (1.0, 3.6)], &[(0.0, 4.2), (1.0, 4.2)]]),
        // An ellipsis: what did not fit.
        '\u{2026}' => (3.2, &[&[(0.0, 6.7), (0.0, 7.0)], &[(1.6, 6.7), (1.6, 7.0)], &[(3.2, 6.7), (3.2, 7.0)]]),
        // A PlayStation pad's cross, circle, square and triangle.
        '\u{2715}' => (3.6, &[&[(0.0, 1.6), (3.6, 5.8)], &[(3.6, 1.6), (0.0, 5.8)]]),
        '\u{25CB}' => (4.0, &[&[(1.2, 1.2), (2.8, 1.2), (4.0, 2.4), (4.0, 4.6), (2.8, 5.8), (1.2, 5.8), (0.0, 4.6), (0.0, 2.4), (1.2, 1.2)]]),
        '\u{25A1}' => (4.0, &[&[(0.0, 1.4), (4.0, 1.4), (4.0, 5.8), (0.0, 5.8), (0.0, 1.4)]]),
        '\u{25B3}' => (4.2, &[&[(2.1, 1.0), (4.2, 5.8), (0.0, 5.8), (2.1, 1.0)]]),
        _ => return None,
    })
}

/// What stands for a letter the lettering does not have.
const UNKNOWN: (f32, Strokes) = (2.4, &[&[(0.0, 1.0), (2.4, 1.0), (2.4, 7.0), (0.0, 7.0), (0.0, 1.0)]]);

/// How text is set: the capitals' height in pixels, and how wide a
/// letter is beside its design (1 as drawn; the header's are narrower).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Face {
    pub cap: f32,
    pub wide: f32,
}

impl Face {
    fn unit(&self) -> f32 {
        self.cap / CAP
    }

    fn advance(&self, c: char) -> f32 {
        let (width, _) = glyph(c).unwrap_or(UNKNOWN);
        (width * self.wide + 2.0 * HALF + GAP * self.wide.min(1.0)) * self.unit()
    }

    /// The width of `text` in pixels.
    pub(super) fn width(&self, text: &str) -> f32 {
        text.chars().map(|c| self.advance(c)).sum::<f32>() - if text.is_empty() { 0.0 } else { GAP * self.wide.min(1.0) * self.unit() }
    }

    /// `text` cut to `room` pixels, an ellipsis in place of what is cut.
    pub(super) fn fit(&self, text: &str, room: f32) -> String {
        if self.width(text) <= room {
            return text.to_owned();
        }
        let mut out = String::new();
        let mut used = self.advance('\u{2026}');
        for c in text.chars() {
            used += self.advance(c);
            if used > room {
                break;
            }
            out.push(c);
        }
        out.truncate(out.trim_end().len());
        out.push('\u{2026}');
        out
    }
}

/// How far `(px, py)` is from the stroke `a` to `b`, as a square pen
/// measures it (the larger of the two axes' distances): strokes along an
/// axis end square, as cut lettering does.
fn pen_distance(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (ox, oy) = (px - a.0, py - a.1);
    let at = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        (ox - dx * t).abs().max((oy - dy * t).abs())
    };
    // The distance is least at an end, or where the two axes' distances
    // meet, or where one of them is nothing.
    let mut least = at(0.0).min(at(1.0));
    for (num, den) in [(ox - oy, dx - dy), (ox + oy, dx + dy), (ox, dx), (oy, dy)] {
        if den.abs() > 1e-6 {
            least = least.min(at(num / den));
        }
    }
    least
}

/// Lays `text` over `pixels` (a picture `width` wide, RGBA) with its
/// left at `x` and its capitals' top at `y`, in `rgb`; nothing right of
/// `clip`. Each pixel takes the colour by how much of it the strokes
/// cover, and is made solid by as much.
pub(super) fn draw(pixels: &mut [[u8; 4]], width: usize, face: Face, text: &str, x: f32, y: f32, rgb: [u8; 3], clip: f32) {
    let height = pixels.len() / width.max(1);
    let unit = face.unit();
    let mut left = x;
    for c in text.chars() {
        let (_, strokes) = glyph(c).unwrap_or(UNKNOWN);
        let advance = face.advance(c);
        // The pen's half width in pixels, never under one pixel's worth.
        let half = (HALF * unit).max(0.5);
        let origin = left + half;
        let to_px = |p: (f32, f32)| (origin + p.0 * face.wide * unit, y + p.1 * unit);
        for stroke in strokes {
            for pair in stroke.windows(2) {
                let (a, b) = (to_px(pair[0]), to_px(pair[1]));
                // A slanted stroke's pen is narrower, so that it is as
                // thick across as an upright one.
                let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
                let long = dx.hypot(dy);
                let pen = if long > 1e-6 { half * long / (dx + dy) } else { half };
                let x0 = (a.0.min(b.0) - pen - 1.0).floor().max(0.0) as usize;
                let x1 = ((a.0.max(b.0) + pen + 1.0).ceil().min(clip.min(width as f32))).max(0.0) as usize;
                let y0 = (a.1.min(b.1) - pen - 1.0).floor().max(0.0) as usize;
                let y1 = ((a.1.max(b.1) + pen + 1.0).ceil().min(height as f32)).max(0.0) as usize;
                for py in y0..y1 {
                    for px in x0..x1 {
                        let d = pen_distance(px as f32 + 0.5, py as f32 + 0.5, a, b);
                        let cover = (pen - d + 0.5).clamp(0.0, 1.0);
                        if cover > 0.0 {
                            let p = &mut pixels[py * width + px];
                            for i in 0..3 {
                                p[i] = (f32::from(p[i]) + (f32::from(rgb[i]) - f32::from(p[i])) * cover).round() as u8;
                            }
                            p[3] = (f32::from(p[3]) + (255.0 - f32::from(p[3])) * cover).round() as u8;
                        }
                    }
                }
            }
        }
        left += advance;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_printable_character_has_a_letter_and_small_letters_are_capitals() {
        for c in (0x20u8..0x7F).map(char::from) {
            assert!(glyph(c).is_some(), "{c:?}");
        }
        for c in ['\u{2022}', '\u{2026}', '\u{2715}', '\u{25CB}', '\u{25A1}', '\u{25B3}'] {
            assert!(glyph(c).is_some(), "{c:?}");
        }
        assert!(glyph('\u{4E2D}').is_none());
        let face = Face { cap: 12.0, wide: 1.0 };
        assert_eq!(face.width("wardrobe"), face.width("WARDROBE"));
        assert_eq!(face.width(""), 0.0);
        // Narrow letters take less room: the lettering is not a grid.
        assert!(face.width("III") < face.width("MMM") / 2.0);
    }

    #[test]
    fn text_is_cut_to_its_room_with_an_ellipsis() {
        let face = Face { cap: 12.0, wide: 1.0 };
        let whole = "Refill Equipped Weapon";
        assert_eq!(face.fit(whole, 1000.0), whole);
        let cut = face.fit(whole, 100.0);
        assert!(cut.ends_with('\u{2026}') && cut.starts_with("Refill"), "{cut}");
        assert!(face.width(&cut) <= 100.0);
        assert_eq!(face.fit(whole, 0.0), "\u{2026}");
    }

    #[test]
    fn letters_are_drawn_inside_their_room_and_stop_at_the_clip() {
        let (w, h) = (200usize, 30usize);
        let face = Face { cap: 14.0, wide: 1.0 };
        let mut pixels = vec![[0u8; 4]; w * h];
        draw(&mut pixels, w, face, "Hg0", 10.0, 8.0, [255, 240, 214], 200.0);
        let inked: Vec<usize> = (0..w * h).filter(|&i| pixels[i][3] != 0).collect();
        assert!(!inked.is_empty());
        let (left, right) = (inked.iter().map(|i| i % w).min().unwrap(), inked.iter().map(|i| i % w).max().unwrap());
        assert!(left >= 9 && right as f32 <= 10.0 + face.width("Hg0") + 1.0, "{left}..{right}");
        // A stem is solid at its middle, in the colour asked for.
        let stem = pixels[(8 + 7) * w + 10 + 1];
        assert_eq!(stem, [255, 240, 214, 255]);
        // Clipped: nothing at or right of the clip.
        let mut pixels = vec![[0u8; 4]; w * h];
        draw(&mut pixels, w, face, "HHHHHHHH", 10.0, 8.0, [255, 255, 255], 40.0);
        assert!((0..w * h).all(|i| i % w < 40 || pixels[i][3] == 0));
    }
}
