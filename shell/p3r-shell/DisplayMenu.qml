import QtQuick
import Quickshell
import Quickshell.Wayland

// Super+P: what the screens show. Pressing Super+P again goes to the next row, Enter takes it.
PanelWindow {
    id: win
    required property var theme
    property string output: ""
    property bool open: false
    property int at: 0
    property string current: "extend"
    signal chosen(string mode)

    // `left` and `right` say what the two little screens show: "a", "b" or nothing.
    readonly property var modes: [
        { key: "extend", name: "Extend", note: "The other screen continues to the right", left: "a", right: "b" },
        { key: "mirror", name: "Mirror", note: "Both screens show the laptop", left: "a", right: "a" },
        { key: "pc", name: "Laptop only", note: "The other screen goes dark", left: "a", right: "" },
        { key: "second", name: "Other screen only", note: "The laptop goes dark", left: "", right: "a" }
    ]

    function press(now) {
        if (open) {
            at = (at + 1) % modes.length;
            return;
        }
        current = now;
        at = Math.max(0, modes.findIndex(m => m.key === now));
        open = true;
        panel.forceActiveFocus();
    }
    function take(i) {
        open = false;
        chosen(modes[i].key);
    }

    screen: Quickshell.screens.find(s => s.name === output) || Quickshell.screens[0]
    anchors { top: true; left: true; right: true; bottom: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "p3r-display"
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: "transparent"
    visible: open || slide > 0

    property real slide: open ? 1 : 0
    Behavior on slide { NumberAnimation { duration: 240; easing.type: Easing.OutQuart } }

    MouseArea { anchors.fill: parent; onClicked: win.open = false }

    Item {
        id: panel
        focus: true
        x: -40 - (1 - win.slide) * 800
        y: Math.round((parent.height - height) / 2)
        width: 760
        height: 560
        Keys.onPressed: event => {
            const n = win.modes.length;
            const k = event.key;
            if (k === Qt.Key_Escape || k === Qt.Key_Q)
                win.open = false;
            else if (k === Qt.Key_Down || k === Qt.Key_Right || k === Qt.Key_J || k === Qt.Key_Tab)
                win.at = (win.at + 1) % n;
            else if (k === Qt.Key_Up || k === Qt.Key_Left || k === Qt.Key_K || k === Qt.Key_Backtab)
                win.at = (win.at + n - 1) % n;
            else if (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space)
                win.take(win.at);
            else if (k >= Qt.Key_1 && k < Qt.Key_1 + n)
                win.take(k - Qt.Key_1);
            else
                return;
            event.accepted = true;
        }
        MouseArea { anchors.fill: parent }

        Slab { x: -178; width: parent.width + 200; height: parent.height; slant: 120; color: win.theme.shadow; opacity: 0.75 }
        Slab { x: -191; width: parent.width + 200; height: parent.height; slant: 120; color: win.theme.red }
        Slab { x: -200; width: parent.width + 200; height: parent.height; slant: 120; color: "#f7fbff" }

        Stamp { theme: win.theme; x: 62; y: 0; size: 78; spacing: -0.02; text: "SCREENS"; color: win.theme.ink }

        Repeater {
            model: win.modes
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool on: win.at === index
                x: 64
                y: 104 + 96 * index
                width: 560
                height: 88

                Slab { x: 6; y: 6; width: parent.width - 8; height: 80; slant: 15; color: row.on ? "#c2cbe0" : "transparent" }
                Slab { width: parent.width - 8; height: 80; slant: 15; color: row.on ? win.theme.ink : "#e6ecf7" }
                Slab { width: 21; height: 80; slant: 15; color: row.on ? win.theme.hi : "#9aa8c6" }

                Repeater {
                    model: [row.modelData.left, row.modelData.right]
                    delegate: Rectangle {
                        required property string modelData
                        required property int index
                        // The laptop is the smaller one; the tops are level.
                        x: 42 + 54 * index
                        y: 22
                        width: index ? 54 : 48
                        height: index ? 36 : 30
                        border.width: 2
                        border.color: row.on ? "white" : win.theme.ink
                        color: modelData === "a" ? win.theme.main : modelData === "b" ? win.theme.hi : "transparent"
                    }
                }
                Text {
                    x: 170; y: 13
                    text: row.modelData.name
                    textFormat: Text.PlainText
                    font.family: win.theme.mainFont
                    font.pixelSize: 22
                    font.weight: Font.DemiBold
                    color: row.on ? "white" : win.theme.ink
                }
                Text {
                    x: 168; y: 43
                    text: row.modelData.note
                    textFormat: Text.PlainText
                    font.family: win.theme.mainFont
                    font.pixelSize: 15
                    font.weight: Font.Medium
                    color: row.on ? win.theme.hi : "#3d4a68"
                }
                Text {
                    visible: win.current === row.modelData.key
                    anchors.right: parent.right
                    anchors.rightMargin: 34
                    y: 17
                    text: "Now"
                    font.family: win.theme.mainFont
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    color: row.on ? win.theme.hi : "#23407f"
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onPositionChanged: win.at = row.index
                    onClicked: win.take(row.index)
                }
            }
        }

        Text {
            x: 64
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 22
            text: "Super P Next     Enter Choose     Esc Back"
            font.family: win.theme.mainFont
            font.pixelSize: 16
            font.weight: Font.Medium
            color: "#23304f"
        }
    }
}
