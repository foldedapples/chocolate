//! Chocolate Menu's picture: a narrow, square-cornered panel at the upper
//! right (or left) of the output. A short flat header with the menu's
//! name and a small chocolate bar, an amber rule, the page's name, one
//! list of compact single-line rows (label on the left; value, on/off dot
//! or chevron on the right; a hairline under each; one cyan bar on the
//! selected row), one line of help or of what an action came to, and a
//! slim footer. Sizes are for an output 1080 high and follow its height.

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
    /// On or off, in this colour.
    Dot([u8; 3]),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub value: String,
    /// The value's colour.
    pub tint: [u8; 3],
    pub mark: Mark,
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
    /// The page's name, under the header.
    pub page: String,
    /// The buttons of the device in hand, at the right of the page's name
    /// where there is room.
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
const WIDTH: f32 = 425.0;
const HEADER: f32 = 62.0;
const RULE: f32 = 4.0;
const PAGE: f32 = 28.0;
const ROW: f32 = 24.0;
const INFO: f32 = 23.0;
const FOOTER: f32 = 30.0;
/// From the output's side, and from its top.
const FROM_SIDE: f32 = 15.0;
const FROM_TOP: f32 = 115.0;
/// The panel is never more of the output's width than this.
const MOST_OF_WIDTH: f32 = 0.42;

const IVORY: [u8; 3] = [255, 240, 214];
const AMBER: [u8; 3] = [226, 158, 62];
const CYAN: [u8; 3] = [0, 200, 235];
const ON_CYAN: [u8; 3] = [14, 9, 7];
const DIM: [u8; 3] = [132, 116, 102];
const HINT: [u8; 3] = [158, 140, 124];
/// Grounds, with how solid each is over the game.
const HEADER_GROUND: [u8; 4] = [10, 7, 6, 242];
const PAGE_GROUND: [u8; 4] = [24, 16, 12, 236];
const ROW_GROUND: [u8; 4] = [16, 10, 8, 226];
const INFO_GROUND: [u8; 4] = [12, 8, 6, 232];
const HAIRLINE: [u8; 4] = [52, 39, 31, 232];
const EDGE: [u8; 4] = [222, 208, 186, 255];

/// How many pixels a size is on an output `height` high and `width` wide.
fn unit(width: u32, height: u32) -> f32 {
    (height as f32 / 1080.0).min(width as f32 * MOST_OF_WIDTH / WIDTH)
}

/// The panel's size on an output, for `rows` rows.
pub fn size(rows: usize, output: (u32, u32)) -> (u32, u32) {
    let u = unit(output.0, output.1);
    let px = |v: f32| (v * u).round() as u32;
    (px(WIDTH), px(HEADER) + px(RULE) + px(PAGE) + rows.max(1) as u32 * px(ROW) + px(INFO) + px(FOOTER))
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
/// The overlay copies the picture opaque ([`super::Painter`]): the
/// alpha [`paint`] gives is not used on this branch.
pub fn show(menu: Menu, right: bool) {
    SIDE_RIGHT.store(right, Ordering::Release);
    put_content(Place::Side, Content::Painted(Arc::new(move |width, height| Some(paint(&menu, width, height)))));
}

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Canvas {
    fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, colour: [u8; 4]) {
        let edge = |v: f32, most: usize| (v.round().max(0.0) as usize).min(most);
        let (x0, x1, y0, y1) = (edge(x0, self.width), edge(x1, self.width), edge(y0, self.height), edge(y1, self.height));
        for y in y0..y1 {
            self.pixels[y * self.width + x0..y * self.width + x1].fill(colour);
        }
    }

    /// Lays `rgb` over a pixel by `cover` (0 to 1), making it as solid.
    fn over(&mut self, x: usize, y: usize, rgb: [u8; 3], cover: f32) {
        if x >= self.width || y >= self.height || cover <= 0.0 {
            return;
        }
        let p = &mut self.pixels[y * self.width + x];
        for i in 0..3 {
            p[i] = (f32::from(p[i]) + (f32::from(rgb[i]) - f32::from(p[i])) * cover).round() as u8;
        }
        p[3] = (f32::from(p[3]) + (255.0 - f32::from(p[3])) * cover).round() as u8;
    }

    fn text(&mut self, face: Face, text: &str, x: f32, top: f32, rgb: [u8; 3]) {
        lettering::draw(&mut self.pixels, self.width, face, text, x, top, rgb, self.width as f32);
    }

    /// A filled circle.
    fn dot(&mut self, cx: f32, cy: f32, radius: f32, rgb: [u8; 3]) {
        for y in (cy - radius - 1.0).floor().max(0.0) as usize..=(cy + radius + 1.0).ceil() as usize {
            for x in (cx - radius - 1.0).floor().max(0.0) as usize..=(cx + radius + 1.0).ceil() as usize {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                self.over(x, y, rgb, (radius - d + 0.5).clamp(0.0, 1.0));
            }
        }
    }

    /// A chevron pointing right, `wide` by `tall`, its strokes `thick`.
    fn chevron(&mut self, left: f32, cy: f32, wide: f32, tall: f32, thick: f32, rgb: [u8; 3]) {
        let half = tall / 2.0;
        for y in (cy - half - 1.0).floor().max(0.0) as usize..=(cy + half + 1.0).ceil() as usize {
            for x in (left - thick).floor().max(0.0) as usize..=(left + wide + thick).ceil() as usize {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                // The stroke's middle at this height.
                let at = left + wide * (1.0 - (py - cy).abs() / half);
                let inside = (py - cy).abs() <= half + 0.5;
                let cover = if inside { (thick / 2.0 - (px - at).abs() + 0.5).clamp(0.0, 1.0) } else { 0.0 };
                self.over(x, y, rgb, cover);
            }
        }
    }
}

