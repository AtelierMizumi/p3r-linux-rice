# Domain Glossary

Canonical domain terminology for `p3r-desktop-fresh`.

## Camp Overlay
The full-screen Wayland layer-shell menu surface hosted by `p3r-daemon` above active windows. It remains hidden and consumes zero render frames until toggled by the user.

## Camp Backdrop
The live desktop screenshot transformed through the cobalt monochrome curve, Laplacian ink edge pass, and animated water-wave and caustic layers (`RT_BackdropFinal`).

## Hero Stage
The offscreen 3D character render of Makoto Yuki (`PC0051`) featuring toon shading, eyes, inward-normal ink outline, diagonal clip boundary, hero fade mask, and hard drop shadow (`RT_Hero`).

## Stencil Cutout Label
A selected menu entry rendered in two contrasting colors split cleanly along the white cursor wedge boundary: black outside the wedge and crimson-red inside the wedge.

## Motion Budget
The active animation pacing policy while the Camp Overlay is visible (`Full`, `Balanced`, or `Reduced`). All modes drop to zero frame submissions when the overlay is hidden.

## Navigation Profile
A named keyboard mapping layer (`DesktopErgonomic` or `P3rGame`) that governs how physical keys map to menu navigation intents, quick jumps, and text search.

## Deep-Link Command
An IPC command (`show <screen>` or `toggle <screen>`) that opens the Camp Overlay directly onto a target screen instead of Root.

## Root Sub-Screen
One of the nine dedicated daily-driver desktop screens opened from the Root menu (`SKILL`, `ITEM`, `EQUIP`, `PERSONA`, `STATS`, `QUEST`, `SOCIAL LINK`, `CALENDAR`, `SYSTEM`).
