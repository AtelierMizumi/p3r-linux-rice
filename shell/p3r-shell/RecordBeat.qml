import QtQuick
import Quickshell
import Quickshell.Wayland

// niri hands wf-recorder a picture only when something on the screen has changed: a film of a still full-screen window
// would have none, and could not be ended. While a recording runs, one pixel in the corner above everything changes from
// all but clear to all but clear.
Variants {
    id: beat
    property bool running: false
    model: running ? Quickshell.screens : []

    PanelWindow {
        id: dot
        required property var modelData
        property bool odd: false
        screen: modelData
        anchors { left: true; bottom: true }
        implicitWidth: 1
        implicitHeight: 1
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        mask: Region {}
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "p3r-record-beat"
        Rectangle { anchors.fill: parent; color: "black"; opacity: dot.odd ? 0.004 : 0.008 }
        Timer { interval: 500; running: true; repeat: true; onTriggered: dot.odd = !dot.odd }
    }
}
