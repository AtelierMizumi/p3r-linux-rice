#!/usr/bin/env python3
"""Prepares the art of the Space screen, which shows the workspaces the way the game shows the floors of Tartarus.

usage: build-space.py [--store EXTRACT_DIR] [--out DIR]

The output holds game art: keep it out of git.
"""
import argparse, json, os, pathlib, shutil, sys, tempfile

import numpy as np
from PIL import Image, ImageDraw

UI = "P3R/Content/Xrd777/UI/TartarusMap/Texture"
ATLAS = "textures/P3R/Content/L10N/en/Xrd777/UI/TartarusMap/Texture/T_UI_TartarusMap_00_texture.png"
SHAPES = "json/P3R/Content/L10N/en/Xrd777/UI/TartarusMap/Polygon/PLG_UI_TartarusMap_00.uasset.json"
FONT = "raw/P3R/Content/Xrd777/Font/Amrys-Medium.ufont"  # a plain OpenType file under the engine's extension

# The tower on a 1920 wide screen, y going down from the top of the screen while you stand at its foot. The offsets were
# measured by matching the pictures where they overlap and against footage.
TOWER = (1040, 4237)
TOWER_LEFT, TOWER_TOP = 880, -3157  # nothing stands further left
TOWER_AT = (("Tower_00", (-124, -964)), ("Tower_01", (894, -2544)), ("Tower_02", (890, -3157)))
# The glow of the clocks: cell in Light_00, picture and place on it, matched to the clock faces.
LIGHTS = (((434, 1, 780, 462), 0, (1688, 1295)), ((781, 1, 1160, 380), 0, (1553, 121)), ((1, 1456, 495, 2047), 1, (524, 266)))
CLOUDS = {3: ("Cloud_00", (1, 1, 917, 341)), 4: ("Cloud_00", (1, 342, 917, 682)), 5: ("Cloud_00", (1, 683, 917, 1023)),
          6: ("Cloud_01", (1, 1, 894, 415)), 7: ("Cloud_01", (1, 416, 816, 719)), 8: ("Cloud_01", (1, 720, 816, 1023))}
MOON = (1618, 809)
SOFT = (809, 405)  # enough for its dark side and the shadows, which have no fine detail
MOON_GAIN = (.77, 1.13, .37)  # from the picture to the footage
MINT, INK, GREEN, DARK = "#9df3c4", "#050b08", "#0fd06f", "#043322"
SMALL = [(1 + 67 * d, 142, 67 + 67 * d, 208) for d in range(10)]
BIG = [(x, y, x + 140, y + 140) for y in (209, 350) for x in (1, 142, 283, 424, 565)]
CELLS = {  # name: cells side by side in the atlas, colour
    "icon": ([(706, 204, 960, 458)], None), "title": ([(1, 1, 771, 141)], "#e8e8e8"),
    "digits": (SMALL, MINT), "digits-ink": (SMALL, INK), "count": (BIG, None),
    "f": ([(82, 924, 126, 968)], MINT), "f-ink": ([(82, 924, 126, 968)], INK),
    "here": ([(1, 924, 61, 984)], "#dffbe9"), "here-ink": ([(1, 924, 61, 984)], "#5b645f"),
    "badge": ([(220, 598, 280, 658)], None), "block": ([(1, 491, 343, 597)], GREEN),
    "alarm": ([(1, 598, 219, 882)], "#fc1c1b"), "alarm-shadow": ([(1, 598, 219, 882)], "#000000"),
    "triangle": ([(344, 598, 755, 1000)], "#066a38"),
}
PIECES = ("sky", "sea-1", "sea-2", "town", "moon", "moon-dark", "tower", *(f"cloud-{n}" for n in CLOUDS), *CELLS)


def picture(store, name):
    with Image.open(store / "textures" / UI / f"T_UI_TartarusMapBG_{name}_texture.png") as im:
        return im.convert("RGBA")


def tone(image, gain=(1, 1, 1), saturate=1):
    a = np.asarray(image).astype(float)
    rgb = a[..., :3] * gain
    grey = (rgb @ np.array([.213, .715, .072]))[..., None]
    a[..., :3] = grey + (rgb - grey) * saturate
    return Image.fromarray(np.clip(a, 0, 255).round().astype(np.uint8), "RGBA")


def add_light(base, glow, at):
    """`glow` added to what `base` shows, as the game blends its lights; the shape of `base` stays."""
    out = np.asarray(base).astype(int)
    x, y = at
    x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + glow.width, base.width), min(y + glow.height, base.height)
    if x1 > x0 and y1 > y0:
        g = np.asarray(glow.crop((x0 - x, y0 - y, x1 - x, y1 - y))).astype(int)
        out[y0:y1, x0:x1, :3] += g[..., :3] * g[..., 3:] // 255
    return Image.fromarray(np.minimum(out, 255).astype(np.uint8), "RGBA")


