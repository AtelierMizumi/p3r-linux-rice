#!/usr/bin/env python3
"""Writes session/kitty/panel.png, the ground of the terminal: the colours of the game's message box, which goes from
violet blue on the left to near-black navy on the right. Measured on a still of an evening talk; kitty stretches it."""
import pathlib
import struct
import zlib

STOPS = [(0.0, (31, 26, 106)), (0.38, (25, 24, 82)), (0.75, (18, 21, 52)), (1.0, (18, 21, 52))]
WIDTH, HEIGHT = 512, 2


def at(t):
    for (a, ca), (b, cb) in zip(STOPS, STOPS[1:]):
        if t <= b:
            k = (t - a) / (b - a)
            k = k * k * (3 - 2 * k)
            return bytes(round(x + (y - x) * k) for x, y in zip(ca, cb))


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))


row = b"\0" + b"".join(at(x / (WIDTH - 1)) for x in range(WIDTH))
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(row * HEIGHT, 9)) + chunk(b"IEND", b"")
dest = pathlib.Path(__file__).resolve().parent.parent / "session/kitty/panel.png"
dest.write_bytes(png)
print(dest, len(png), "bytes")
