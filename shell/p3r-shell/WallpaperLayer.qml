import QtQuick
import Quickshell
import Quickshell.Wayland

Variants {
    id: wallpaperVariants
    model: Quickshell.screens

    required property var theme
    required property string wallpaperPath

    PanelWindow {
        id: wpWin
        required property var modelData
        screen: modelData

        anchors {
            top: true
            bottom: true
            left: true
            right: true
        }
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Background
        WlrLayershell.namespace: "p3r-wallpaper"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        color: theme.navyBg

        // Fallback procedural P3R canvas so even without a PNG file the background is never grey.
        Canvas {
            anchors.fill: parent
            visible: bgImage.status !== Image.Ready
            onPaint: {
                var ctx = getContext("2d");
                var w = width;
                var h = height;
                var grad = ctx.createLinearGradient(0, 0, 0, h);
                grad.addColorStop(0.0, "#091230");
                grad.addColorStop(0.5, "#0E2464");
                grad.addColorStop(1.0, "#070E24");
                ctx.fillStyle = grad;
                ctx.fillRect(0, 0, w, h);

                ctx.fillStyle = "rgba(7, 15, 44, 0.72)";
                ctx.beginPath();
                ctx.moveTo(w * 0.36, 0);
                ctx.lineTo(w, 0);
                ctx.lineTo(w, h * 0.90);
                ctx.lineTo(w * 0.49, h * 0.78);
                ctx.closePath();
                ctx.fill();

                ctx.fillStyle = "#FA1D49";
                ctx.beginPath();
                ctx.moveTo(0, h * 0.585);
                ctx.lineTo(w * 0.215, h);
                ctx.lineTo(w * 0.200, h);
                ctx.lineTo(0, h * 0.614);
                ctx.closePath();
                ctx.fill();

                ctx.fillStyle = "#FFFFFF";
                ctx.beginPath();
                ctx.moveTo(0, h * 0.610);
                ctx.lineTo(w * 0.204, h);
                ctx.lineTo(0, h);
                ctx.closePath();
                ctx.fill();
            }
        }

        Image {
            id: bgImage
            anchors.fill: parent
            source: wallpaperPath !== "" ? ("file://" + wallpaperPath) : ""
            fillMode: Image.PreserveAspectCrop
            smooth: true
            asynchronous: false
            visible: status === Image.Ready
        }
    }
}
