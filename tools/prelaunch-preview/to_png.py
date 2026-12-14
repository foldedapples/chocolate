#!/usr/bin/env python3
"""The window before the game's pictures for the docs.

The pixels are the window's own: the `previews` test of
apps/chocolate/src/prelaunch.rs (ignored unless asked for) paints the
window at 1280 x 800 with the painter the window uses
(larp_gpu::overlay::prelaunch) and writes each picture as raw RGBA after
its width and height. This script saves them as PNGs.

    CHOCOLATE_PRELAUNCH_PREVIEW=<raw> cargo test -p chocolate --bin chocolate previews -- --ignored
    python3 tools/prelaunch-preview/to_png.py <raw> docs/images/prelaunch
"""
import os, struct, sys
from PIL import Image

def main():
    raw, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for name in sorted(os.listdir(raw)):
        if not name.endswith(".rgba"):
            continue
        data = open(os.path.join(raw, name), "rb").read()
        w, h = struct.unpack_from("<2I", data)
        image = Image.frombytes("RGBA", (w, h), data[8:8 + w * h * 4]).convert("RGB")
        path = os.path.join(out, name[:-5] + ".png")
        image.save(path, optimize=True)
        print(path)

if __name__ == "__main__":
    main()
