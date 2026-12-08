# ADR 0004: Ergonomic Desktop-First Navigation, Pointer Support, and IPC Deep-Links

Date: 2026-12-03. Status: **accepted**.

## Context
Through M6, `p3r-daemon` mapped keys strictly from `DefaultInput.ini` (`W/A/S/D`, `SpaceBar`, `L` as Cancel) plus basic arrow keys, lacked quick-jump shortcuts, lacked mouse pointer support (`wl_pointer`), and only accepted `show`/`hide`/`toggle`/`quit` over IPC. On a daily-driver Linux desktop, users expect Vim-style navigation (`j/k/h/l`), single-key `1–9` jumps, instant `/` search, `Ctrl+J/K/N/P/U/W` & `Tab` inside search, mouse hover/click/scroll, and direct compositor hotkeys (e.g., `Super+D` directly to `SKILL`).

## Decision
Adopt `DesktopErgonomic` as the default `Navigation Profile` with full `wl_pointer` hit-testing and screen-targeted `Deep-Link Command` IPC (`show/toggle <screen>`), while preserving `P3rGame` (`DefaultInput.ini`) as a first-class selectable profile in `keybindings.json`.

## Consequences
- **Positive:** Immediate ergonomic productivity for Linux desktop users without losing authentic P3R controller/PC game keybindings for users who prefer `P3rGame`.
- **Negative / Trade-off:** `Screen::Skill` and text-input modals must carefully separate `Ctrl+*` / non-printable navigation intents from `fcitx5` IME preedit composition.
