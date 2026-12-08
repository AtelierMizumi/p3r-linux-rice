#!/usr/bin/env python3
"""Deterministically sample flat UI colours from ground-truth frames 543 (Root), 380 (Skill), and 7200 (System).
Rejects ROIs with pixel count < 40 or per-channel std > 12.0 (anti-aliased fringe / gradient / translucent contamination)."""
import json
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

MIN_PIXELS = 40
MAX_STD = 12.0


def erode4(mask: np.ndarray) -> np.ndarray:
    if mask.shape[0] < 3 or mask.shape[1] < 3:
        return np.zeros_like(mask, dtype=bool)
    out = np.zeros_like(mask, dtype=bool)
    out[1:-1, 1:-1] = (
        mask[1:-1, 1:-1]
        & mask[:-2, 1:-1]
        & mask[2:, 1:-1]
        & mask[1:-1, :-2]
        & mask[1:-1, 2:]
    )
    return out


def measure_roi(
    img_rgb: np.ndarray,
    name: str,
    roi_xyxy: tuple[int, int, int, int],
    predicate,
    *,
    erode: bool = True,
) -> dict:
    x0, y0, x1, y1 = roi_xyxy
    sub = img_rgb[y0:y1, x0:x1]
    mask = np.asarray(predicate(sub), dtype=bool)
    if erode:
        mask = erode4(mask)
    pts = sub[mask].astype(np.float32)
    count = int(len(pts))
    if count < MIN_PIXELS:
        std_rgb = [round(float(pts[:, c].std()), 2) for c in range(3)] if count > 0 else None
        std_max = round(max(std_rgb), 2) if std_rgb is not None else None
        med = [int(round(float(np.median(pts[:, c])))) for c in range(3)] if count > 0 else None
        return {
            "name": name,
            "roiXyxy": [x0, y0, x1, y1],
            "eroded": erode,
            "pixelCount": count,
            "medianRgb": med,
            "stdRgb": std_rgb,
            "stdMax": std_max,
            "accepted": False,
            "rejectionReason": f"pixel count {count} < {MIN_PIXELS}",
        }

    med = [int(round(float(np.median(pts[:, c])))) for c in range(3)]
    q25 = [int(round(float(np.percentile(pts[:, c], 25)))) for c in range(3)]
    q75 = [int(round(float(np.percentile(pts[:, c], 75)))) for c in range(3)]
    std_rgb = [round(float(pts[:, c].std()), 2) for c in range(3)]
    std_max = round(max(std_rgb), 2)

    if std_max > MAX_STD:
        return {
            "name": name,
            "roiXyxy": [x0, y0, x1, y1],
            "eroded": erode,
            "pixelCount": count,
            "medianRgb": med,
            "q25Rgb": q25,
            "q75Rgb": q75,
            "stdRgb": std_rgb,
            "stdMax": std_max,
            "accepted": False,
            "rejectionReason": f"channel std {std_max} > {MAX_STD}",
        }

    return {
        "name": name,
        "roiXyxy": [x0, y0, x1, y1],
        "eroded": erode,
        "pixelCount": count,
        "medianRgb": med,
        "q25Rgb": q25,
        "q75Rgb": q75,
        "stdRgb": std_rgb,
        "stdMax": std_max,
        "accepted": True,
    }


def sample_all(frames_dir: str = FRAMES_DIR) -> dict:
    specs = [
        (
            "root",
            543,
            [
                ("whiteSelectedWedge", (600, 160, 760, 270), lambda p: (p[..., 0] > 235) & (p[..., 1] > 235) & (p[..., 2] > 235), True),
                ("redSelectedLabel", (510, 180, 710, 280), lambda p: (p[..., 0] > 200) & (p[..., 1] < 45) & (p[..., 2] < 60), True),
                ("blackSelectedDropShadow", (510, 220, 680, 310), lambda p: (p[..., 0] < 25) & (p[..., 1] < 25) & (p[..., 2] < 30), True),
                ("cyanUnselectedLabels", (510, 310, 810, 560), lambda p: (p[..., 0] < 155) & (p[..., 1] > 215) & (p[..., 2] > 235), True),
            ],
        ),
        (
            "skill",
            380,
            [
                ("whiteSelectedRowBar", (700, 100, 1180, 145), lambda p: (p[..., 0] > 235) & (p[..., 1] > 235) & (p[..., 2] > 235), True),
                ("costDarkBoxFill", (1100, 108, 1205, 136), lambda p: (p[..., 0] < 35) & (p[..., 1] < 35) & (p[..., 2] < 50), True),
                ("selectedRowDarkText", (830, 105, 1000, 138), lambda p: (p[..., 0] < 45) & (p[..., 1] < 45) & (p[..., 2] < 55), True),
                ("unselectedRowCyanText", (825, 138, 920, 170), lambda p: (p[..., 0] < 125) & (p[..., 1] > 185) & (p[..., 2] > 215), False),
            ],
        ),
        (
            "system",
            7200,
            [
                ("whiteSelectedWedge", (700, 55, 1210, 160), lambda p: (p[..., 0] > 235) & (p[..., 1] > 235) & (p[..., 2] > 235), True),
                ("redSelectedLabel", (780, 65, 1150, 135), lambda p: (p[..., 0] > 195) & (p[..., 1] < 45) & (p[..., 2] < 55), True),
                ("giantBlackSystemText", (200, 300, 520, 520), lambda p: (p[..., 0] < 20) & (p[..., 1] < 20) & (p[..., 2] < 20), True),
                ("unselectedWhiteLabelStroke", (840, 130, 1060, 185), lambda p: (p[..., 0] > 210) & (p[..., 1] > 235) & (p[..., 2] > 240), False),
                ("unselectedCyanLabelStroke", (780, 175, 1120, 415), lambda p: (p[..., 0] < 105) & (p[..., 1] > 205) & (p[..., 2] > 230), False),
                ("darkCircleTranslucentArc", (380, 100, 460, 260), lambda p: (p[..., 0] < 30) & (p[..., 1] < 40) & (p[..., 2] < 145), True),
            ],
        ),
    ]

    screens = {}
    for screen_name, frame_num, rois in specs:
        frame_path = os.path.join(frames_dir, f"{frame_num:06d}.png")
        img = np.asarray(Image.open(frame_path).convert("RGB"))
        screens[screen_name] = {
            "frame": frame_num,
            "resolution": [int(img.shape[1]), int(img.shape[0])],
            "samples": [
                measure_roi(img, roi_name, box, pred, erode=erode)
                for roi_name, box, pred, erode in rois
            ],
        }
    return {
        "toolVersion": f"python3 PIL {Image.__version__} numpy {np.__version__}",
        "thresholds": {"minPixels": MIN_PIXELS, "maxChannelStd": MAX_STD},
        "screens": screens,
    }


def main() -> int:
    if not os.path.isdir(FRAMES_DIR):
        print(f"missing frames dir: {FRAMES_DIR}", file=sys.stderr)
        return 1
    print(json.dumps(sample_all(FRAMES_DIR), indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
