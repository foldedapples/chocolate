//! The picture at the top of Chocolate Menu: the player's own
//! (`chocolate-menu-banner.png` beside the menu's settings) or Chocolate's,
//! drawn here: a melting chocolate bar on a chocolate ground, with the
//! menu's name over it.
//!
//! The PNG reader takes what image editors write: 8 bits a channel, grey,
//! grey with alpha, RGB, RGBA or a palette (with its transparency), not
//! interlaced. The picture is made at most [`WIDEST`] wide.

use std::sync::Arc;

use larp_gpu::overlay::Image;

/// The player's banner, beside the menu's settings file.
pub const FILE: &str = "chocolate-menu-banner.png";
/// The widest banner kept (twice the panel's width before scaling); a
/// wider one is made smaller.
const WIDEST: u32 = 1104;
/// The largest PNG read.
const LARGEST: u32 = 8192;

/// Chocolate's own banner: 552 x 120 (the panel's width before scaling).
pub fn chocolate() -> Arc<Image> {
    const W: u32 = 552;
    const H: u32 = 120;
    let mut rgba = vec![[0u8; 4]; (W * H) as usize];
    let lerp = |a: [u8; 3], b: [u8; 3], t: f32| -> [u8; 3] {
        std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t.clamp(0.0, 1.0)).round() as u8)
    };
    const TOP: [u8; 3] = [104, 60, 34];
    const BOTTOM: [u8; 3] = [40, 20, 11];
    const DRIP: [u8; 3] = [58, 29, 14];
    const SQUARE: [u8; 3] = [122, 68, 36];
    const LIGHT: [u8; 3] = [168, 104, 62];
    const SHADE: [u8; 3] = [70, 36, 18];
    const GOLD: [u8; 3] = [214, 160, 112];
    // Drips from the top edge: centre, width, length.
    // Short enough to stay above the menu's name (its glyphs start 42
    // pixels down).
    const DRIPS: [(f32, f32, f32); 9] = [
        (18.0, 14.0, 22.0),
        (64.0, 10.0, 31.0),
        (102.0, 16.0, 18.0),
        (150.0, 12.0, 34.0),
        (205.0, 18.0, 25.0),
        (258.0, 11.0, 33.0),
        (300.0, 15.0, 20.0),
        (346.0, 12.0, 29.0),
        (388.0, 9.0, 17.0),
    ];
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut c = lerp(TOP, BOTTOM, fy / H as f32);
            // A soft shine across the upper part.
            let shine = (1.0 - ((fy - 30.0) / 22.0).powi(2)).max(0.0) * 0.18;
            c = lerp(c, [255, 220, 190], shine);
            // Melted chocolate along the top edge.
            if fy < 7.0 + 2.5 * (fx / 11.0).sin() + 1.5 * (fx / 4.3).cos() {
                c = DRIP;
            }
            // The drips: a stem and a round end.
            for &(cx, w, len) in &DRIPS {
                let r = w / 2.0;
                let stem = (fx - cx).abs() <= r * (0.75 + 0.25 * (1.0 - fy / len).max(0.0)) && fy <= len;
                let end = (fx - cx).powi(2) + (fy - len).powi(2) <= r * r;
                if stem || end {
                    c = DRIP;
                    // A highlight down the drip's left side.
                    if (fx - (cx - r * 0.45)).abs() < 1.2 && fy < len {
                        c = lerp(DRIP, LIGHT, 0.6);
                    }
                }
            }
            // The bar: four by two squares on the right, a groove between.
            let (bx0, by0, side, gap) = (408.0, 22.0, 32.0, 4.0);
            let (col, row) = (((fx - bx0) / (side + gap)).floor(), ((fy - by0) / (side + gap)).floor());
            if (0.0..4.0).contains(&col) && (0.0..2.0).contains(&row) {
                let (sx, sy) = (fx - bx0 - col * (side + gap), fy - by0 - row * (side + gap));
                if sx < side && sy < side {
                    let edge = 4.0;
                    c = if sx < edge || sy < edge {
                        LIGHT
                    } else if sx > side - edge || sy > side - edge {
                        SHADE
                    } else {
                        lerp(SQUARE, LIGHT, 0.25 * (1.0 - sy / side))
                    };
                } else {
                    c = DRIP;
                }
            }
            // A gold line along the bottom.
            if y >= H - 3 {
                c = GOLD;
            }
            rgba[(y * W + x) as usize] = [c[0], c[1], c[2], 255];
        }
    }
    Arc::new(Image { width: W, height: H, rgba })
}

