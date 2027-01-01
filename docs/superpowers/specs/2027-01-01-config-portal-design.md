# Config as the one place for lasting settings

Status: approved on 2027-01-01. Part 1 is built; parts 2 and 3 wait until the owner has seen it.

## Why

Config repeats what other pages do better: volume and brightness (Equip), Wi-Fi (Social Link), power profile (Stats). What only
it offers is thin: seven lines about input, two about being away. The owner wants a detailed portal for nearly every behaviour
of the computer, that really works, with previews as in large games, and nothing that is there for show.

## Goals

- Every lasting choice the session can make without a password is a line in Config.
- Every line works at once, says what it does, shows its effect, and can go back to its default.
- Nothing can be changed in two places, other than the switch of the night light, which is one value on both pages.

## Not goals

- Anything that needs root: lid switch, boot, users, packages. Config does not show such lines.
- Wi-Fi, Bluetooth, VPN, the volume of now, the brightness of now, the power profile of now. They are daily acts and stay on
  Equip, Social Link and Stats.
- KDE's own settings, and the Mizu session's files.

This would be a failure: a line that changes nothing, a preview that shows something other than what will happen, or
decoration that is not the game's and not said to be ours.

## What the game does

`DT_ConfigContents` holds 45 entries: five groups (Game System, Sound, Graphics, Display, Key Configuration) and their lines.
Every entry has a name and a sentence, shown on the "Info" line. The game has two previews: a classroom picture under the
brightness curve (`T_UI_Camp_Config_Brightness`, `MM_ConfigBrightnessPreview`) and an equalizer that moves
(`MI_UI_Configuration_Equalizer01` to `03`). Our footage opens no group, so where the previews stand is not known: their place
here is ours.

From other games we take: a picture that follows the chosen line (Gears Tactics), a countdown before a screen mode is kept
(Equip has it already), a mark on what differs from the default, and saving at once instead of an Apply button.

## Approaches

| Way | For | Against |
|---|---|---|
| **A. One deep portal with preview** (chosen by the owner) | One home for each setting | The most work; done in three parts |
| B. Only remove what is double | Quick | Leaves Config nearly empty |
| C. Open other settings programs | Little code | Leaves the look of the rice, and few exist for niri |

## The page

Rebuilt on 2027-01-01, after the owner found the first form unprofessional beside KDE, GNOME and COSMIC. It has the build of
their settings, in the letters and colours of the game:

```
 CONFIG            Mouse & touchpad
                   Touchpad
 Menu             | Pointer speed        ====|====   Normal |
 Sound            | Natural scrolling                  (on) |   Makoto,
 Displays         |  Content follows your fingers           |   further
|Mouse & touchpad | Scroll with       [Two fingers| Edge ]  |   right
 Keyboard          Mouse
 Power            | Pointer speed        ====|====   Normal |
```

- The pages and the chosen page are always both there. Enter or Right goes into the page, Esc back to the list.
- One kind of line: name, a short description under it where the name does not say enough, the control at one right edge.
- Four controls: track with its number, switch, two or three values side by side, and a list that opens.
- Del sets the default, and is named only where the value differs from it. Tab goes to the next page.
- What waits for another line (the hours of a night light that is off) or is set in `niri.kdl` is grey and says why.
- Previews only where something can be judged or tried: the classroom, what is playing, a field for a held key with the letters of
  the layout. A picture for every line was tried and dropped: it explained what the names say already.

## Groups and lines

The names on the page are Menu (Desktop), Displays (Screens), Mouse & touchpad and Keyboard (Input), Power (Away). Previews of
later parts follow the rule above, not this table.

