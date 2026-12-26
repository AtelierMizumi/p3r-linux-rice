import QtQuick
import "TitleLayout.js" as Title

// One shot of the game's title level as the pictures of build-title.py, laid over each other: sky, what stands outside, room.
Item {
    id: layers

    /// Folder of build-title.py, or empty.
    required property string dir
    required property string scene
    required property string shot
    /// Seconds of movement so far; the sky and the clouds drift with it.
    property real clock: 0
    /// Every picture is there; half a scene is never worth showing.
    readonly property bool good: dir !== "" && loaded === names.length
    readonly property var names: Title.layout.scenes[scene].layers
    property int loaded: 0

    clip: true
    Repeater {
        model: layers.dir === "" ? [] : layers.names
        Image {
            required property string modelData
            readonly property var drift: Title.layout.drift
            readonly property bool drifts: drift.layer.includes(modelData)
            readonly property real over: drifts ? Title.layout.overscan : 0
            property bool counted: false
            source: "file://" + layers.dir + "/" + layers.scene + "-" + layers.shot + "-" + modelData + ".png"
            asynchronous: true
            smooth: true
            width: (1920 + 2 * over) * layers.width / 1920
            height: layers.height
            x: (-over + (drifts ? Math.sin(layers.clock * drift.pxPerSecond / 60) * (over - 4) : 0)) * layers.width / 1920
            function count() {
                const ok = status === Image.Ready;
                if (ok !== counted) { counted = ok; layers.loaded += ok ? 1 : -1; }
            }
            onStatusChanged: count()
            Component.onCompleted: count()
            Component.onDestruction: if (counted) layers.loaded--
        }
    }
}
