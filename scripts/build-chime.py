#!/usr/bin/env python3
"""Synthesises the notification chime: two water-bell notes 140 ms apart. Own sound, nothing taken from the game."""
import math
import struct
import wave
from pathlib import Path

RATE = 44100
OUT = Path(__file__).resolve().parent.parent / "shell/p3r-shell/chime.wav"


def note(t: float, hz: float) -> float:
    """A struck glass with a drop's upward glide; partials die faster than the ground note."""
    if t < 0:
        return 0.0
    glide = hz * (1 + 0.05 * math.exp(-t * 38))
    body = sum(a * math.exp(-t * d) * math.sin(2 * math.pi * glide * m * t)
               for m, a, d in ((1, 0.62, 7.0), (2.76, 0.17, 13.0), (5.4, 0.07, 24.0)))
    return body * min(1.0, t / 0.003)


def main() -> None:
    samples = []
    for i in range(int(RATE * 0.95)):
        t = i / RATE
        fade = min(1.0, (0.95 - t) / 0.12)
        v = (note(t, 1174.66) * 0.8 + note(t - 0.14, 1567.98)) * 0.55 * fade
        samples.append(int(max(-1.0, min(1.0, v)) * 32000))
    with wave.open(str(OUT), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(struct.pack(f"<{len(samples)}h", *samples))
    print(OUT, OUT.stat().st_size)


if __name__ == "__main__":
    main()