| Group | Lines | Preview |
|---|---|---|
| **Desktop** | Motion of the menu, live screen behind the menu | The menu itself |
| **Windows** | Gap, focus line width, slanted corners, shadow, speed of animations, centre the chosen column, width of new windows, focus follows the mouse | Three small windows drawn with the same numbers |
| **Sound** | Menu sound, sound of a message, step of the volume keys | The game's equalizer, moved by what is playing |
| **Screens** | Warmth at night, from and until, variable refresh rate for each screen, step of the brightness keys | The classroom picture, tinted by the chosen warmth |
| **Input** | The seven lines of today, scroll speed, two-finger or edge scrolling, left-handed mouse, Num Lock, keyboard layout | A field to try the pointer, the wheel and a held key |
| **Messages** | Time on the screen, quiet hours, text on the lock screen | A sample message at its real place |
| **Away** | Screens off after, lock after, sleep after, each on battery and on the charger; profile on battery and on the charger | A time line: dim, lock, sleep |
| **Apps** | Browser, files, terminal, pictures, video, PDF, text; which programs start with the session | Icon and name of the choice |
| **Keys** | Opens the Shortcuts page | None |

"Try it" fields and the time line are ours, not the game's.

### What moves

| Today in Config | Then |
|---|---|
| Volume, mute, output | Equip, Audio |
| Brightness, list of screens | Equip, Displays |
| Motion | Config only; it leaves Equip |
| Wi-Fi, "More" | Social Link; "More" becomes its last line |
| Power profile of now | Stats |

The menu's own sound leaves Equip for Config. The switch of the night light is on both, as one value: on Equip for daily use, here above its hours and strength.
`p3r-daemon show audio|display|network|power|input` keeps working and opens the page that has the thing now.

## How it works

**One table.** Each setting is one entry: id, group, name, sentence, kind (switch, range, choice, time, list), default, and
where it is kept. Drawing, keys, mouse, marks and resetting read the table, so that a new setting is one entry and its effect.

**Kept in** `~/.config/p3r-desktop/settings.json`, as now. Values of the old `desk` block are read on.

**Effects:**

| Where | How |
|---|---|
| niri | `input.kdl` as now, and a new `look.kdl`, both included before the owner's `niri.kdl`. niri loads them again by itself |
| Menu and shell | They read `settings.json`; the shell watches it already |
| Default programs | `xdg-mime default`, one call for each kind of file |
| Programs at login | The entries of `~/.config/autostart`; off writes `Hidden=true`, and nothing is deleted |
| Profile on battery or charger | The PowerProfiles service, when the plug changes |

**niri files are checked first.** A new file is written beside the old one, `niri validate` reads it, and only then does it
take the old one's place. When it is refused, the old one stays and the line says why.

**The owner's file has the last word.** When `niri.kdl` sets the same thing, the line shows "Set in niri.kdl" and cannot be
changed, instead of a switch without effect.

**Programs at login** of the owner start from the dotfiles script `apps-start`, which both desktops share. Config lists only
`~/.config/autostart` and says so; it never edits that script.

**A value that cannot be read** shows "Not available" and the reason, without hiding the other lines.

## To settle while planning

Each is checked on niri 26.04 before its line is built. A line that fails the check is left out, not shown dead.

- niri 26.04 accepts all of the planned lines in an included file (`niri validate`, 2027-01-01). Whether each wins over the
  session's own is still to be seen in an isolated session. Window rules are added, not merged, and single animations are
  replaced whole: speed therefore goes through `slowdown`, which leaves our slanted opening alone.
- Variable refresh rate goes through the code that keeps screens today (`displays.rs`), not through a second `output` block.
- Warmth is set by the menu through `wlsunset` (`displays.rs`); its hours and strength are added there, so it has one owner.
- "Screens off" and "lock" are two idle watchers of the shell (`shell.qml`). Battery or charger has to be known there.
- Quiet is a switch of the shell, on by itself in the Dark Hour. Quiet hours are a third reason beside those two.

## In three parts

Each can be used by itself and is shown to the owner before the next.

1. **The frame:** table, preview, marks, Del, scrolling; Input, Sound, Screens; everything double removed.
2. **The desktop:** Desktop, Windows, Messages.
3. **The computer:** Away, Apps, Keys.

## Done when

- A test goes through the table: each entry has a sentence, a default inside its range, and an effect that a stubbed run sees.
- A test finds no command that two pages offer, other than those listed as staying.
- Every generated niri file passes `niri validate`, at both ends of every range.
- Pictures of every group are looked at, at 1080p, 16:10 and 4K, beside the game's Config frame.
- Each line is changed once in an isolated session and its effect seen; what only the owner's hardware can show is listed.
- The frame time stays within the menu's budget with a preview moving.
