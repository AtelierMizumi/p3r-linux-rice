#!/usr/bin/env python3
"""How much of each Camp screen is empty: the share of 40x40 tiles (at 1280x720) that hold only a smooth gradient.

Usage: measure-emptiness.py PICTURES [GAME_FRAMES]
PICTURES holds skill.png, item.png, ... from `p3r-daemon capture`. With GAME_FRAMES (footage frames, not in this
repository) the game stands beside it; a screen may be at most 8 points emptier. Needs ImageMagick and numpy.
"""
import pathlib
import subprocess
import sys

import numpy as np

FRAMES = dict(skill="000440", item="000790", equip="001100", persona="001950", status="002402", quest="004700", commu="005185", calendar="007004")
LIMIT = 8


def empty_share(path: pathlib.Path) -> float:
    raw = subprocess.run(["magick", str(path), "-resize", "1280x720!", "-colorspace", "sRGB", "-depth", "8", "rgb:-"], capture_output=True, check=True).stdout
    tiles = np.frombuffer(raw, np.uint8).reshape(18, 40, 32, 40, 3).astype(int).transpose(0, 2, 1, 3, 4).reshape(18 * 32, -1, 3)
    return 100 * float(((tiles.max(1) - tiles.min(1)).max(1) < 14).mean())


def main() -> int:
    if len(sys.argv) not in (2, 3):
        print(__doc__, file=sys.stderr)
        return 2
    over = 0
    for name, frame in FRAMES.items():
        ours = pathlib.Path(sys.argv[1]) / f"{name}.png"
        if not ours.exists():
            continue
        share = empty_share(ours)
        line = f"{name:9} {share:3.0f} %"
        if len(sys.argv) == 3:
            game = empty_share(pathlib.Path(sys.argv[2]) / f"{frame}.png")
            bad = share > game + LIMIT
            over += bad
            line += f"   game {game:3.0f} %{'   too empty' if bad else ''}"
        print(line)
    return 1 if over else 0


if __name__ == "__main__":
    sys.exit(main())
