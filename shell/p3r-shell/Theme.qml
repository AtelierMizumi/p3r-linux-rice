import QtQuick

QtObject {
    id: theme

    readonly property color navyBg: "#091230"
    readonly property color navyMid: "#0E2464"
    readonly property color navyDeep: "#070E24"
    readonly property color navyPanel: "#EB091230"
    readonly property color navyCard: "#CC102256"
    readonly property color white: "#FFFFFF"
    readonly property color crimson: "#FA1D49"
    readonly property color red: "#FE0000"
    readonly property color cyan: "#6AF8FD"
    readonly property color cyanDim: "#886AF8FD"
    readonly property color textLight: "#E8F6FF"
    readonly property color ink: "#050A18"

    readonly property string mainFont: "Be Vietnam Pro"
    readonly property string monoFont: "JetBrains Mono"

    function pad2(n) {
        return n < 10 ? "0" + n : "" + n;
    }

    function dateLabel(d) {
        var days = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
        return pad2(d.getMonth() + 1) + " / " + pad2(d.getDate()) + " " + days[d.getDay()];
    }

    function timeLabel(d) {
        return pad2(d.getHours()) + ":" + pad2(d.getMinutes());
    }

    function periodLabel(d) {
        var h = d.getHours();
        if (h === 0) return "DARK HOUR";
        if (h < 6) return "LATE NIGHT";
        if (h < 9) return "EARLY MORNING";
        if (h < 12) return "MORNING";
        if (h < 17) return "AFTERNOON";
        if (h < 20) return "EVENING";
        return "NIGHT";
    }

    function moonPhaseName(d) {
        // Known new moon reference: 2000-01-06 18:14 UTC; synodic month 29.53058867 days.
        var refMs = Date.UTC(2000, 0, 6, 18, 14, 0);
        var synodic = 29.53058867;
        var days = (d.getTime() - refMs) / 86400000.0;
        var phase = ((days % synodic) + synodic) % synodic;
        var frac = phase / synodic;
        if (frac < 0.04 || frac >= 0.96) return "NEW MOON";
        if (frac < 0.21) return "WAXING CRESCENT";
        if (frac < 0.29) return "FIRST QUARTER";
        if (frac < 0.46) return "WAXING GIBBOUS";
        if (frac < 0.54) return "FULL MOON";
        if (frac < 0.71) return "WANING GIBBOUS";
        if (frac < 0.79) return "LAST QUARTER";
        return "WANING CRESCENT";
    }
}
