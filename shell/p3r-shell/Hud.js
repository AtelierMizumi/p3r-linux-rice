.pragma library
// What the HUD shows, decided without drawing. Tested by shell/tests/hud.test.mjs.

const SYNODIC_DAYS = 29.530588853;
const NEW_MOON_MS = Date.UTC(2000, 0, 6, 18, 14);

/** 0 new, 0.5 full, towards 1 waning. */
function moonFraction(date) {
    const days = (date.getTime() - NEW_MOON_MS) / 86400000;
    return (((days % SYNODIC_DAYS) + SYNODIC_DAYS) % SYNODIC_DAYS) / SYNODIC_DAYS;
}

function daysToFullMoon(date) {
    const left = (((0.5 - moonFraction(date)) % 1) + 1) % 1 * SYNODIC_DAYS;
    // Within half a day of the peak tonight is the full moon, on either side of it.
    return left > SYNODIC_DAYS - 0.5 ? 0 : Math.round(left);
}

const PERIODS = {
    day: { key: "day", label: "Daytime" },
    evening: { key: "evening", label: "Evening" },
    night: { key: "night", label: "Late Night" },
    dark: { key: "dark", label: "Dark Hour" }
};

function period(date, darkHour) {
    const h = date.getHours();
    if (h === 0 && darkHour !== false)
        return PERIODS.dark;
    if (h >= 6 && h < 17)
        return PERIODS.day;
    if (h >= 17 && h < 22)
        return PERIODS.evening;
    return PERIODS.night;
}

// Vietnamese public holidays with a fixed solar date, as "month/day".
const HOLIDAYS = ["1/1", "4/30", "5/1", "9/2"];

function dayWord(date, darkHour) {
    if (period(date, darkHour).key === "dark")
        return "DARK HOUR";
    if (HOLIDAYS.indexOf((date.getMonth() + 1) + "/" + date.getDate()) !== -1)
        return "HOLIDAY";
    const d = date.getDay();
    return d === 0 || d === 6 ? "WEEKEND" : "WEEKDAY";
}

// The game keeps one blue through the day; only the Dark Hour changes it.
// `body` is the plane that carries text.
const RED = "#e8123f";
const PALETTES = {
    evening: { strip: "#081138", main: "#0a35ff", mid: "#0d1f9a", hi: "#6af8fd", dim: "#9db2e6", rim: "#9fe9ff", body: "#050a26", shadow: "#020617", red: RED },
    dark: { strip: "#04190f", main: "#0fa336", mid: "#063a1b", hi: "#a4ffac", dim: "#93c9a0", rim: "#c8ffc0", body: "#02100a", shadow: "#010a05", red: RED }
};

function palette(key) {
    return PALETTES[key] || PALETTES.evening;
}

/** Nothing open on the floor this screen shows. Before niri has answered the plain bar stays. */
function outputEmpty(workspaces, windows, output) {
    const shown = workspaces.find(w => w.is_active && (!w.output || !output || w.output === output));
    return !!shown && !windows.some(w => w.workspace_id === shown.id);
}

/** The window that stands for a floor: the one in front there, or any while niri has not said which. */
function frontWindow(workspace, windows) {
    const here = windows.filter(w => w.workspace_id === workspace.id);
    return here.find(w => w.id === workspace.active_window_id) || here[0] || null;
}

/** Width for "2F Name" on each of the `others` floors next to the `plate` of this one, when the bar is free up to `end`.
    0 stands for the number alone. The 30 are the gap `HudBar.qml` puts around a floor. */
function floorRoom(end, plate, others) {
    const room = Math.min(170, Math.floor((end - plate) / Math.max(1, others)) - 30);
    return room < 80 ? 0 : room;
}

/** What to call the program of `win`: the name in its menu entry, else the title of a nameless game, else its id made
    readable ("com.discord.libdiscord" is Discord). */
function programName(win, entryName) {
    if (!win)
        return "";
    if (entryName)
        return entryName;
    const id = win.app_id || "";
    if (win.title && (id === "" || /^steam_app_\d+$/.test(id)))
        return win.title;
    const parts = id.split(".");
    let last = parts.pop();
    const maker = parts.pop();
    if (maker && last.toLowerCase() === "lib" + maker.toLowerCase())
        last = maker;
    last = last.replace(/[-_]app$/, "").replace(/[-_]/g, " ");
    return last.charAt(0).toUpperCase() + last.slice(1);
}

/** The game's names for the parts of a day, as in its pictures. Lessons only on working days. */
function partOfDay(date, darkHour) {
    const h = date.getHours();
    if (period(date, darkHour).key === "dark")
        return "DarkHour";
    if (h >= 22 || h < 5)
        return "LateNight";
    if (h >= 17)
        return "Evening";
    if (h < 8)
        return "EarlyMorning";
    if (dayWord(date, darkHour) !== "WEEKDAY")
        return "Daytime";
    return h < 11 ? "Morning" : h < 13 ? "LunchTime" : "Afternoon";
}

/** One of the game's 30 moons: 14 is full, 29 new. */
function moonPicture(fraction) {
    return (Math.round(fraction * SYNODIC_DAYS) + 29) % 30;
}

/** How far the waves stand up, 0 at full moon to 1 at new moon. Fitted to three days of footage, all after a full moon. */
function waterLevel(fraction) {
    return Math.abs(fraction - 0.5) * 2;
}

/** Sideways offsets of the four waves; the speeds are the defaults of the game's MM_UI_Wave. */
function waveDrift(seconds) {
    return [0.09, 0.14, 0.04, 0.04].map(v => seconds * v % 1);
}

