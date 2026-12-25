#!/usr/bin/env python3
"""Measure the width and colour of thin contour lines along probe segments.

Each probe is a segment drawn perpendicular across one contour line (for example the
outline between Makoto's white collar and the white Root strip). The script samples
the segment with bilinear interpolation every 0.25 px, measures each sample's RGB
distance to the blends of the two end colours, and reports the full width at half
maximum (FWHM) of that contrast peak in reference pixels (1920x1080), plus the median
colour of the line core.

Usage:
  measure-outline-profile.py --probes data/probes/outline-probes.json [--out FILE]

The probe file lists images (path relative to $P3R_FRAMES for footage, or absolute),
a scale factor to 1080p reference pixels, and probes as [x0, y0, x1, y1] in image
pixel coordinates. Measurement only: nothing here chooses a value for the renderer.
"""
import argparse
import json
import math
import os
import sys

import numpy as np
from PIL import Image

FRAMES_DIR = os.path.expanduser(
    os.environ.get(
        "P3R_FRAMES",
        "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/ground-truth/4d6x1CIgLSc/frames",
    )
)

STEP_PX = 0.25
END_FRACTION = 0.2
MIN_CONTRAST = 20.0  # RGB units (0..255) away from both sides
CORE_FRACTION = 0.25  # samples within 25 % of the peak contrast form the core


def bilinear(img: np.ndarray, xs: np.ndarray, ys: np.ndarray) -> np.ndarray:
    h, w = img.shape[:2]
    x0 = np.clip(np.floor(xs).astype(int), 0, w - 1)
    y0 = np.clip(np.floor(ys).astype(int), 0, h - 1)
    x1 = np.clip(x0 + 1, 0, w - 1)
    y1 = np.clip(y0 + 1, 0, h - 1)
    fx = (xs - x0)[:, None]
    fy = (ys - y0)[:, None]
    f = img.astype(np.float64)
    top = f[y0, x0] * (1 - fx) + f[y0, x1] * fx
    bot = f[y1, x0] * (1 - fx) + f[y1, x1] * fx
    return top * (1 - fy) + bot * fy


def reject(name, probe, reason, **extra) -> dict:
    out = {"name": name, "probe": list(probe), "accepted": False, "rejectionReason": reason}
    out.update(extra)
    return out


def half_crossing(prof: np.ndarray, i_in: int, i_out: int, half: float) -> float:
    """Sub-sample index where the profile crosses `half` between an inside and an outside sample."""
    a, b = prof[i_in], prof[i_out]
    if b == a:
        return float(i_out)
    t = (half - a) / (b - a)
    return i_in + t * (i_out - i_in)


