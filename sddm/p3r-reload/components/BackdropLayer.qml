import QtQuick

Item {
    id: backdropRoot
    property string backgroundSource: ""
    property string watermarkText: "SYSTEM"
    property string fontFamily: "Be Vietnam Pro"
    property real uiScale: 1.0

    // Deep P3R navy gradient background (zero runtime animation when idle)
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#091230" }
            GradientStop { position: 0.48; color: "#0E2464" }
            GradientStop { position: 1.0; color: "#08143A" }
        }
    }

    // Optional owner-selected background image underneath a dark translucent navy wash
    Image {
        id: customBg
        anchors.fill: parent
        visible: backdropRoot.backgroundSource !== "" && status === Image.Ready
        source: backdropRoot.backgroundSource
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: true
    }

    Rectangle {
        anchors.fill: parent
        visible: customBg.visible
        color: "#09163C"
        opacity: 0.58
    }

    // Procedural geometric P3R backdrop: translucent deep-blue diagonal arc + crisp white left-bottom shard
    Canvas {
        id: geoCanvas
        anchors.fill: parent
        antialiasing: true
        renderStrategy: Canvas.Cooperative

        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()

        onPaint: {
            var ctx = getContext("2d");
            var w = width;
            var h = height;
            if (w <= 0 || h <= 0) return;

            ctx.clearRect(0, 0, w, h);

            // Subtle dark navy sweeping wedge on the right/center stage (frame 7200 silhouette feel)
            ctx.fillStyle = "rgba(8, 17, 50, 0.72)";
            ctx.beginPath();
            ctx.moveTo(w * 0.30, 0);
            ctx.lineTo(w, 0);
            ctx.lineTo(w, h * 0.86);
            ctx.lineTo(w * 0.44, h * 0.72);
            ctx.closePath();
            ctx.fill();

            // Thin diagonal cyan accent line cutting behind the login column
            ctx.strokeStyle = "rgba(106, 248, 253, 0.22)";
            ctx.lineWidth = Math.max(1.5, 2.0 * backdropRoot.uiScale);
            ctx.beginPath();
            ctx.moveTo(w * 0.22, h);
            ctx.lineTo(w * 0.74, 0);
            ctx.stroke();

            // Crimson outer edge accent sliver on the left slab boundary
            ctx.fillStyle = "#FA1D49";
            ctx.beginPath();
            ctx.moveTo(0, h * 0.20);
            ctx.lineTo(w * 0.435, h);
            ctx.lineTo(w * 0.422, h);
            ctx.lineTo(0, h * 0.225);
            ctx.closePath();
            ctx.fill();

            // Crisp white lower-left diagonal slab (matches SYSTEM frame 7200 polarity)
            ctx.fillStyle = "#FFFFFF";
            ctx.beginPath();
            ctx.moveTo(0, h * 0.22);
            ctx.lineTo(w * 0.426, h);
            ctx.lineTo(0, h);
            ctx.closePath();
            ctx.fill();

            // Subtle floating P3R shard accents
            ctx.fillStyle = "rgba(106, 248, 253, 0.14)";
            ctx.beginPath();
            ctx.moveTo(w * 0.56, h * 0.14);
            ctx.lineTo(w * 0.61, h * 0.11);
            ctx.lineTo(w * 0.59, h * 0.16);
            ctx.closePath();
            ctx.fill();

            ctx.fillStyle = "rgba(250, 29, 73, 0.28)";
            ctx.beginPath();
            ctx.moveTo(w * 0.39, h * 0.74);
            ctx.lineTo(w * 0.43, h * 0.72);
            ctx.lineTo(w * 0.41, h * 0.78);
            ctx.closePath();
            ctx.fill();
        }
    }

    // Giant black rotated watermark ("SYSTEM") anchored cleanly along the bottom-left white slab
    Text {
        x: Math.round(28 * backdropRoot.uiScale)
        y: parent.height - Math.round(395 * backdropRoot.uiScale)
        text: backdropRoot.watermarkText
        font.family: backdropRoot.fontFamily
        font.pixelSize: Math.round(118 * backdropRoot.uiScale)
        font.weight: Font.Black
        font.letterSpacing: -3 * backdropRoot.uiScale
        color: "#000000"
        rotation: 29
        transformOrigin: Item.TopLeft
    }
}
