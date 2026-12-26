#!/usr/bin/env python3
"""Turns the game's title level into the pictures behind the lock screen, in ~/.local/share/p3r-desktop/title.

Reads the converted title set (docs/extracting-assets.md). Needs Blender, Pillow and numpy; takes about five minutes on the
processor. The new folder replaces the old one only when every picture is good.
usage: build-title.py [--store DIR] [--fit FILE] [--out DIR] [--samples N] [--from DIR]
--from takes finished renders of title_scene.py instead of rendering again.
"""
import argparse, json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
FONT = "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf"
SHOTS = ("press", "room")
# Light of the window over the day's picture, screened on: colour at the top left, colour half way, end of the slope.
HAZE = {"day": ((110, 130, 255, .34), (110, 130, 255, .12), .5)}
NOISE = "textures/P3R/Content/Xrd777/Environments/Textures/T_EN_CloudNoise.png"
CHARA = "night-press-chara"  # rendered apart; becomes a part of the room's picture


def layout():
    text = (ROOT / "shell/p3r-shell/TitleLayout.js").read_text()
    return json.loads(text[text.index("var layout =") + 12:text.rindex(";")])


def pictures(lay):
    return [f"{s}-{shot}-{layer}" for s, v in lay["scenes"].items() for shot in SHOTS for layer in v["layers"]]


def check(folder):
    """What is wrong with a finished folder; empty means good."""
    lay, bad = layout(), []
    if not (folder / "title.json").is_file(): bad.append("title.json is missing")
    want = {n: (1920 + (2 * lay["overscan"] if n.split("-")[2] in lay["drift"]["layer"] else 0), 1080) for n in pictures(lay)}
    want |= {"prompt-fill": (1000, 1080), "prompt-line": (1000, 1080)}
    for name, size in want.items():
        try:
            with Image.open(folder / f"{name}.png") as im:
                im.load()
                if im.size != size: bad.append(f"{name}.png is {im.size}, not {size}")
        except FileNotFoundError: bad.append(f"{name}.png is missing")
        except Exception as e: bad.append(f"{name}.png cannot be read: {e}")
    return bad


def haze(im, scene):
    a, b, half = HAZE[scene]
    w, h = im.size; over = (w - 1920) / 2
    y, x = np.mgrid[0:h, 0:w].astype(np.float32); x -= over
    t = np.clip((x * 1100 + y * 800) / (1100 ** 2 + 800 ** 2), 0, 1)[..., None]
    pre = lambda c: np.array([v / 255 * c[3] for v in c[:3]], np.float32)
    add = np.where(t < half, pre(a) + (pre(b) - pre(a)) * t / half, pre(b) * (1 - (t - half) / (1 - half)))
    px = np.asarray(im).astype(np.float32); c = px[..., :3] / 255
    px[..., :3] = (c + add * (1 - c)) * 255
    return Image.fromarray(np.rint(np.clip(px, 0, 255)).astype(np.uint8), im.mode)


def night_filter(im, noise):
    """The game's own filter over the title at night (MI_EN_P_TitleFil): blue light that grows from (0.5, 0.6) to the corners.

    It works on each layer alone: what it does to a colour is linear on either side of the middle, so until a channel is full stacking filtered layers is filtering the stack.
    """
    w, h = im.size; over = (w - 1920) / 2
    y, x = np.mgrid[0:h, 0:w].astype(np.float32); u, v = (x - over + .5) / 1920, (y + .5) / h
    mask = np.exp(-(3.0 * np.clip(1 - np.hypot(u - .5, v - .6), 0, None)) ** 2)[..., None]
    n = np.asarray(noise.convert("RGB")).astype(np.float32) / 255
    at = lambda a, b: n[(b * .25 * n.shape[0]).astype(int) % n.shape[0], (a * .25 * n.shape[1]).astype(int) % n.shape[1]]
    lean = (at(u, v) + at(-u, -v)) * mask * (np.array([.181164, .955973, 1.0], np.float32) - .5)
    px = np.asarray(im).astype(np.float32); c = px[..., :3] / 255
    c = np.where(c >= .5, 1 - 2 * (1 - c) * (.5 - lean), 2 * c * (lean + .5)) + np.array([0, .27293, .989583], np.float32) * .5 * mask
    px[..., :3] = c * 255
    return Image.fromarray(np.rint(np.clip(px, 0, 255)).astype(np.uint8), im.mode)


def with_lines(im):
    """The thin darker line the game draws round a character's flat colours, on the inner side."""
    px = np.asarray(im).astype(np.float32); a = px[..., 3] / 255; c = px[..., :3] * a[..., None]
    step = np.zeros(a.shape, np.float32)
    for axis in (0, 1):
        for way in (1, -1):
            step = np.maximum(step, np.abs(np.roll(np.dstack([c / 255, a]), way, axis) - np.dstack([c / 255, a])).max(-1))
    step[[0, -1]] = 0; step[:, [0, -1]] = 0
    px[..., :3] *= 1 - np.clip(step * .75, 0, .3)[..., None]
    return Image.fromarray(np.rint(px).astype(np.uint8), "RGBA")


