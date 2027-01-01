#!/usr/bin/env python3
"""Prepares the art of the login screen, which looks like the game's Load screen.

usage: build-login.py [--store EXTRACT_DIR] [--wallpaper FILE] [--out DIR]

The background is the wallpaper Mizu remembers, or FILE, through the colours of the game's save screen. Run it again after
changing the wallpaper, then install the theme again. The output holds game art: keep it out of git.
"""
import argparse, json, math, os, pathlib, shutil, sys, tempfile

import numpy as np
from PIL import Image, ImageChops, ImageDraw

UI, EN = "P3R/Content/Xrd777/UI/SaveLoad", "P3R/Content/L10N/en/Xrd777/UI/SaveLoad"
ATLAS0 = f"textures/{EN}/Textures/T_UI_SaveLoad_00_texture.png"
ATLAS2 = f"textures/{UI}/Textures/T_UI_SaveLoad_00_texture.png"
WORD = f"json/{EN}/Plg/PLG_UI_SaveLoad.uasset.json"
FONT = "raw/P3R/Content/Xrd777/Font/Amrys-Medium.ufont"  # a plain OpenType file under the engine's extension
SIZE = (1920, 1080)
WORD_BOX = (740, 0, 1260, 600)  # where LoadScreen.qml puts word.png on a 1920x1080 screen
SLOPE = .2955  # of the white sheet and of the navy corner


def fit(image):
    """The middle of the picture, covering the whole screen."""
    im = image.convert("RGB")
    s = max(SIZE[0] / im.width, SIZE[1] / im.height)
    im = im.resize((round(im.width * s), round(im.height * s)), Image.LANCZOS)
    x, y = (im.width - SIZE[0]) // 2, (im.height - SIZE[1]) // 2
    return im.crop((x, y, x + SIZE[0], y + SIZE[1]))


def grade(image):
    """The material MM_UI_SaveLoad_BG: three flat tones, dark outlines, blue; the light at the top was fitted to footage."""
    a = np.asarray(image.convert("RGB"), float) / 255
    luma = np.clip(a * 1.015 - .0076, 0, 1) @ np.array([.2126, .7152, .0722])
    tone = np.zeros(luma.shape)
    for step in (.259049, .344009, .847177):
        tone = np.where(luma >= step, step, tone)
    tone = np.clip(tone + .03, 0, 1)
    ramp = np.stack([np.interp(tone, [0, .4, 1], c) for c in ([.1, .1, .15], [.2, .2, .3], [.6, .8, .95])], -1)
    c = np.clip(a, .02, .9)
    p = np.pad(c, ((2, 2), (2, 2), (0, 0)), "edge")  # beyond the border the picture goes on, so no line is drawn there
    around = p[2:-2, :-4] + p[2:-2, 4:] + p[:-4, 2:-2] + p[4:, 2:-2]
    edge = np.clip((around - 4 * c) * 1.5 - .05, 0, 1) @ np.array([.299, .587, .114])
    h = a.shape[0]
    down = np.clip((np.arange(h) + .5) / h * 1.35, 0, 1)[:, None, None]
    base = (ramp + (np.array([0, .062745, .505882]) - ramp) * .7) * np.array([1, .75, .84])
    out = base * (1 - .95 * np.clip(edge * 2.2, 0, 1))[..., None] + (1 - down) * .77 * np.array([.03, .70, .42])
    return Image.fromarray((np.clip(out, 0, 1) * 255).astype(np.uint8))


def word(store):
    data = json.loads((store / WORD).read_text())
    data = data[0] if isinstance(data, list) else data
    shapes = {s["Name"]: s for s in data["Properties"]["PlgData"]["PlgDatas"]}
    lost = [n for n in ("LOAD", "LOAD_Line") if n not in shapes]
    if lost:
        raise ValueError(f"{store / WORD} has no shape {', '.join(lost)}")
    return {n: {"v": [round(c, 4) for p in shapes[n]["Vertices"] for c in (p["X"], p["Y"])], "i": shapes[n]["Indices"]} for n in ("LOAD", "LOAD_Line")}


def draw_word(shapes):
    """LOAD, solid and outlined, cut off where the white sheet ends. A picture: QML may not read local data files."""
    x0, y0, w, h = WORD_BOX
    k = 4  # drawn at twice the final size
    at = lambda x, y: ((x - x0) * k, (y - y0) * k)
    out = Image.new("RGBA", (w * k, h * k), (0xce, 0xce, 0xd0, 0))
    cos, sin = math.cos(.288), math.sin(.288)
    for name, (dx, dy), colour in (("LOAD", (1363, 223), "#ceced0"), ("LOAD_Line", (1365, 183), "#b6b6b8")):
        v, i, draw = shapes[name]["v"], shapes[name]["i"], ImageDraw.Draw(out)
        points = [at(dx + x * cos - y * sin, dy + x * sin + y * cos) for x, y in zip(v[::2], v[1::2])]
        for t in range(0, len(i), 3):
            draw.polygon([points[n] for n in i[t:t + 3]], fill=colour)
    sheet = Image.new("L", out.size)
    left, right = x0, x0 + w
    ImageDraw.Draw(sheet).polygon([at(left, 20 + SLOPE * left), at(right, 20 + SLOPE * right), at(right, SLOPE * (right - 1522)), at(left, SLOPE * (left - 1522))], fill=255)
    out.putalpha(ImageChops.multiply(out.getchannel("A"), sheet))
    return out.resize((w * 2, h * 2), Image.BOX)


def current_wallpaper():
    """The same file p3r-niri-session reads."""
    state = pathlib.Path(os.environ.get("XDG_CACHE_HOME") or pathlib.Path.home() / ".cache") / "mizu/state/wallpaper"
    path = state.read_text().split("\n")[0] if state.is_file() else ""
    return pathlib.Path(path) if path and pathlib.Path(path).is_file() else None


def build(store, wallpaper, out):
    """The new folder replaces the old one only when everything in it is made."""
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".login-") as tmp:
        new = pathlib.Path(tmp) / "new"; new.mkdir()
        draw_word(word(store)).save(new / "word.png")
        for source, name in ((ATLAS0, "atlas0.png"), (ATLAS2, "atlas2.png"), (FONT, "Amrys-Medium.otf")):
            shutil.copyfile(store / source, new / name)
        with Image.open(wallpaper) as im:
            grade(fit(im)).save(new / "background.png")
        if out.exists(): out.rename(pathlib.Path(tmp) / "old")
        new.rename(out)


def main():
    home = pathlib.Path.home()
    state = pathlib.Path(os.environ.get("XDG_STATE_HOME") or home / ".local/state")
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--store", type=pathlib.Path, default=state / "agent-artifacts/p3r-desktop-fresh/extract")
    ap.add_argument("--wallpaper", type=pathlib.Path)
    ap.add_argument("--out", type=pathlib.Path, default=data / "p3r-desktop/login")
    o = ap.parse_args()
    wallpaper = o.wallpaper or current_wallpaper()
    if not wallpaper:
        sys.exit("error: Mizu remembers no wallpaper; name one with --wallpaper FILE")
    try:
        build(o.store, wallpaper, o.out)
    except FileNotFoundError as e:
        sys.exit(f"error: missing {e.filename} (see docs/extracting-assets.md)")
    except (OSError, ValueError) as e:
        sys.exit(f"error: {e}")
    print(f"login art ready: {o.out} (background from {wallpaper})")


if __name__ == "__main__": main()
