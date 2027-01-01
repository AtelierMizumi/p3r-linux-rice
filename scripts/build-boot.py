#!/usr/bin/env python3
"""Prepares the picture of the boot menu: the game's title menu at night, the classroom and the logo.

usage: build-boot.py [--title DIR] [--store EXTRACT_DIR] [--out DIR]

Takes the classroom from the folder scripts/build-title.py made. The middle is darkened, because Limine always writes its
list there. The output holds game art: keep it out of git.
"""
import argparse, os, pathlib, sys, tempfile

import numpy as np
from PIL import Image, ImageFilter

LOGO = "textures/P3R/Content/Xrd777/Field/Resource/TitleBG/T_UI_Title_Logo.png"
SIZE = (1920, 1080)
# Four corners of the lettering in the texture, and where they stand on the game's title menu (measured on footage).
CORNERS = [((546, 38), (1200, 117)), ((1461, 38), (1492, 58)), ((382, 730), (1152, 328)), ((1628, 932), (1553, 357))]
SHADE = {"centre": (920, 600), "radius": (620, 330), "colour": (2, 6, 34), "depth": .72}


def classroom(title):
    out = Image.new("RGBA", SIZE, (0, 0, 0, 255))
    for layer in ("sky", "clouds", "room"):
        with Image.open(title / f"night-room-{layer}.png") as im:
            left = (im.width - SIZE[0]) // 2  # sky and clouds are wider, for their drift
            out.alpha_composite(im.convert("RGBA").crop((left, 0, left + SIZE[0], SIZE[1])))
    return np.asarray(out.convert("RGB")).astype(np.float32)


def logo(store):
    """The logo as the title menu shows it, colours already multiplied by alpha."""
    with Image.open(store / LOGO) as im:
        px = np.asarray(im.convert("RGBA").crop((0, 0, 2048, 1024))).astype(np.float32)
    px[..., :3] *= px[..., 3:] / 255
    rows, want, twice = [], [], 2
    for (u, v), (x, y) in CORNERS:
        x, y = x * twice, y * twice
        rows += [[x, y, 1, 0, 0, 0, -u * x, -u * y], [0, 0, 0, x, y, 1, -v * x, -v * y]]
        want += [u, v]
    turn = np.linalg.solve(np.array(rows, float), want)
    im = Image.fromarray(px.astype(np.uint8), "RGBA").filter(ImageFilter.BoxBlur(1))
    im = im.transform((SIZE[0] * twice, SIZE[1] * twice), Image.PERSPECTIVE, turn, Image.BICUBIC)
    return np.asarray(im.resize(SIZE, Image.LANCZOS)).astype(np.float32)


def shade(px):
    y, x = np.mgrid[0:SIZE[1], 0:SIZE[0]]
    (cx, cy), (rx, ry) = SHADE["centre"], SHADE["radius"]
    w = np.clip(1.25 - np.hypot((x - cx) / rx, (y - cy) / ry), 0, 1)
    w = (w * w * (3 - 2 * w))[..., None] * SHADE["depth"]
    return px * (1 - w) + np.array(SHADE["colour"], np.float32) * w


def build(title, store, out):
    """The new picture replaces the old one only when it is finished."""
    front = logo(store)
    px = shade(classroom(title)) * (1 - front[..., 3:] / 255) + front[..., :3]
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".boot-") as tmp:
        new = pathlib.Path(tmp) / "wallpaper.png"
        Image.fromarray(np.clip(px, 0, 255).astype(np.uint8)).save(new)
        new.replace(out / "wallpaper.png")


def main():
    home = pathlib.Path.home()
    state = pathlib.Path(os.environ.get("XDG_STATE_HOME") or home / ".local/state")
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share") / "p3r-desktop"
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--title", type=pathlib.Path, default=data / "title")
    ap.add_argument("--store", type=pathlib.Path, default=state / "agent-artifacts/p3r-desktop-fresh/extract")
    ap.add_argument("--out", type=pathlib.Path, default=data / "boot")
    o = ap.parse_args()
    try:
        build(o.title, o.store, o.out)
    except FileNotFoundError as e:
        sys.exit(f"error: missing {e.filename} (see docs/extracting-assets.md)")
    except (OSError, ValueError) as e:
        sys.exit(f"error: {e}")
    print(f"boot menu picture ready: {o.out / 'wallpaper.png'}")


if __name__ == "__main__": main()
