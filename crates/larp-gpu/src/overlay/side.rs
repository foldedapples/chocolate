//! Chocolate Menu's picture: a narrow panel with rounded corners at the
//! upper right (or left) of the output, dark and see-through over the game.
//! A header with a small chocolate bar on a tile, the menu's name and its
//! subtitle; the path of pages to the one shown; one list of compact rows
//! (an icon tile on rows that open a page, the label, and at the right a
//! value, a switch or a chevron; the selected row on a rounded amber-brown
//! band); one line of help or of what an action came to; the device's
//! buttons as key caps; and a slim footer. Sizes are for an output 1080
//! high and follow its height. Everything is painted here, on the
//! processor, once per change: no images, no other library.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::lettering::{self, Face};
use super::{Content, Image, Place, SIDE_RIGHT, put_content};

/// What a row shows at its right edge, besides its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    None,
    /// The row opens a page.
    Chevron,
    /// A switch: on or off, and whether it can be used now.
    Switch {
        on: bool,
        usable: bool,
    },
}

/// The small picture on a row that opens a page, by what the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    None,
    Player,
    Health,
    Body,
    Money,
    Wardrobe,
    Vehicle,
    Weapon,
    Teleport,
    World,
    Fun,
    Packs,
    Favorites,
    Settings,
    /// The window before the game's: the console, a pad.
    Console,
    /// The frame-rate cap, a gauge.
    Gauge,
    /// The upscaler: a small picture made large.
    Upscale,
    /// Frame generation: frames one behind another.
    Frames,
    /// Launch.
    Play,
    /// Back to the defaults.
    Restore,
    /// The window itself.
    Window,
    /// Quit.
    Power,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub value: String,
    /// The value's colour.
    pub tint: [u8; 3],
    pub mark: Mark,
    pub icon: Icon,
    /// The row cannot be used now.
    pub dim: bool,
}

/// The menu as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// The name in the header.
    pub title: String,
    /// The player's own picture for the header, in place of the name and
    /// the chocolate bar.
    pub banner: Option<Arc<Image>>,
    /// The pages before the one shown, from the first (the path's start).
    pub path: Vec<String>,
    /// The page's name.
    pub page: String,
    /// The buttons of the device in hand: `key label` pairs, two spaces
    /// apart ("Enter Select  Esc Back").
    pub hints: String,
    /// The rows shown: the part of the list in view.
    pub rows: Vec<Item>,
    /// Which of `rows` the cursor is on.
    pub selected: usize,
    /// One line of help, or what an action came to, and its colour.
    pub info: (String, [u8; 3]),
    /// The footer: its words, the word for the last action with its
    /// colour, and the count at the right.
    pub footer: String,
    pub status: Option<(String, [u8; 3])>,
    pub count: String,
}

/// Sizes on an output 1080 high.
const WIDTH: f32 = 440.0;
const HEADER: f32 = 74.0;
const PATH: f32 = 30.0;
const ROW: f32 = 30.0;
const INFO: f32 = 26.0;
const KEYS: f32 = 30.0;
const FOOTER: f32 = 30.0;
/// The panel's rounded corners, and the inset of the rows' band.
const CORNER: f32 = 14.0;
const INSET: f32 = 8.0;
/// From the output's side, and from its top.
const FROM_SIDE: f32 = 15.0;
const FROM_TOP: f32 = 115.0;
/// The panel is never more of the output's width than this.
const MOST_OF_WIDTH: f32 = 0.42;

/// Ink.
pub(super) const CREAM: [u8; 3] = [242, 232, 220];
pub(super) const GOLD_CREAM: [u8; 3] = [240, 200, 150];
pub(super) const AMBER: [u8; 3] = [214, 150, 72];
pub(super) const MUTED: [u8; 3] = [150, 136, 124];
pub(super) const DIM: [u8; 3] = [108, 96, 88];
pub(super) const ON_AMBER: [u8; 3] = [30, 20, 14];
/// Grounds, with how solid each is over the game.
const GROUND: [u8; 4] = [24, 19, 17, 228];
pub(super) const BAND: [u8; 4] = [74, 48, 30, 255];
pub(super) const TILE: [u8; 4] = [46, 37, 33, 255];
pub(super) const KEYCAP: [u8; 4] = [50, 41, 36, 255];
pub(super) const LINE: [u8; 4] = [64, 52, 45, 255];
pub(super) const BORDER: [u8; 3] = [86, 70, 60];
pub(super) const TRACK_OFF: [u8; 3] = [70, 60, 54];
/// A switch that cannot be used now is the dimmest.
pub(super) const TRACK_UNUSABLE: [u8; 3] = [44, 37, 34];

/// How many pixels a size is on an output `height` high and `width` wide.
fn unit(width: u32, height: u32) -> f32 {
    (height as f32 / 1080.0).min(width as f32 * MOST_OF_WIDTH / WIDTH)
}

/// The panel's size on an output, for `rows` rows.
pub fn size(rows: usize, output: (u32, u32)) -> (u32, u32) {
    let u = unit(output.0, output.1);
    let px = |v: f32| (v * u).round() as u32;
    (
        px(WIDTH),
        px(HEADER) + px(PATH) + rows.max(1) as u32 * px(ROW) + px(INFO) + px(KEYS) + px(FOOTER),
    )
}

