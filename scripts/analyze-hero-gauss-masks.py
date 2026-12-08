#!/usr/bin/env python3
"""Analyze T_UI_HeroGaussMask*.png textures against matching ground-truth Camp footage frames."""
import json
import os
import sys
import numpy as np
from PIL import Image

MASK_DIR = os.path.expanduser(
    os.environ.get(
        "P3R_HERO_GAUSS_MASK_DIR",
        "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/raw/textures/Xrd777/UI/Camp/Textures/HeroGaussMask",
    )
)
FRAMES_DIR = os.path.expanduser(
    os.environ.get(
        "P3R_FRAMES",
        "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/ground-truth/4d6x1CIgLSc/frames",
    )
)

CASES = [
    ("Top", 543),
    ("Skill", 380),
    ("Item", 640),
    ("System", 7200),
    ("Config", 7950),
]


def sobel_mag(arr: np.ndarray) -> np.ndarray:
    p = np.pad(arr.astype(np.float32), 1, mode="edge")
    gx = (
        -p[:-2, :-2] + p[:-2, 2:]
        - 2.0 * p[1:-1, :-2] + 2.0 * p[1:-1, 2:]
        - p[2:, :-2] + p[2:, 2:]
    ) / 8.0
    gy = (
        -p[:-2, :-2] - 2.0 * p[:-2, 1:-1] - p[:-2, 2:]
        + p[2:, :-2] + 2.0 * p[2:, 1:-1] + p[2:, 2:]
    ) / 8.0
    return np.hypot(gx, gy)


def bbox_and_centroid(mask: np.ndarray) -> dict:
    ys, xs = np.nonzero(mask)
    if len(xs) == 0:
        return {"count": 0, "bbox": None, "centroid": None}
    return {
        "count": int(len(xs)),
        "fraction": round(float(len(xs)) / float(mask.size), 4),
        "bbox_xyxy": [int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())],
        "centroid_xy": [round(float(xs.mean()), 1), round(float(ys.mean()), 1)],
    }


def analyze_pair(name: str, frame_num: int) -> dict:
    mask_path = os.path.join(MASK_DIR, f"T_UI_HeroGaussMask{name}.png")
    frame_path = os.path.join(FRAMES_DIR, f"{frame_num:06d}.png")
    mask_img = np.asarray(Image.open(mask_path).convert("RGBA"))
    frame_img = np.asarray(Image.open(frame_path).convert("RGB"))

    rgb = mask_img[..., :3]
    alpha = mask_img[..., 3]
    alpha_f = alpha.astype(np.float32) / 255.0

    luma = (
        0.2126 * frame_img[..., 0].astype(np.float32)
        + 0.7152 * frame_img[..., 1].astype(np.float32)
        + 0.0722 * frame_img[..., 2].astype(np.float32)
    ) / 255.0

    # Resize mask alpha if dimensions differ (here both are 1280x720)
    assert mask_img.shape[:2] == frame_img.shape[:2], (
        f"shape mismatch: mask {mask_img.shape[:2]} vs frame {frame_img.shape[:2]}"
    )

    grad_a = sobel_mag(alpha_f)
    grad_l = sobel_mag(luma)

    # Pearson correlations (handle zero-variance safely)
    def corr(a: np.ndarray, b: np.ndarray) -> float:
        a0 = a - a.mean()
        b0 = b - b.mean()
        denom = float(np.linalg.norm(a0) * np.linalg.norm(b0))
        return round(float((a0 * b0).sum()) / denom, 4) if denom > 1e-12 else 0.0

    low = alpha < 32
    mid = (alpha >= 32) & (alpha < 224)
    high = alpha >= 224

    return {
        "name": name,
        "frame": frame_num,
        "dimensions": [int(mask_img.shape[1]), int(mask_img.shape[0])],
        "rgb_minmax": [int(rgb.min()), int(rgb.max())],
        "rgb_std": [round(float(rgb[..., c].std()), 4) for c in range(3)],
        "alpha_stats": {
            "min": int(alpha.min()),
            "max": int(alpha.max()),
            "mean": round(float(alpha.mean()), 2),
            "std": round(float(alpha.std()), 2),
            "zero_fraction": round(float((alpha == 0).mean()), 4),
            "soft_fraction_1_to_254": round(float(((alpha > 0) & (alpha < 255)).mean()), 4),
            "opaque_fraction_255": round(float((alpha == 255).mean()), 4),
            "grad_mean": round(float(grad_a.mean()), 5),
            "grad_max": round(float(grad_a.max()), 4),
        },
        "low_alpha_lt_128": bbox_and_centroid(alpha < 128),
        "high_alpha_ge_128": bbox_and_centroid(alpha >= 128),
        "footage_edge_mean_by_alpha_band": {
            "low_lt_32": round(float(grad_l[low].mean()), 5) if low.any() else None,
            "mid_32_223": round(float(grad_l[mid].mean()), 5) if mid.any() else None,
            "high_ge_224": round(float(grad_l[high].mean()), 5) if high.any() else None,
        },
        "corr_alpha_vs_luma": corr(alpha_f, luma),
        "corr_alpha_vs_footage_grad": corr(alpha_f, grad_l),
        "corr_alpha_grad_vs_footage_grad": corr(grad_a, grad_l),
    }


def main() -> int:
    if not os.path.isdir(MASK_DIR) or not os.path.isdir(FRAMES_DIR):
        print("missing mask or frames dir", file=sys.stderr)
        return 1
    results = [analyze_pair(name, frame) for name, frame in CASES]
    print(json.dumps({"tool": "PIL " + Image.__version__ + " numpy " + np.__version__, "results": results}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