/// The player's banner from `path`, if there is one: `Ok(None)` without
/// the file.
pub fn from_file(path: &std::path::Path) -> Result<Option<Arc<Image>>, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let image = decode_png(&bytes)?;
    Ok(Some(Arc::new(narrowed(image, WIDEST))))
}

/// `image` made at most `widest` wide (nearest pixel), its shape kept.
fn narrowed(image: Image, widest: u32) -> Image {
    if image.width <= widest {
        return image;
    }
    let (w, h) = (widest, (u64::from(image.height) * u64::from(widest) / u64::from(image.width)).max(1) as u32);
    let mut rgba = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let sy = (u64::from(y) * u64::from(image.height) / u64::from(h)) as u32;
        for x in 0..w {
            let sx = (u64::from(x) * u64::from(image.width) / u64::from(w)) as u32;
            rgba.push(image.rgba[(sy * image.width + sx) as usize]);
        }
    }
    Image { width: w, height: h, rgba }
}

/// A PNG's pixels.
pub fn decode_png(bytes: &[u8]) -> Result<Image, String> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.get(..8) != Some(&SIGNATURE[..]) {
        return Err("not a PNG file".into());
    }
    let (mut width, mut height, mut depth, mut colour, mut interlace) = (0u32, 0u32, 0u8, 0u8, 0u8);
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut alpha: Vec<u8> = Vec::new();
    let mut data = Vec::new();
    let mut at = 8;
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().expect("4")) as usize;
        let kind = &bytes[at + 4..at + 8];
        let body = bytes.get(at + 8..at + 8 + len).ok_or("the file is cut short")?;
        match kind {
            b"IHDR" if len >= 13 => {
                width = u32::from_be_bytes(body[0..4].try_into().expect("4"));
                height = u32::from_be_bytes(body[4..8].try_into().expect("4"));
                (depth, colour, interlace) = (body[8], body[9], body[12]);
            }
            b"PLTE" => palette = body.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            b"tRNS" => alpha = body.to_vec(),
            b"IDAT" => data.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    if width == 0 || height == 0 || width > LARGEST || height > LARGEST {
        return Err(format!("a size of {width} x {height} pixels is not taken (1 to {LARGEST})"));
    }
    if depth != 8 {
        return Err(format!("{depth} bits a channel: save it with 8"));
    }
    if interlace != 0 {
        return Err("interlaced: save it without interlacing".into());
    }
    let channels: usize = match colour {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        6 => 4,
        c => return Err(format!("colour type {c} is not a PNG one")),
    };
    if colour == 3 && palette.is_empty() {
        return Err("a palette picture without its palette".into());
    }
    let stride = width as usize * channels;
    let mut raw = vec![0u8; (stride + 1) * height as usize];
    let (out, code) = zlib_rs::decompress_slice(&mut raw, &data, zlib_rs::InflateConfig::default());
    if code != zlib_rs::ReturnCode::Ok || out.len() != raw.len() {
        return Err("its pixel data does not unpack".into());
    }
    // Undo the filters, row by row.
    let mut pixels = vec![0u8; stride * height as usize];
    for y in 0..height as usize {
        let filter = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for i in 0..stride {
            let left = if i >= channels { pixels[y * stride + i - channels] } else { 0 };
            let up = if y > 0 { pixels[(y - 1) * stride + i] } else { 0 };
            let up_left = if y > 0 && i >= channels { pixels[(y - 1) * stride + i - channels] } else { 0 };
            let predicted = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, up_left),
                f => return Err(format!("filter {f} is not a PNG one")),
            };
            pixels[y * stride + i] = line[i].wrapping_add(predicted);
        }
    }
    let rgba = pixels
        .chunks_exact(channels)
        .map(|p| match colour {
            0 => [p[0], p[0], p[0], 255],
            4 => [p[0], p[0], p[0], p[1]],
            2 => [p[0], p[1], p[2], 255],
            6 => [p[0], p[1], p[2], p[3]],
            _ => {
                let i = usize::from(p[0]);
                let [r, g, b] = palette.get(i).copied().unwrap_or([0, 0, 0]);
                [r, g, b, alpha.get(i).copied().unwrap_or(255)]
            }
        })
        .collect();
    Ok(Image { width, height, rgba })
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of `rows` (each with its filter byte first), stored without
    /// compression (zlib's stored blocks).
    fn png(width: u32, height: u32, colour: u8, rows: &[u8], extra: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
            out.extend_from_slice(&(body.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(body);
            let mut crc_input = kind.to_vec();
            crc_input.extend_from_slice(body);
            out.extend_from_slice(&zlib_rs::crc32::crc32(0, &crc_input).to_be_bytes());
        }
        let mut z = vec![0x78, 0x01, 0x01];
        z.extend_from_slice(&(rows.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(rows.len() as u16)).to_le_bytes());
        z.extend_from_slice(rows);
        let (mut a, mut b) = (1u32, 0u32);
        for &x in rows {
            a = (a + u32::from(x)) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, colour, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        for (kind, body) in extra {
            chunk(&mut out, kind, body);
        }
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    #[test]
    fn reads_rgb_rgba_and_palettes_with_filters() {
        // Two by two RGB: row one unfiltered, row two "up" (adds the row above).
        let rows = [0, 10, 20, 30, 40, 50, 60, 2, 1, 1, 1, 2, 2, 2];
        let img = decode_png(&png(2, 2, 2, &rows, &[])).unwrap();
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(img.rgba, vec![[10, 20, 30, 255], [40, 50, 60, 255], [11, 21, 31, 255], [42, 52, 62, 255]]);
        // RGBA with "sub" (adds the pixel to the left) and Paeth.
        let rows = [1, 5, 5, 5, 200, 1, 1, 1, 0, 4, 1, 2, 3, 4, 0, 0, 0, 0];
        let img = decode_png(&png(2, 2, 6, &rows, &[])).unwrap();
        assert_eq!(img.rgba[1], [6, 6, 6, 200]);
        assert_eq!(img.rgba[2], [6, 7, 8, 204], "Paeth over the row above");
        assert_eq!(img.rgba[3], [6, 7, 8, 204], "Paeth beside it");
        // A palette with transparency.
        let rows = [0, 1, 0];
        let extra = [(b"PLTE", vec![1, 2, 3, 200, 100, 50]), (b"tRNS", vec![0])];
        let img = decode_png(&png(2, 1, 3, &rows, &extra)).unwrap();
        assert_eq!(img.rgba, vec![[200, 100, 50, 255], [1, 2, 3, 0]]);
    }

    #[test]
    fn refuses_what_it_cannot_read() {
        assert!(decode_png(b"GIF89a").is_err());
        assert!(decode_png(&png(2, 1, 2, &[0, 1, 2, 3], &[])).is_err(), "cut short");
        assert!(decode_png(&png(1, 1, 5, &[0, 1], &[])).is_err(), "no such colour type");
    }

    #[test]
    fn wide_pictures_are_narrowed_and_ours_is_the_panels_width() {
        let wide = Image { width: 3000, height: 600, rgba: vec![[1, 2, 3, 255]; 3000 * 600] };
        let n = narrowed(wide, WIDEST);
        assert_eq!((n.width, n.height), (1104, 220));
        assert_eq!(n.rgba.len(), 1104 * 220);
        let ours = chocolate();
        assert_eq!((ours.width, ours.height), (552, 120));
        assert!(ours.rgba.iter().all(|p| p[3] == 255));
    }
}
