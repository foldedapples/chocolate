//! The window before the game's picture (`chocolate.exe run`, the
//! `prelaunch` module of `apps/chocolate`): Chocolate's own look, painted on
//! the processor with the side panel's painter ([`super::side`]: its canvas,
//! rounded shapes, icons, switches, key caps and lettering). It is no
//! overlay: the window shows it with GDI and is closed, and everything of
//! it freed, before the title starts.
//!
//! On the left the choices, in sections, each row an icon tile, its label
//! and at the right a switch or a value with arrows; on the right the big
//! Launch button, the other two buttons, and a card that says what the
//! focused row does and what fixes it. Key caps and a status line below.
//! Sizes are for a window 1280 x 800 and follow its size, the picture
//! kept in that shape in the middle.

use super::lettering::Face;
use super::side::{
    AMBER, BAND, BORDER, CREAM, Canvas, DIM, GOLD_CREAM, Icon, KEYCAP, LINE, MUTED, Mark, ON_AMBER,
    TILE, TRACK_OFF, TRACK_UNUSABLE, chocolate_bar, icon, key_pairs,
};

/// The size the layout is drawn for.
pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 800;

/// One choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub value: String,
    /// The value's colour.
    pub tint: [u8; 3],
    pub mark: Mark,
    pub icon: Icon,
    /// It cannot be changed here (something else fixes it).
    pub dim: bool,
    /// Left and Right step its value: arrows on either side of it.
    pub steps: bool,
}

/// Rows under a heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
}

/// A button at the right: the first is the big one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub detail: String,
    pub icon: Icon,
}

/// What can have the focus (or be clicked): a row, counted over every
/// section, or a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Row(usize),
    Button(usize),
}

/// The window as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub title: String,
    pub subtitle: String,
    /// The game's file, at the header's right.
    pub game: String,
    pub version: String,
    pub sections: Vec<Section>,
    pub buttons: Vec<Button>,
    pub focus: Target,
    /// The card at the right: its heading and what the focused row does.
    pub about: (String, String),
    /// Lines under it: what fixes a value, a value the file has that is
    /// none of the option's, what was refused.
    pub notes: Vec<(String, [u8; 3])>,
    /// `key label` pairs, two spaces apart, drawn as key caps.
    pub hints: String,
    /// At the right of the key caps.
    pub status: (String, [u8; 3]),
}

/// Where rows and buttons are on a window of a size, for the mouse:
/// `[left, top, right, bottom]` in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub rows: Vec<[f32; 4]>,
    pub buttons: Vec<[f32; 4]>,
}

impl Layout {
    /// The row or button at `(x, y)`.
    pub fn hit(&self, x: f32, y: f32) -> Option<Target> {
        let inside = |r: &[f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        self.rows
            .iter()
            .position(inside)
            .map(Target::Row)
            .or_else(|| self.buttons.iter().position(inside).map(Target::Button))
    }
}

/// The ground behind everything, from the top to the bottom.
const SKY: [u8; 3] = [30, 23, 20];
const FLOOR: [u8; 3] = [14, 11, 10];
/// The cards' ground (the side panel's, solid).
const CARD: [u8; 4] = [24, 19, 17, 255];
/// Help text on a card.
const TEXT: [u8; 3] = [200, 188, 176];

/// The left panel, the right column, the bottom line, in layout units.
const PANEL: [f32; 4] = [40.0, 112.0, 790.0, 716.0];
const COLUMN: [f32; 2] = [820.0, 1240.0];
const BIG: [f32; 2] = [112.0, 240.0];
const SMALL: f32 = 62.0;
const SMALL_GAP: f32 = 12.0;
const ABOUT_BOTTOM: f32 = 716.0;
const BOTTOM: f32 = 736.0;
const HEAD: f32 = 34.0;
const ROW: f32 = 52.0;

/// Layout units to pixels: the 1280 x 800 picture scaled to fit and kept
/// in the middle.
#[derive(Clone, Copy)]
struct Frame {
    u: f32,
    ox: f32,
    oy: f32,
}

impl Frame {
    fn new(width: u32, height: u32) -> Frame {
        let u = (width as f32 / WIDTH as f32).min(height as f32 / HEIGHT as f32);
        Frame {
            u,
            ox: ((width as f32 - WIDTH as f32 * u) / 2.0).round(),
            oy: ((height as f32 - HEIGHT as f32 * u) / 2.0).round(),
        }
    }

