import QtQuick
import "Hud.js" as Hud

// Colours and type. A period of the day is one set of values; changing `periodKey` fades every role together.
QtObject {
    id: theme

    property string periodKey: "evening"
    readonly property var p: Hud.palette(periodKey)
    readonly property int fadeMs: 800

    property color strip: p.strip
    property color main: p.main
    property color mid: p.mid
    property color hi: p.hi
    property color dim: p.dim
    property color rim: p.rim
    property color body: p.body
    property color shadow: p.shadow
    property color moon: p.moon
    property color moonDark: p.moonDark
    readonly property color red: p.red

    Behavior on strip { ColorAnimation { duration: theme.fadeMs } }
    Behavior on main { ColorAnimation { duration: theme.fadeMs } }
    Behavior on mid { ColorAnimation { duration: theme.fadeMs } }
    Behavior on hi { ColorAnimation { duration: theme.fadeMs } }
    Behavior on dim { ColorAnimation { duration: theme.fadeMs } }
    Behavior on rim { ColorAnimation { duration: theme.fadeMs } }
    Behavior on body { ColorAnimation { duration: theme.fadeMs } }
    Behavior on shadow { ColorAnimation { duration: theme.fadeMs } }
    Behavior on moon { ColorAnimation { duration: theme.fadeMs } }
    Behavior on moonDark { ColorAnimation { duration: theme.fadeMs } }

    readonly property color white: "#FFFFFF"
    readonly property color ink: "#050A18"
    readonly property color gold: "#FFE21F"
    readonly property color pink: "#FF5FD0"
    // Names used by the lock screen.
    readonly property color navyBg: "#091230"
    readonly property color crimson: "#FA1D49"
    readonly property color cyan: "#6AF8FD"

    // Sentences, Vietnamese included.
    readonly property string mainFont: "Be Vietnam Pro"
    readonly property string monoFont: "JetBrains Mono"
    // Titles and digits. The game's HUD uses a heavy condensed grotesque, not its text face Skip; compared with the
    // footage this is the closest free one. Without it Qt falls back to mainFont's family list.
    readonly property string titleFont: Qt.fontFamilies().indexOf("Barlow Condensed") !== -1 ? "Barlow Condensed" : mainFont

    function pad2(n) {
        return n < 10 ? "0" + n : "" + n;
    }

    function dayName(d) {
        return ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][d.getDay()];
    }

    function dateLabel(d) {
        return pad2(d.getMonth() + 1) + " / " + pad2(d.getDate()) + " " + dayName(d).toUpperCase();
    }

    function timeLabel(d) {
        return pad2(d.getHours()) + ":" + pad2(d.getMinutes());
    }

    function periodLabel(d) {
        return Hud.period(d).label.toUpperCase();
    }

    function moonPhaseName(d) {
        const f = Hud.moonFraction(d);
        if (f < 0.04 || f >= 0.96) return "NEW MOON";
        if (f < 0.21) return "WAXING CRESCENT";
        if (f < 0.29) return "FIRST QUARTER";
        if (f < 0.46) return "WAXING GIBBOUS";
        if (f < 0.54) return "FULL MOON";
        if (f < 0.71) return "WANING GIBBOUS";
        if (f < 0.79) return "LAST QUARTER";
        return "WANING CRESCENT";
    }
}
