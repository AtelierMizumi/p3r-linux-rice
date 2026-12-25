import QtQuick

// Three rings spreading once from the centre: the mark of something that has just landed. Draws nothing at rest.
Item {
    id: ripple
    property color color: "white"
    property real reach: 90
    property int duration: 800
    property real u: 1
    width: 0
    height: 0
    visible: run.running

    function start() {
        run.restart();
    }

    NumberAnimation {
        id: run
        target: ripple
        property: "u"
        from: 0
        to: 1
        duration: ripple.duration
    }

    Repeater {
        model: 3
        Rectangle {
            required property int index
            readonly property real v: Math.max(0, Math.min(1, ripple.u * 1.35 - index * 0.16))
            readonly property real r: (1 - Math.pow(1 - v, 3.85)) * ripple.reach
            anchors.centerIn: parent
            width: 2 * r
            height: 2 * r
            radius: r
            color: "transparent"
            visible: v > 0 && v < 1
            opacity: (1 - v) * 0.95
            border.color: ripple.color
            border.width: Math.max(1, ripple.reach * 0.07 * (1 - v))
            antialiasing: true
        }
    }
}
