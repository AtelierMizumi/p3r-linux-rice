import QtQuick

// One picture of an atlas in one colour. `box` is [left, top, right, bottom] on the atlas.
Canvas {
    id: sprite
    required property Image atlas
    property var box: [0, 0, 1, 1]
    property color colour: "#ffffff"
    property real density: 1 // screen dots per unit, so that a scaled screen stays sharp

    readonly property real w: box[2] - box[0]
    readonly property real h: box[3] - box[1]
    width: Math.ceil(w * density)
    height: Math.ceil(h * density)
    scale: 1 / density
    transformOrigin: Item.TopLeft

    onBoxChanged: requestPaint()
    onColourChanged: requestPaint()
    onDensityChanged: requestPaint()
    Connections {
        target: sprite.atlas
        function onStatusChanged() { sprite.requestPaint(); }
    }
    onPaint: {
        const c = getContext("2d");
        c.reset();
        if (atlas.status !== Image.Ready)
            return;
        c.drawImage(atlas, box[0], box[1], w, h, 0, 0, w * density, h * density);
        c.globalCompositeOperation = "source-in";
        c.fillStyle = colour;
        c.fillRect(0, 0, width, height);
    }
}
