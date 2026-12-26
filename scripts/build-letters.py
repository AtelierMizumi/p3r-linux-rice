#!/usr/bin/env python3
"""Writes crates/p3r-ui/src/letters.rs: the heavy slanted capitals of the SYSTEM menu and the Config titles, and the
lighter slanted letters of the guide line ("Which skill do you want to use?"), as triangles.

The game draws those words as pictures of its own entries. Ours have other names, so they are set in Adwaita Sans Black
Italic (Inter, SIL Open Font License 1.1), narrowed, leaned and tightened towards the game's lettering.
Run again only to change the letters: build-letters.py [AdwaitaSans-Italic.ttf]. Needs fontTools.
"""
import pathlib
import sys

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

TEXT = "ABCDEFGHIJKLMNOPQRSTUVWXYZ "
CAP = 8000  # height of a capital in the file
NARROW, LEAN, TIGHT, STEPS = 0.86, 0.09, 0.075 * CAP, 6

# "Which skill do you want to use?" is 16.3 capitals wide in the footage.
GUIDE_TEXT = "".join(map(chr, range(32, 127))) + "\u00b7\u2014\u2190\u2192"
GUIDE_WEIGHT, GUIDE_NARROW, GUIDE_TIGHT, GUIDE_STEPS = 600, 0.85, 0.012 * CAP, 2
# The soft edge is many copies of a line under it: corners on rows a 16th of a capital apart are enough.
HALO_STEPS, HALO_ROW = 1, CAP / 16


def contours(font, name, steps):
    pen = DecomposingRecordingPen(font.getGlyphSet())
    font.getGlyphSet()[name].draw(pen)
    out = []
    for op, args in pen.value:
        if op == "moveTo":
            out.append([args[0]])
        elif op == "lineTo":
            out[-1].append(args[0])
        elif op == "qCurveTo":
            pts, start = list(args), out[-1][-1]
            for i, c in enumerate(pts[:-1]):
                end = pts[-1] if i == len(pts) - 2 else ((c[0] + pts[i + 1][0]) / 2, (c[1] + pts[i + 1][1]) / 2)
                for k in range(1, steps + 1):
                    t = k / steps
                    out[-1].append(tuple((1 - t) ** 2 * start[j] + 2 * t * (1 - t) * c[j] + t * t * end[j] for j in (0, 1)))
                start = end
    return out


def fill(shapes):
    """The inside (non-zero winding, so strokes may cross) cut into flat bands. Neighbouring bands share their points."""
    edges = [(a, b, 1) if a[1] < b[1] else (b, a, -1) for c in shapes for a, b in zip(c, c[1:] + c[:1]) if a[1] != b[1]]
    levels = {p[1] for a, b, _ in edges for p in (a, b)}
    slope = lambda e: (e[1][0] - e[0][0]) / (e[1][1] - e[0][1])
    x_at = lambda e, y: e[0][0] + slope(e) * (y - e[0][1])
    for i, e in enumerate(edges):
        for f in edges[i + 1 :]:
            if slope(e) != slope(f):
                y = (x_at(e, 0) - x_at(f, 0)) / (slope(f) - slope(e))
                if max(e[0][1], f[0][1]) < y < min(e[1][1], f[1][1]):
                    levels.add(y)
    levels = sorted(levels)
    levels = [y for i, y in enumerate(levels) if not i or y - levels[i - 1] > 1e-6]
    bands = []
    for lo, hi in zip(levels, levels[1:]):
        mid, wind = (lo + hi) / 2, 0
        for e in sorted((e for e in edges if e[0][1] < mid < e[1][1]), key=lambda e: x_at(e, mid)):
            if wind == 0:
                left = e
            wind += e[2]
            if wind == 0:
                bands.append((lo, hi, x_at(left, lo), x_at(e, lo), x_at(left, hi), x_at(e, hi)))
    ends = {}
    for lo, hi, a, b, c, d in bands:
        ends.setdefault(lo, set()).update((round(a), round(b)))
        ends.setdefault(hi, set()).update((round(c), round(d)))
    pts, idx, where = [], [], {}

    def point(x, y):
        key = (round(x), round(y))
        if key not in where:
            where[key] = len(pts)
            pts.append(key)
        return where[key]

    for lo, hi, a, b, c, d in bands:
        low = [point(x, lo) for x in sorted(ends[lo]) if round(a) <= x <= round(b)]
        high = [point(x, hi) for x in sorted(ends[hi]) if round(c) <= x <= round(d)]
        while len(low) > 1 or len(high) > 1:
            if len(high) == 1 or (len(low) > 1 and pts[low[1]][0] - pts[low[0]][0] <= pts[high[1]][0] - pts[high[0]][0]):
                idx.append((low[0], low[1], high[0]))
                low.pop(0)
            else:
                idx.append((low[0], high[1], high[0]))
                high.pop(0)
    idx = [i for t in idx if len(set(t)) == 3 for i in t]
    want = sum((d - c + b - a) / 2 * (hi - lo) for lo, hi, a, b, c, d in bands)
    got = sum(abs((pts[b][0] - pts[a][0]) * (pts[c][1] - pts[a][1]) - (pts[b][1] - pts[a][1]) * (pts[c][0] - pts[a][0])) for a, b, c in zip(*[iter(idx)] * 3)) / 2
    assert abs(got - want) <= want * 2e-3, (got, want)
    return pts, idx