/// Where a panel of `size` stands on an output: 15 from its side (the
/// right one if `right`) and 115 from its top on one 1080 high, higher
/// where it would not fit below that; nowhere on an output too small.
pub fn place(size: (u32, u32), output: (u32, u32), right: bool) -> Option<(u32, u32)> {
    let u = unit(output.0, output.1);
    let side = (FROM_SIDE * u).round() as u32;
    if size.0 + side > output.0 || size.1 > output.1 {
        return None;
    }
    let y = ((FROM_TOP * u).round() as u32).min(output.1 - size.1);
    Some(if right { (output.0 - size.0 - side, y) } else { (side, y) })
}

/// Shows `menu` at the output's side from the next present on, in place
/// of what was shown there.
pub fn show(menu: Menu, right: bool) {
    SIDE_RIGHT.store(right, Ordering::Release);
    put_content(Place::Side, Content::Painted(Arc::new(move |width, height| Some(paint(&menu, width, height)))));
}

/// A picture painted on the processor, RGBA, rows top to bottom: the side
/// panel's, and the window before the game's (`super::prelaunch`).
pub(super) struct Canvas {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) pixels: Vec<[u8; 4]>,
}

impl Canvas {
    /// A picture `width` by `height`, every pixel `ground`.
    pub(super) fn new(width: usize, height: usize, ground: [u8; 4]) -> Canvas {
        Canvas {
            width,
            height,
            pixels: vec![ground; width * height],
        }
    }

    pub(super) fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, colour: [u8; 4]) {
        let edge = |v: f32, most: usize| (v.round().max(0.0) as usize).min(most);
        let (x0, x1, y0, y1) = (edge(x0, self.width), edge(x1, self.width), edge(y0, self.height), edge(y1, self.height));
        for y in y0..y1 {
            self.pixels[y * self.width + x0..y * self.width + x1].fill(colour);
        }
    }

    /// Lays `rgb` over a pixel by `cover` (0 to 1): what was there shows
    /// through by as much as it was solid and the new colour does not cover.
    pub(super) fn over(&mut self, x: usize, y: usize, rgb: [u8; 3], cover: f32) {
        if x >= self.width || y >= self.height || cover <= 0.0 {
            return;
        }
        let p = &mut self.pixels[y * self.width + x];
        let under = f32::from(p[3]) / 255.0 * (1.0 - cover);
        let solid = cover + under;
        for i in 0..3 {
            p[i] = ((f32::from(rgb[i]) * cover + f32::from(p[i]) * under) / solid).round() as u8;
        }
        p[3] = (solid * 255.0).round() as u8;
    }

    /// How much of the pixel at `(x, y)` a rectangle with corners rounded by
    /// `radius` covers (0 to 1), smoothed over one pixel.
    pub(super) fn round_cover(
        x: f32,
        y: f32,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
        radius: f32,
    ) -> f32 {
        let (cx, cy) = (
            x.clamp(x0 + radius, x1 - radius),
            y.clamp(y0 + radius, y1 - radius),
        );
        let d = (x - cx).hypot(y - cy);
        if d > 0.0 {
            (radius - d + 0.5).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// A rectangle with corners rounded by `radius`, laid over what is there.
    pub(super) fn round_rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius: f32,
        colour: [u8; 4],
    ) {
        let radius = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let (rgb, solid) = (
            [colour[0], colour[1], colour[2]],
            f32::from(colour[3]) / 255.0,
        );
        let (first, last) = (
            x0.floor().max(0.0) as usize,
            (x1.ceil() as usize).min(self.width),
        );
        for y in y0.floor().max(0.0) as usize..(y1.ceil() as usize).min(self.height) {
            let py = y as f32 + 0.5;
            // Between the corners a row is covered alike from side to side:
            // only its ends, a corner's width in the rows of the corners,
            // are measured pixel by pixel.
            let ends = if py < y0 + radius || py > y1 - radius {
                radius
            } else {
                0.0
            } + 1.0;
            let (from, to) = (
                ((x0 + ends).ceil().max(0.0) as usize).clamp(first, last),
                ((x1 - ends).floor().max(0.0) as usize).clamp(first, last),
            );
            let row = ((py - y0).min(y1 - py) + 0.5).clamp(0.0, 1.0) * solid;
            for x in (first..from.min(to)).chain(to.max(from)..last) {
                let px = x as f32 + 0.5;
                let edge = ((px - x0).min(x1 - px).min(py - y0).min(y1 - py) + 0.5).clamp(0.0, 1.0);
                let cover = Self::round_cover(px, py, (x0, y0, x1, y1), radius).min(edge) * solid;
                self.over(x, y, rgb, cover);
            }
            if from >= to || row <= 0.0 {
                continue;
            }
            let alpha = (row * 255.0).round() as u8;
            for x in from..to {
                let at = y * self.width + x;
                if alpha == 255 || self.pixels[at][3] == 0 {
                    self.pixels[at] = [rgb[0], rgb[1], rgb[2], alpha];
                } else {
                    self.over(x, y, rgb, row);
                }
            }
        }
    }

    pub(super) fn text(&mut self, face: Face, text: &str, x: f32, top: f32, rgb: [u8; 3]) {
        lettering::draw(&mut self.pixels, self.width, face, text, x, top, rgb, self.width as f32);
    }

    /// A line from `a` to `b`, `thick` wide, with round ends.
    pub(super) fn line(&mut self, a: (f32, f32), b: (f32, f32), thick: f32, rgb: [u8; 3]) {
        let (lo_x, hi_x) = (a.0.min(b.0) - thick, a.0.max(b.0) + thick);
        let (lo_y, hi_y) = (a.1.min(b.1) - thick, a.1.max(b.1) + thick);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        for y in lo_y.floor().max(0.0) as usize..=hi_y.ceil() as usize {
            for x in lo_x.floor().max(0.0) as usize..=hi_x.ceil() as usize {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0);
                let d = (px - a.0 - t * dx).hypot(py - a.1 - t * dy);
                self.over(x, y, rgb, (thick / 2.0 - d + 0.5).clamp(0.0, 1.0));
            }
        }
    }

    /// A circle's outline, `thick` wide; filled with `thick` at least the radius.
    pub(super) fn ring(&mut self, cx: f32, cy: f32, radius: f32, thick: f32, rgb: [u8; 3]) {
        for y in
            (cy - radius - thick).floor().max(0.0) as usize..=(cy + radius + thick).ceil() as usize
        {
            for x in (cx - radius - thick).floor().max(0.0) as usize
                ..=(cx + radius + thick).ceil() as usize
            {
                let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - radius).abs();
                self.over(x, y, rgb, (thick / 2.0 - d + 0.5).clamp(0.0, 1.0));
            }
        }
    }

    /// A chevron pointing right, `wide` by `tall`, its strokes `thick`.
    pub(super) fn chevron(
        &mut self,
        left: f32,
        cy: f32,
        wide: f32,
        tall: f32,
        thick: f32,
        rgb: [u8; 3],
    ) {
        self.line((left, cy - tall / 2.0), (left + wide, cy), thick, rgb);
        self.line((left + wide, cy), (left, cy + tall / 2.0), thick, rgb);
    }
}

