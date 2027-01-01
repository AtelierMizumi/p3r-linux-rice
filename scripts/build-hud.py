#!/usr/bin/env python3
"""Cuts the game's date display and floor numbers into the pictures GameDate.qml, HudBar.qml and the Config page read.

usage: build-hud.py [--store EXTRACT_DIR] [--out DIR]

Rectangles come from SPR_UI_Field_Day; the floor digits have no readable table and were measured on the sheet.
The output is game art: keep it out of git.
"""
import argparse, json, os, pathlib, sys
from PIL import Image

UI, WAVE = "P3R/Content/L10N/en/Xrd777/UI", "P3R/Content/Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_"
SOURCES = {"day": (f"{UI}/Field/Day/T_UI_Field_Day_00_texture.png", (2048, 1024)),
           "brush": (f"{UI}/Field/Day/T_UI_Field_Day_02_texture.png", (1024, 512)),
           "floor": (f"{UI}/MiniMap/T_UI_MiniMap_00_texture.png", (1024, 512)),
           "mail": (f"{UI}/Mail/Texture/T_UI_Mail_Main_00_texture.png", (2048, 1024)),
           "party": ("P3R/Content/Xrd777/UI/PartyPanel/T_UI_Battle_PartyPanel_00_texture.png", (1024, 512)),
           "classroom": ("P3R/Content/Xrd777/UI/Configuration/Textures/T_UI_Camp_Config_Brightness.png", (1024, 512)),
           "all": (f"{WAVE}MaskAll_00.png", (1024, 256)),
           **{f"form{i}": (f"{WAVE}Form_0{i}.png", (1024, 256)) for i in range(4)},
           **{f"mask{i}": (f"{WAVE}Form_Mask_0{i}.png", (1024, 256)) for i in range(4)},
           **{f"warp{i}": (f"{WAVE}Warp_0{i}.png", (256, 256)) for i in range(2)}}
WORDS = {"HOLIDAY": (0, 484, 539), "WEEKDAY": (541, 484, 565), "DARKHOUR": (0, 741, 583), "WEEKEND": (585, 741, 557)}
TIMES = {"EarlyMorning": (967, 323), "Morning": (1209, 323), "LunchTime": (1451, 323), "Afternoon": (1693, 323), "AfterSchool": (1795, 366),
         "Evening": (1795, 409), "LateNight": (1795, 452), "Daytime": (1795, 495), "DarkHour": (1795, 538)}
FLOOR = {"0": (18, 11, 98, 123), "1": (142, 11, 197, 123), "2": (237, 11, 322, 123), "3": (346, 11, 428, 123), "4": (15, 142, 95, 254),
         "5": (127, 142, 209, 254), "6": (240, 142, 322, 254), "7": (360, 142, 436, 254), "8": (15, 273, 97, 385), "9": (125, 273, 208, 385),
         "F": (235, 273, 284, 340)}
# The mail screen: titles, the mark of a new one, the envelope, the shape a sender's picture is cut to, and the picture of
# a sender nobody knows.
MAIL = {"word": (9, 145, 647, 335), "today": (383, 66, 695, 125), "new": (1036, 4, 1300, 50), "bang": (664, 140, 688, 184),
        "envelope": (1420, 167, 1590, 273), "chip": (5, 349, 216, 472), "stranger": (1165, 877, 1376, 1000)}
CYAN, GREEN = (22, 226, 234), (77, 238, 139)


