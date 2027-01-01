import QtQuick
import Quickshell
import Quickshell.Wayland

// The messages of this session as the game's TODAY'S MAIL: a dark sheet in a thick white frame leans into view from the
// left. The white row is the chosen one; Enter opens it, Delete closes it, Esc goes back to work.
PanelWindow {
    id: win
    required property var theme
    required property var notes
    required property string art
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
    Behavior on slide { NumberAnimation { duration: 340; easing.type: Easing.OutQuart } }

    MouseArea { anchors.fill: parent; onClicked: win.notes.logOpen = false }

    // The game's 1920 x 1080 units, scaled to this screen: the sheet stands at the left, whole on an upright one too.
    Item {
        id: panel
        focus: true
        readonly property real k: Math.min(win.height / 1080, win.width / 1060)
        width: 960
        height: 1080
        scale: k
        transformOrigin: Item.TopLeft
        x: -1100 * k * (1 - win.slide)
        transform: Rotation { origin.x: 0; origin.y: 1080; angle: -14 * (1 - win.slide) }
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

        Rectangle { x: -300; y: -420; width: 1290; height: 1760; rotation: -13; color: "black"; opacity: 0.5; antialiasing: true }
        Rectangle { x: 37; y: -301; width: 913; height: 1360; rotation: -7.9; radius: 5; color: "#1e1e20"; border.width: 17; border.color: "white"; antialiasing: true }

        component Art: Image {
            property string name
            source: win.art === "" ? "" : "file://" + win.art + "/" + name + ".png"
            smooth: true
            mipmap: true
        }
        Item {
            x: 46
            y: 34
            width: 638
            height: 190
            rotation: -7.9
            Art { id: word; name: "mail-word"; visible: false }
            Tint { source: word; color: "#68686c"; visible: word.status === Image.Ready }
        }
        Canvas {
            x: 632
            y: 120
            width: 262
            height: 134
            onPaint: {
                const g = getContext("2d");
                g.reset();
                g.fillStyle = "#1716f0";
                g.moveTo(0, 0);
                g.lineTo(width, 0);
                g.lineTo(width / 2, height);
                g.fill();
            }
        }
        Art { x: 506; y: 138; name: "mail-today" }
        Art { x: 606; y: 198; name: "mail-new" }
        Stamp { visible: win.art === ""; theme: win.theme; x: 500; y: 110; size: 80; text: "TODAY'S MAIL" }

        Text {
            visible: win.notes.log.length === 0
            x: 230
            y: 330
            text: "Nothing new. Enjoy the quiet."
            font.family: win.theme.mainFont
            font.pixelSize: 32
            font.weight: Font.DemiBold
            color: "#c8c8cc"
        }

        ListView {
            id: list
            x: 100
            y: 268
            width: 800
            height: 1080 - 268 - 96
            clip: true
            spacing: 8
            boundsBehavior: Flickable.StopAtBounds
            highlightMoveDuration: 90
            model: ScriptModel { values: win.notes.log; objectProp: "id" }
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                width: list.width
                height: 134
                MailRow {
                    // The rows follow the lean of the sheet.
                    x: 64
                    y: 4
                    theme: win.theme
                    art: win.art
                    note: row.modelData
                    lit: row.ListView.isCurrentItem
                    fresh: row.index < win.notes.fresh
                    time: win.theme.timeLabel(row.modelData.time)
                    width: 720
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

        Row {
            x: 46
            y: 1018
            spacing: 22
            component Key: Row {
                property string key
                property string does
                spacing: 7
                Rectangle {
                    width: label.width + 20
                    height: 32
                    radius: 16
                    color: "#0a0d2e"
                    border.width: 2.5
                    border.color: "white"
                    Text { id: label; anchors.centerIn: parent; text: parent.parent.key; font.family: win.theme.mainFont; font.pixelSize: 17; font.weight: Font.Bold; color: "white" }
                }
                Text { anchors.verticalCenter: parent.verticalCenter; text: parent.does; font.family: win.theme.mainFont; font.pixelSize: 23; font.weight: Font.Bold; font.italic: true; color: "white"; style: Text.Outline; styleColor: "#0a0d2e" }
            }
            Key { visible: win.notes.log.length > 0; key: "Enter"; does: "Open" }
            Key { visible: win.notes.log.length > 0; key: "Del"; does: "Close" }
            Key { visible: win.notes.log.length > 1; key: "Shift Del"; does: "Close all" }
            Key { key: "M"; does: win.notes.quietByHand ? "Speak again" : "Quiet" }
            Key { key: "Esc"; does: "Back" }
        }
    }
}