def raster(shape, colour="#ffffff"):
    """A shape made of triangles, cut to its own size."""
    k = 4
    v = [(p["X"], p["Y"]) for p in shape["Vertices"]]
    x0, y0 = (min(p[i] for p in v) for i in (0, 1))
    w, h = (round(max(p[i] for p in v) - o) for i, o in ((0, x0), (1, y0)))
    im = Image.new("RGBA", (w * k, h * k), colour)
    im.putalpha(0)
    draw = ImageDraw.Draw(im)
    points, idx = [((x - x0) * k, (y - y0) * k) for x, y in v], shape["Indices"]
    for t in range(0, len(idx), 3):
        draw.polygon([points[n] for n in idx[t:t + 3]], fill=colour)
    return im.resize((w, h), Image.BOX)


def ordinals(store):
    """The shapes 1st to 6th, by number."""
    data = json.loads((store / SHAPES).read_text())
    data = data[0] if isinstance(data, list) else data
    shapes = {s["Name"]: s for s in data["Properties"]["PlgData"]["PlgDatas"]}
    lost = [str(n) for n in range(1, 7) if str(n) not in shapes]
    if lost:
        raise ValueError(f"{store / SHAPES} has no shape {', '.join(lost)}")
    return {n: shapes[str(n)] for n in range(1, 7)}


def tower_parts(store):
    parts = [[picture(store, name), at] for name, at in TOWER_AT]
    lights = picture(store, "Light_00")
    for cell, part, at in LIGHTS:
        parts[part][0] = add_light(parts[part][0], lights.crop(cell), at)
    return [tuple(p) for p in parts]


def tower(store):
    foot, middle, top = tower_parts(store)
    out = Image.new("RGBA", TOWER)
    for im, (x, y) in (foot, top, middle):  # the middle lies over both
        layer = Image.new("RGBA", TOWER)
        layer.paste(im, (x - TOWER_LEFT, y - TOWER_TOP))
        out.alpha_composite(layer)
    return tone(out, (.9,) * 3, 1.15)


def cells(atlas, boxes, colour):
    """The cells in one row with a clear column after each, in one colour if there is one."""
    w, h = boxes[0][2] - boxes[0][0], boxes[0][3] - boxes[0][1]
    out = Image.new("RGBA", (len(boxes) * (w + 1) - 1, h))
    for i, box in enumerate(boxes):
        out.paste(atlas.crop(box), (i * (w + 1), 0))
    if colour:
        flat = Image.new("RGBA", out.size, colour)
        flat.putalpha(out.getchannel("A"))
        return flat
    return out


def build(store, out):
    """The new folder replaces the old one only when everything in it is made."""
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".space-") as tmp:
        new = pathlib.Path(tmp) / "new"; new.mkdir()
        save = lambda im, name: im.save(new / f"{name}.png", compress_level=4)
        with Image.open(store / ATLAS) as im:
            atlas = im.convert("RGBA")
        for name, (boxes, colour) in CELLS.items():
            save(cells(atlas, boxes, colour), name)
        for n, shape in ordinals(store).items():
            save(raster(shape, GREEN), f"nth-{n}"); save(raster(shape, DARK), f"nth-{n}-ink")
        save(picture(store, "Sky_00").crop((1, 1, 861, 2047)).resize((960, 1080), Image.LANCZOS), "sky")
        sea = tone(picture(store, "Sky_01"), (1.2,) * 3, 1.6)
        save(sea.crop((0, 1, 1024, 511)), "sea-1"); save(sea.crop((0, 513, 1024, 1023)), "sea-2")
        save(picture(store, "Town_00").crop((1, 118, 1117, 511)), "town")
        save(tone(picture(store, "Moon_00").resize(MOON, Image.LANCZOS), MOON_GAIN), "moon")
        save(picture(store, "Moon_01").resize(SOFT, Image.LANCZOS), "moon-dark")
        for n in range(1, 8):
            save(picture(store, f"MoonS_0{n}").resize(SOFT, Image.LANCZOS), f"shade-{n}")
        for n, (name, box) in CLOUDS.items():
            save(picture(store, name).crop(box), f"cloud-{n}")
        save(tower(store), "tower")
        shutil.copyfile(store / FONT, new / "Amrys-Medium.otf")
        (new / "space.json").write_text(json.dumps({"version": 1}) + "\n")
        if out.exists(): out.rename(pathlib.Path(tmp) / "old")
        new.rename(out)


def main():
    home = pathlib.Path.home()
    state = pathlib.Path(os.environ.get("XDG_STATE_HOME") or home / ".local/state")
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--store", type=pathlib.Path, default=state / "agent-artifacts/p3r-desktop-fresh/extract")
    ap.add_argument("--out", type=pathlib.Path, default=data / "p3r-desktop/space")
    o = ap.parse_args()
    try:
        build(o.store, o.out)
    except FileNotFoundError as e:
        sys.exit(f"error: missing {e.filename} (see docs/extracting-assets.md)")
    except (OSError, ValueError) as e:
        sys.exit(f"error: {e}")
    print(f"wrote {o.out}")


if __name__ == "__main__": main()