def tint(im, colour):
    """White becomes the colour, black stays black, the shape stays."""
    r, g, b, a = im.convert("RGBA").split()
    return Image.merge("RGBA", [c.point(lambda v, k=k: v * k // 255) for c, k in zip((r, g, b), colour)] + [a])


def pictures(src):
    day = src["day"].convert("RGBA")
    cut = lambda x, y, w, h: day.crop((x, y, x + w, y + h))
    for i in range(30):
        yield f"moon-{i}", cut(1 + 161 * (i % 12), 1 + 161 * (i // 12), 160, 160)
    for i in range(12):
        yield f"month-{i + 1}", cut((1143, 1254)[i // 6], 449 + 75 * (i % 6), 110, 74)
    for i in range(10):
        yield f"day-{i}", cut((1365, 1414)[i // 5], 449 + 75 * (i % 5), 48, 74)
        yield f"small-{i}", cut((1463, 1500)[i // 5], 522 + 61 * (i % 5), 36, 60)
    for i in range(7):  # Sunday first, as in JavaScript; the sheet starts on Monday
        k = (i + 6) % 7
        yield f"week-{i}", cut((1537, 1598)[k // 4], 449 + 61 * (k % 4), 60, 60)
    plate = cut(1463, 449, 72, 72)
    for name, colour in (("day", (7, 8, 31)), ("sat", (79, 182, 234)), ("sun", (232, 18, 63))):
        yield f"plate-{name}", tint(plate, colour)
    for name, (x, y, w) in WORDS.items():
        yield f"word-{name}", cut(x, y, w, 256)
    for name, (x, y) in TIMES.items():
        im = tint(cut(x, y, 241, 42), GREEN if name == "DarkHour" else CYAN)
        box = im.getbbox() or (0, 0, 241, 42)
        yield f"time-{name}", im.crop((box[0], 0, 241, 42))  # its width tells where the clock may end
    brush = src["brush"].convert("RGBA")
    yield "shade", brush.crop((1, 1, 877, 253))
    for name, colour in (("blue", (10, 34, 221)), ("green", (10, 138, 16))):
        yield f"brush-{name}", tint(brush.crop((1, 254, 877, 506)), colour)
    for name, box in FLOOR.items():
        yield f"floor-{name}", src["floor"].convert("RGBA").crop(box)
    for name, box in MAIL.items():
        im = src["mail"].convert("RGBA").crop(box)
        yield f"mail-{name}", im.crop(im.getchannel("A").point(lambda v: 255 * (v > 20)).getbbox()) if name in ("envelope", "new") else im
    party = src["party"].convert("RGBA")
    for i in range(10):  # HP and SP: thin figures on a bold black shape of themselves
        x = 488 + round(53.3 * i)
        yield f"bold-{i}", tint(party.crop((x, 4, x + 53, 56)), (0, 0, 0))
        yield f"thin-{i}", party.crop((x, 62, x + 53, 106))
    yield "max", party.crop((840, 344, 1001, 388))
    yield "classroom", src["classroom"].convert("RGBA").crop((140, 70, 884, 442))  # inside its empty rim; what Config shows the night light on
    grey = {k: v.convert("L") for k, v in src.items() if k[:4] in ("form", "mask", "warp") or k == "all"}
    yield "forms", Image.merge("RGB", [grey[f"form{i}"] for i in range(3)])
    yield "masks", Image.merge("RGB", [grey[f"mask{i}"] for i in range(3)])
    yield "edges", Image.merge("RGB", [grey["form3"], grey["mask3"], grey["all"]])
    yield "warp", Image.merge("RGB", [grey["warp0"], grey["warp1"], grey["warp0"]])


def build(store, out):
    src = {}
    for name, (path, size) in SOURCES.items():
        f = store / "textures" / path
        if not f.is_file():
            sys.exit(f"error: missing {f} (see docs/extracting-assets.md)")
        src[name] = Image.open(f)
        if src[name].size != size:
            sys.exit(f"error: {f} is {src[name].size}, expected {size}")
    out.mkdir(parents=True, exist_ok=True)
    count = 0
    for name, im in pictures(src):
        part = out / f"{name}.png.part"
        im.save(part, "PNG")
        part.replace(out / f"{name}.png")
        count += 1
    # Written last: a shell that finds it finds the pictures too.
    (out / "hud.json").write_text(json.dumps({"pictures": count}))
    return count


def main():
    home = pathlib.Path.home()
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or home / ".local/share")
    ap = argparse.ArgumentParser()
    ap.add_argument("--store", type=pathlib.Path, default=home / ".local/state/agent-artifacts/p3r-desktop-fresh/extract")
    ap.add_argument("--out", type=pathlib.Path, default=data / "p3r-desktop/hud")
    o = ap.parse_args()
    print(f"HUD ready: {o.out} ({build(o.store, o.out)} pictures)")


if __name__ == "__main__":
    main()
