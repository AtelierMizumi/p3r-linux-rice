import QtQuick
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: osd

    required property var theme
    property string osdTitle: ""
    property string osdValueText: ""
    property real osdFraction: 0.0
    property bool osdAlert: false
    property bool osdVisible: false

    function trigger(title, valueText, fraction, alert) {
        osdTitle = title;
        osdValueText = valueText;
        osdFraction = Math.max(0.0, Math.min(1.0, fraction));
        osdAlert = !!alert;
        osdVisible = true;
        hideTimer.restart();
    }

    anchors {
        bottom: true
    }
    margins {
        bottom: 72
    }
    implicitWidth: 360
    implicitHeight: 68
    visible: osdVisible
    exclusiveZone: 0
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "p3r-osd"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    color: "transparent"

    Timer {
        id: hideTimer
        interval: 1800
        repeat: false
        onTriggered: osd.osdVisible = false
    }

    Rectangle {
        anchors.fill: parent
        color: "#F0091230"
        border.width: 2
        border.color: osd.osdAlert ? theme.crimson : theme.cyan
        radius: 3

        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: 6
            color: osd.osdAlert ? theme.crimson : theme.white
        }

        Column {
            anchors.fill: parent
            anchors.leftMargin: 18
            anchors.rightMargin: 16
            anchors.topMargin: 10
            spacing: 8

            Row {
                width: parent.width

                Text {
                    text: osd.osdTitle
                    width: parent.width * 0.65
                    elide: Text.ElideRight // the name of a song may be long
                    textFormat: Text.PlainText
                    font.family: theme.mainFont
                    font.pixelSize: 13
                    font.weight: Font.Bold
                    color: theme.white
                }

                Text {
                    text: osd.osdValueText
                    width: parent.width * 0.35
                    horizontalAlignment: Text.AlignRight
                    font.family: theme.monoFont
                    font.pixelSize: 13
                    font.weight: Font.Black
                    color: osd.osdAlert ? theme.crimson : theme.cyan
                }
            }

            Rectangle {
                width: parent.width
                height: 10
                color: "#162A5A"
                radius: 2

                Rectangle {
                    width: parent.width * osd.osdFraction
                    height: parent.height
                    color: osd.osdAlert ? theme.crimson : theme.cyan
                    radius: 2
                }
            }
        }
    }
}