/// `icon` in the square of side `s` at `(x, y)`, drawn with lines `t` wide.
pub(super) fn icon(c: &mut Canvas, icon: Icon, x: f32, y: f32, s: f32, t: f32, rgb: [u8; 3]) {
    let p = |u: f32, v: f32| (x + u * s, y + v * s);
    let lines = |c: &mut Canvas, points: &[(f32, f32)]| {
        for w in points.windows(2) {
            c.line(p(w[0].0, w[0].1), p(w[1].0, w[1].1), t, rgb);
        }
    };
    match icon {
        Icon::None => {}
        Icon::Player => {
            c.ring(p(0.5, 0.3).0, p(0.5, 0.3).1, 0.15 * s, t, rgb);
            lines(
                c,
                &[
                    (0.22, 0.9),
                    (0.26, 0.68),
                    (0.5, 0.58),
                    (0.74, 0.68),
                    (0.78, 0.9),
                ],
            );
        }
        Icon::Body => {
            c.ring(p(0.5, 0.16).0, p(0.5, 0.16).1, 0.11 * s, t, rgb);
            lines(c, &[(0.14, 0.38), (0.5, 0.44), (0.86, 0.38)]);
            lines(c, &[(0.5, 0.36), (0.5, 0.64)]);
            lines(c, &[(0.28, 0.94), (0.5, 0.64), (0.72, 0.94)]);
        }
        Icon::Health => {
            lines(
                c,
                &[
                    (0.5, 0.86),
                    (0.14, 0.48),
                    (0.14, 0.3),
                    (0.3, 0.16),
                    (0.5, 0.3),
                    (0.7, 0.16),
                    (0.86, 0.3),
                    (0.86, 0.48),
                    (0.5, 0.86),
                ],
            );
            lines(
                c,
                &[
                    (0.22, 0.52),
                    (0.38, 0.52),
                    (0.46, 0.38),
                    (0.56, 0.66),
                    (0.62, 0.52),
                    (0.78, 0.52),
                ],
            );
        }
        Icon::Money => {
            lines(
                c,
                &[
                    (0.12, 0.28),
                    (0.88, 0.28),
                    (0.88, 0.84),
                    (0.12, 0.84),
                    (0.12, 0.28),
                ],
            );
            lines(c, &[(0.88, 0.46), (0.62, 0.46), (0.62, 0.66), (0.88, 0.66)]);
            lines(c, &[(0.2, 0.28), (0.62, 0.12), (0.72, 0.28)]);
        }
        Icon::Wardrobe => {
            lines(
                c,
                &[
                    (0.36, 0.14),
                    (0.12, 0.3),
                    (0.2, 0.5),
                    (0.3, 0.44),
                    (0.3, 0.88),
                    (0.7, 0.88),
                    (0.7, 0.44),
                    (0.8, 0.5),
                    (0.88, 0.3),
                    (0.64, 0.14),
                ],
            );
            lines(c, &[(0.36, 0.14), (0.5, 0.26), (0.64, 0.14)]);
        }
        Icon::Vehicle => {
            lines(
                c,
                &[
                    (0.08, 0.66),
                    (0.08, 0.5),
                    (0.24, 0.46),
                    (0.34, 0.26),
                    (0.66, 0.26),
                    (0.76, 0.46),
                    (0.92, 0.5),
                    (0.92, 0.66),
                    (0.08, 0.66),
                ],
            );
            c.ring(p(0.28, 0.72).0, p(0.28, 0.72).1, 0.09 * s, t, rgb);
            c.ring(p(0.72, 0.72).0, p(0.72, 0.72).1, 0.09 * s, t, rgb);
        }
        Icon::Weapon => {
            c.ring(p(0.5, 0.5).0, p(0.5, 0.5).1, 0.3 * s, t, rgb);
            for (a, b) in [
                ((0.5, 0.06), (0.5, 0.3)),
                ((0.5, 0.7), (0.5, 0.94)),
                ((0.06, 0.5), (0.3, 0.5)),
                ((0.7, 0.5), (0.94, 0.5)),
            ] {
                lines(c, &[a, b]);
            }
        }
        Icon::Teleport => {
            c.ring(p(0.5, 0.36).0, p(0.5, 0.36).1, 0.12 * s, t, rgb);
            lines(c, &[(0.24, 0.48), (0.5, 0.92), (0.76, 0.48)]);
            lines(
                c,
                &[
                    (0.24, 0.48),
                    (0.26, 0.24),
                    (0.5, 0.1),
                    (0.74, 0.24),
                    (0.76, 0.48),
                ],
            );
        }
        Icon::World => {
            c.ring(p(0.36, 0.36).0, p(0.36, 0.36).1, 0.14 * s, t, rgb);
            for (a, b) in [
                ((0.36, 0.06), (0.36, 0.14)),
                ((0.06, 0.36), (0.14, 0.36)),
                ((0.15, 0.15), (0.2, 0.2)),
                ((0.57, 0.15), (0.52, 0.2)),
            ] {
                lines(c, &[a, b]);
            }
            lines(
                c,
                &[
                    (0.3, 0.84),
                    (0.88, 0.84),
                    (0.94, 0.72),
                    (0.86, 0.58),
                    (0.7, 0.56),
                    (0.6, 0.46),
                    (0.44, 0.5),
                    (0.38, 0.64),
                    (0.26, 0.68),
                    (0.3, 0.84),
                ],
            );
        }
        Icon::Fun => {
            lines(
                c,
                &[
                    (0.58, 0.06),
                    (0.24, 0.54),
                    (0.5, 0.54),
                    (0.42, 0.94),
                    (0.76, 0.42),
                    (0.5, 0.42),
                    (0.58, 0.06),
                ],
            );
        }
        Icon::Packs => {
            lines(
                c,
                &[
                    (0.5, 0.08),
                    (0.88, 0.28),
                    (0.88, 0.72),
                    (0.5, 0.92),
                    (0.12, 0.72),
                    (0.12, 0.28),
                    (0.5, 0.08),
                ],
            );
            lines(c, &[(0.12, 0.28), (0.5, 0.48), (0.88, 0.28)]);
            lines(c, &[(0.5, 0.48), (0.5, 0.92)]);
        }
        Icon::Favorites => {
            let mut star = Vec::with_capacity(11);
            for i in 0..=10 {
                let a = std::f32::consts::PI * (i as f32 / 5.0) - std::f32::consts::FRAC_PI_2;
                let r = if i % 2 == 0 { 0.44 } else { 0.18 };
                star.push((0.5 + r * a.cos(), 0.54 + r * a.sin()));
            }
            lines(c, &star);
        }
        Icon::Settings => {
            c.ring(p(0.5, 0.5).0, p(0.5, 0.5).1, 0.16 * s, t, rgb);
            for i in 0..8 {
                let a = std::f32::consts::PI * i as f32 / 4.0;
                lines(
                    c,
                    &[
                        (0.5 + 0.27 * a.cos(), 0.5 + 0.27 * a.sin()),
                        (0.5 + 0.42 * a.cos(), 0.5 + 0.42 * a.sin()),
                    ],
                );
            }
        }
        Icon::Console => {
            lines(
                c,
                &[
                    (0.08, 0.66),
                    (0.16, 0.34),
                    (0.36, 0.28),
                    (0.64, 0.28),
                    (0.84, 0.34),
                    (0.92, 0.66),
                    (0.8, 0.8),
                    (0.64, 0.64),
                    (0.36, 0.64),
                    (0.2, 0.8),
                    (0.08, 0.66),
                ],
            );
            lines(c, &[(0.22, 0.46), (0.4, 0.46)]);
            lines(c, &[(0.31, 0.37), (0.31, 0.55)]);
            c.ring(p(0.64, 0.42).0, p(0.64, 0.42).1, 0.035 * s, t, rgb);
            c.ring(p(0.74, 0.52).0, p(0.74, 0.52).1, 0.035 * s, t, rgb);
        }
        Icon::Gauge => {
            let arc: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
                    (0.5 + 0.4 * a.cos(), 0.66 + 0.4 * a.sin())
                })
                .collect();
            lines(c, &arc);
            lines(c, &[(0.5, 0.66), (0.72, 0.38)]);
            c.ring(p(0.5, 0.66).0, p(0.5, 0.66).1, 0.06 * s, t, rgb);
        }
        Icon::Upscale => {
            lines(
                c,
                &[
                    (0.1, 0.12),
                    (0.9, 0.12),
                    (0.9, 0.88),
                    (0.1, 0.88),
                    (0.1, 0.12),
                ],
            );
            lines(c, &[(0.1, 0.56), (0.44, 0.56), (0.44, 0.88)]);
            lines(c, &[(0.52, 0.48), (0.76, 0.24)]);
            lines(c, &[(0.56, 0.24), (0.76, 0.24), (0.76, 0.44)]);
        }
        Icon::Frames => {
            lines(
                c,
                &[
                    (0.08, 0.36),
                    (0.62, 0.36),
                    (0.62, 0.86),
                    (0.08, 0.86),
                    (0.08, 0.36),
                ],
            );
            lines(
                c,
                &[
                    (0.24, 0.36),
                    (0.24, 0.24),
                    (0.76, 0.24),
                    (0.76, 0.72),
                    (0.62, 0.72),
                ],
            );
            lines(
                c,
                &[
                    (0.4, 0.24),
                    (0.4, 0.12),
                    (0.92, 0.12),
                    (0.92, 0.58),
                    (0.76, 0.58),
                ],
            );
        }
        Icon::Play => {
            lines(c, &[(0.28, 0.14), (0.84, 0.5), (0.28, 0.86), (0.28, 0.14)]);
        }
        Icon::Restore => {
            let arc: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let a =
                        -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * 1.6 * i as f32 / 14.0;
                    (0.5 + 0.36 * a.cos(), 0.54 + 0.36 * a.sin())
                })
                .collect();
            lines(c, &arc);
            lines(c, &[(0.3, 0.1), (0.5, 0.18), (0.34, 0.34)]);
        }
        Icon::Window => {
            lines(
                c,
                &[
                    (0.08, 0.16),
                    (0.92, 0.16),
                    (0.92, 0.84),
                    (0.08, 0.84),
                    (0.08, 0.16),
                ],
            );
            lines(c, &[(0.08, 0.34), (0.92, 0.34)]);
            lines(c, &[(0.22, 0.52), (0.6, 0.52)]);
            lines(c, &[(0.22, 0.66), (0.48, 0.66)]);
        }
        Icon::Power => {
            let arc: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2
                        + 0.6
                        + (2.0 * std::f32::consts::PI - 1.2) * i as f32 / 14.0;
                    (0.5 + 0.38 * a.cos(), 0.56 + 0.38 * a.sin())
                })
                .collect();
            lines(c, &arc);
            lines(c, &[(0.5, 0.08), (0.5, 0.5)]);
        }
    }
}

