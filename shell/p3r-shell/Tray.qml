import QtQuick
import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Widgets

// Programs that wait in the background. The first ones stand in the bar, the rest behind a number. The input method is
// left out: its plate is already there.
Row {
    id: tray
    required property var theme
    property int most: 4
    property bool unfolded: false
    readonly property var all: SystemTray.items.values.filter(i => i.status !== Status.Passive && i.id !== "Fcitx")
    readonly property var shown: unfolded || all.length <= most ? all : all.slice(0, most - 1)
    signal menuAsked(var item, real x)
    height: 64

    Repeater {
        model: tray.shown
        Item {
            id: one
            required property var modelData
            // A name no icon theme here knows would show as a chequered square.
            readonly property string known: {
                const m = /^image:\/\/icon\/([^?]+)$/.exec(modelData.icon);
                return m ? Quickshell.iconPath(m[1], true) : modelData.icon;
            }
            width: 34
            height: 64
            Rectangle { visible: over.containsMouse; x: 1; y: 16; width: 32; height: 32; radius: 6; color: tray.theme.mid }
            IconImage { x: 5; y: 20; implicitSize: 24; source: one.known; asynchronous: true }
            Text {
                visible: one.known === ""
                anchors.centerIn: parent
                text: (one.modelData.title || one.modelData.id || "?").charAt(0).toUpperCase()
                font.family: tray.theme.titleFont
                font.pixelSize: 24
                font.weight: Font.Bold
                color: "white"
            }
            Rectangle { visible: one.modelData.status === Status.NeedsAttention; x: 24; y: 17; width: 8; height: 8; radius: 4; color: tray.theme.red }
            MouseArea {
                id: over
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                onClicked: mouse => {
                    const i = one.modelData;
                    if (mouse.button === Qt.MiddleButton)
                        i.secondaryActivate();
                    else if (i.hasMenu && (mouse.button === Qt.RightButton || i.onlyMenu))
                        tray.menuAsked(i, one.mapToItem(null, 0, 0).x);
                    else
                        i.activate();
                }
                onWheel: wheel => one.modelData.scroll(wheel.angleDelta.y, false)
            }
        }
    }
    Item {
        visible: tray.all.length > tray.most
        width: 34
        height: 64
        Text {
            anchors.centerIn: parent
            text: tray.unfolded ? "\u2039" : "+" + (tray.all.length - tray.shown.length)
            font.family: tray.theme.titleFont
            font.pixelSize: 22
            font.weight: Font.Bold
            color: tray.theme.hi
        }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: tray.unfolded = !tray.unfolded }
    }
}
