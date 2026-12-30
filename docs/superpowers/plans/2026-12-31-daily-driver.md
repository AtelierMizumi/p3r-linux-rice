# Daily driver: network in sight, sharp keys, the evoker, frame time, desktop gaps

Status: waiting for the owner's approval. Each step lands on its own, so stopping after any of them leaves a working desktop.

## Why

On 2026-12-30 the owner graded a Docker project on this desktop and could neither see nor control Wi-Fi and WARP.
Their words: easy to use, easy to configure, every small thing adjustable, no change of behaviour from optimising.

## What was measured (2026-12-30 and 31)

| Finding | Evidence |
|---|---|
| Wi-Fi never dropped between 13:09 and 15:40; WARP's tunnel did | NetworkManager log: `wlan0` 0 changes; `CloudflareWARP` came up 17 times; 1100 s of 9070 s without full internet |
| 11 of the drops are WARP's own `InternalTunnelError`, 1 manual, the rest around `SettingsChanged` | `warp-svc` journal |
| Nothing on the desktop shows this | no WARP code, no Wi-Fi state in the bar, no StatusNotifier host, so the icon of `warp-taskbar` has nowhere to go |
| Social Link lists the tunnel as an ordinary connection | `read_links` leaves out only `bridge`, `loopback`, `veth`; "Disconnect" there asks NetworkManager, not WARP |
| Key names are jagged | the guide row is triangles under 4x MSAA, on fractional pixels, with 2.5 px rings and six offset copies as an edge |
| The evoker is too pale | asset `FillColor` (0.337, 0.410, 0.568) shown directly is (86, 105, 145); the game shows (85, 103, 143); ours (150, 164, 196). It is encoded to sRGB once too often |
| The notches at the lower left of its grip | they are in the mesh, also without the outline. In the game the dark fill and near-black line hide them; ours has a pale fill and a grey line |
| The cuff that ends in the water | the same in the game (footage 330, 480): the jacket is painted with the water. Not a fault |
| Idle cost is already low | shell 0.47 % of a core with its children, daemon 0 % |
| Menu frames are too slow for the screens | 9 to 15 ms by the benchmark of 2026-12-28; 144 Hz needs 6.9, 120 Hz 8.3. Makoto and water take 3.4 |

Not proven: that WARP's drops broke the Docker deployment. A second suspect is the MTU: WARP 1300, Docker's networks 1500.

## Steps

### 1. Network in sight and in hand
- Bar: Wi-Fi name and strength, WARP state. Three troubles read differently: no Wi-Fi, Wi-Fi without internet, WARP reconnecting.
  On a bare desktop it hides like the other readings unless something is wrong.
- Fed by events: `Quickshell.Networking` and `warp-cli --listen status` (check first that it streams), not the 15 s poll.
- One message when trouble lasts longer than 5 s and one when it ends; never one per drop.
- Social Link: a WARP row (connect, disconnect, reason of the last drop); the raw tunnel leaves the list of connections.
- `Super+W` opens Social Link. Terms of WARP are never accepted on the owner's behalf.
- Tray: `Quickshell.Services.SystemTray` with working menus, folded behind one button.
- Recheck the room of floor names and call-outs at 1366, 1920 and 3440 px.
- Tests: stub `nmcli` and `warp-cli`. The live Wi-Fi and WARP are never touched.

### 2. Sharpness and the evoker
- Guide row: rasterised once per text at the screen's own resolution with full coverage, cached, drawn 1:1 on whole pixels.
- Behind the guide row the window text of the live backdrop is calmed, so names are read against one tone.
- `CaFiOp` fills and the outline colour go out as the asset has them. Then compare the grip with footage 330 and 480 at 6x;
  only if notches still show, widen the line there.
- Test on colour: fill within 3 of the game's 8-bit value. Pictures checked at 1:1 from a real `p3r-daemon capture`.

### 3. Frame time, same picture
- Profile first; about 6 to 11 ms per frame are outside Makoto and water. Suspects: scene lists and glyph lookups rebuilt every frame.
- Goal: under 8.3 ms on every page at 1080p. Guard: pictures before and after are identical, except step 2's.
- Shell: keep windows from niri's event stream instead of starting `niri msg` twice per focus change; PipeWire and UPower
  events instead of the 15 s shell script.

### 4. Desktop gaps, quick ones
Media keys and a player card (MPRIS), battery low warning, choice of microphone, WARP and Wi-Fi keys on the Shortcuts page.

### 5. Desktop gaps, larger
Touchpad, mouse and keyboard page; key editor; removable drives; idle screen-off and lock (off by default); screen recording;
hidden and 802.1X networks and DNS through Plasma's own network settings, already installed.

## Rules
- Test first. `cargo test`, the shell tests and the nested tests in parallel groups. Nested sessions only through the repo's scripts.
- New bar pieces use the game's own art; anything invented is called invented.
- Local commits per step on `feat/daily-driver`, no push. The owner installs.
- Docker: only a throwaway container on its own network, to test the MTU. Running stacks and `daemon.json` stay as they are.
