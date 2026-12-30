import QtQuick
import QtQml
import Quickshell
import Quickshell.Wayland

// The menu of a program in the tray, as a list of the game: white bar with a red edge on the chosen line. A submenu takes
// the place of its parent; the first line then leads back.
PanelWindow {
    id: win
    required property var theme
    property var item: null
    property var path: [] // the submenus gone into
    property real at: 0 // where the icon stands
    property int sel: -1
    readonly property bool open: item !== null
    readonly property var lines: {
        const level = openers.objectAt(Math.min(path.length, openers.count - 1));
        const own = level && level.children ? level.children.values : [];
        return path.length ? [{ back: true, text: path[path.length - 1].text, enabled: true, isSeparator: false }].concat(own) : own;
    }

    function show(what, x) {
        path = [];
        sel = -1;
        at = x;
        item = what;
        list.forceActiveFocus();
    }
    function hide() {
        item = null;
        path = [];
    }
    function take(i) {
        const e = lines[i];
        if (!e || e.isSeparator || !e.enabled)
            return;
        sel = -1;
        if (e.back) {
            path = path.slice(0, -1);
        } else if (e.hasChildren && path.length < openers.count - 1) {
            path = path.concat([e]);
        } else {
            e.triggered();
            hide();
        }
    }
    function step(d) {
        const n = lines.length;
        for (let k = 1; k <= n; k++) {
            const i = ((sel < 0 && d < 0 ? 0 : sel) + d * k + n * k) % n;
            if (!lines[i].isSeparator && lines[i].enabled) {
                sel = i;
                return;
            }
        }
    }

    // Every level stays open while one below it is shown: closing a menu takes its entries with it, submenus too.
    Instantiator {
        id: openers
        model: 5
        QsMenuOpener {
            required property int index
            menu: index === 0 ? (win.item ? win.item.menu : null) : win.path[index - 1] || null
        }
    }

    visible: open
    anchors { top: true; left: true; right: true; bottom: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "p3r-tray-menu"
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: "transparent"

    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onClicked: win.hide() }

    Rectangle {
        x: Math.max(8, Math.min(win.at, win.width - width - 8))
        y: 60
        width: 330
        height: Math.min(list.contentHeight + 16, win.height - 80)
        color: win.theme.strip
        MouseArea { anchors.fill: parent }

        ListView {
            id: list
            anchors { fill: parent; topMargin: 8; bottomMargin: 8 }
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            focus: true
            model: win.lines
            Keys.onPressed: event => {
                const k = event.key;
                if (k === Qt.Key_Escape || (k === Qt.Key_Left && win.path.length === 0))
                    win.hide();
                else if (k === Qt.Key_Left)
                    win.take(0);
                else if (k === Qt.Key_Down || k === Qt.Key_Tab)
                    win.step(1);
                else if (k === Qt.Key_Up || k === Qt.Key_Backtab)
                    win.step(-1);
                else if (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space || k === Qt.Key_Right)
                    win.take(win.sel);
                else
                    return;
                event.accepted = true;
            }
            delegate: Item {
                id: line
                required property var modelData
                required property int index
                readonly property bool on: win.sel === index
                width: list.width
                height: modelData.isSeparator ? 9 : 36
                Rectangle { visible: line.modelData.isSeparator; x: 16; y: 4; width: parent.width - 32; height: 1; color: win.theme.mid }
                Rectangle { visible: line.on; width: parent.width; height: 36; color: "white" }
                Rectangle { visible: line.on; width: parent.width; height: 3; color: win.theme.red }
                Text {
                    x: 14
                    anchors.verticalCenter: parent.verticalCenter
                    text: line.modelData.back ? "\u2039" : line.modelData.checkState === Qt.Checked ? "\u2713" : ""
                    font.family: win.theme.mainFont
                    font.pixelSize: 17
                    font.weight: Font.Bold
                    color: line.on ? win.theme.ink : win.theme.hi
                }
                Text {
                    x: 36
                    width: parent.width - 66
                    anchors.verticalCenter: parent.verticalCenter
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: line.modelData.isSeparator ? "" : line.modelData.text || ""
                    font.family: win.theme.mainFont
                    font.pixelSize: 16
                    font.weight: Font.Medium
                    color: line.on ? win.theme.ink : line.modelData.enabled ? "white" : win.theme.dim
                    opacity: line.modelData.enabled ? 1 : 0.6
                }
                Text {
                    visible: line.modelData.hasChildren === true
                    anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                    text: "\u203a"
                    font.family: win.theme.mainFont
                    font.pixelSize: 20
                    color: line.on ? win.theme.ink : win.theme.hi
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: !line.modelData.isSeparator && line.modelData.enabled
                    cursorShape: Qt.PointingHandCursor
                    onPositionChanged: win.sel = line.index
                    onClicked: win.take(line.index)
                }
            }
        }
    }
}
