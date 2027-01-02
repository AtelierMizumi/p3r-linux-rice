# The showcase page: direction

**World.** The browser window is the desktop. The first screen is a recording of the real session at the visitor's hour, and
the visitor drives it. Scrolling sinks the same picture into the sea of the Camp Menu, then climbs Tartarus, then locks.

Surface: art, after the original. Shapes, colours and timing come from `shell/p3r-shell`, `crates/p3r-daemon/src/wipe.rs` or
the recordings. Nothing is redrawn that the desktop can show itself.

## One stage, one state

`desk | menu(row) | page(row, stop) | midnight`, and under them `tower(floor)` and `lock`. Keys and taps change the state.
Scrolling raises the water, runs it off the tower and opens the moon; it never changes what the visitor chose. All pictures
go through one WebGL canvas, so a still, a film, the water and the rings are one image and can meet without a cut.

- **The menu opens once by itself**, moves its cursor and closes again, so the desktop and the headline are both seen.
  Scrolling then floods whatever is on the stage.
- **Keys.** `M` opens the menu. Arrows belong to the page until the visitor has taken the menu (M, click or tap); `Esc`
  gives them back. The wheel and touch scrolling are never taken.
- **Enter opens the page** under the cursor, with the recorded wipe; arrows take its first two steps, `Enter` again looks closer, `Esc` goes back. In the
  tower arrows climb. On the lock screen any key types the password, and the page goes on to the install card.
- **Films, not the web menu.** p3r-menu.minhthuan.dev was measured at 19.2 MB in 593 files (60 fps, Iris Xe). It also shows
  the menu of the game, not apps and Wi-Fi of a desktop. It stays a link.

## Worlds and what joins them

| Scene | World | Carried into the next by |
|---|---|---|
| Classroom | the visitor's hour: day, night, Dark Hour | the water line, rising over the glass |
| Sea of the menu | deep blue, cyan light, white and red cursor | the sea turns green and runs off the tower |
| Tartarus | near black, sick green | the moon over the tower opens; behind it hangs the moon of the lock screen |
| Lock screen | classroom by day, moon by night | the install card slides over it with the edge of a slab |
| Install | navy, or green in the Dark Hour | |

## Colour (from `Hud.js`)

| Role | Blue | Dark Hour |
|---|---|---|
| strip, ground | `#081138` | `#04190f` |
| main | `#0a35ff` | `#0fa336` |
| light | `#6af8fd` | `#a4ffac` |
| text, on ground | `#ffffff` 18.5:1 | `#ffffff` 18.4:1 |
| quiet text, on ground | `#9db2e6` 8.7:1 | `#93c9a0` 9.9:1 |
| chosen | black on white, red `#e8123f` edge | same |

Type: Barlow Condensed ExtraBold Italic for words of the desktop, Be Vietnam Pro for sentences, JetBrains Mono for commands.
Shapes: slabs slanted 12 degrees, no round corners.

## Layout

- **Wide:** the recording fills the window above a key strip. Words stand in the open water right of the list.
- **Phone:** an own recording of a tall screen, cropped on face and list. Words stand in the water below them; keys for
  thumbs at the bottom.
- The strip with the keys, the hour and Install stays at the bottom everywhere. The face is never covered.

## Motion

| When | What | Time |
|---|---|---|
| Page opens | desktop, then the game's foam opens the menu, the cursor moves | foam at 0.6 s, menu at 1.2 s |
| Menu closes | the two circles of `WipeKind::Close`, `(437,1004) r1200` and `(1396,92) r1650` | 16 frames |
| Row changes | the recorded cursor | as recorded |
| Hour changes | daylight sweeps across the glass | 0.9 s |
| Midnight | the desktop's own midnight, recorded: clocks, the strike, the dial opens on the green desktop. Until its film is there, the two rings of `night.frag` | 10 s, rings 1.5 s |
| Page opens, goes back | the recorded wipe | 1.9 s, 1.2 s; System 5.4 s, as in the game |
| Tower | the recorded climb; one ride to the top on arrival | 1.5 s a floor |
| Moon opens | a hole with the displaced edge of `night.frag` | bound to the scroll |
| Scrolling | three crests, then the menu's own sea; its words come once the water has closed | bound to the scroll |
| Hover, focus, press | the white slab shifts off its red edge | 0.25 s |

Main easing `cubic-bezier(.16, 1, .3, 1)`. With reduced motion: stills, no water movement, states change at once.

## Budget

First visit, before any input: 1.5 MB at most. Later films load when asked for or about to be seen.

Six pages have a second layer (`LAYERED`): Item, Equip, Persona, Stats, Quest and Social Link. Their film is the list (two stops),
three cards, and the list again after a card. Enter opens a card, the arrows turn to the next one, Esc goes back to the list and
then to the menu, as on the desktop.
System is cut the same way: its three cards are the tabs of Shortcuts. Config, its second line, has no film, so Enter there takes
the cursor up to Shortcuts first.