    fn x(self, v: f32) -> f32 {
        (self.ox + v * self.u).round()
    }

    fn y(self, v: f32) -> f32 {
        (self.oy + v * self.u).round()
    }

    fn s(self, v: f32) -> f32 {
        v * self.u
    }

    fn rect(self, r: [f32; 4]) -> [f32; 4] {
        [self.x(r[0]), self.y(r[1]), self.x(r[2]), self.y(r[3])]
    }
}

/// Where everything that can be clicked is, in layout units.
fn units(w: &Window) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    let mut rows = Vec::new();
    let mut y = PANEL[1] + 10.0;
    for section in &w.sections {
        y += HEAD;
        for _ in &section.rows {
            rows.push([PANEL[0] + 10.0, y, PANEL[2] - 10.0, y + ROW]);
            y += ROW;
        }
    }
    let mut buttons = Vec::new();
    let mut top = BIG[1] + 16.0;
    for i in 0..w.buttons.len() {
        if i == 0 {
            buttons.push([COLUMN[0], BIG[0], COLUMN[1], BIG[1]]);
        } else {
            buttons.push([COLUMN[0], top, COLUMN[1], top + SMALL]);
            top += SMALL + SMALL_GAP;
        }
    }
    (rows, buttons)
}

/// Where the rows and buttons of `w` are on a window `width` by `height`.
pub fn layout(w: &Window, width: u32, height: u32) -> Layout {
    let f = Frame::new(width, height);
    let (rows, buttons) = units(w);
    Layout {
        rows: rows.into_iter().map(|r| f.rect(r)).collect(),
        buttons: buttons.into_iter().map(|r| f.rect(r)).collect(),
    }
}

/// `text` in lines no wider than `room`, broken at spaces; a word too
/// long for a line is cut.
fn wrap(face: Face, text: &str, room: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || face.width(&longer) <= room {
            line = longer;
        } else {
            lines.push(face.fit(&std::mem::replace(&mut line, word.to_owned()), room));
        }
    }
    if !line.is_empty() {
        lines.push(face.fit(&line, room));
    }
    lines
}

/// A card: the ground, rounded, with a warm hairline round it.
fn card(c: &mut Canvas, r: [f32; 4], radius: f32, hair: f32) {
    c.round_rect(
        r[0],
        r[1],
        r[2],
        r[3],
        radius,
        [BORDER[0], BORDER[1], BORDER[2], 255],
    );
    c.round_rect(
        r[0] + hair,
        r[1] + hair,
        r[2] - hair,
        r[3] - hair,
        (radius - hair).max(0.0),
        CARD,
    );
}

/// A chevron pointing left, as [`Canvas::chevron`] points right.
fn chevron_left(
    c: &mut Canvas,
    right: f32,
    cy: f32,
    wide: f32,
    tall: f32,
    thick: f32,
    rgb: [u8; 3],
) {
    c.line((right, cy - tall / 2.0), (right - wide, cy), thick, rgb);
    c.line((right - wide, cy), (right, cy + tall / 2.0), thick, rgb);
}

/// The switch of a row, its right end at `edge`: as the side panel draws one.
fn switch(c: &mut Canvas, f: Frame, edge: f32, middle: f32, on: bool, live: bool) -> f32 {
    let (track_w, track_h) = (f.s(36.0).round(), f.s(20.0).round());
    let x0 = edge - track_w;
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
    let knob = track_h / 2.0 - f.s(2.5);
    let kx = if on {
        edge - track_h / 2.0
    } else {
        x0 + track_h / 2.0
    };
    let ink = match (live, on) {
        (false, _) => DIM,
        (true, true) => CREAM,
        (true, false) => [160, 148, 138],
    };
    c.ring(kx, middle, knob / 2.0, knob, ink);
    x0
}

