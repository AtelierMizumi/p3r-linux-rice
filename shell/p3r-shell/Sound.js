.pragma library

// Volume of the message sound for pw-play from the menu's settings file (Config, Sound: "Message sound",
// else "Menu sounds", 0 to 100), as loud as the cues of the menu (audio.rs). The game's own file is 8.6 dB hotter than the chime.
function chimeVolume(settings, own) {
    let percent = 40;
    try {
        const s = JSON.parse(settings);
        const p = [s.message_sound, s.menu_sound].find(v => typeof v === "number" && v >= 0);
        if (p !== undefined)
            percent = Math.min(100, p);
    } catch (e) {}
    return Math.min(1, 0.4 * Math.pow(percent / 100, 2) * (own ? 0.36 : 0.97));
}
