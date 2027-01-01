import QtQuick
import "Hud.js" as Hud

// The date as the game shows it in its top right corner, cut from the owner's copy by scripts/build-hud.py.
// Positions are the game's own, in a 1920 x 1080 frame whose right edge is this item's right edge.
// `tuck` 0: the game's size on a bare desktop; 1: the lower part of the same picture, small, inside the strip.
Item {
    id: date
    required property string art
    required property date now
    property bool darkHour: true
    property real tuck: 0
    property int stripHeight: 56
    property bool moving: true
    readonly property string part: Hud.partOfDay(now, darkHour)
    readonly property bool dark: part === "DarkHour"
    readonly property real k: 1 - Hud.DATE_SHRINK * tuck
    signal clicked()

    width: 920
    height: 170 + (stripHeight - 170) * tuck
    clip: true
    property real seconds: 0

    // The game's water never rests; thirty steps a second look the same here and cost half.
    Timer {
        interval: 33
        repeat: true
        running: date.moving
        onTriggered: date.seconds += 0.033
    }

    component Pic: Image {
        property string name
        source: name === "" ? "" : "file://" + date.art + "/" + name + ".png"
        smooth: true
        mipmap: true
    }

    Item {
        id: frame // (0, 0) is the game's (1320, 0)
        x: date.width - 600 * date.k
        y: -Hud.DATE_LIFT * date.k * date.tuck
        width: 600
        height: 170
        scale: date.k
        transformOrigin: Item.TopLeft

        Pic { x: -276; name: "shade"; opacity: 1 - date.tuck }
        Pic { x: -276; name: date.dark ? "brush-green" : "brush-blue"; opacity: 0.3 * (1 - date.tuck) }

        Pic { id: forms; name: "forms"; visible: false }
        Pic { id: masks; name: "masks"; visible: false }
        Pic { id: edges; name: "edges"; visible: false }
        Pic { id: warp; name: "warp"; visible: false }
        Pic { id: word; readonly property string says: Hud.dayWord(date.now, date.darkHour); name: "word-" + says.replace(" ", ""); visible: false }
        component Tiled: ShaderEffectSource { live: false; wrapMode: ShaderEffectSource.Repeat; visible: false }
        Tiled { id: formsTile; sourceItem: forms }
        Tiled { id: masksTile; sourceItem: masks }
        Tiled { id: edgesTile; sourceItem: edges }
        Tiled { id: warpTile; sourceItem: warp }

        ShaderEffect {
            anchors.fill: parent
            property var forms: formsTile
            property var masks: masksTile
            property var edges: edgesTile
            property var warp: warpTile
            property var word: word
            property real wordWidth: word.implicitWidth
            property real shore: Hud.waterLeft(word.says, wordWidth, clock.x)
            property real level: Hud.waterLevel(Hud.moonFraction(date.now))
            readonly property var run: Hud.waveDrift(date.seconds)
            property vector4d drift: Qt.vector4d(run[0], run[1], run[2], run[3])
            property vector2d stir: Qt.vector2d(date.seconds * 0.5 % 1, date.seconds * 0.05 % 1)
            readonly property var at: Hud.wordPlace(date.tuck)
            property vector3d place: Qt.vector3d(at[0], at[1], at[2])
            property color base: date.dark ? Qt.rgba(0.02, 0.49, 0.03, 1) : Qt.rgba(0.035, 0.13, 0.87, 1)
            property color font: date.dark ? Qt.rgba(0.27, 0.88, 0.08, 1) : Qt.rgba(0.05, 0.48, 0.86, 1)
            property color back: date.dark ? Qt.rgba(0.065, 0.40, 0.09, 1) : Qt.rgba(0.098, 0.106, 0.38, 1)
            Behavior on base { ColorAnimation { duration: 800 } }
            Behavior on font { ColorAnimation { duration: 800 } }
            Behavior on back { ColorAnimation { duration: 800 } }
            fragmentShader: "shaders/tide.frag.qsb"
        }

        Pic { x: 413; y: 8; name: "moon-" + Hud.moonPicture(Hud.moonFraction(date.now)) }
        readonly property int day: date.now.getDate()
        Pic { x: 164; y: 31; name: "month-" + (date.now.getMonth() + 1) }
        Pic { x: 268; y: 31; name: frame.day > 9 ? "day-" + Math.floor(frame.day / 10) : "" }
        Pic { x: 308; y: 31; name: "day-" + frame.day % 10 }
        Pic { x: 351; y: 35; name: "plate-" + (date.now.getDay() === 6 ? "sat" : date.now.getDay() === 0 ? "sun" : "day") }
        Pic { x: 354; y: 37; name: "week-" + date.now.getDay() }
        Pic { id: time; x: 408 - width; y: 96; name: "time-" + date.part }

        // The game has no clock. This one uses its small digits and stands where the line has room.
        Row {
            id: clock
            anchors.right: time.left
            anchors.rightMargin: 9
            y: 99
            component Digit: Pic { property int n; name: "small-" + n; width: 22; height: 37 }
            Digit { n: Math.floor(date.now.getHours() / 10) }
            Digit { n: date.now.getHours() % 10 }
            Item {
                width: 9
                height: 37
                Rectangle { x: 2; y: 9; width: 5; height: 5 }
                Rectangle { x: 2; y: 20; width: 5; height: 5 }
            }
            Digit { n: Math.floor(date.now.getMinutes() / 10) }
            Digit { n: date.now.getMinutes() % 10 }
        }
    }
    MouseArea {
        x: frame.x
        width: 600 * date.k
        height: 140 * date.k
        cursorShape: Qt.PointingHandCursor
        onClicked: date.clicked()
    }
}
