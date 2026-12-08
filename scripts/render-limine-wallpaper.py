#!/usr/bin/env python3
"""Render a 1920x1080 Persona 3 Reload themed wallpaper for Limine 12 (and an optional
terminal-overlay mockup PNG) without any copyrighted game assets."""
import argparse
import os
import subprocess
import numpy as np
from PIL import Image, ImageDraw, ImageFont

NAVY_TOP = (9, 18, 48)       # #091230
NAVY_MID = (14, 36, 100)     # #0E2464
NAVY_BOT = (8, 20, 58)       # #08143A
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
    # Render at 2x resolution then Lanczos downsample for crisp anti-aliased diagonals
    sw, sh = width * 2, height * 2

    y = np.linspace(0.0, 1.0, sh, dtype=np.float32)[:, None]
    t1 = np.clip(y / 0.48, 0.0, 1.0)
    t2 = np.clip((y - 0.48) / 0.52, 0.0, 1.0)
    top = np.array(NAVY_TOP, dtype=np.float32)
    mid = np.array(NAVY_MID, dtype=np.float32)
    bot = np.array(NAVY_BOT, dtype=np.float32)
    row_colors = np.where(
        y <= 0.48,
        top + (mid - top) * t1,
        mid + (bot - mid) * t2,
    )
    bg_arr = np.broadcast_to(row_colors[:, None, :], (sh, sw, 3)).clip(0, 255).astype(np.uint8)
    canvas = Image.fromarray(bg_arr, mode="RGB").convert("RGBA")

    overlay = Image.new("RGBA", (sw, sh), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay, "RGBA")

    # Sweeping deep-navy polygon arc across center-right (System frame 7200 layout echo)
    draw.polygon(
        [
            (int(sw * 0.28), 0),
            (sw, 0),
            (sw, int(sh * 0.88)),
            (int(sw * 0.42), int(sh * 0.72)),
        ],
        fill=(8, 17, 50, 184),
    )

    # Secondary crisp dark-navy structural wedge on bottom-right corner
    draw.polygon(
        [
            (int(sw * 0.76), sh),
            (sw, int(sh * 0.72)),
            (sw, sh),
        ],
        fill=(6, 13, 40, 220),
    )

    # Diagonal cyan accent line behind center-left
    draw.line(
        [(int(sw * 0.22), sh), (int(sw * 0.75), 0)],
        fill=(*CYAN, 62),
        width=4,
    )
    draw.line(
        [(int(sw * 0.68), sh), (sw, int(sh * 0.46))],
        fill=(*CYAN, 40),
        width=3,
    )

    # Subtle geometric shards (kept out of center terminal region)
    draw.polygon(
        [(int(sw * 0.88), int(sh * 0.10)), (int(sw * 0.93), int(sh * 0.07)), (int(sw * 0.91), int(sh * 0.14))],
        fill=(*CYAN, 42),
    )
    draw.polygon(
        [(int(sw * 0.91), int(sh * 0.80)), (int(sw * 0.96), int(sh * 0.77)), (int(sw * 0.94), int(sh * 0.85))],
        fill=(*CRIMSON, 95),
    )

    # Crimson outer rim behind bottom-left white shard
    draw.polygon(
        [
            (0, int(sh * 0.455)),
            (int(sw * 0.292), sh),
            (int(sw * 0.278), sh),
            (0, int(sh * 0.483)),
        ],
        fill=(*CRIMSON, 255),
    )

    # Bottom-left crisp white diagonal shard (framed cleanly below menu entries)
    draw.polygon(
        [
            (0, int(sh * 0.478)),
            (int(sw * 0.282), sh),
            (0, sh),
        ],
        fill=(*WHITE, 255),
    )

    # Small slanted top-left corner accent badge (fits cleanly in top margin)
    draw.polygon(
        [
            (int(sw * 0.028), int(sh * 0.022)),
            (int(sw * 0.210), int(sh * 0.022)),
            (int(sw * 0.200), int(sh * 0.050)),
            (int(sw * 0.022), int(sh * 0.050)),
        ],
        fill=(*WHITE, 255),
    )
    draw.polygon(
        [
            (int(sw * 0.028), int(sh * 0.022)),
            (int(sw * 0.210), int(sh * 0.022)),
            (int(sw * 0.208), int(sh * 0.027)),
            (int(sw * 0.027), int(sh * 0.027)),
        ],
        fill=(*CRIMSON, 255),
    )

    badge_font = resolve_font("Be Vietnam Pro:weight=800", 42)
    draw.text((int(sw * 0.036), int(sh * 0.027)), "LIMINE //", font=badge_font, fill=(*BLACK, 255))
    draw.text((int(sw * 0.118), int(sh * 0.027)), "UEFI BOOT", font=badge_font, fill=(*RED, 255))

    # Giant rotated black "SYSTEM" watermark fitted strictly inside the bottom-left white shard
    wm_font = resolve_font("Be Vietnam Pro:weight=900", 200)
    wm_layer = Image.new("RGBA", (1200, 420), (0, 0, 0, 0))
    wm_draw = ImageDraw.Draw(wm_layer)
    wm_draw.text((20, 40), "SYSTEM", font=wm_font, fill=(*BLACK, 255))
    wm_rot = wm_layer.rotate(-33, resample=Image.Resampling.BICUBIC, expand=True)
    overlay.alpha_composite(wm_rot, (-30, int(sh * 0.635)))

    composed = Image.alpha_composite(canvas, overlay).convert("RGB")
    return composed.resize((width, height), Image.Resampling.LANCZOS)


