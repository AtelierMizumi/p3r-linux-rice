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

// One set of roles per period. `body` is the plane that carries text; `deep` and `lit` colour the water.
const RED = "#e8123f";
const PALETTES = {
    day: { strip: "#0a3f86", main: "#1693ff", mid: "#0b4c9c", hi: "#9ff6ff", dim: "#b9d8ff", rim: "#c9f6ff", body: "#06204a", shadow: "#021028", red: RED, deep: "#0a78e6", lit: "#c2fbff", moon: "#ffffff", moonDark: "#2a7fd6" },
    evening: { strip: "#081138", main: "#0a35ff", mid: "#0d1f9a", hi: "#6af8fd", dim: "#9db2e6", rim: "#9fe9ff", body: "#050a26", shadow: "#020617", red: RED, deep: "#002ef2", lit: "#59f2ff", moon: "#f7fbff", moonDark: "#1238c8" },
    night: { strip: "#050a22", main: "#1b34a8", mid: "#0a1552", hi: "#7fd3ee", dim: "#8d9cc8", rim: "#93bfe0", body: "#030716", shadow: "#01030c", red: RED, deep: "#04154f", lit: "#2f7fb4", moon: "#e6effa", moonDark: "#14275f" },
    dark: { strip: "#04190f", main: "#0fa336", mid: "#063a1b", hi: "#a4ffac", dim: "#93c9a0", rim: "#c8ffc0", body: "#02100a", shadow: "#010a05", red: RED, deep: "#004d21", lit: "#73ff73", moon: "#eaffa0", moonDark: "#0b3b1c" }
};

function palette(key) {
    return PALETTES[key] || PALETTES.evening;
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
    return value >= 90 ? "danger" : "ok";
}