// Widths of the floor digits' pictures; they are set 6 units apart. All are 112 high, the F 67.
const DIGIT_WIDTH = [80, 55, 85, 82, 80, 82, 82, 76, 82, 83];
function floorDigits(n) {
    let x = 0;
    return String(n).split("").map(c => {
        const d = { name: c, x: x };
        x += DIGIT_WIDTH[Number(c)] + 6;
        return d;
    });
}
function floorWidth(n) {
    return String(n).split("").reduce((a, c) => a + DIGIT_WIDTH[Number(c)] + 6, 0);
}

/** Busy share between two copies of /proc/stat; -1 while there is nothing to compare. */
function cpuPercent(before, after) {
    const read = text => {
        const m = /^cpu\s+([\d ]+)/m.exec(text || "");
        if (!m)
            return null;
        const n = m[1].trim().split(/\s+/).map(Number);
        return { idle: n[3] + (n[4] || 0), all: n.slice(0, 8).reduce((a, b) => a + b, 0) };
    };
    const a = read(before), b = read(after);
    if (!a || !b)
        return -1;
    const all = b.all - a.all;
    return all <= 0 ? 0 : Math.max(0, Math.min(100, Math.round(100 * (1 - (b.idle - a.idle) / all))));
}

function memPercent(text) {
    const total = /^MemTotal:\s+(\d+)/m.exec(text || ""), free = /^MemAvailable:\s+(\d+)/m.exec(text || "");
    return total && free && Number(total[1]) > 0 ? Math.round(100 * (1 - Number(free[1]) / Number(total[1]))) : -1;
}

function vitalState(kind, value, charging) {
    if (kind === "battery")
        return value <= 20 && !charging ? "danger" : "ok";
    if (kind === "sound")
        return "ok"; // loud is no danger to the machine
    return value >= 90 ? "danger" : "ok";
}

/** Two letters for the fcitx5 input method in use. */
function imeLabel(name) {
    if (!name || name.startsWith("keyboard-"))
        return "EN";
    if (/^(lotus|unikey|bamboo)/.test(name))
        return "VI";
    if (/^(anthy|mozc|kkc|skk)/.test(name))
        return "JA";
    return name.slice(0, 3).toUpperCase();
}

/** The language of an fcitx5 input method, in its own words. */
function imeName(name) {
    const label = imeLabel(name);
    return { EN: "English", VI: "Tiếng Việt", JA: "日本語" }[label] || name;
}

/** The input methods next to `current` in fcitx5's profile, in the owner's order; `current` alone if it is in none. */
function imeItems(profile, current) {
    const now = current || "keyboard-us", groups = {};
    let items = null;
    for (const line of (profile || "").split("\n")) {
        const head = /^\[(?:Groups\/(\d+)\/Items\/\d+)?/.exec(line);
        if (head)
            items = head[1] === undefined ? null : groups[head[1]] = groups[head[1]] || [];
        else if (items && line.startsWith("Name="))
            items.push(line.slice(5).trim());
    }
    return Object.values(groups).find(g => g.indexOf(now) !== -1) || [now];
}

// Inside the strip the date is this much smaller, and moved up this many units of the game's frame.
var DATE_SHRINK = 0.42;
var DATE_LIFT = 36;

/** Upper edge, height and width of the word behind the date: the game's own at 0, whole inside the strip at 1. */
function wordPlace(tuck) {
    return [-2 + 45 * tuck, 1 - 0.2 * tuck, 1];
}

// Where the first letter begins in the picture of each word; the pictures end at the edge of the screen.
var WORD_START = { "HOLIDAY": 64, "WEEKDAY": 27, "WEEKEND": 35, "DARK HOUR": 28 };

/** Where the water behind the date begins: as far left of a short word as of a long one, and always left of the clock,
    which begins at `clock`. */
function waterLeft(word, width, clock) {
    const own = 17;
    return Math.max(own, Math.min(600 - width + WORD_START[word] - 45, clock - 16));
}

/** Which player the media keys steer: one that plays, else the one steered last, else any. */
function pickPlayer(players, last) {
    const can = players.filter(p => p && p.canControl);
    return can.find(p => p.isPlaying) || can.find(p => p.dbusName === last) || can[0] || null;
}

/** What the card says after a media key. */
function playerCard(p) {
    if (!p)
        return { title: "Nothing to play", value: "", part: 0 };
    return {
        title: [p.trackTitle, p.trackArtist].filter(t => t).join(", ") || p.identity,
        value: p.isPlaying ? "PLAYING" : "PAUSED",
        part: p.lengthSupported && p.length > 0 ? Math.max(0, Math.min(1, p.position / p.length)) : 0
    };
}

/** Whether to warn now. `said` is the last level told, 100 for none. */
function batteryStep(said, pct, discharging) {
    if (!discharging || pct < 0)
        return { said: 100, tell: false, urgent: false };
    const at = [5, 10, 20].find(l => pct <= l) || 100;
    return at < said ? { said: at, tell: true, urgent: at <= 10 } : { said: said, tell: false, urgent: false };
}

/** Seconds without input until the screens go off and until the lock, 0 for never, from the text of settings.json. */
function away(text, minute) {
    let desk = {};
    try {
        desk = JSON.parse(text).desk || {};
    } catch (e) {}
    const seconds = m => typeof m === "number" && m > 0 ? m * minute : 0;
    return { off: seconds(desk.screens_off), lock: seconds(desk.lock) };
}
