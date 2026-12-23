import QtQuick
import Quickshell
import Quickshell.Wayland

// The messages of this session, newest first: a white plane that slides out under the count. One white-on-dark row is
// the chosen one; Enter opens it, Delete closes it, Esc goes back to work.
PanelWindow {
    id: win
    required property var theme
    required property var notes
    property string output: ""

    screen: Quickshell.screens.find(s => s.name === output) || Quickshell.screens[0]
    anchors { top: true; left: true; right: true; bottom: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "p3r-notes"
    WlrLayershell.keyboardFocus: notes.logOpen ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: "transparent"
    visible: notes.logOpen || slide > 0

    property real slide: notes.logOpen ? 1 : 0
    Behavior on slide { NumberAnimation { duration: 260; easing.type: Easing.OutQuart } }

    MouseArea { anchors.fill: parent; onClicked: win.notes.logOpen = false }

    Item {
        id: panel
        focus: true
        x: -40 - (1 - win.slide) * 760
        y: 56
        width: 720
        height: parent.height - 56
        Keys.onPressed: event => {
            const n = win.notes.log[list.currentIndex];
            if (event.key === Qt.Key_Escape || event.key === Qt.Key_Q)
                win.notes.logOpen = false;
            else if (event.key === Qt.Key_Down || event.key === Qt.Key_J || event.key === Qt.Key_Tab)
                list.incrementCurrentIndex();
            else if (event.key === Qt.Key_Up || event.key === Qt.Key_K || event.key === Qt.Key_Backtab)
                list.decrementCurrentIndex();
            else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) && n)
                win.notes.choose(n.id);
            else if (event.key === Qt.Key_Delete && (event.modifiers & Qt.ShiftModifier))
                win.notes.closeAll();
            else if ((event.key === Qt.Key_Delete || event.key === Qt.Key_Backspace || event.key === Qt.Key_X) && n)
                win.notes.close(n.id);
            else if (event.key === Qt.Key_M)
                win.notes.quietByHand = !win.notes.quietByHand;
            else
                return;
            event.accepted = true;
        }
        Connections {
            target: win.notes
            function onLogOpenChanged() {
                if (win.notes.logOpen) {
                    list.currentIndex = 0;
                    panel.forceActiveFocus();
                }
            }
        }
        MouseArea { anchors.fill: parent }

        // The planes start left of the screen: only their right edge may lean into view.
        Slab { x: -178; width: parent.width + 200; height: parent.height; slant: 150; color: win.theme.shadow; opacity: 0.75 }
        Slab { x: -191; width: parent.width + 200; height: parent.height; slant: 150; color: win.theme.red }
        Slab { x: -200; width: parent.width + 200; height: parent.height; slant: 150; color: "#f7fbff" }

        Stamp {
            theme: win.theme
            x: 58
            y: -8
            size: 78
            spacing: -0.02
            text: "SOCIAL LINK"
            color: win.theme.ink
        }
        Text {
            x: 64
            y: 86
            text: win.notes.log.length === 0 ? "Nothing new. Enjoy the quiet." : win.notes.log.length === 1 ? "1 message" : win.notes.log.length + " messages"
            font.family: win.theme.mainFont
            font.pixelSize: 17
            font.weight: Font.DemiBold
            color: "#3d4a68"
        }

        ListView {
            id: list
            x: 64
            y: 126
            width: 500
            height: parent.height - 126 - 74
            clip: true
            spacing: 8
            boundsBehavior: Flickable.StopAtBounds
            highlightMoveDuration: 90
            model: ScriptModel { values: win.notes.log; objectProp: "id" }
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool on: ListView.isCurrentItem
                width: list.width
                height: 82

                Slab { x: 6; y: 6; width: parent.width - 8; height: 74; slant: 14; color: row.on ? "#c2cbe0" : "transparent" }
                Slab { width: parent.width - 8; height: 74; slant: 14; color: row.on ? win.theme.ink : "#e6ecf7" }
                Slab { width: 20; height: 74; slant: 14; color: row.modelData.urgent ? win.theme.red : row.on ? win.theme.hi : "#9aa8c6" }
                Text {
                    id: who
                    x: 34; y: 10
                    width: 340
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: row.modelData.app + (row.modelData.title && row.modelData.title !== row.modelData.app ? "  ·  " + row.modelData.title : "")
                    font.family: win.theme.mainFont
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    color: row.on ? win.theme.hi : "#23407f"
                }
                Text {
                    anchors.right: parent.right
                    anchors.rightMargin: 26
                    anchors.baseline: who.baseline
                    text: win.theme.timeLabel(row.modelData.time)
                    font.family: win.theme.mainFont
                    font.pixelSize: 15
                    font.weight: Font.Medium
                    color: row.on ? "#c4d0ec" : "#4a5878"
                }
                Text {
                    x: 32; y: 38
                    width: parent.width - 62
                    elide: Text.ElideRight
                    maximumLineCount: 1
                    textFormat: Text.PlainText
                    text: row.modelData.body || row.modelData.title
                    font.family: win.theme.mainFont
                    font.pixelSize: 19
                    font.weight: Font.Medium
                    color: row.on ? "white" : win.theme.ink
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onPositionChanged: list.currentIndex = row.index
                    onClicked: event => event.button === Qt.RightButton ? win.notes.close(row.modelData.id) : win.notes.choose(row.modelData.id)
                }
            }
        }

        Text {
            x: 64
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 24
            text: (win.notes.log.length > 0 ? "Enter Open     Del Close     Shift Del Close all     " : "") + (win.notes.quietByHand ? "M Speak again" : "M Quiet")
            font.family: win.theme.mainFont
            font.pixelSize: 16
            font.weight: Font.Medium
            color: "#23304f"
        }
    }
}