def table(path, text, weight, narrow, lean, tight, steps, row=None):
    font = TTFont(path)
    font = instantiateVariableFont(font, {a.axisTag: {"wght": weight, "opsz": a.maxValue}.get(a.axisTag, a.defaultValue) for a in font["fvar"].axes})
    k = CAP / font["OS/2"].sCapHeight
    rows = []
    for ch in text:
        name = font.getBestCmap()[ord(ch)]
        advance = round(font["hmtx"][name][0] * k * narrow - tight)
        level = lambda y: round(y / row) * row if row else y
        # A point moved to its row slides along the lean of the letters.
        at = lambda x, y: ((x * narrow + y * lean) * k + (level(y * k) - y * k) * 0.1655 * bool(row), level(y * k))
        pts, idx = fill([[at(x, y) for x, y in c] for c in contours(font, name, steps)])
        rows.append((ch, advance, pts, idx))
    return rows


def rust(rows, name):
    out = ["#[rustfmt::skip]", f"pub const {name}: [Letter; {len(rows)}] = ["]
    for ch, adv, pts, idx in rows:
        lit = {"'": "\\'", "\\": "\\\\"}.get(ch, ch)
        out.append(f"    ('{lit}', {adv}, &[{', '.join(f'[{x}, {y}]' for x, y in pts)}], &{idx}),")
    return out + ["];"]


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/Adwaita/AdwaitaSans-Italic.ttf"
    heavy = table(path, TEXT, 900, NARROW, LEAN, TIGHT, STEPS)
    guide = table(path, GUIDE_TEXT, GUIDE_WEIGHT, GUIDE_NARROW, 0.0, GUIDE_TIGHT, GUIDE_STEPS)
    halo = table(path, GUIDE_TEXT, GUIDE_WEIGHT, GUIDE_NARROW, 0.0, GUIDE_TIGHT, HALO_STEPS, HALO_ROW)
    out = [
        "// @generated by scripts/build-letters.py; do not edit.",
        "// Outlines of Adwaita Sans (Inter), Copyright The Inter Project Authors, SIL Open Font License 1.1.",
        "",
        "/// Letter, advance, points (cap height 8000, baseline 0, upwards), triangles.",
        "pub type Letter = (char, i16, &'static [[i16; 2]], &'static [u16]);",
        "",
        *rust(heavy, "LETTERS"),
        "",
        "/// Letters of the guide line, leaning 9.4 degrees.",
        *rust(guide, "GUIDE_LETTERS"),
        "",
        "/// The same letters with few corners, for the soft edge under them.",
        *rust(halo, "GUIDE_HALO"),
    ]
    dest = pathlib.Path(__file__).resolve().parent.parent / "crates/p3r-ui/src/letters.rs"
    dest.write_text("\n".join(out) + "\n")
    print(dest, dest.stat().st_size // 1024, "KB", sum(len(r[3]) // 3 for r in heavy + guide + halo), "triangles")


if __name__ == "__main__":
    main()