def prompt(lay):
    """PRESS ANY BUTTON filled, and its outline only: letters whose parts overlap must show no line inside."""
    p, k = lay["prompt"], 2
    font = ImageFont.truetype(FONT, p["size"] * k); axes = font.get_variation_axes()
    font.set_variation_by_axes([800 if "eight" in str(a["name"]) else (32 if "ptical" in str(a["name"]) else a["default"]) for a in axes])
    masks = [Image.new("L", (1000 * k, 1080 * k)) for _ in range(2)]
    for i, (word, width) in enumerate(zip(("PRESS", "ANY", "BUTTON"), p["widths"])):
        for mask, stroke in zip(masks, (0, 3 * k)):
            line = Image.new("L", (1400 * k, 300 * k)); d = ImageDraw.Draw(line); x = 100 * k
            for ch in word:
                one = Image.new("L", line.size); ImageDraw.Draw(one).text((x, 230 * k), ch, 255, font, "ls", stroke_width=stroke)
                line = Image.fromarray(np.maximum(np.asarray(line), np.asarray(one))); x += font.getlength(ch) - .043 * p["size"] * k
            if not stroke:
                box = line.getbbox(); left, scale = box[0], width * k / (box[2] - box[0])
            # Both kinds are squeezed the same way, about the filled word's left edge.
            pad = 20 * k
            part = line.crop((left - pad, 0, left - pad + 1200 * k, 300 * k)).resize((round(1200 * k * scale), 300 * k), Image.LANCZOS)
            at = (round(p["x"] * k - pad * scale), round((p["y"] + i * p["line"] - 230) * k))
            full = Image.new("L", mask.size); full.paste(part, at)
            mask.paste(Image.fromarray(np.maximum(np.asarray(mask), np.asarray(full))))
    fill, thick = (np.asarray(m.resize((1000, 1080), Image.LANCZOS)).astype(np.int16) for m in masks)
    line = np.where(fill > 0, np.minimum(np.clip(thick - fill, 0, 255), 255 - fill), thick); line[fill > 250] = 0
    colour = [int(p["color"][j:j + 2], 16) for j in (1, 3, 5)]
    out = []
    for m in (fill, line):
        px = np.empty((1080, 1000, 4), np.uint8); px[..., :3] = colour; px[..., 3] = np.clip(m, 0, 255); out.append(Image.fromarray(px))
    return out


def main():
    home = Path.home()
    state = Path(os.environ.get("XDG_STATE_HOME", home / ".local/state")); share = Path(os.environ.get("XDG_DATA_HOME", home / ".local/share"))
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--store", type=Path, default=state / "agent-artifacts/p3r-desktop-fresh/extract")
    ap.add_argument("--fit", type=Path, default=ROOT / "data/title-fit.json")
    ap.add_argument("--out", type=Path, default=share / "p3r-desktop/title")
    ap.add_argument("--samples", type=int, default=40)
    ap.add_argument("--from", dest="ready", type=Path)
    a = ap.parse_args(); lay = layout()
    a.out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=a.out.parent, prefix=".title-") as tmp:
        made = a.ready or Path(tmp) / "render"; new = Path(tmp) / "title"; new.mkdir()
        if not a.ready:
            # The processor only: the desktop's card stays free. Mesa, because Blender opens a GL context even so.
            env = {**os.environ, "CUDA_VISIBLE_DEVICES": "", "LIBGL_ALWAYS_SOFTWARE": "1", "__EGL_VENDOR_LIBRARY_FILENAMES": "/usr/share/glvnd/egl_vendor.d/50_mesa.json"}
            for k in ("DISPLAY", "WAYLAND_DISPLAY"): env.pop(k, None)
            for scene in lay["scenes"]:
                for shot in SHOTS:
                    print("rendering", scene, shot, flush=True)
                    subprocess.run(["blender", "-b", "-P", str(ROOT / "scripts/title_scene.py"), "--", "--store", str(a.store), "--scene", scene, "--shot", shot,
                                    "--fit", str(a.fit), "--out", str(made), "--samples", str(a.samples)], check=True, env=env, stdout=subprocess.DEVNULL)
        noise = Image.open(a.store / NOISE)
        for name in pictures(lay):
            if not (made / f"{name}.png").exists(): continue
            im = Image.open(made / f"{name}.png")
            if name == "night-press-room" and (made / f"{CHARA}.png").exists(): im.alpha_composite(with_lines(Image.open(made / f"{CHARA}.png")))
            (night_filter(im, noise) if name.startswith("night") else haze(im, "day")).save(new / f"{name}.png")
        for n, im in zip(("prompt-fill", "prompt-line"), prompt(lay)): im.save(new / f"{n}.png")
        (new / "title.json").write_text('{"version": 1}\n')
        bad = check(new)
        if bad: sys.exit("not installed:\n  " + "\n  ".join(bad))
        old = Path(tmp) / "old"
        if a.out.exists(): a.out.rename(old)
        new.rename(a.out)
    print("title pictures:", a.out)


if __name__ == "__main__": main()
