import QtQuick
import "Hud.js" as Hud

// Tonight's moon. Repainted only when the phase or a colour changes.
Canvas {
    id: moon
    property real phase: 0.5
    property color lit: "#ffe94a"
    property color dark: "#0c1330"
    antialiasing: true
    onPhaseChanged: requestPaint()
    onLitChanged: requestPaint()
    onDarkChanged: requestPaint()
    onPaint: {
        const g = getContext("2d"), r = width / 2 - 0.5;
        g.reset();
        g.translate(width / 2, height / 2);
        g.fillStyle = dark;
        g.beginPath();
        g.arc(0, 0, r, 0, 2 * Math.PI);
        g.fill();
        // Lit on the right while waxing. The terminator is half an ellipse.
        g.scale(phase < 0.5 ? 1 : -1, 1);
        g.fillStyle = lit;
        litPath(g, r);
        g.fill();
    }

    // The lit shape around the origin, for a context already mirrored while waning.
    function litPath(g, r) {
        const k = Math.cos(phase * 2 * Math.PI);
        g.beginPath();
        for (let i = 0; i <= 48; i++) {
            const a = -Math.PI / 2 + Math.PI * i / 48;
            g.lineTo(Math.cos(a) * r, Math.sin(a) * r);
        }
        for (let i = 48; i >= 0; i--) {
            const a = -Math.PI / 2 + Math.PI * i / 48;
            g.lineTo(Math.cos(a) * r * k, Math.sin(a) * r);
        }
        g.closePath();
    }
}
