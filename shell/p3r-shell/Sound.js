.pragma library

// Volume of the message sound for pw-play from the menu's settings file ("Menu sounds" on the Equip screen, 0 to 100),
// as loud as the cues of the menu (audio.rs). The game's own file is 8.6 dB hotter than the chime.
function chimeVolume(settings, own) {
    let percent = 40;
    try {
        const p = JSON.parse(settings).menu_sound;
        if (typeof p === "number" && p >= 0)
            percent = Math.min(100, p);
    } catch (e) {}
    return Math.min(1, 0.4 * Math.pow(percent / 100, 2) * (own ? 0.36 : 0.97));
}