def render_mockup(wallpaper: Image.Image) -> Image.Image:
    """Composites a simulated Limine 12 boot menu terminal over the generated wallpaper."""
    img = wallpaper.copy().convert("RGBA")
    w, h = img.size
    margin = 64

    term = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    td = ImageDraw.Draw(term, "RGBA")
    # Simulates term_background: 58091230 (~0xA7 opacity dark navy wash across margin inner box)
    td.rectangle([margin, margin, w - margin, h - margin], fill=(9, 18, 48, 176))
    td.rectangle([margin, margin, w - margin, h - margin], outline=(106, 248, 253, 80), width=1)

    mono_lg = resolve_font("JetBrains Mono:weight=700", 22)
    mono = resolve_font("JetBrains Mono:weight=500", 19)

    cx = margin + 40
    cy = margin + 32
    td.text((w // 2 - 170, cy), "PERSONA 3 RELOAD // BOOT", font=mono_lg, fill=(*CYAN, 255))

    cy += 48
    td.text((cx, cy), "ARROWS: Select   ENTER: Boot   E: Edit cmdline   C: Console", font=mono, fill=(*CYAN, 255))
    cy += 32
    td.text((cx, cy), "Booting automatically in ", font=mono, fill=(*CYAN, 255))
    td.text((cx + 286, cy), "5s", font=mono_lg, fill=(*CRIMSON, 255))

    cy += 58
    entries = [
        ("CachyOS Linux (6.14-cachyos)", True),
        ("CachyOS Linux LTS (6.12-lts)", False),
        ("CachyOS Linux (fallback initramfs)", False),
        ("+ Snapshots (btrfs /@)", False),
        ("UEFI Firmware Settings", False),
    ]
    for label, selected in entries:
        if selected:
            td.rectangle([cx - 10, cy - 4, cx + 620, cy + 32], fill=(*WHITE, 255))
            td.rectangle([cx - 10, cy - 4, cx - 4, cy + 32], fill=(*CRIMSON, 255))
            td.text((cx + 8, cy + 2), f"> {label}", font=mono_lg, fill=(*RED, 255))
        else:
            td.text((cx + 8, cy + 2), f"  {label}", font=mono, fill=(232, 246, 255, 255))
        cy += 42

    return Image.alpha_composite(img, term).convert("RGB")


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate P3R Limine 12 wallpaper and optional mockup.")
    parser.add_argument("--out", default="out/limine-wallpaper-1080p.png", help="Output wallpaper PNG path")
    parser.add_argument("--mockup", default="", help="Optional output mockup PNG path simulating Limine text")
    parser.add_argument("--width", type=int, default=1920)
    parser.add_argument("--height", type=int, default=1080)
    args = parser.parse_args()

    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    wp = render_wallpaper(args.width, args.height)
    wp.save(args.out, format="PNG")
    print(f"wrote {args.out} ({args.width}x{args.height})")

    if args.mockup:
        os.makedirs(os.path.dirname(os.path.abspath(args.mockup)), exist_ok=True)
        mk = render_mockup(wp)
        mk.save(args.mockup, format="PNG")
        print(f"wrote {args.mockup} ({args.width}x{args.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
