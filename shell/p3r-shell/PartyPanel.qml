import QtQuick
import "Hud.js" as Hud

// Two readings of the machine as one member of the party: a black plate leaning up to the right with a cyan and a yellow
// bar on a blue one, and the two numbers. A full battery raises the red MAX flag; danger turns a number red and shakes.
Item {
    id: panel
    required property var theme
    required property string art
    // [{ kind, label, value, charging, target }], the upper one cyan, the lower one yellow
    required property var readings
    signal chosen(string target)
    signal turned(bool up) // the wheel over the sound

    readonly property bool danger: readings.some(r => Hud.vitalState(r.kind, r.value, r.charging === true) === "danger")
    width: 224
    height: 64

    onDangerChanged: if (danger) shake.restart()
    SequentialAnimation {
        id: shake
        loops: 3
        NumberAnimation { target: body; property: "x"; to: 3; duration: 17 }
        NumberAnimation { target: body; property: "x"; to: -3; duration: 33 }
        onStopped: body.x = 0
    }

    Item {
        id: body
        width: parent.width
        height: parent.height

        Item { // the plate and its bars
            x: 4
            y: 21
            width: 92
            height: 27
            rotation: -20
            Rectangle { x: -7; y: 5; width: 92; height: 30; color: panel.danger ? panel.theme.red : "#1a3fd0"; antialiasing: true }
            Rectangle { width: 94; height: 29; color: "black"; antialiasing: true }
            Repeater {
                model: panel.readings
                Item {
                    id: bar
                    required property var modelData
                    required property int index
                    property real shown: modelData.value
                    property real trail: modelData.value
                    Behavior on shown { NumberAnimation { duration: 240; easing.type: Easing.OutQuart } }
                    // After a fall a white rest follows the bar, as after a hit.
                    Behavior on trail { SequentialAnimation { PauseAnimation { duration: 280 } NumberAnimation { duration: 500; easing.type: Easing.InOutQuad } } }
                    x: 7
                    y: 5 + index * 11
                    width: 80
                    height: 7.5
                    Rectangle { anchors.fill: parent; color: "#2a2f45"; antialiasing: true }
                    Rectangle { width: parent.width * Math.min(1, bar.trail / 100); height: parent.height; color: "white"; antialiasing: true }
                    Rectangle { width: parent.width * Math.max(0.03, Math.min(1, bar.shown / 100)); height: parent.height; color: bar.index === 0 ? "#5cf2ff" : "#ffe94a"; antialiasing: true }
                }
            }
        }
        Repeater {
            model: panel.readings
            Item {
                id: line
                required property var modelData
                required property int index
                readonly property bool bad: Hud.vitalState(modelData.kind, modelData.value, modelData.charging === true) === "danger"
                readonly property bool max: panel.art !== "" && modelData.kind === "battery" && modelData.value >= 100
                x: 92 - index * 6
                y: 3 + index * 28
                width: 130
                height: 28
                PartyFigure {
                    visible: !line.max
                    theme: panel.theme
                    art: panel.art
                    value: line.modelData.value
                    color: line.bad ? "#ff4d6d" : "white"
                    scale: 0.62
                    transformOrigin: Item.TopLeft
                    y: -2
                }
                Item {
                    visible: line.max
                    x: 0
                    y: 3
                    Rectangle { width: 74; height: 21; color: "#e0142e"; antialiasing: true; transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.5, 0, 8, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) } }
                    Image { x: 8; y: 2; width: 62; height: 17; source: panel.art === "" ? "" : "file://" + panel.art + "/max.png"; smooth: true; mipmap: true }
                }
                Text {
                    x: 83
                    y: 6
                    text: line.modelData.label
                    textFormat: Text.PlainText
                    font.family: panel.theme.titleFont
                    font.pixelSize: 18
                    font.weight: Font.Bold
                    font.italic: true
                    color: line.bad ? "#ff8aa0" : line.index === 0 ? "#7feaff" : "#ffe94a"
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: panel.chosen(line.modelData.target); onWheel: wheel => { if (line.modelData.kind === "sound") panel.turned(wheel.angleDelta.y > 0); } }
            }
        }
    }
}