/// A small bar of chocolate, three squares by two, in a square of side `s`.
pub(super) fn chocolate_bar(c: &mut Canvas, left: f32, top: f32, s: f32) {
    let (gap, edge) = ((s * 0.05).max(1.0), (s * 0.04).max(1.0));
    let (square_w, square_h) = ((s - 4.0 * gap) / 2.0, (s - 4.0 * gap) / 3.0);
    for column in 0..2 {
        for row in 0..3 {
            let x = left + gap + column as f32 * (square_w + 2.0 * gap);
            let y = top + gap + row as f32 * (square_h + gap);
            c.round_rect(
                x,
                y,
                x + square_w,
                y + square_h,
                edge * 1.5,
                [92, 54, 31, 255],
            );
            c.round_rect(
                x,
                y,
                x + square_w - edge,
                y + square_h - edge,
                edge * 1.5,
                [196, 130, 78, 255],
            );
            c.round_rect(
                x + edge,
                y + edge,
                x + square_w - edge,
                y + square_h - edge,
                edge,
                [150, 92, 52, 255],
            );
        }
    }
}

/// The player's own picture across the header, at the header's size.
fn banner(c: &mut Canvas, image: &Image, width: f32, height: f32) {
    if image.width == 0 || image.height == 0 || image.rgba.len() != (image.width * image.height) as usize {
        return;
    }
    for y in 0..height as usize {
        for x in 0..width as usize {
            let sx = ((x as f32 + 0.5) / width * image.width as f32) as u32;
            let sy = ((y as f32 + 0.5) / height * image.height as f32) as u32;
            let [r, g, b, a] = image.rgba[(sy.min(image.height - 1) * image.width + sx.min(image.width - 1)) as usize];
            c.over(x, y, [r, g, b], f32::from(a) / 255.0);
        }
    }
}

