#!/usr/bin/env python3
"""Turns the game's day change into the pictures and curves DayChangeScene.qml reads.

usage: build-day-change.py [--store EXTRACT_DIR] [--out DIR]

The game draws the scene from triangles; here each shape becomes a white picture, which the scene colours.
The output is game art: keep it out of git.
"""
import argparse, json, math, os, pathlib, sys, tempfile
from PIL import Image, ImageDraw

UI = "P3R/Content/Xrd777/UI/DayChange"
CURVES = {"1DaySpeed": "CRV_DayChange_1DaySpeed", "CenterBlueBand_Out": "CRV_DayChange_CenterBlueBand_Out", "InRect_Mask": "CRV_DayChange_InRect_Mask",
          "InRect": "CRV_DayChange_InRect", "Ripple": "CRV_DayChange_Ripple", "Day_In": "Day/CRV_DayChange_Day_In",
          "DaysGroup_In": "Day/CRV_DayChange_DaysGroup_In", "BigMoonAge_InOut": "BigMoonAge/CRV_BigMoonAge_InOut"}
# Name: number of the shape, picture dots per unit of the shape. About two dots per dot of a 1080p screen at the size it is drawn.
SPRITES = {**{f"digit-{i}": (40 + i, .25) for i in range(10)}, **{f"week-{i}": (55 + i, .7) for i in range(7)},
           **{f"year-{i}": (99 + i, .18) for i in range(1, 10)}, "year-0": (109, .18), **{f"month-{i}": (100 + i, .8) for i in range(12)},
           **{f"limit-{i}": (115 + i, 1) for i in range(10)}, "limit-new": (125, 1), "limit-half": (126, 1), "limit-full": (127, 1),
           **{f"mini-{i}": (67 + i, .7) for i in range(29)}, "mini-body": (96, .7), "disc": (66, .7), "rim": (65, .7),
           **{f"big-{i}": (i, 1.5) for i in range(29)}, "big-body": (30, 1.5)}


def shapes(store):
    data = json.loads((store / "json" / UI / "Texture/PLG_UI_DayChange.uasset.json").read_text())
    data = data[0] if isinstance(data, list) else data
    return [{"v": [c for p in s["Vertices"] for c in (p["X"], p["Y"])], "i": s["Indices"]} for s in data["Properties"]["PlgData"]["PlgDatas"]]


def curves(store):
    """Per channel its keys: time, value, cubic to the next key, tangent in, tangent out."""
    out = {}
    for name, path in CURVES.items():
        data = json.loads((store / "json" / UI / f"Param/{path}.uasset.json").read_text())
        p = (data[0] if isinstance(data, list) else data)["Properties"]
        names = ["FloatCurves"] + [f"FloatCurves[{i}]" for i in range(1, 4)]
        found = [p[n] for n in names if n in p] or [p["FloatCurve"]]
        out[name] = [[[k["Time"], k["Value"], k["InterpMode"] == "RCIM_Cubic", k["ArriveTangent"], k["LeaveTangent"]] for k in c["Keys"]] for c in found if c.get("Keys")]
    return out


def raster(shape, scale, keep=lambda x: True):
    """A white picture of the shape, and its place and size in the shape's own units."""
    v, over = shape["v"], 4
    tri = [[(v[2 * n], v[2 * n + 1]) for n in shape["i"][j:j + 3]] for j in range(0, len(shape["i"]), 3)]
    tri = [t for t in tri if keep(sum(p[0] for p in t) / 3)]
    xs, ys = [p[0] for t in tri for p in t], [p[1] for t in tri for p in t]
    x0, y0 = min(xs) - 2 / scale, min(ys) - 2 / scale
    w, h = (math.ceil((max(c) - c0) * scale) + 2 for c, c0 in ((xs, x0), (ys, y0)))
    mask = Image.new("L", (w * over, h * over)); d = ImageDraw.Draw(mask)
    for t in tri:
        d.polygon([((x - x0) * scale * over, (y - y0) * scale * over) for x, y in t], fill=255)
    im = Image.new("RGBA", (w, h), (255, 255, 255, 0)); im.putalpha(mask.resize((w, h), Image.BOX))
    return im, (x0, y0, w / scale, h / scale)


def build(store, out):
    store, out = pathlib.Path(store), pathlib.Path(out)
    sheet = Image.open(store / "textures" / UI / "Texture/T_UI_DayChange_00_texture.png").convert("RGBA")
    all_shapes, made = shapes(store), {}
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".day-") as tmp:
        new = pathlib.Path(tmp) / "new"; new.mkdir()
        for name, (n, scale) in SPRITES.items():
            # The year's 0 is the month 10 without its 1.
            im, box = raster(all_shapes[n], scale, (lambda x: x >= -40) if name == "year-0" else (lambda x: True))
            im.save(new / f"{name}.png"); made[name] = [round(c, 4) for c in box]
        for m in range(12):
            x, y = (m % 2) * 197 + 1, (m >> 1) * 44 + 1
            sheet.crop((x, y, x + 196, y + 43)).save(new / f"name-{m}.png")
        sheet.crop((1, 333, 129, 361)).save(new / "limit-word.png")
        (new / "day.json").write_text(json.dumps({"version": 1, "sprites": made, "curves": curves(store)}))
        if out.exists(): out.rename(pathlib.Path(tmp) / "old")
        new.rename(out)
    return len(made) + 13


def main():
    home = pathlib.Path.home()
    state = pathlib.Path(os.environ.get("XDG_STATE_HOME") or home / ".local/state"); data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--store", type=pathlib.Path, default=state / "agent-artifacts/p3r-desktop-fresh/extract")
    ap.add_argument("--out", type=pathlib.Path, default=data / "p3r-desktop/day-change")
    o = ap.parse_args()
    try:
        print(f"day change ready: {o.out} ({build(o.store, o.out)} pictures)")
    except FileNotFoundError as e:
        sys.exit(f"error: missing {e.filename} (see docs/extracting-assets.md)")


if __name__ == "__main__": main()
