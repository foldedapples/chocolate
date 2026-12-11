#!/usr/bin/env python3
"""Chocolate Menu's pictures for the docs.

The pixels are the game's own: the menu's `previews` test (ignored
unless asked for) draws each page with the renderer the game uses
(larp_gpu::overlay::side) for outputs of 1080p, 1440p, 4K and
ultrawide, and writes each as raw RGBA with where it stands on that
output. This script lays them over an abstract background, at that
place, and saves PNGs.

    CHOCOLATE_MENU_PREVIEW=<raw> cargo test -p larp-hle previews -- --ignored
    python3 tools/menu-preview/compose.py <raw> docs/images/chocolate-menu [reference.png]

With a reference picture, `compare-1080p.png` shows it beside Home and
Weapons & Ammo at 1080p.
"""
import os, struct, sys
from PIL import Image, ImageFilter

def backdrop(size):
    """An evening sky over dunes, blurred: no game picture."""
    w, h = size
    small = Image.new("RGB", (w // 8, h // 8))
    px = small.load()
    for y in range(small.height):
        t = y / small.height
        top, low = (38, 44, 92), (150, 92, 92)
        for x in range(small.width):
            c = [round(a + (b - a) * min(1.0, t * 1.45)) for a, b in zip(top, low)]
            import math
            ridge = 0.72 + 0.06 * math.sin(x / small.width * 9.0) + 0.03 * math.sin(x / small.width * 23.0)
            if t > ridge:
                c = [round(v * 0.62) for v in c]
            px[x, y] = tuple(c)
    return small.resize(size, Image.BICUBIC).filter(ImageFilter.GaussianBlur(w / 160))

def panel(path):
    data = open(path, "rb").read()
    w, h, x, y = struct.unpack_from("<4I", data)
    return Image.frombytes("RGBA", (w, h), data[16:16 + w * h * 4]), (x, y)

def shot(raw, name, size):
    image, at = panel(os.path.join(raw, f"{name}@{size[0]}x{size[1]}.rgba"))
    frame = backdrop(size).convert("RGBA")
    frame.alpha_composite(image, at)
    return frame.convert("RGB")

def main():
    raw, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    names = sorted({f.split("@")[0] for f in os.listdir(raw) if f.endswith(".rgba")})
    for name in names:
        shot(raw, name, (1920, 1080)).save(os.path.join(out, f"{name}.png"), optimize=True)
        print(name)
    for label, size in (("1440p", (2560, 1440)), ("4k", (3840, 2160)), ("ultrawide", (3440, 1440))):
        for name in ("home", "weapons"):
            shot(raw, name, size).save(os.path.join(out, f"{name}-{label}.png"), optimize=True)
    if len(sys.argv) > 3:
        ref = Image.open(sys.argv[3]).convert("RGB")
        ref = ref.resize((round(ref.width * 1080 / ref.height), 1080), Image.LANCZOS)
        # The right 560 pixels of each, where the panel is.
        parts = [ref.crop((ref.width - 560, 60, ref.width, 760))]
        parts += [shot(raw, n, (1920, 1080)).crop((1360, 60, 1920, 760)) for n in ("home", "weapons")]
        sheet = Image.new("RGB", (560 * 3 + 16, 700), (0, 0, 0))
        for i, part in enumerate(parts):
            sheet.paste(part, (i * 568, 0))
        sheet.save(os.path.join(out, "compare-1080p.png"), optimize=True)

if __name__ == "__main__":
    main()