def distance_to_segment(rgb: np.ndarray, a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """RGB distance of each sample to the colour segment a-b (the blends of the two sides)."""
    ab = b - a
    denom = float(ab @ ab)
    if denom < 1e-9:
        return np.linalg.norm(rgb - a, axis=1)
    t = np.clip(((rgb - a) @ ab) / denom, 0.0, 1.0)
    return np.linalg.norm(rgb - (a + t[:, None] * ab), axis=1)


def measure_probe(img_rgb: np.ndarray, name: str, probe, *, scale: float) -> dict:
    """Width (FWHM, reference px) and core colour of a line crossed by `probe`.

    The two probe ends give the side colours. A sample's contrast is its RGB distance to
    the blends of the two sides, so an anti-aliased edge between two flat colours has no
    contrast and only a band that differs from both sides counts as a line.
    """
    x0, y0, x1, y1 = (float(v) for v in probe)
    h, w = img_rgb.shape[:2]
    if min(x0, x1) < 0 or min(y0, y1) < 0 or max(x0, x1) > w - 1 or max(y0, y1) > h - 1:
        return reject(name, probe, f"probe outside image {w}x{h}")
    length = math.hypot(x1 - x0, y1 - y0)
    n = int(math.ceil(length / STEP_PX)) + 1
    if n < 12:
        return reject(name, probe, f"probe too short ({length:.2f} px)")
    t = np.linspace(0.0, 1.0, n)
    xs = x0 + (x1 - x0) * t
    ys = y0 + (y1 - y0) * t
    rgb = bilinear(img_rgb[..., :3], xs, ys)
    step = length / (n - 1)

    k = max(3, int(n * END_FRACTION))
    side_a = np.median(rgb[:k], axis=0)
    side_b = np.median(rgb[-k:], axis=0)
    prof = distance_to_segment(rgb, side_a, side_b)

    i_peak = int(np.argmax(prof[k:-k])) + k
    peak = float(prof[i_peak])
    base = {
        "sideARgb": [int(round(float(v))) for v in side_a],
        "sideBRgb": [int(round(float(v))) for v in side_b],
        "contrast": round(peak, 2),
    }
    if peak < MIN_CONTRAST:
        return reject(name, probe, f"contrast {peak:.2f} < {MIN_CONTRAST}", **base)

    half = peak / 2.0
    lo = i_peak
    while lo > 0 and prof[lo - 1] >= half:
        lo -= 1
    hi = i_peak
    while hi < n - 1 and prof[hi + 1] >= half:
        hi += 1
    if lo == 0 or hi == n - 1:
        return reject(name, probe, "line reaches the probe end; lengthen the probe", **base)
    left = half_crossing(prof, lo, lo - 1, half)
    right = half_crossing(prof, hi, hi + 1, half)
    fwhm = (right - left) * step * scale

    core_cut = peak * (1.0 - CORE_FRACTION)
    core = rgb[lo : hi + 1][prof[lo : hi + 1] >= core_cut]
    core_rgb = [int(round(float(v))) for v in np.median(core, axis=0)]

    return {
        "name": name,
        "probe": [x0, y0, x1, y1],
        "accepted": True,
        "fwhmPx": round(fwhm, 3),
        "coreRgb": core_rgb,
        **base,
    }


REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def resolve_image(path: str, base: str = "frames") -> str:
    """Footage paths are relative to $P3R_FRAMES; renders (base "repo") to the repo root."""
    path = os.path.expanduser(path)
    if os.path.isabs(path):
        return path
    return os.path.join(REPO_ROOT if base == "repo" else FRAMES_DIR, path)


def _class_stats(rows: list[dict], ceiling: float | None) -> dict:
    widths = np.array([r["fwhmPx"] for r in rows])
    cores = np.array([r["coreRgb"] for r in rows], dtype=np.float64)
    return {
        "accepted": len(rows),
        "fwhmPxMedian": round(float(np.median(widths)), 3),
        "fwhmPxMin": round(float(widths.min()), 3),
        "fwhmPxMax": round(float(widths.max()), 3),
        "coreRgbMedian": [int(round(float(v))) for v in np.median(cores, axis=0)],
        "aboveControl": sum(1 for r in rows if ceiling is None or r["contrast"] > ceiling),
    }


def summarize(results: list[dict]) -> dict:
    """Per-class statistics of accepted probes.

    Probes of class "control" cross edges where no outline can exist (UI-only edges), so
    their contrast is what video compression alone produces. A line whose contrast does
    not exceed the highest control contrast is listed in `belowControl`: it cannot be told
    apart from an edge artifact and is not evidence of an outline.
    """
    ok = [r for r in results if r["accepted"]]
    controls = [r["contrast"] for r in ok if r.get("class") == "control"]
    ceiling = max(controls) if controls else None
    classes: dict[str, list[dict]] = {}
    for r in ok:
        classes.setdefault(r.get("class", "unclassified"), []).append(r)
    return {
        "accepted": len(ok),
        "rejected": len(results) - len(ok),
        "controlContrastMax": ceiling,
        "classes": {k: _class_stats(v, ceiling) for k, v in sorted(classes.items())},
        "belowControl": [
            r["name"]
            for r in ok
            if r.get("class") != "control" and ceiling is not None and r["contrast"] <= ceiling
        ],
    }


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--probes", required=True)
    ap.add_argument("--out")
    args = ap.parse_args(argv)
    with open(args.probes, encoding="utf-8") as f:
        spec = json.load(f)
    report = {"method": spec.get("method", ""), "images": []}
    for entry in spec["images"]:
        path = resolve_image(entry["path"], entry.get("base", "frames"))
        img = np.asarray(Image.open(path).convert("RGB"))
        results = [
            {
                **measure_probe(img, p["name"], p["segment"], scale=float(entry["scaleTo1080"])),
                "class": p.get("class", "unclassified"),
            }
            for p in entry["probes"]
        ]
        report["images"].append(
            {"id": entry["id"], "path": entry["path"], "results": results, "summary": summarize(results)}
        )
    text = json.dumps(report, indent=2)
    if args.out:
        with open(args.out, "w", encoding="utf-8") as f:
            f.write(text + "\n")
    print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
