# A HUD that adapts to the desktop

The owner approved the sketch of 2026-12-26 and asked for the game's real water.

| Desktop on this screen | HUD |
|---|---|
| Bare | No strip. The date stands at the game's size and place, the floor as the dungeon plate. Vitals show only in danger |
| Windows open | The 56 px strip, with the lower part of the same date picture at 58 % |

The change takes 450 ms. Each screen decides for itself; the reserved height stays 56 px, so windows never jump.
Without the art of `scripts/build-hud.py` the old strip stays.

## The water (`shaders/tide.frag`)

Read from the material `MM_UI_Wave` / `MM_UI_WaveBack` in the owner's copy, then written anew:

- Four wave pictures scroll at 0.09, 0.14, 0.04 and 0.04 widths a second. Their sum is the water's opacity, so one layer is
  thin and overlaps are dense.
- The letters mix from the water's colour to the font colour by the same sum. Past 1 the mix goes on: that is the glow.
- A noise picture bends the letters by 1.5 % under water. The word above the water shows only where no wave covers it.
- The left edge fades by the game's mask, the lower edge by the pictures' own gradients.

| Value | Source |
|---|---|
| Positions, digits, speeds, bend | game files |
| Colours | fitted to 4K footage (June 19th) and to a Dark Hour frame |
| Water level by moon phase | fitted to three days of footage, all after a full moon; the days before it are assumed to mirror |
| Clock digits, tucking, vitals, app names | ours |

One blue for the whole day, as in the game; only the Dark Hour changes it. The water steps 30 times a second and stands still
on battery and behind the lock.
