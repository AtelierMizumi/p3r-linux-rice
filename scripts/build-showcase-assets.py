#!/usr/bin/env python3
"""Build curated 1280x720 showcase screenshots and a 3-panel hero banner under docs/screenshots/
from the verified captures in out/."""
import os
import subprocess
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "out")
DEST = os.path.join(ROOT, "docs", "screenshots")

NAVY = (9, 18, 48)
PANEL_BG = (12, 22, 56)
CRIMSON = (250, 29, 73)
RED = (254, 0, 0)
CYAN = (106, 248, 253)
WHITE = (255, 255, 255)

SOURCES = [
    ("limine-preview-1080p.png", "limine-boot.png"),
    ("sddm-preview-1080p.png", "sddm-greeter.png"),
    ("m5-full-root.png", "root-camp.png"),
    ("m6-skill-ime-preedit.png", "skill-launcher-ime.png"),
    ("m5-full-system.png", "system-menu.png"),
    ("m5-full-system-confirm.png", "system-confirm.png"),
    ("m5-full-config.png", "config-settings.png"),
]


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
    return ImageFont.load_default()


def fit_16_9(src: Image.Image, target_w: int = 1280, target_h: int = 720) -> Image.Image:
    rgb = src.convert("RGB")
    if rgb.size == (target_w, target_h):
        return rgb
    scale = min(target_w / rgb.width, target_h / rgb.height)
    nw = max(1, int(round(rgb.width * scale)))
    nh = max(1, int(round(rgb.height * scale)))
    resized = rgb.resize((nw, nh), Image.Resampling.LANCZOS)
    if (nw, nh) == (target_w, target_h):
        return resized
    frame = Image.new("RGB", (target_w, target_h), NAVY)
    frame.paste(resized, ((target_w - nw) // 2, (target_h - nh) // 2))
    return frame


def build_hero_strip(cards: list[tuple[str, str, Image.Image]], dest_path: str) -> None:
    w, h = 1800, 520
    canvas = Image.new("RGB", (w, h), NAVY)
    draw = ImageDraw.Draw(canvas)

    # Top P3R accent bar
    draw.rectangle([0, 0, w, 5], fill=CRIMSON)
    draw.rectangle([0, 5, w, 7], fill=CYAN)

    title_font = resolve_font("Be Vietnam Pro:weight=800", 26)
    sub_font = resolve_font("JetBrains Mono:weight=600", 15)
    label_font = resolve_font("JetBrains Mono:weight=700", 17)

    # Header bar inside banner
    draw.text((36, 22), "P3R LINUX DESKTOP", font=title_font, fill=WHITE)
    draw.text((340, 28), "// LIMINE 12  ·  SDDM QT6  ·  NIRI LAYER-SHELL OVERLAY", font=sub_font, fill=CYAN)

    # Three evenly spaced 16:9 panels (556x313 each, gaps = 36 px)
    pw, ph = 556, 313
    gap = 30
    x0 = (w - (3 * pw + 2 * gap)) // 2
    y0 = 86

    for idx, (tag, caption, img) in enumerate(cards):
        px = x0 + idx * (pw + gap)
        # Slanted crimson tag above/left corner + 1px cyan frame
        draw.rectangle([px - 2, y0 - 2, px + pw + 2, y0 + ph + 54], fill=PANEL_BG, outline=(42, 72, 130), width=1)
        draw.rectangle([px - 2, y0 - 2, px + pw + 2, y0 + 2], fill=CRIMSON if idx == 1 else CYAN)

        thumb = img.resize((pw, ph), Image.Resampling.LANCZOS)
        canvas.paste(thumb, (px, y0))

        # Caption pill below thumbnail
        draw.text((px + 14, y0 + ph + 14), tag, font=label_font, fill=CYAN)
        draw.text((px + 68, y0 + ph + 14), caption, font=label_font, fill=WHITE)

    # Footer bar
    draw.text(
        (36, h - 38),
        "Intel Iris Xe Vulkan iGPU  |  0 frames/s idle  |  Coexists safely with KDE Plasma & existing niri",
        font=sub_font,
        fill=(168, 224, 255),
    )

    canvas.save(dest_path, format="PNG", optimize=True)


def main() -> int:
    os.makedirs(DEST, exist_ok=True)
    rendered = {}
    for src_name, dst_name in SOURCES:
        src_path = os.path.join(OUT, src_name)
        if not os.path.isfile(src_path):
            raise FileNotFoundError(f"missing source screenshot: {src_path}")
        dst_path = os.path.join(DEST, dst_name)
        framed = fit_16_9(Image.open(src_path))
        framed.save(dst_path, format="PNG", optimize=True)
        rendered[dst_name] = framed
        print(f"wrote {os.path.relpath(dst_path, ROOT)} ({framed.size[0]}x{framed.size[1]})")

    hero_path = os.path.join(DEST, "hero-strip.png")
    build_hero_strip(
        [
            ("01", "LIMINE 12 BOOT", rendered["limine-boot.png"]),
            ("02", "SDDM QT6 GREETER", rendered["sddm-greeter.png"]),
            ("03", "CAMP MENU OVERLAY", rendered["root-camp.png"]),
        ],
        hero_path,
    )
    print(f"wrote {os.path.relpath(hero_path, ROOT)} (1800x520)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