/// One square of the header's chocolate bar.
const BAR_SQUARE: (f32, f32) = (24.0, 18.0);

/// A small bar of chocolate, three squares by two: lit from the upper
/// left. Chocolate's own mark.
fn chocolate_bar(c: &mut Canvas, left: f32, top: f32, u: f32) {
    let (square_w, square_h, gap) = (BAR_SQUARE.0 * u, BAR_SQUARE.1 * u, (1.5 * u).max(1.0));
    let edge = (1.6 * u).max(1.0);
    for row in 0..2 {
        for column in 0..3 {
            let x = left + column as f32 * (square_w + gap);
            let y = top + row as f32 * (square_h + gap);
            c.fill(x, y, x + square_w, y + square_h, [92, 54, 31, 255]);
            c.fill(x, y, x + square_w - edge, y + square_h - edge, [196, 130, 78, 255]);
            c.fill(x + edge, y + edge, x + square_w - edge, y + square_h - edge, [150, 92, 52, 255]);
            c.fill(x + 3.0 * edge, y + 2.6 * edge, x + square_w - 3.0 * edge, y + square_h - 2.6 * edge, [166, 104, 60, 255]);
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

/// `menu` drawn for an output `out_width` by `out_height`: its width, its
/// height and its pixels (RGBA, rows top to bottom; the alpha is how
/// solid each is over the game).
pub fn paint(menu: &Menu, out_width: u32, out_height: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let u = unit(out_width, out_height);
    let px = |v: f32| (v * u).round();
    let (w, h) = size(menu.rows.len(), (out_width, out_height));
    let mut c = Canvas { width: w as usize, height: h as usize, pixels: vec![[0; 4]; (w * h) as usize] };
    let width = w as f32;
    let (pad, right) = (px(14.0), width - px(14.0));
    let hair = u.round().max(1.0);

    // The header: the name and the chocolate bar, or the player's picture.
    let header = px(HEADER);
    c.fill(0.0, 0.0, width, header, HEADER_GROUND);
    match &menu.banner {
        Some(image) => banner(&mut c, image, width, header),
        None => {
            let bar_wide = BAR_SQUARE.0 * u * 3.0 + (1.5 * u).max(1.0) * 2.0;
            let bar_left = right - bar_wide;
            chocolate_bar(&mut c, bar_left.round(), ((header - BAR_SQUARE.1 * u * 2.0) / 2.0).round(), u);
            // The name, narrowed to the room left of the bar.
            let room = bar_left - pad - px(12.0);
            let mut face = Face { cap: 29.0 * u, wide: 0.78 };
            let wide = face.width(&menu.title);
            if wide > room {
                face.wide *= room / wide;
            }
            c.text(face, &menu.title, pad, ((header - face.cap) / 2.0).round(), IVORY);
        }
    }
    let mut y = header;
    c.fill(0.0, y, width, y + px(RULE), [AMBER[0], AMBER[1], AMBER[2], 255]);
    y += px(RULE);

    // The page's name, and the device's buttons where they fit beside it.
    let page = px(PAGE);
    c.fill(0.0, y, width, y + page, PAGE_GROUND);
    let name = Face { cap: 12.5 * u, wide: 1.0 };
    let title = name.fit(&menu.page, right - pad);
    c.text(name, &title, pad, y + ((page - name.cap) / 2.0).round(), IVORY);
    let small = Face { cap: 8.5 * u, wide: 0.95 };
    let hints_wide = small.width(&menu.hints);
    if pad + name.width(&title) + px(18.0) + hints_wide <= right {
        c.text(small, &menu.hints, right - hints_wide, y + ((page - small.cap) / 2.0).round(), HINT);
    }
    y += page;

    // The rows.
    let row = px(ROW);
    let face = Face { cap: 11.5 * u, wide: 1.0 };
    let label_left = px(22.0);
    for (i, item) in menu.rows.iter().enumerate() {
        let selected = i == menu.selected;
        if selected {
            c.fill(0.0, y, width, y + row, [CYAN[0], CYAN[1], CYAN[2], 255]);
            c.chevron(px(8.0), y + row / 2.0, 3.5 * u, 8.0 * u, 1.9 * u, ON_CYAN);
        } else {
            c.fill(0.0, y, width, y + row - hair, ROW_GROUND);
            c.fill(0.0, y + row - hair, width, y + row, HAIRLINE);
        }
        let ink = |rgb: [u8; 3]| if selected { ON_CYAN } else if item.dim { DIM } else { rgb };
        let middle = y + row / 2.0;
        let top = y + ((row - face.cap) / 2.0).round();
        // From the right edge leftwards: the mark, then the value.
        let mut edge = right;
        match item.mark {
            Mark::None => {}
            Mark::Chevron => {
                c.chevron(edge - 5.5 * u, middle, 5.5 * u, 11.0 * u, 2.7 * u, ink(AMBER));
                edge -= px(13.0);
            }
            Mark::Dot(rgb) => {
                c.dot(edge - 5.0 * u, middle, 4.6 * u, if item.dim { DIM } else { rgb });
                edge -= px(17.0);
            }
        }
        if !item.value.is_empty() {
            let value = face.fit(&item.value, width * 0.5);
            let wide = face.width(&value);
            lettering::draw(&mut c.pixels, c.width, face, &value, edge - wide, top, ink(item.tint), edge + 1.0);
            edge -= wide + px(12.0);
        }
        let label = face.fit(&item.label, edge - label_left);
        c.text(face, &label, label_left, top, ink(IVORY));
        y += row;
    }
    if menu.rows.is_empty() {
        c.fill(0.0, y, width, y + row, ROW_GROUND);
        y += row;
    }

    // One line: help, or what the last action came to.
    let info = px(INFO);
    c.fill(0.0, y, width, y + info, INFO_GROUND);
    let fine = Face { cap: 9.5 * u, wide: 0.9 };
    let line = fine.fit(&menu.info.0, right - pad);
    c.text(fine, &line, pad, y + ((info - fine.cap) / 2.0).round(), menu.info.1);
    y += info;

    // The footer.
    c.fill(0.0, y, width, h as f32, HEADER_GROUND);
    c.fill(px(6.0), y, width - px(6.0), y + hair, [AMBER[0], AMBER[1], AMBER[2], 255]);
    let foot = Face { cap: 10.5 * u, wide: 1.0 };
    let top = y + ((h as f32 - y - foot.cap) / 2.0).round();
    let count_wide = foot.width(&menu.count);
    c.text(foot, &menu.count, right - count_wide, top, IVORY);
    c.text(foot, &menu.footer, pad, top, IVORY);
    if let Some((word, rgb)) = &menu.status {
        let at = pad + foot.width(&menu.footer) + px(14.0);
        let word = foot.fit(word, right - count_wide - px(10.0) - at);
        c.text(foot, &word, at, top, *rgb);
    }

    // A thin edge all round, square at the corners.
    c.fill(0.0, 0.0, width, hair, EDGE);
    c.fill(0.0, h as f32 - hair, width, h as f32, EDGE);
    c.fill(0.0, 0.0, hair, h as f32, EDGE);
    c.fill(width - hair, 0.0, width, h as f32, EDGE);
    (w, h, c.pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(rows: usize) -> Menu {
        Menu {
            title: "CHOCOLATE MENU".into(),
            banner: None,
            page: "HOME".into(),
            hints: "A SELECT".into(),
            rows: (0..rows)
                .map(|i| Item {
                    label: format!("Row {i}"),
                    value: if i == 0 { "+$100,000".into() } else { String::new() },
                    tint: IVORY,
                    mark: [Mark::None, Mark::Chevron, Mark::Dot([98, 214, 120])][i % 3],
                    dim: false,
                })
                .collect(),
            selected: 0,
            info: ("Help".into(), DIM),
            footer: "OFFLINE \u{2022} STORY MODE".into(),
            status: None,
            count: "01/16".into(),
        }
    }

    #[test]
    fn the_panel_is_narrow_and_stands_at_the_upper_right() {
        // 1080p: 425 wide, 15 from the right, 115 from the top; rows of 24.
        let (w, h) = size(16, (1920, 1080));
        assert_eq!((w, h), (425, 62 + 4 + 28 + 16 * 24 + 23 + 30));
        assert_eq!(place((w, h), (1920, 1080), true), Some((1920 - 425 - 15, 115)));
        assert_eq!(place((w, h), (1920, 1080), false), Some((15, 115)));
        assert_eq!(size(17, (1920, 1080)).1 - h, 24);
        // The same share of the height at 1440p, 4K and ultrawide.
        assert_eq!(size(16, (2560, 1440)).0, 567);
        assert_eq!(size(16, (3840, 2160)), (850, h * 2));
        assert_eq!(size(16, (3440, 1440)), size(16, (2560, 1440)));
        assert_eq!(place(size(16, (3440, 1440)), (3440, 1440), true), Some((3440 - 567 - 20, 153)));
        // A narrow output: never more than 42% of its width.
        assert_eq!(size(16, (800, 1080)).0, 336);
        // Twenty rows still fit under the top at 1080p; a list too long
        // for that is raised, and one too long for the output is not placed.
        assert_eq!(place(size(20, (1920, 1080)), (1920, 1080), true).map(|p| p.1), Some(115));
        assert_eq!(place((425, 1000), (1920, 1080), true), Some((1480, 80)));
        assert_eq!(place((425, 1081), (1920, 1080), true), None);
    }

    #[test]
    fn rows_are_flat_with_one_cyan_bar_and_the_game_shows_through() {
        let m = menu(16);
        let (w, h, pixels) = paint(&m, 1920, 1080);
        assert_eq!(pixels.len(), (w * h) as usize);
        let at = |x: u32, y: u32| pixels[(y * w + x) as usize];
        let first = 62 + 4 + 28;
        // The selected row: cyan from edge to edge (inside the outline).
        for x in [1, 200, w - 2] {
            assert_eq!(at(x, first + 2), [0, 200, 235, 255], "{x}");
        }
        // The next row: the see-through ground, and a hairline under it.
        assert_eq!(at(200, first + 24 + 3), ROW_GROUND);
        assert_eq!(at(200, first + 2 * 24 - 1), HAIRLINE);
        assert!(ROW_GROUND[3] < 255, "the game shows through the rows");
        // Every row is the same height: a hairline every 24 pixels.
        for row in 1..16 {
            assert_eq!(at(120, first + (row + 1) * 24 - 1), HAIRLINE, "{row}");
        }
        // The amber rule under the header, and the square outline.
        assert_eq!(at(200, 63), [226, 158, 62, 255]);
        assert_eq!((at(0, 0), at(w - 1, h - 1)), (EDGE, EDGE));
        // The same picture for the same menu; another for another row.
        assert_eq!(paint(&m, 1920, 1080).2, pixels);
        let moved = Menu { selected: 1, ..m };
        assert_ne!(paint(&moved, 1920, 1080).2, pixels);
    }

    #[test]
    fn nothing_is_drawn_past_the_panel_at_any_size_and_long_text_is_cut() {
        let mut m = menu(18);
        m.rows[0].label = "A label far too long for the panel's width, by a wide margin indeed".into();
        m.rows[0].value = "and a value that is also much too long to fit".into();
        m.info.0 = "Help that runs on and on past the edge of the panel and would spill out of it otherwise.".into();
        m.page = "A page name that is too long to fit beside anything at all in here".into();
        for output in [(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160)] {
            let (w, h, pixels) = paint(&m, output.0, output.1);
            assert_eq!((w, h), size(18, output));
            // The outline's right column is the outline, untouched by text.
            for y in 0..h {
                assert_eq!(pixels[(y * w + w - 1) as usize], EDGE, "{output:?} row {y}");
            }
            assert!(place((w, h), output, true).is_some(), "{output:?}");
        }
    }
}
