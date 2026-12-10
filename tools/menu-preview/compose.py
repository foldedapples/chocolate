"""Chocolate Menu's pictures for the docs.

The menu's pages are drawn by the overlay's own code (the ignored test
`trainer::menu::tests::previews` in larp-hle writes each as raw RGB); this
puts each on an abstract 1920x1080 background where the game's picture would
be, at the side the menu is drawn on, and writes PNGs.

    set CHOCOLATE_MENU_PREVIEW=<folder>
    cargo test --release -p larp-hle --lib trainer::menu::tests::previews -- --ignored
    python tools/menu-preview/compose.py <folder> docs/images/chocolate-menu

Needs Pillow and NumPy.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

W, H = 1920, 1080
# Where the overlay puts the side's panel: inset 16 (at scale 1), a fifth
# of the way down.
INSET = 16


def background(seed: int) -> Image.Image:
    """A dusk-coloured gradient with soft shapes: no game, nothing real."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    t = y / H
    top = np.array([38, 46, 78], np.float32)
    bottom = np.array([196, 120, 92], np.float32)
    img = top * (1 - t[..., None]) + bottom * t[..., None]
    # A few large, blurred discs and a low band of "hills".
    for _ in range(7):
        cx, cy = rng.uniform(0, W * 0.7), rng.uniform(H * 0.1, H * 0.9)
        r = rng.uniform(120, 360)
        colour = rng.uniform([40, 40, 60], [240, 170, 140])
        d = np.clip(1 - np.hypot(x - cx, y - cy) / r, 0, 1) ** 2 * 0.45
        img = img * (1 - d[..., None]) + colour * d[..., None]
    hills = H * 0.72 + 40 * np.sin(x / 210 + seed) + 25 * np.sin(x / 77 + 2 * seed)
    ground = (y > hills).astype(np.float32)
    img = img * (1 - 0.55 * ground[..., None]) + np.array([30, 26, 40], np.float32) * 0.55 * ground[..., None]
    pic = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8), "RGB")
    return pic.filter(ImageFilter.GaussianBlur(6))


def main() -> None:
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    names = sorted(p.stem for p in src.glob("*.rgb"))
    if not names:
        sys.exit(f"no .rgb pictures in {src}")
    for n, name in enumerate(names):
        w, h = map(int, (src / f"{name}.txt").read_text().split())
        panel = Image.frombytes("RGB", (w, h), (src / f"{name}.rgb").read_bytes())
        pic = background(n + 3)
        x, y = W - w - INSET, max(INSET, (H - h) // 5)
        pic.paste(panel, (x, y))
        pic.save(out / f"{name}.png", optimize=True)
        print(out / f"{name}.png", pic.size)


if __name__ == "__main__":
    main()
