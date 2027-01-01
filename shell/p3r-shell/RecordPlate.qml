import QtQuick
import "Record.js" as Record

// Stands in the bar while the screen is recorded, also over a bare desktop; a click ends the recording. Not from the
// game: it has no such sign.
Item {
    id: plate
    required property var theme
    required property real since // seconds of the clock, 0 when nothing is recorded
    property bool stopping: false
    property int gone: 0
    signal stopAsked()

    visible: since > 0
    width: visible ? 40 + time.width + 16 : 0
    height: 64

    Timer {
        interval: 1000
        running: plate.visible && !plate.stopping
        repeat: true
        triggeredOnStart: true
        onTriggered: plate.gone = Date.now() / 1000 - plate.since
    }
    Slab { y: 14; width: parent.width; height: 36; slant: 11; color: over.containsMouse ? "#ff2b52" : plate.theme.red }
    // A dot while it runs, a square under the pointer: what a click does.
    Rectangle { x: 18; y: 25; width: 14; height: 14; radius: over.containsMouse ? 0 : 7; color: "white" }
    Text {
        id: time
        x: 40
        anchors.verticalCenter: parent.verticalCenter
        textFormat: Text.PlainText
        text: plate.stopping ? "SAVING" : Record.length(plate.gone)
        font.family: plate.theme.titleFont
        font.pixelSize: 24
        font.weight: Font.Bold
        color: "white"
    }
    MouseArea {
        id: over
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: plate.stopAsked()
    }
}
