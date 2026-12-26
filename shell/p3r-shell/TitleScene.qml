import QtQuick
import "TitleLayout.js" as Title

// The game's title screen: PRESS ANY BUTTON over the classroom window; a key turns the camera to the classroom, where the
// password stands on the blue bar of the game's menu. Only draws: no password check and no keyboard here.
Item {
    id: root

    /// Folder of build-title.py; without it the plain colour, the words and the field remain.
    required property string dir
    required property string scene
    /// A state of Lock.js. Only the number of letters is used, never the letters.
    required property var face
    required property date now
    /// False on battery or at rest: nothing moves and nothing is redrawn.
    required property bool mayMove

    readonly property var lay: Title.layout
    readonly property bool night: scene === "night"
    readonly property bool entry: face.phase !== "title"
    readonly property bool pictured: press.good && room.good
    readonly property color blue: night ? lay.bar.color : lay.bar.dayColor
    readonly property string time: Qt.formatTime(now, "HH:mm")
    readonly property string day: Qt.locale("en_US").toString(now, "dddd d MMMM")

    signal prompted

    // 0 is the window, 1 the classroom.
    property real turn: entry ? 1 : 0
    readonly property bool turning: turn > 0 && turn < 1
    Behavior on turn {
        enabled: root.mayMove
        NumberAnimation { duration: root.lay.openMs; easing.type: Easing.InOutCubic }
    }

    // One clock for the letters and the clouds. The letters stop only while they are full.
    property real clock: 0 // seconds of movement so far; the day change goes on from the lock's
    readonly property var p: lay.prompt
    readonly property real beat: clock * 1000 % p.pulseMs
    readonly property real hold: p.pulseMs - p.outMs - p.restMs - p.inMs
    FrameAnimation {
        running: root.visible && (root.mayMove || (!root.entry && root.beat > root.hold))
        onTriggered: root.clock += Math.min(frameTime, 0.1)
    }

    component Layers: Item {
        id: layers
        required property string shot
        readonly property bool good: root.dir !== "" && loaded === names.length
        readonly property var names: root.lay.scenes[root.scene].layers
        property int loaded: 0
        clip: true
        Repeater {
            model: root.dir === "" ? [] : layers.names
            Image {
                required property string modelData
                readonly property bool drifts: root.lay.drift.layer.includes(modelData)
                readonly property real over: drifts ? root.lay.overscan : 0
                property bool counted: false
                source: "file://" + root.dir + "/" + root.scene + "-" + layers.shot + "-" + modelData + ".png"
                asynchronous: true
                smooth: true
                width: (1920 + 2 * over) * layers.width / 1920
                height: layers.height
                x: (-over + (drifts ? Math.sin(root.clock * root.lay.drift.pxPerSecond / 60) * (over - 4) : 0)) * layers.width / 1920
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

    // The pictures cover the screen whatever its shape; half a picture is never shown.
    Item {
        id: view
        readonly property real k: Math.max(root.width / 1920, root.height / 1080)
        width: 1920 * k
        height: 1080 * k
        anchors.centerIn: parent
        opacity: root.pictured ? 1 : 0

        Layers { id: press; shot: "press"; anchors.fill: parent; visible: root.turn < 1 }
        Layers { id: room; shot: "room"; anchors.fill: parent; visible: root.turn > 0 }
        ShaderEffect {
            anchors.fill: parent
            visible: root.turning && root.pictured
            property real turn: root.turn
            property real blur: 0.3 * Math.sin(Math.PI * root.turn)
            property var from: ShaderEffectSource { sourceItem: press; live: root.turning; hideSource: root.turning }
            property var to: ShaderEffectSource { sourceItem: room; live: root.turning; hideSource: root.turning }
            fragmentShader: "shaders/whip.frag.qsb"
        }
    }

    component Word: Text {
        property real spacing: -0.035
        required property real px
        font.pixelSize: px
        color: "#F0F0F0"
        font.family: "Adwaita Sans"
        font.weight: Font.ExtraBold
        font.letterSpacing: spacing * px
        renderType: Text.CurveRendering
        textFormat: Text.PlainText
    }

    // ---- the window: everything hangs on the left edge
    Item {
        id: title
        readonly property real k: Math.min(root.width / 1920, root.height / 1080)
        width: 1920
        height: 1080
        scale: k
        transformOrigin: Item.Left
        anchors.verticalCenter: parent.verticalCenter
        x: -1400 * Math.min(1, root.turn * 2)
        visible: root.turn < 0.5

        Rectangle {
            x: root.lay.bar.x; y: root.lay.bar.y; width: root.lay.bar.w; height: root.lay.bar.h
            color: root.blue
        }
        Image { id: full; source: root.dir === "" ? "" : "file://" + root.dir + "/prompt-fill.png"; asynchronous: true; visible: false }
        Image { id: thin; source: root.dir === "" ? "" : "file://" + root.dir + "/prompt-line.png"; asynchronous: true; visible: false }
        readonly property bool lettered: full.status === Image.Ready && thin.status === Image.Ready
        ShaderEffect {
            width: 1000
            height: 1080
            visible: title.lettered
            property var fill: full
            property var line: thin
            property size size: Qt.size(width, height)
            property real lean: root.p.lean
            property real upper: 250
            // From left of the first letter to where the last stripe has left the last one.
            function edge(ms, length) { return ms <= 0 ? -1000 : 50 + 1360 * Math.min(1, ms / length); }
            property real emptied: edge(root.beat - root.hold, root.p.outMs)
            property real filled: edge(root.beat - root.hold - root.p.outMs - root.p.restMs, root.p.inMs)
            fragmentShader: "shaders/prompt.frag.qsb"
        }
        Repeater {
            model: title.lettered ? [] : ["PRESS", "ANY", "BUTTON"]
            Word {
                required property string modelData
                required property int index
                text: modelData
                x: root.p.x - 12
                y: root.p.y + index * root.p.line - baselineOffset
                px: root.p.size
            }
        }
        Word {
            text: root.day
            x: root.lay.date.x; y: root.lay.date.y - baselineOffset
            px: root.lay.date.size
            font.weight: Font.Bold
        }
        Word {
            text: root.time
            x: root.lay.clock.x; y: root.lay.clock.y - baselineOffset
            px: root.lay.clock.size
            spacing: -0.05
        }
        MouseArea {
            x: root.p.x; y: root.lay.bar.y; width: 760; height: root.lay.bar.h
            cursorShape: Qt.PointingHandCursor
            onClicked: root.prompted()
        }
    }

    // ---- the classroom: everything hangs on the right edge
    Item {
        id: menu
        readonly property var f: root.lay.field
        readonly property var c: root.lay.roomClock
        readonly property real come: Math.max(0, Math.min(1, (root.turn - 0.55) / 0.45))
        width: 1920
        height: 1080
        scale: title.k
        transformOrigin: Item.Right
        anchors.verticalCenter: parent.verticalCenter
        x: root.width - 1920 + (1 - come) * 700
        visible: come > 0

        // The clock floats where the game has its logo, leaning like it.
        Item {
            x: menu.c.x; y: menu.c.y
            transform: Matrix4x4 { matrix: Qt.matrix4x4(1, 0, 0, 0, menu.c.lean, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
            Word {
                id: big
                text: root.time
                y: -baselineOffset
                px: menu.c.size
                spacing: -0.055
                color: "#EAF4FF"
                style: Text.Outline
                styleColor: root.night ? "#405AA0FF" : "#4078AAFF"
            }
            Rectangle {
                x: 6; y: 30; width: big.width - 10; height: 52
                color: "#28D2FA"
                Word {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    text: root.day
                    px: 42
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: 20
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    color: "#062A6E" // white on this cyan is too pale to read
                }
            }
        }

        Word {
            text: "PASSWORD"
            x: menu.f.right - width
            y: menu.f.y - 16 - baselineOffset
            px: menu.f.size
            spacing: -0.05
            color: "white"
            style: Text.Raised
            styleColor: "#66000A3C"
        }
        Rectangle {
            x: menu.f.x; y: menu.f.y; width: menu.f.w + 700; height: menu.f.h
            color: root.face.error ? menu.f.errorColor : root.blue
            Row {
                anchors.verticalCenter: parent.verticalCenter
                x: menu.f.right - menu.f.x - width
                spacing: 12
                Repeater {
                    model: Math.min(14, root.face.text.length)
                    Rectangle {
                        width: 18; height: 34
                        color: "white"
                        antialiasing: true
                        transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.26, 0, 4, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
                    }
                }
            }
            Rectangle {
                visible: root.face.phase === "entry" && root.face.text === ""
                x: menu.f.right - menu.f.x - 5
                anchors.verticalCenter: parent.verticalCenter
                width: 5; height: 44
                color: "white"
            }
        }
        Text {
            text: root.face.message
            visible: text !== ""
            width: 900
            x: menu.f.right - width
            y: menu.f.y + menu.f.h + 14
            horizontalAlignment: Text.AlignRight
            wrapMode: Text.Wrap
            maximumLineCount: 2
            textFormat: Text.PlainText // PAM's words, not ours
            color: "white"
            style: Text.Outline
            styleColor: "#CC000A3C"
            font.family: "Be Vietnam Pro"
            font.pixelSize: 30
            font.weight: Font.DemiBold
        }
    }
}
