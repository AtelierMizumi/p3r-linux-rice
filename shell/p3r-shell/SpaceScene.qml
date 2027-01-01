import QtQuick
import QtQuick.Effects
import "Hud.js" as Hud
import "Space.js" as Space

// The picture of the Space screen, in the game's 1920x1080 units. The scenery fills any screen from its right edge; the
// list stays at the left and the name of the floor at the right.
Item {
    id: root
    required property string art
    required property var floors
    required property int chosen
    required property int pick
    required property date nowDate
    signal floorPressed(int id)
    signal stepped(int by)

    readonly property int count: floors.length
    readonly property int at: Space.at(floors, chosen)
    readonly property var floor: at >= 0 ? floors[at] : null
    readonly property var front: floor && floor.windows[Math.min(pick, floor.windows.length - 1)] || null
    readonly property bool calls: !!floor && floor.calls
    readonly property string program: front ? programs.nameOf(front) : ""
    readonly property string bigName: (program || (floor ? floor.number + "F" : "")).toUpperCase()
    readonly property bool ready: sky.status === Image.Ready && moon.status === Image.Ready && tower.status === Image.Ready && atlas.status === Image.Ready

    property int first: 0
    onAtChanged: first = Space.firstShown(first, at, count)
    onCountChanged: first = Space.firstShown(first, at, count)

    // The view climbs with the chosen floor; the tower goes dark and lights up again where it stops.
    property real climb: Space.climb(at, count)
    Behavior on climb { enabled: root.ready; NumberAnimation { duration: 750; easing.type: Easing.OutCubic } }
    readonly property real cam: climb * 3093
    readonly property real high: Math.min(1, cam / 2008)
    property real lit: 1
    property real plate: 1
    readonly property real plateIn: 1 - Math.pow(1 - plate, 3)
    property real clock: 0
    NumberAnimation on clock { from: 0; to: 3600; duration: 3600000; loops: Animation.Infinite }
    onChosenChanged: if (ready) change.restart()
    ParallelAnimation {
        id: change
        SequentialAnimation {
            NumberAnimation { target: root; property: "lit"; to: 0; duration: 100 }
            PauseAnimation { duration: 200 }
            NumberAnimation { target: root; property: "lit"; to: 1; duration: 450 }
        }
        NumberAnimation { target: root; property: "plate"; from: 0; to: 1; duration: 330 }
    }

    Programs { id: programs }
    FontLoader { id: amrys; source: "file://" + root.art + "/Amrys-Medium.otf" }

    component Art: Image {
        property string name
        source: "file://" + root.art + "/" + name + ".png"
        asynchronous: true
        smooth: true
    }
    // One cell of a picture that holds several side by side.
    component Cell: Item {
        property string name
        property int cell: 0
        property int step: width + 1
        clip: true
        Art { name: parent.name; x: -parent.cell * parent.step }
    }

    // ---- scenery
    Item {
        id: view
        readonly property real k: Math.max(root.width / 1920, root.height / 1080)
        width: 1920
        height: 1080
        scale: k
        transformOrigin: Item.TopLeft
        x: root.width - 1920 * k
        y: (root.height - 1080 * k) / 2

        Art { id: sky; name: "sky"; width: 1920; height: 1080 }
        Item {
            x: 128
            y: -397 + 160 * root.high
            width: moon.width
            height: moon.height
            readonly property var shade: Space.moonShade(Hud.moonFraction(root.nowDate))
            id: night
            Art { name: "moon-dark"; anchors.fill: parent }
            Art { id: moon; name: "moon"; visible: night.shade.picture === 0 }
            Item {
                id: shade
                anchors.fill: parent
                visible: false
                layer.enabled: true
                Art { name: "shade-" + Math.max(1, Math.min(7, night.shade.picture)); mirror: night.shade.flip; anchors.fill: parent }
            }
            MultiEffect {
                anchors.fill: parent
                visible: night.shade.picture > 0 && night.shade.picture < 8
                source: moon
                maskEnabled: true
                maskSource: shade
                maskThresholdMin: 0.5
                maskSpreadAtMin: 1
            }
        }
        // The game's own clouds: place, size, colour, strength, picture, speed, and whether it is light.
        Repeater {
            model: [
                [-250, -235, .6, .5, "#323232", .2, 3, 4, 0], [700, -200, .5, .5, "#ffffff", .524, 3, 7, 0],
                [-252, -128, .9, .9, "#ffffff", .1, 4, 4, 0], [500, 0, 1, 1, "#ffffff", .1, 5, 5, 0],
                [420, -100, .7, .6, "#1e1e1e", .4, 5, 9, 0], [1095, 100, .8, .6, "#ffffff", 1, 6, 4.5, 0],
                [200, 300, 1.2, 1, "#ffffff", 1, 7, 5, 0], [-600, 200, .7, .6, "#ffffff", .6, 7, 7.5, 0],
                [0, 50, 1.2, .6, "#ffffff", .8, 7, 10, 0], [1600, 0, .8, .6, "#ffffff", 1, 8, 5, 0],
                [-200, 330, 1.2, 1.3, "#ffffff", .7, 8, 9, 0], [200, 120, .6, .4, "#ffffff", 1, 8, 13, 0],
                [-300, -120, .6, .4, "#ffffff", .2, 3, 4, 1], [0, 220, .8, .6, "#ffffff", .2, 3, 10, 1],
                [250, -50, 1, .8, "#ffffff", .1, 4, 4, 1], [700, -250, .7, .4, "#ffff00", .3, 5, 4, 1]
            ]
            ShaderEffect {
                required property var modelData
                readonly property real gone: 1920 + width
                x: (((modelData[0] - modelData[7] * root.clock + width) % gone) + gone) % gone - width
                y: modelData[1] + 50 + 110 * root.climb
                width: puff.implicitWidth * modelData[2]
                height: puff.implicitHeight * modelData[3]
                opacity: modelData[5]
                property color col: modelData[4]
                property real add: modelData[8]
                property var src: puff
                fragmentShader: "shaders/glow.frag.qsb"
                Art { id: puff; name: "cloud-" + parent.modelData[6]; visible: false }
            }
        }
        // Two seas of cloud with the town between and before them, near the foot of the tower.
        readonly property real low: 1 - Math.min(1, root.cam / 900)
        component Sea: Item {
            property string name
            property real speed
            width: 1920
            Repeater {
                model: 2
                Art { required property int index; name: parent.name; width: 1920; height: parent.height; x: index * 1920 - (root.clock * parent.speed) % 1920 }
            }
        }
        Sea { name: "sea-1"; speed: 5; y: 640 - 40 * view.low; height: 520; opacity: .9 }
        Art { name: "town"; x: 60; y: 700 + root.cam * .5; width: 1000; height: 352; opacity: .55 * Math.min(1, view.low * 8); visible: view.low > 0 }
        Sea { name: "sea-2"; speed: 9; y: 760 + root.cam * .05; height: 420; opacity: .75 }
        Art { name: "town"; x: 20; y: 800 + root.cam * .5; width: 1000; height: 300; opacity: .9 * Math.min(1, view.low * 8); visible: view.low > 0 }
        ShaderEffect {
            anchors.fill: parent
            property var src: tower
            property real lit: root.lit
            property real tall: tower.implicitHeight
            property real from: 1 - tower.implicitWidth / 1920
            property real rise: root.cam - 3157
            property real above: 1 - Math.max(0, Math.min(1, (root.cam - 2750) / 300))
            property real below: Math.min(1, root.cam / 600)
            fragmentShader: "shaders/tower.frag.qsb"
            Art { id: tower; name: "tower"; visible: false; cache: false }
        }
    }

    // ---- words
    component Word: Text {
        property real edge // where the line ends
        property real base
        property real lean: 0
        property real room: 0
        property real least: 1 // how far the letters may be squeezed before the text is cut
        readonly property real squeeze: room > 0 ? Math.min(1, room / width) : 1
        x: edge - width
        y: base - baselineOffset
        width: room > 0 ? Math.min(implicitWidth, room / least) : implicitWidth
        elide: Text.ElideRight
        textFormat: Text.PlainText
        maximumLineCount: 1
        font.family: Space.gameLetters(text) ? amrys.name : "Adwaita Sans"
        font.weight: Font.DemiBold
        transform: [
            Scale { origin.x: width; xScale: squeeze },
            Matrix4x4 { matrix: Qt.matrix4x4(1, -lean, 0, lean * baselineOffset, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
        ]
    }

    Item {
        id: ui
        readonly property real k: Math.min(root.height / 1080, root.width / 1780)
        width: root.width / k
        height: 1080
        scale: k
        transformOrigin: Item.TopLeft
        y: (root.height - 1080 * k) / 2

        // The list, highest floor on top.
        Rectangle {
            y: 302
            width: 791
            height: 663
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.rgba(0, 58 / 255, 2 / 255, .8) }
                GradientStop { position: .75; color: Qt.rgba(0, 58 / 255, 2 / 255, .78) }
                GradientStop { position: 1; color: Qt.rgba(0, 84 / 255, 10 / 255, .7) }
            }
        }
        Art { x: 45; y: 77; name: "icon" }
        Art { id: atlas; x: 173; y: 208; name: "title" }

        readonly property real nameEdge: 528 - 46 * (("" + root.floors.reduce((n, f) => Math.max(n, f.number), 0)).length - 1)
        readonly property int shown: Math.min(root.count, Space.SHOWN)
        function rowY(i) { return 394 + 72.3 * (shown - 1 - (i - root.first)); }

        component Rows: Item {
            id: list
            property bool ink: false
            property string tail: ink ? "-ink" : ""
            Repeater {
                model: Space.SHOWN
                Item {
                    id: row
                    required property int index
                    readonly property int i: root.first + index
                    readonly property var floor: root.floors[i] || null
                    visible: !!floor
                    y: ui.rowY(i)
                    Repeater {
                        model: row.floor ? ("" + row.floor.number).length : 0
                        Cell {
                            required property int index
                            readonly property string digits: "" + (row.floor ? row.floor.number : "")
                            name: "digits" + list.tail
                            cell: +digits[digits.length - 1 - index] || 0
                            x: 551 - 46 * index
                            y: -33
                            width: 66
                            height: 66
                        }
                    }
                    Art { name: "f" + list.tail; x: 616; y: -22 }
                    Word {
                        id: called
                        text: row.floor ? programs.nameOf(row.floor.windows[row.floor.front]) : ""
                        edge: ui.nameEdge
                        base: 10
                        room: 400
                        font.pixelSize: 31
                        color: list.ink ? "#050b08" : "#dffbe9"
                    }
                    Art { visible: !!row.floor && row.floor.here; name: "here" + list.tail; x: ui.nameEdge - called.width - (called.width > 0 ? 68 : 60); y: -30 }
                    Art { visible: !!row.floor && row.floor.calls; name: "badge"; x: 693; y: -30 }
                }
            }
        }
        Rows {}
        Repeater { // between the screens
            model: Space.SHOWN - 1
            Rectangle {
                required property int index
                readonly property int i: root.first + index
                visible: i + 1 < root.count && root.floors[i].block !== root.floors[i + 1].block
                y: ui.rowY(i) - 37.65
                width: 782
                height: 3
                color: Qt.rgba(210 / 255, 1, 215 / 255, .62)
            }
        }
        Rectangle {
            id: bar
            y: ui.rowY(root.at) - 36
            Behavior on y { enabled: root.ready; NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            width: 782
            height: 72
            color: Qt.rgba(10 / 255, 160 / 255, 60 / 255, .8)
            Rectangle {
                y: 6
                width: 782
                height: 60
                color: "#e6e6e6"
                clip: true
                Rows { ink: true; y: -bar.y - 6 }
            }
        }
        Rectangle {
            visible: root.count > Space.SHOWN
            x: 782
            width: 9
            height: 598 * Space.SHOWN / Math.max(1, root.count)
            y: 326 + 598 * (root.count - Space.SHOWN - root.first) / Math.max(1, root.count)
            Behavior on y { enabled: root.ready; NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            color: "#e6e6e6"
        }
        MouseArea {
            y: 358
            width: 791
            height: 72.3 * ui.shown
            cursorShape: Qt.PointingHandCursor
            onClicked: event => {
                const f = root.floors[root.first + ui.shown - 1 - Math.floor(event.y / 72.3)];
                if (f)
                    root.floorPressed(f.id);
            }
            // A touchpad sends many small turns for one swipe.
            property real turned: 0
            onWheel: event => {
                turned += event.angleDelta.y;
                const by = Math.trunc(turned / 120);
                turned -= by * 120;
                if (by)
                    root.stepped(by);
            }
        }

        // The floor, at the right edge.
        Item {
            id: side
            x: parent.width - 1920
            readonly property real off: (1 - root.plateIn) * 760

            component Tall: Item {
                id: tall
                property color color
                x: 1932
                y: 1092 + (1 - root.plateIn) * 420
                rotation: -90
                transformOrigin: Item.TopLeft
                Text {
                    id: letters
                    y: -baselineOffset
                    text: root.bigName
                    textFormat: Text.PlainText
                    color: tall.color
                    font.family: "Adwaita Sans"
                    font.weight: Font.Black
                    font.pixelSize: 292
                    font.letterSpacing: -20
                    transform: Scale { xScale: Math.min(1, 1056 / Math.max(1, letters.implicitWidth)) }
                }
            }
            component Nth: Art {
                readonly property int n: root.floor ? root.floor.block : 1
                visible: n <= 6
                x: 1107 + ([-39, -103, -104, -105, -101, -95][n - 1] || 0) + side.off
                y: 763 + ([-108, -114, -114, -108, -108, -114][n - 1] || 0)
            }

            Tall { color: "#10e85f" }
            Rectangle { x: 937 + side.off; y: 758; width: 983 - side.off; height: 101; color: "#14f08c" }
            Art { name: "block"; x: 1170 + side.off; y: 670 }
            Nth { name: "nth-" + Math.min(6, n) }
            Item {
                x: 937 + side.off
                y: 758
                width: 983 - side.off
                height: 101
                clip: true
                Item {
                    x: -parent.x
                    y: -parent.y
                    Tall { color: "#043322" }
                    Nth { name: "nth-" + Math.min(6, n) + "-ink" }
                }
            }
            Word { text: root.front ? root.front.title || "" : ""; edge: 1572 + side.off; base: 797; room: 282; lean: .2; font.pixelSize: 24; font.weight: Font.Medium; color: "#04180f" }
            Word { text: root.bigName; edge: 1572 + side.off; base: 843; room: 282; least: .62; lean: .2; font.pixelSize: 46; color: "#04180f" }

            Item {
                opacity: 1 - Math.pow(1 - Math.max(0, root.plate * 1.2 - .2), 3)
                readonly property string digits: "" + (root.floor ? root.floor.windows.length : 0)
                readonly property real wide: (digits.length - 1) * 95
                id: tally
                // Places and angles are measured on footage; the triangle and the red are light on what lies behind.
                component Light: ShaderEffect {
                    id: light
                    property string name
                    property color col: "white"
                    property real add: 1
                    property var src: Art { name: light.name; visible: false }
                    visible: root.calls
                    fragmentShader: "shaders/glow.frag.qsb"
                }
                Light { name: "triangle"; x: 1491; y: 690; width: 411; height: 402; scale: 1.02; rotation: 17.5; transformOrigin: Item.TopLeft }
                Art { visible: root.calls; name: "alarm-shadow"; x: 1534; y: 761 }
                Light { name: "alarm"; x: 1545; y: 770; width: 218; height: 284; rotation: 3 }
                Repeater {
                    model: tally.digits.length
                    Cell {
                        required property int index
                        name: "count"
                        cell: +tally.digits[index] || 0
                        x: 1520 - tally.wide + 95 * index
                        y: 835
                        width: 140
                        height: 140
                    }
                }
                Word { text: "Windows on this floor:"; edge: 1524 - tally.wide; base: 951; lean: .2; font.pixelSize: 31; color: "white"; style: Text.Outline; styleColor: "#04120b" }
            }
        }

        // The keys, in the shell's own help style.
        Row {
            x: 48
            y: 1014
            spacing: 24
            component Key: Row {
                id: key
                property string key
                property string does
                spacing: 7
                Rectangle {
                    width: Math.max(36, label.implicitWidth + 24)
                    height: 36
                    radius: 18
                    color: "#101a5e"
                    border.width: 3
                    border.color: "white"
                    Text { id: label; anchors.centerIn: parent; text: key.key; font.family: "Adwaita Sans"; font.pixelSize: 21; font.weight: Font.Bold; color: "white" }
                }
                Text { anchors.verticalCenter: parent.verticalCenter; text: key.does; font.family: "Adwaita Sans"; font.pixelSize: 32; font.letterSpacing: -1; font.weight: Font.Bold; font.italic: true; color: "white"; style: Text.Outline; styleColor: "#111111" }
            }
            Key { key: "↑↓"; does: "Floor" }
            Key { key: "← →"; does: "Window" }
            Key { key: "Enter"; does: "Travel" }
            Key { key: "Esc"; does: "Close" }
        }
    }
}
