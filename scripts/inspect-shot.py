#!/usr/bin/env python3
"""Visual proof tool: 1:1 region-of-interest crop, multi-frame contact sheets, and pixel diffs."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageOps


def cmd_crop(args: argparse.Namespace) -> int:
    parts = [int(p.strip()) for p in args.box.split(",")]
    if len(parts) != 4:
        print("crop --box must be X,Y,W,H", file=sys.stderr)
        return 64
    x, y, w, h = parts
    img = Image.open(args.input).convert("RGBA")
    crop_box = (
        max(0, x),
        max(0, y),
        min(img.width, x + max(1, w)),
        min(img.height, y + max(1, h)),
    )
    cropped = img.crop(crop_box)
    if args.scale > 1:
        cropped = cropped.resize(
            (cropped.width * args.scale, cropped.height * args.scale),
            Image.Resampling.NEAREST,
        )

    banner_h = 26
    canvas = Image.new("RGBA", (cropped.width, cropped.height + banner_h), (8, 16, 36, 255))
    canvas.paste(cropped, (0, banner_h))
    draw = ImageDraw.Draw(canvas)
    title = args.label or f"ROI ({x},{y}) {w}x{h} @{args.scale}x"
    draw.text((8, 6), title, fill=(117, 230, 255, 255))
    draw.rectangle([0, banner_h, canvas.width - 1, canvas.height - 1], outline=(0, 229, 255, 255), width=1)

    Path(args.output).parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.output)
    print(json.dumps({"out": str(args.output), "width": canvas.width, "height": canvas.height}))
    return 0


def cmd_sheet(args: argparse.Namespace) -> int:
    items: list[tuple[str, Image.Image]] = []
    for raw in args.inputs:
        if "=" in raw:
            label, path = raw.split("=", 1)
        else:
            path = raw
            label = Path(path).name
        im = Image.open(path).convert("RGBA")
        tw = args.tile_width
        th = max(1, round(im.height * (tw / max(1, im.width))))
        im = im.resize((tw, th), Image.Resampling.LANCZOS)
        items.append((label, im))

    if not items:
        print("sheet requires at least one --inputs entry", file=sys.stderr)
        return 64

    cols = max(1, args.cols)
    rows = (len(items) + cols - 1) // cols
    tw = max(im.width for _, im in items)
    th = max(im.height for _, im in items)
    pad = 12
    banner_h = 24
    sheet_w = cols * tw + (cols + 1) * pad
    sheet_h = rows * (th + banner_h) + (rows + 1) * pad
    canvas = Image.new("RGBA", (sheet_w, sheet_h), (6, 12, 28, 255))
    draw = ImageDraw.Draw(canvas)

    for idx, (label, im) in enumerate(items):
        r = idx // cols
        c = idx % cols
        ox = pad + c * (tw + pad)
        oy = pad + r * (th + banner_h + pad)
        draw.rectangle([ox, oy, ox + tw, oy + banner_h], fill=(14, 30, 68, 255))
        draw.text((ox + 8, oy + 5), label, fill=(244, 248, 255, 255))
        canvas.paste(im, (ox, oy + banner_h))
        draw.rectangle([ox, oy, ox + tw, oy + banner_h + th], outline=(60, 140, 230, 255), width=1)

    Path(args.output).parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.output)
    print(json.dumps({"out": str(args.output), "tiles": len(items), "width": sheet_w, "height": sheet_h}))
    return 0


def cmd_diff(args: argparse.Namespace) -> int:
    ref = Image.open(args.ref).convert("RGB")
    act = Image.open(args.actual).convert("RGB")
    if act.size != ref.size:
        act = ImageOps.fit(act, ref.size, method=Image.Resampling.LANCZOS)

    diff = ImageChops.difference(ref, act)
    hist = diff.histogram()
    total_channels = ref.width * ref.height * 3
    sum_abs = 0
    changed_ch = 0
    max_diff = 0
    for channel_base in (0, 256, 512):
        for val in range(256):
            cnt = hist[channel_base + val]
            if val > 0 and cnt > 0:
                sum_abs += val * cnt
                changed_ch += cnt
                if val > max_diff:
                    max_diff = val

    amplified = diff.point(lambda p: min(255, p * 4))
    w, h = ref.size
    canvas = Image.new("RGB", (w * 3, h + 26), (8, 16, 36))
    canvas.paste(ref, (0, 26))
    canvas.paste(act, (w, 26))
    canvas.paste(amplified, (w * 2, 26))
    draw = ImageDraw.Draw(canvas)
    draw.text((8, 6), "REFERENCE", fill=(117, 230, 255))
    draw.text((w + 8, 6), "ACTUAL", fill=(255, 255, 255))
    draw.text((w * 2 + 8, 6), "4x ABS DIFF", fill=(255, 92, 119))

    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.out)

    stats = {
        "mean_abs_diff": round(sum_abs / max(1, total_channels), 4),
        "max_diff": max_diff,
        "changed_pct": round((changed_ch / max(1, total_channels)) * 100.0, 3),
        "out": str(args.out),
    }
    print(json.dumps(stats))
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Inspect P3R UI screenshots cleanly (crop / sheet / diff).")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_crop = sub.add_parser("crop", help="Crop exact X,Y,W,H region")
    p_crop.add_argument("input", type=Path)
    p_crop.add_argument("output", type=Path)
    p_crop.add_argument("--box", required=True, help="X,Y,W,H")
    p_crop.add_argument("--scale", type=int, default=1)
    p_crop.add_argument("--label", default="")

    p_sheet = sub.add_parser("sheet", help="Build labeled contact sheet")
    p_sheet.add_argument("output", type=Path)
    p_sheet.add_argument("--cols", type=int, default=2)
    p_sheet.add_argument("--tile-width", type=int, default=640)
    p_sheet.add_argument("--inputs", nargs="+", required=True, help="label=path entries")

    p_diff = sub.add_parser("diff", help="Reference vs actual comparison image + pixel metrics")
    p_diff.add_argument("ref", type=Path)
    p_diff.add_argument("actual", type=Path)
    p_diff.add_argument("out", type=Path)

    args = parser.parse_args()
    if args.cmd == "crop":
        return cmd_crop(args)
    if args.cmd == "sheet":
        return cmd_sheet(args)
    return cmd_diff(args)


if __name__ == "__main__":
    sys.exit(main())