/// `hints` as key caps: `key label` pairs, two spaces apart.
pub(super) fn key_pairs(hints: &str) -> Vec<(&str, &str)> {
    hints
        .split("  ")
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(|h| h.split_once(' ').unwrap_or((h, "")))
        .collect()
}

/// `menu` drawn for an output `out_width` by `out_height`: its width, its
/// height and its pixels (RGBA, rows top to bottom; the alpha is how
/// solid each is over the game; outside the rounded corners, nothing).
pub fn paint(menu: &Menu, out_width: u32, out_height: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let u = unit(out_width, out_height);
    let px = |v: f32| (v * u).round();
    let (w, h) = size(menu.rows.len(), (out_width, out_height));
    let mut c = Canvas { width: w as usize, height: h as usize, pixels: vec![[0; 4]; (w * h) as usize] };
    let (width, height) = (w as f32, h as f32);
    let (pad, right) = (px(16.0), width - px(16.0));
    let hair = u.round().max(1.0);
    let corner = px(CORNER);

    // The ground, rounded, and a warm edge just inside it.
    c.round_rect(0.0, 0.0, width, height, corner, GROUND);

    // The header: a tile with the bar, the name and its subtitle; or the
    // player's picture.
    let header = px(HEADER);
    match &menu.banner {
        Some(image) => banner(&mut c, image, width, header),
        None => {
            let tile = px(42.0);
            let top = ((header - tile) / 2.0).round();
            c.round_rect(pad, top, pad + tile, top + tile, px(9.0), [70, 44, 28, 255]);
            chocolate_bar(&mut c, pad + px(7.0), top + px(5.0), tile - px(14.0));
            let left = pad + tile + px(14.0);
            let mut name = Face {
                cap: 20.0 * u,
                wide: 0.92,
            };
            let room = right - left - px(4.0);
            let wide = name.width(&menu.title);
            if wide > room {
                name.wide *= room / wide;
            }
            c.text(name, &menu.title, left, top + px(4.0), GOLD_CREAM);
            let sub = Face {
                cap: 8.5 * u,
                wide: 1.0,
            };
            c.text(
                sub,
                "STORY MODE / TRAINER",
                left,
                top + tile - sub.cap - px(5.0),
                MUTED,
            );
        }
    }
    let mut y = header;
    c.fill(pad, y, right, y + hair, LINE);

    // The path to the page, the page itself brighter.
    let path_h = px(PATH);
    let small = Face {
        cap: 9.0 * u,
        wide: 1.0,
    };
    let mut at = pad;
    let top = y + ((path_h - small.cap) / 2.0).round();
    for part in &menu.path {
        let part = part.to_uppercase();
        let room = (right - at) * 0.5;
        let part = small.fit(&part, room);
        c.text(small, &part, at, top, DIM);
        at += small.width(&part) + px(6.0);
        c.chevron(at, top + small.cap / 2.0, 3.0 * u, 6.0 * u, 1.4 * u, DIM);
        at += px(10.0);
    }
    let page = small.fit(&menu.page.to_uppercase(), right - at);
    c.text(small, &page, at, top, CREAM);
    y += path_h;

    // The rows.
    let row = px(ROW);
    let face = Face { cap: 11.5 * u, wide: 1.0 };
    let inset = px(INSET);
    let tile = px(21.0);
    for (i, item) in menu.rows.iter().enumerate() {
        let selected = i == menu.selected;
        if selected {
            c.round_rect(
                inset,
                y + hair,
                width - inset,
                y + row - hair,
                px(8.0),
                BAND,
            );
            c.round_rect(
                inset + px(2.0),
                y + px(8.0),
                inset + px(5.0),
                y + row - px(8.0),
                px(1.5),
                [AMBER[0], AMBER[1], AMBER[2], 255],
            );
        }
        let ink = |rgb: [u8; 3]| if item.dim { DIM } else { rgb };
        let middle = y + row / 2.0;
        let top = y + ((row - face.cap) / 2.0).round();
        let mut label_left = pad + px(4.0);
        if item.icon != Icon::None {
            let tile_top = middle - tile / 2.0;
            let ground = if selected {
                [AMBER[0], AMBER[1], AMBER[2], 255]
            } else {
                TILE
            };
            c.round_rect(
                label_left,
                tile_top,
                label_left + tile,
                tile_top + tile,
                px(6.0),
                ground,
            );
            let glyph = if selected { ON_AMBER } else { ink(GOLD_CREAM) };
            icon(
                &mut c,
                item.icon,
                label_left + tile * 0.2,
                tile_top + tile * 0.2,
                tile * 0.6,
                (1.5 * u).max(1.0),
                glyph,
            );
            label_left += tile + px(10.0);
        }
        // From the right edge leftwards: the mark, then the value.
        let mut edge = right;
        match item.mark {
            Mark::None => {}
            Mark::Chevron => {
                c.chevron(
                    edge - 6.0 * u,
                    middle,
                    4.5 * u,
                    9.0 * u,
                    1.8 * u,
                    if selected { AMBER } else { MUTED },
                );
                edge -= px(16.0);
            }
            Mark::Switch { on, usable } => {
                let (track_w, track_h) = (px(28.0), px(15.0));
                let x0 = edge - track_w;
                let live = usable && !item.dim;
                let track = match (live, on) {
                    (false, _) => TRACK_UNUSABLE,
                    (true, true) => AMBER,
                    (true, false) => TRACK_OFF,
                };
                c.round_rect(
                    x0,
                    middle - track_h / 2.0,
                    edge,
                    middle + track_h / 2.0,
                    track_h / 2.0,
                    [track[0], track[1], track[2], 255],
                );
                let knob = track_h / 2.0 - px(2.0);
                let kx = if on {
                    edge - track_h / 2.0
                } else {
                    x0 + track_h / 2.0
                };
                let knob_ink = match (live, on) {
                    (false, _) => DIM,
                    (true, true) => CREAM,
                    (true, false) => [160, 148, 138],
                };
                c.ring(kx, middle, knob / 2.0, knob, knob_ink);
                edge -= track_w + px(12.0);
            }
        }
        if !item.value.is_empty() {
            let value = face.fit(&item.value, width * 0.5);
            let wide = face.width(&value);
            lettering::draw(&mut c.pixels, c.width, face, &value, edge - wide, top, ink(item.tint), edge + 1.0);
            edge -= wide + px(12.0);
        }
        let label = face.fit(&item.label, edge - label_left);
        c.text(
            face,
            &label,
            label_left,
            top,
            if selected { GOLD_CREAM } else { ink(CREAM) },
        );
        y += row;
    }
    if menu.rows.is_empty() {
        y += row;
    }

    // One line: help, or what the last action came to.
    let info = px(INFO);
    c.fill(pad, y, right, y + hair, LINE);
    let fine = Face {
        cap: 9.5 * u,
        wide: 0.92,
    };
    let line = fine.fit(&menu.info.0, right - pad);
    c.text(fine, &line, pad, y + ((info - fine.cap) / 2.0).round(), menu.info.1);
    y += info;

    // The device's buttons, as key caps.
    let keys = px(KEYS);
    let cap = Face {
        cap: 8.5 * u,
        wide: 1.0,
    };
    let mut at = pad;
    for (key, label) in key_pairs(&menu.hints) {
        let key_w = cap.width(key) + px(10.0);
        let label_w = cap.width(label);
        if at + key_w + px(6.0) + label_w > right {
            break;
        }
        let (k0, k1) = (y + px(6.0), y + keys - px(6.0));
        c.round_rect(at, k0, at + key_w, k1, px(4.0), KEYCAP);
        c.text(
            cap,
            key,
            at + px(5.0),
            y + ((keys - cap.cap) / 2.0).round(),
            GOLD_CREAM,
        );
        c.text(
            cap,
            label,
            at + key_w + px(6.0),
            y + ((keys - cap.cap) / 2.0).round(),
            MUTED,
        );
        at += key_w + px(6.0) + label_w + px(16.0);
    }
    y += keys;

    // The footer.
    c.fill(pad, y, right, y + hair, LINE);
    let foot = Face {
        cap: 9.5 * u,
        wide: 1.0,
    };
    let top = y + ((height - y - foot.cap) / 2.0).round();
    let count_wide = foot.width(&menu.count);
    c.text(foot, &menu.count, right - count_wide, top, CREAM);
    c.text(foot, &menu.footer, pad, top, MUTED);
    if let Some((word, rgb)) = &menu.status {
        let at = pad + foot.width(&menu.footer) + px(14.0);
        let word = foot.fit(word, right - count_wide - px(10.0) - at);
        c.text(foot, &word, at, top, *rgb);
    }

    // The edge: a hairline just inside the rounded outline. Only the rows
    // of the corners are gone over whole; of the others, the two ends.
    // (Where the renderer cannot blend and copies the panel instead, the
    // corners left empty here show black, as the ground shows solid.)
    let r = corner;
    let band = (r + hair).ceil() as usize + 1;
    let side = hair as usize + 1;
    for y in 0..h as usize {
        let whole = y < band || y + band >= h as usize;
        let ends = if whole {
            w as usize
        } else {
            side.min(w as usize)
        };
        for x in (0..ends).chain((w as usize).saturating_sub(side).max(ends)..w as usize) {
            let (px_, py_) = (x as f32 + 0.5, y as f32 + 0.5);
            let outer = Canvas::round_cover(px_, py_, (0.0, 0.0, width, height), r);
            let inner = Canvas::round_cover(
                px_,
                py_,
                (hair, hair, width - hair, height - hair),
                (r - hair).max(0.0),
            );
            let ring = (outer - inner).clamp(0.0, 1.0);
            if ring > 0.0 {
                c.over(x, y, BORDER, ring);
            }
            // Outside the rounded outline nothing is drawn: the game shows.
            if outer <= 0.0 {
                c.pixels[y * w as usize + x] = [0; 4];
            }
        }
    }
    (w, h, c.pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(rows: usize) -> Menu {
        Menu {
            title: "CHOCOLATE".into(),
            banner: None,
            path: vec!["Main Menu".into()],
            page: "Wardrobe".into(),
            hints: "\u{2195} Navigate  A Select  B Back".into(),
            rows: (0..rows)
                .map(|i| Item {
                    label: format!("Row {i}"),
                    value: if i == 0 { "+$100,000".into() } else { String::new() },
                    tint: CREAM,
                    mark: [
                        Mark::None,
                        Mark::Chevron,
                        Mark::Switch {
                            on: true,
                            usable: true,
                        },
                    ][i % 3],
                    icon: if i % 3 == 1 {
                        Icon::Vehicle
                    } else {
                        Icon::None
                    },
                    dim: false,
                })
                .collect(),
            selected: 0,
            info: ("Help".into(), MUTED),
            footer: "OFFLINE \u{2022} STORY MODE".into(),
            status: None,
            count: "01/16".into(),
        }
    }

    #[test]
    fn the_panel_is_narrow_and_stands_at_the_upper_right() {
        // 1080p: 440 wide, 15 from the right, 115 from the top; rows of 30.
        let (w, h) = size(16, (1920, 1080));
        assert_eq!((w, h), (440, 74 + 30 + 16 * 30 + 26 + 30 + 30));
        assert_eq!(
            place((w, h), (1920, 1080), true),
            Some((1920 - 440 - 15, 115))
        );
        assert_eq!(place((w, h), (1920, 1080), false), Some((15, 115)));
        assert_eq!(size(17, (1920, 1080)).1 - h, 30);
        // The same share of the height at 1440p, 4K and ultrawide.
        assert_eq!(size(16, (3840, 2160)), (880, h * 2));
        assert_eq!(size(16, (3440, 1440)), size(16, (2560, 1440)));
        // A narrow output: never more than 42% of its width.
        assert_eq!(size(16, (800, 1080)).0, 336);
        // The menu's eighteen rows fit under the top at 1080p; a list too
        // long is raised, and one too long for the output is not placed.
        assert_eq!(
            place(size(18, (1920, 1080)), (1920, 1080), true).map(|p| p.1),
            Some(115)
        );
        assert_eq!(place((440, 1000), (1920, 1080), true), Some((1465, 80)));
        assert_eq!(place((440, 1081), (1920, 1080), true), None);
    }

    #[test]
    fn the_selected_row_is_a_rounded_amber_band_and_the_game_shows_through() {
        let m = menu(16);
        let (w, h, pixels) = paint(&m, 1920, 1080);
        assert_eq!(pixels.len(), (w * h) as usize);
        let at = |x: u32, y: u32| pixels[(y * w + x) as usize];
        let first = 74 + 30;
        // The selected row's band, inside the panel's inset, solid; the
        // ground beside it is the see-through panel.
        let band = at(220, first + 15);
        assert!(
            band[..3]
                .iter()
                .zip(&BAND[..3])
                .all(|(a, b)| a.abs_diff(*b) <= 2)
                && band[3] == 255,
            "{band:?}"
        );
        assert_eq!(at(3, first + 15), GROUND);
        assert!(GROUND[3] < 255, "the game shows through");
        // Outside the rounded corners: nothing at all.
        assert_eq!(at(0, 0), [0; 4]);
        assert_eq!(at(w - 1, h - 1), [0; 4]);
        // The next row is not banded.
        assert_eq!(at(220, first + 30 + 15)[3], GROUND[3]);
        // The same picture for the same menu; another for another row.
        assert_eq!(paint(&m, 1920, 1080).2, pixels);
        let moved = Menu { selected: 1, ..m };
        assert_ne!(paint(&moved, 1920, 1080).2, pixels);
    }

    #[test]
    fn a_switch_shows_on_and_off_and_an_icon_is_drawn_on_its_tile() {
        let mut m = menu(3);
        m.selected = 1;
        let on = paint(&m, 1920, 1080).2;
        m.rows[2].mark = Mark::Switch {
            on: false,
            usable: true,
        };
        let off = paint(&m, 1920, 1080).2;
        assert_ne!(on, off, "a switch off is drawn apart from one on");
        m.rows[2].mark = Mark::Switch {
            on: false,
            usable: false,
        };
        assert_ne!(
            paint(&m, 1920, 1080).2,
            off,
            "and one that cannot be used apart from both"
        );
        m.rows[2].mark = Mark::Switch {
            on: false,
            usable: true,
        };
        m.rows[1].icon = Icon::None;
        assert_ne!(paint(&m, 1920, 1080).2, off, "the icon tile is drawn");
        // Every icon draws something, and none the same as another.
        let mut seen = Vec::new();
        for i in [
            Icon::Player,
            Icon::Health,
            Icon::Body,
            Icon::Money,
            Icon::Wardrobe,
            Icon::Vehicle,
            Icon::Weapon,
            Icon::Teleport,
            Icon::World,
            Icon::Fun,
            Icon::Packs,
            Icon::Favorites,
            Icon::Settings,
            Icon::Console,
            Icon::Gauge,
            Icon::Upscale,
            Icon::Frames,
            Icon::Play,
            Icon::Restore,
            Icon::Window,
            Icon::Power,
        ] {
            let mut c = Canvas {
                width: 40,
                height: 40,
                pixels: vec![[0; 4]; 1600],
            };
            icon(&mut c, i, 4.0, 4.0, 32.0, 2.0, CREAM);
            assert!(c.pixels.iter().any(|p| p[3] > 0), "{i:?}");
            assert!(!seen.contains(&c.pixels), "{i:?}");
            seen.push(c.pixels);
        }
    }

    #[test]
    fn the_prompts_are_key_caps() {
        assert_eq!(
            key_pairs("Enter Select  Esc Back  PgUp/Dn Page"),
            [("Enter", "Select"), ("Esc", "Back"), ("PgUp/Dn", "Page")]
        );
        assert_eq!(key_pairs("\u{2715} Select"), [("\u{2715}", "Select")]);
        assert!(key_pairs("  ").is_empty());
    }

    #[test]
    fn nothing_is_drawn_past_the_panel_at_any_size_and_long_text_is_cut() {
        let mut m = menu(18);
        m.rows[0].label = "A label far too long for the panel's width, by a wide margin indeed".into();
        m.rows[0].value = "and a value that is also much too long to fit".into();
        m.info.0 = "Help that runs on and on past the edge of the panel and would spill out of it otherwise.".into();
        m.page = "A page name that is too long to fit beside anything at all in here".into();
        m.path = vec![
            "Main Menu".into(),
            "Wardrobe".into(),
            "Body & Physique".into(),
        ];
        for output in [
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
            (3440, 1440),
            (3840, 2160),
        ] {
            let (w, h, pixels) = paint(&m, output.0, output.1);
            assert_eq!((w, h), size(18, output));
            // Past the selected row's band and short of the edge's hairline
            // there is the ground alone: no text reaches there.
            let u = unit(output.0, output.1);
            let (hair, inset) = (u.round().max(1.0) as u32, (INSET * u).round() as u32);
            assert!(inset > hair + 1, "{output:?}");
            for y in (h / 8)..(h - h / 8) {
                for x in (w - inset + 1)..(w - hair - 1) {
                    assert_eq!(
                        pixels[(y * w + x) as usize],
                        GROUND,
                        "{output:?} at {x}, {y}"
                    );
                }
            }
            assert!(place((w, h), output, true).is_some(), "{output:?}");
        }
    }
}
