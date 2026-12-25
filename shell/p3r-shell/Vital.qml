import QtQuick
import "Hud.js" as Hud

// CPU, RAM or battery as the party's HP and SP plates: number first, bar second. After a sudden fall a white trail
// follows the bar, as after a hit. In danger the plate turns red and trembles once.
Item {
    id: vital
    required property var theme
    required property string kind
    required property string label
    property int value: 0
    property bool charging: false
    readonly property bool danger: Hud.vitalState(kind, value, charging) === "danger"
    signal clicked()

    width: 150
    height: 58

    property real shown: value
    property real trail: value
    Behavior on shown { NumberAnimation { duration: 240; easing.type: Easing.OutQuart } }
    onValueChanged: {
        if (value >= trail) {
            follow.stop();
            trail = value;
        } else {
            follow.restart();
        }
    }
    SequentialAnimation {
        id: follow
        PauseAnimation { duration: 280 }
        NumberAnimation { target: vital; property: "trail"; to: vital.value; duration: 500; easing.type: Easing.InOutQuad }
    }

    onDangerChanged: if (danger) tremble.restart()
    SequentialAnimation {
        id: tremble
        loops: 3
        NumberAnimation { target: plate; property: "x"; to: 3; duration: 17 }
        NumberAnimation { target: plate; property: "x"; to: -3; duration: 33 }
        onStopped: plate.x = 0
    }

    Item {
        id: plate
        width: parent.width
        height: parent.height

        Slab { x: 4; y: 12; width: 150; height: 46; slant: 12; color: vital.theme.shadow }
        Slab { y: 7; width: 150; height: 46; slant: 12; color: vital.danger ? "#3a0416" : vital.theme.body }
        Slab { y: 7; width: 17; height: 46; slant: 12; color: vital.danger ? vital.theme.red : vital.theme.main }

        Text {
            x: 25
            y: 12
            text: vital.label
            textFormat: Text.PlainText
            font.family: vital.theme.mainFont
            font.pixelSize: 13
            font.weight: Font.DemiBold
            color: vital.danger ? "#ffb3c4" : vital.theme.rim
        }
        Stamp {
            theme: vital.theme
            anchors.right: parent.right
            anchors.rightMargin: 18
            anchors.baseline: parent.top
            anchors.baselineOffset: 38
            size: 32
            text: Math.round(vital.shown)
            shade: vital.danger ? vital.theme.red : vital.theme.mid
        }

        Slab { x: 19; y: 43; width: 114; height: 6; slant: 2; color: "#2a3658" }
        Slab { x: 19; y: 43; width: 114 * Math.max(0.03, vital.trail / 100); height: 6; slant: 2; color: "white"; visible: vital.trail > vital.shown + 0.5 }
        Slab {
            x: 19; y: 43
            width: 114 * Math.max(0.03, Math.min(1, vital.shown / 100))
            height: 6
            slant: 2
            color: vital.danger ? vital.theme.crimson : vital.kind === "battery" ? vital.theme.gold : vital.theme.hi
        }
        Slab { x: 20; y: 43; width: 114 * Math.max(0.03, Math.min(1, vital.shown / 100)) - 1; height: 2; slant: 1; color: "#80ffffff" }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: vital.clicked()
    }
}
