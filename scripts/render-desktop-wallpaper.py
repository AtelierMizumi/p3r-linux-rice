#!/usr/bin/env python3
"""Render a clean-room Persona 3 Reload themed desktop wallpaper (1920x1080 by default)
using the footage-measured palette from data/measured/reference-frames.json."""
import argparse
import os
import subprocess
import numpy as np
from PIL import Image, ImageDraw, ImageFont

NAVY_TOP = (9, 18, 48)       # #091230
NAVY_MID = (14, 36, 100)     # #0E2464
NAVY_BOT = (7, 14, 36)       # #070E24
CRIMSON = (250, 29, 73)      # #FA1D49 (measured.config.row_bounds)
RED = (254, 0, 0)            # #FE0000 (measured.ui.colours)
CYAN = (106, 248, 253)       # #6AF8FD (measured.ui.colours)
WHITE = (255, 255, 255)      # #FFFFFF
BLACK = (0, 0, 0)            # #000000


def resolve_font(pattern: str, size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    try:
        path = subprocess.check_output(
            ["fc-match", "-f", "%{file}", pattern],
            stderr=subprocess.DEVNULL,
            text=True,
        ).strip()
        if path and os.path.isfile(path):
            return ImageFont.truetype(path, size=size)
    except Exception:
        pass
    for fallback in (
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
    ):
        if os.path.isfile(fallback):
            return ImageFont.truetype(fallback, size=size)
    return ImageFont.load_default()


def render_wallpaper(width: int = 1920, height: int = 1080) -> Image.Image:
    # 2x supersampled canvas downsampled with Lanczos for crisp anti-aliased geometry.
    sw, sh = width * 2, height * 2

    yy, xx = np.mgrid[0:sh, 0:sw].astype(np.float32)
    ny = yy / float(sh)
    nx = xx / float(sw)

    # Smooth vertical + subtle radial midnight ocean glow centred slightly upper-right.
    radial = np.exp(-(((nx - 0.68) ** 2) / 0.16 + ((ny - 0.40) ** 2) / 0.20))
    t_mid = np.clip(1.0 - np.abs(ny - 0.45) / 0.55, 0.0, 1.0) * 0.55 + radial * 0.55
    t_mid = np.clip(t_mid, 0.0, 1.0)

    top = np.array(NAVY_TOP, dtype=np.float32)
    mid = np.array(NAVY_MID, dtype=np.float32)
    bot = np.array(NAVY_BOT, dtype=np.float32)
    base_v = top * (1.0 - ny[..., None]) + bot * ny[..., None]
    rgb = base_v * (1.0 - t_mid[..., None]) + mid * t_mid[..., None]
    canvas = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8), mode="RGB").convert("RGBA")

    overlay = Image.new("RGBA", (sw, sh), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay, "RGBA")

    # Sweeping deep-navy Camp diagonal plane across right half.
    draw.polygon(
        [
            (int(sw * 0.36), 0),
            (sw, 0),
            (sw, int(sh * 0.90)),
            (int(sw * 0.49), int(sh * 0.78)),
        ],
        fill=(7, 15, 44, 178),
    )

    # Secondary structural wedge on lower right.
    draw.polygon(
        [
            (int(sw * 0.72), sh),
            (sw, int(sh * 0.66)),
            (sw, sh),
        ],
        fill=(5, 11, 34, 215),
    )

    # Dark Hour concentric clockwork / Tartarus arcs in upper-right quadrant (subtle, calm under windows).
    cx, cy = int(sw * 0.76), int(sh * 0.42)
    for radius, alpha, w in [
        (int(sh * 0.52), 28, 3),
        (int(sh * 0.40), 42, 2),
        (int(sh * 0.29), 58, 3),
        (int(sh * 0.19), 34, 2),
    ]:
        bbox = [cx - radius, cy - radius, cx + radius, cy + radius]
        draw.arc(bbox, start=200, end=40, fill=(*CYAN, alpha), width=w)
        draw.arc(bbox, start=60, end=170, fill=(*CRIMSON, max(18, alpha // 2)), width=w)

    # Subtle crescent moon silhouette inside the clockwork ring.
    moon_r = int(sh * 0.085)
    draw.ellipse(
        [cx - moon_r, cy - moon_r, cx + moon_r, cy + moon_r],
        fill=(*CYAN, 26),
        outline=(*CYAN, 78),
        width=3,
    )
    cut_r = int(moon_r * 0.84)
    draw.ellipse(
        [cx - cut_r + int(moon_r * 0.34), cy - cut_r - int(moon_r * 0.10), cx + cut_r + int(moon_r * 0.34), cy + cut_r - int(moon_r * 0.10)],
        fill=(10, 22, 62, 240),
    )

    # Crisp diagonal cyan light rays.
    draw.line([(int(sw * 0.20), sh), (int(sw * 0.74), 0)], fill=(*CYAN, 70), width=4)
    draw.line([(int(sw * 0.235), sh), (int(sw * 0.775), 0)], fill=(*CYAN, 26), width=2)
    draw.line([(int(sw * 0.63), sh), (sw, int(sh * 0.42))], fill=(*CYAN, 48), width=3)

    # Geometric floating shards (clear of center 60% workspace zone).
    draw.polygon(
        [(int(sw * 0.89), int(sh * 0.11)), (int(sw * 0.94), int(sh * 0.08)), (int(sw * 0.92), int(sh * 0.15))],
        fill=(*CYAN, 52),
    )
    draw.polygon(
        [(int(sw * 0.90), int(sh * 0.82)), (int(sw * 0.95), int(sh * 0.79)), (int(sw * 0.93), int(sh * 0.87))],
        fill=(*CRIMSON, 110),
    )

    # Bottom-left crimson rim + white diagonal shard (signature P3R Camp/SYSTEM motif, compact for daily use).
    draw.polygon(
        [
            (0, int(sh * 0.585)),
            (int(sw * 0.215), sh),
            (int(sw * 0.200), sh),
            (0, int(sh * 0.614)),
        ],
        fill=(*CRIMSON, 255),
    )
    draw.polygon(
        [
            (0, int(sh * 0.610)),
            (int(sw * 0.204), sh),
            (0, sh),
        ],
        fill=(*WHITE, 255),
    )

    # Crisp rotated watermark fitted strictly inside the bottom-left white shard.
    wm_font = resolve_font("Be Vietnam Pro:weight=900", 148)
    wm_layer = Image.new("RGBA", (1100, 320), (0, 0, 0, 0))
    wm_draw = ImageDraw.Draw(wm_layer)
    wm_draw.text((20, 30), "RELOAD", font=wm_font, fill=(*BLACK, 255))
    wm_rot = wm_layer.rotate(-33, resample=Image.Resampling.BICUBIC, expand=True)
    overlay.alpha_composite(wm_rot, (-24, int(sh * 0.74)))

    # Micro HUD typography accent in lower-right corner (never collides with top 44px HUD bar).
    mono_font = resolve_font("JetBrains Mono:weight=700", 26)
    draw.text((int(sw * 0.80), int(sh * 0.935)), "S.E.E.S. // MEMENTO MORI", font=mono_font, fill=(*CYAN, 150))

    composed = Image.alpha_composite(canvas, overlay).convert("RGB")
    return composed.resize((width, height), Image.Resampling.LANCZOS)


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate P3R desktop wallpaper PNG.")
    parser.add_argument("--out", default="out/desktop-wallpaper-1080p.png", help="Output PNG path")
    parser.add_argument("--width", type=int, default=1920)
    parser.add_argument("--height", type=int, default=1080)
    args = parser.parse_args()

    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    wp = render_wallpaper(args.width, args.height)
    wp.save(args.out, format="PNG")
    print(f"wrote {args.out} ({args.width}x{args.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