/// `w` painted for a window `width` by `height`: RGBA, rows top to bottom,
/// every pixel solid.
pub fn paint(w: &Window, width: u32, height: u32) -> Vec<[u8; 4]> {
    let f = Frame::new(width, height);
    let mut c = Canvas::new(
        width as usize,
        height as usize,
        [FLOOR[0], FLOOR[1], FLOOR[2], 255],
    );
    // The ground: warm at the top, darker below.
    for y in 0..height {
        let t = y as f32 / height.max(1) as f32;
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        c.fill(
            0.0,
            y as f32,
            width as f32,
            y as f32 + 1.0,
            [
                mix(SKY[0], FLOOR[0]),
                mix(SKY[1], FLOOR[1]),
                mix(SKY[2], FLOOR[2]),
                255,
            ],
        );
    }
    let hair = f.u.round().max(1.0);

    // The header: the chocolate bar on its tile, the name, the subtitle;
    // the game and the version at the right.
    let tile = f.s(52.0).round();
    let (tx, ty) = (f.x(40.0), f.y(20.0));
    c.round_rect(tx, ty, tx + tile, ty + tile, f.s(11.0), [70, 44, 28, 255]);
    chocolate_bar(&mut c, tx + f.s(9.0), ty + f.s(6.5), tile - f.s(18.0));
    let name = Face {
        cap: f.s(24.0),
        wide: 0.92,
    };
    c.text(name, &w.title, f.x(108.0), f.y(25.0), GOLD_CREAM);
    let sub = Face {
        cap: f.s(9.5),
        wide: 1.0,
    };
    c.text(sub, &w.subtitle, f.x(108.0), f.y(58.0), MUTED);
    let right = f.x(COLUMN[1]);
    let game = Face {
        cap: f.s(11.0),
        wide: 1.0,
    };
    let shown = game.fit(&w.game, f.s(560.0));
    c.text(game, &shown, right - game.width(&shown), f.y(30.0), CREAM);
    c.text(
        sub,
        &w.version,
        right - sub.width(&w.version),
        f.y(52.0),
        MUTED,
    );
    c.fill(f.x(40.0), f.y(92.0), right, f.y(92.0) + hair, LINE);

    // The choices.
    card(&mut c, f.rect(PANEL), f.s(14.0), hair);
    let (rows, buttons) = units(w);
    let heading = Face {
        cap: f.s(9.0),
        wide: 1.0,
    };
    let label = Face {
        cap: f.s(12.5),
        wide: 1.0,
    };
    let value = Face {
        cap: f.s(12.0),
        wide: 1.0,
    };
    let mut at = 0;
    for section in &w.sections {
        let first = rows.get(at).map_or(PANEL[1] + 10.0 + HEAD, |r| r[1]);
        c.text(
            heading,
            &section.title.to_uppercase(),
            f.x(PANEL[0] + 24.0),
            f.y(first - HEAD + 14.0),
            AMBER,
        );
        for row in &section.rows {
            let r = f.rect(rows[at]);
            let focused = w.focus == Target::Row(at);
            let middle = ((r[1] + r[3]) / 2.0).round();
            if focused {
                c.round_rect(r[0], r[1] + hair, r[2], r[3] - hair, f.s(9.0), BAND);
                c.round_rect(
                    r[0] + f.s(3.0),
                    r[1] + f.s(13.0),
                    r[0] + f.s(6.0),
                    r[3] - f.s(13.0),
                    f.s(1.5),
                    [AMBER[0], AMBER[1], AMBER[2], 255],
                );
            }
            let ink = |rgb: [u8; 3]| if row.dim { DIM } else { rgb };
            let tile = f.s(28.0).round();
            let tile_left = r[0] + f.s(14.0);
            let tile_top = middle - tile / 2.0;
            let ground = if focused && !row.dim {
                [AMBER[0], AMBER[1], AMBER[2], 255]
            } else {
                TILE
            };
            c.round_rect(
                tile_left,
                tile_top,
                tile_left + tile,
                tile_top + tile,
                f.s(7.0),
                ground,
            );
            let glyph = if focused && !row.dim {
                ON_AMBER
            } else {
                ink(GOLD_CREAM)
            };
            icon(
                &mut c,
                row.icon,
                tile_left + tile * 0.2,
                tile_top + tile * 0.2,
                tile * 0.6,
                f.s(1.6).max(1.0),
                glyph,
            );
            let text_left = tile_left + tile + f.s(14.0);
            let top = middle - (label.cap / 2.0).round();
            // From the right edge leftwards: the mark, then the value.
            let mut edge = r[2] - f.s(16.0);
            match row.mark {
                Mark::None => {}
                Mark::Chevron => {
                    c.chevron(
                        edge - f.s(6.0),
                        middle,
                        f.s(5.0),
                        f.s(10.0),
                        f.s(2.0),
                        if focused { AMBER } else { MUTED },
                    );
                    edge -= f.s(18.0);
                }
                Mark::Switch { on, usable } => {
                    edge = switch(&mut c, f, edge, middle, on, usable && !row.dim) - f.s(14.0);
                }
            }
            if !row.value.is_empty() {
                let arrows = row.steps && !row.dim;
                let arrow_ink = if focused { AMBER } else { DIM };
                if arrows {
                    c.chevron(
                        edge - f.s(6.0),
                        middle,
                        f.s(4.5),
                        f.s(9.0),
                        f.s(1.8),
                        arrow_ink,
                    );
                    edge -= f.s(20.0);
                }
                let shown = value.fit(&row.value, f.s(300.0));
                let wide = value.width(&shown);
                c.text(
                    value,
                    &shown,
                    edge - wide,
                    middle - (value.cap / 2.0).round(),
                    ink(row.tint),
                );
                edge -= wide + f.s(14.0);
                if arrows {
                    chevron_left(
                        &mut c,
                        edge,
                        middle,
                        f.s(4.5),
                        f.s(9.0),
                        f.s(1.8),
                        arrow_ink,
                    );
                    edge -= f.s(16.0);
                }
            }
            let text = label.fit(&row.label, edge - text_left);
            c.text(
                label,
                &text,
                text_left,
                top,
                if focused { GOLD_CREAM } else { ink(CREAM) },
            );
            at += 1;
        }
    }

    // The buttons: the big one first, amber; the others on tiles.
    for (i, b) in w.buttons.iter().enumerate() {
        let r = f.rect(buttons[i]);
        let focused = w.focus == Target::Button(i);
        let middle = ((r[1] + r[3]) / 2.0).round();
        if i == 0 {
            let radius = f.s(16.0);
            if focused {
                let ring = f.s(3.0).max(2.0);
                c.round_rect(
                    r[0] - ring,
                    r[1] - ring,
                    r[2] + ring,
                    r[3] + ring,
                    radius + ring,
                    [CREAM[0], CREAM[1], CREAM[2], 255],
                );
                c.round_rect(
                    r[0] - ring / 2.0,
                    r[1] - ring / 2.0,
                    r[2] + ring / 2.0,
                    r[3] + ring / 2.0,
                    radius + ring / 2.0,
                    [FLOOR[0], FLOOR[1], FLOOR[2], 255],
                );
            }
            c.round_rect(
                r[0],
                r[1],
                r[2],
                r[3],
                radius,
                [AMBER[0], AMBER[1], AMBER[2], 255],
            );
            let disc = f.s(64.0).round();
            let dx = r[0] + f.s(26.0);
            // A disc: a ring as thick as its radius (a rounded rectangle
            // rounded by half its side leaves a seam down its middle).
            c.ring(
                dx + disc / 2.0,
                middle,
                disc / 4.0,
                disc / 2.0,
                [74, 48, 30],
            );
            icon(
                &mut c,
                b.icon,
                dx + disc * 0.3,
                middle - disc * 0.2,
                disc * 0.4,
                f.s(2.6),
                GOLD_CREAM,
            );
            let big = Face {
                cap: f.s(30.0),
                wide: 0.92,
            };
            let left = dx + disc + f.s(22.0);
            let room = r[2] - f.s(18.0) - left;
            c.text(
                big,
                &big.fit(&b.label, room),
                left,
                middle - f.s(24.0),
                ON_AMBER,
            );
            let small = Face {
                cap: f.s(10.0),
                wide: 1.0,
            };
            c.text(
                small,
                &small.fit(&b.detail, room),
                left,
                middle + f.s(14.0),
                [92, 58, 32],
            );
        } else {
            let ground = if focused { BAND } else { TILE };
            c.round_rect(r[0], r[1], r[2], r[3], f.s(12.0), ground);
            if focused {
                c.round_rect(
                    r[0] + f.s(3.0),
                    r[1] + f.s(16.0),
                    r[0] + f.s(6.0),
                    r[3] - f.s(16.0),
                    f.s(1.5),
                    [AMBER[0], AMBER[1], AMBER[2], 255],
                );
            }
            let tile = f.s(30.0).round();
            let tl = r[0] + f.s(16.0);
            let tile_ground = if focused {
                [AMBER[0], AMBER[1], AMBER[2], 255]
            } else {
                KEYCAP
            };
            c.round_rect(
                tl,
                middle - tile / 2.0,
                tl + tile,
                middle + tile / 2.0,
                f.s(7.0),
                tile_ground,
            );
            icon(
                &mut c,
                b.icon,
                tl + tile * 0.2,
                middle - tile * 0.3,
                tile * 0.6,
                f.s(1.6).max(1.0),
                if focused { ON_AMBER } else { GOLD_CREAM },
            );
            let left = tl + tile + f.s(14.0);
            let room = r[2] - f.s(14.0) - left;
            c.text(
                label,
                &label.fit(&b.label, room),
                left,
                r[1] + f.s(15.0),
                if focused { GOLD_CREAM } else { CREAM },
            );
            let small = Face {
                cap: f.s(9.0),
                wide: 1.0,
            };
            c.text(
                small,
                &small.fit(&b.detail, room),
                left,
                r[1] + f.s(37.0),
                MUTED,
            );
        }
    }

    // What the focused row does, and what fixes it.
    let top = buttons.last().map_or(BIG[1], |b| b[3]) + 20.0;
    let about = f.rect([COLUMN[0], top, COLUMN[1], ABOUT_BOTTOM]);
    card(&mut c, about, f.s(14.0), hair);
    let inner = [about[0] + f.s(20.0), about[2] - f.s(20.0)];
    let mut y = about[1] + f.s(18.0);
    let bottom = about[3] - f.s(14.0);
    c.text(heading, "ABOUT", inner[0], y, AMBER);
    y += f.s(20.0);
    let title = Face {
        cap: f.s(13.0),
        wide: 1.0,
    };
    c.text(
        title,
        &title.fit(&w.about.0, inner[1] - inner[0]),
        inner[0],
        y,
        GOLD_CREAM,
    );
    y += f.s(28.0);
    let body = Face {
        cap: f.s(9.5),
        wide: 0.96,
    };
    let step = f.s(17.0);
    let mut lines: Vec<(String, [u8; 3])> = wrap(body, &w.about.1, inner[1] - inner[0])
        .into_iter()
        .map(|l| (l, TEXT))
        .collect();
    for (note, rgb) in &w.notes {
        lines.push((String::new(), TEXT));
        lines.extend(
            wrap(body, note, inner[1] - inner[0])
                .into_iter()
                .map(|l| (l, *rgb)),
        );
    }
    for (line, rgb) in lines {
        if y + body.cap > bottom {
            break;
        }
        c.text(body, &line, inner[0], y, rgb);
        y += step;
    }

    // The keys, and the status.
    c.fill(f.x(40.0), f.y(BOTTOM), right, f.y(BOTTOM) + hair, LINE);
    let cap = Face {
        cap: f.s(9.0),
        wide: 1.0,
    };
    let (k0, k1) = (f.y(BOTTOM + 18.0), f.y(BOTTOM + 44.0));
    let text_top = ((k0 + k1) / 2.0 - cap.cap / 2.0).round();
    let status = Face {
        cap: f.s(10.0),
        wide: 1.0,
    };
    let status_left = right - status.width(&w.status.0);
    c.text(
        status,
        &w.status.0,
        status_left,
        ((k0 + k1) / 2.0 - status.cap / 2.0).round(),
        w.status.1,
    );
    let mut x = f.x(40.0);
    for (key, what) in key_pairs(&w.hints) {
        let key_w = cap.width(key) + f.s(12.0);
        let what_w = cap.width(what);
        if x + key_w + f.s(7.0) + what_w > status_left - f.s(20.0) {
            break;
        }
        c.round_rect(x, k0, x + key_w, k1, f.s(5.0), KEYCAP);
        c.text(cap, key, x + f.s(6.0), text_top, GOLD_CREAM);
        c.text(cap, what, x + key_w + f.s(7.0), text_top, MUTED);
        x += key_w + f.s(7.0) + what_w + f.s(20.0);
    }
    c.pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Window {
        let row = |label: &str, mark: Mark, steps: bool| Row {
            label: label.into(),
            value: if steps {
                "Series X".into()
            } else {
                String::new()
            },
            tint: CREAM,
            mark,
            icon: Icon::Console,
            dim: false,
            steps,
        };
        Window {
            title: "CHOCOLATE".into(),
            subtitle: "BEFORE THE GAME".into(),
            game: "game.exe".into(),
            version: "0.1.0".into(),
            sections: vec![
                Section {
                    title: "This start".into(),
                    rows: vec![
                        row(
                            "Menu",
                            Mark::Switch {
                                on: true,
                                usable: true,
                            },
                            false,
                        ),
                        row("Console", Mark::None, true),
                    ],
                },
                Section {
                    title: "Every start".into(),
                    rows: vec![row("Restore defaults", Mark::Chevron, false)],
                },
            ],
            buttons: vec![
                Button {
                    label: "Launch".into(),
                    detail: "Saves".into(),
                    icon: Icon::Play,
                },
                Button {
                    label: "Launch without saving".into(),
                    detail: "This start only".into(),
                    icon: Icon::Play,
                },
                Button {
                    label: "Quit".into(),
                    detail: "No game".into(),
                    icon: Icon::Power,
                },
            ],
            focus: Target::Button(0),
            about: (
                "Launch".into(),
                "Starts the game with these settings, saved for the next start too.".into(),
            ),
            notes: vec![("Fixed by LARP_FRAME_RATE".into(), AMBER)],
            hints: "Up/Dn Choose  Left/Right Change  Enter Select  Esc Quit".into(),
            status: ("As saved".into(), MUTED),
        }
    }

    #[test]
    fn rows_and_buttons_are_found_where_they_are_drawn() {
        let w = window();
        let l = layout(&w, WIDTH, HEIGHT);
        assert_eq!(l.rows.len(), 3);
        assert_eq!(l.buttons.len(), 3);
        let centre = |r: [f32; 4]| ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
        for (i, r) in l.rows.iter().enumerate() {
            let (x, y) = centre(*r);
            assert_eq!(l.hit(x, y), Some(Target::Row(i)));
        }
        for (i, r) in l.buttons.iter().enumerate() {
            let (x, y) = centre(*r);
            assert_eq!(l.hit(x, y), Some(Target::Button(i)));
        }
        // The header and the gap between the columns are nothing.
        assert_eq!(l.hit(640.0, 40.0), None);
        assert_eq!(l.hit(805.0, 300.0), None);
        // Twice the size: everything twice as far, the same things found.
        let big = layout(&w, WIDTH * 2, HEIGHT * 2);
        assert_eq!(big.rows[1][1], l.rows[1][1] * 2.0);
        // A wider window keeps the picture's shape, in the middle.
        let wide = layout(&w, 1920, 800);
        assert_eq!(wide.rows[0][0], l.rows[0][0] + 320.0);
    }

    #[test]
    fn the_picture_is_solid_the_same_each_time_and_shows_the_focus() {
        let w = window();
        let pixels = paint(&w, WIDTH, HEIGHT);
        assert_eq!(pixels.len(), (WIDTH * HEIGHT) as usize);
        assert!(
            pixels.iter().all(|p| p[3] == 255),
            "a window has nothing to show through"
        );
        assert_eq!(paint(&w, WIDTH, HEIGHT), pixels);
        // The big button is amber; another focus draws another picture.
        let l = layout(&w, WIDTH, HEIGHT);
        let b = l.buttons[0];
        let at = pixels[(((b[1] + b[3]) / 2.0) as u32 * WIDTH + (b[2] - 20.0) as u32) as usize];
        assert_eq!(&at[..3], &AMBER);
        let moved = Window {
            focus: Target::Row(1),
            ..w.clone()
        };
        assert_ne!(paint(&moved, WIDTH, HEIGHT), pixels);
        // A switch off is drawn apart from one on.
        let mut off = w.clone();
        off.sections[0].rows[0].mark = Mark::Switch {
            on: false,
            usable: true,
        };
        assert_ne!(paint(&off, WIDTH, HEIGHT), pixels);
    }

    #[test]
    fn long_text_wraps_and_is_cut_and_any_size_paints() {
        let face = Face {
            cap: 10.0,
            wide: 1.0,
        };
        let lines = wrap(
            face,
            "one two three four five six seven eight nine ten",
            120.0,
        );
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| face.width(l) <= 120.0), "{lines:?}");
        assert_eq!(
            lines.join(" "),
            "one two three four five six seven eight nine ten"
        );
        let cut = wrap(face, "averyveryveryverylongwordthatcannotfit", 60.0);
        assert_eq!(cut.len(), 1);
        assert!(cut[0].ends_with('\u{2026}'));
        let mut w = window();
        w.about.1 = "word ".repeat(400);
        w.game =
            "a-file-name-much-too-long-for-the-header-of-the-window-before-the-game.exe".repeat(3);
        for (width, height) in [
            (1280, 800),
            (1920, 1200),
            (2560, 1600),
            (960, 600),
            (1366, 768),
            (640, 400),
        ] {
            assert_eq!(paint(&w, width, height).len(), (width * height) as usize);
        }
    }
}
