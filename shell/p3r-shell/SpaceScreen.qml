import QtQuick
import Quickshell
import Quickshell.Wayland
import "Space.js" as Space

// The workspaces as the floors of Tartarus, on the game's screen for choosing where to go. Up and down choose the floor,
// left and right a window on it, Enter goes there and Esc closes. Nothing is loaded and nothing moves while it is closed.
PanelWindow {
    id: win
    required property string art // from scripts/build-space.py; without it niri's own overview opens
    required property var workspaces
    required property var windows
    required property string focusedOutput
    required property date nowDate
    required property bool locked

    property bool open: false
    property string output: "" // stays while the screen is up, so going to another monitor does not take it along
    property int chosen: -1 // id of the floor
    property int pick: 0 // window on it
    property real show: open && scene.ready ? 1 : 0
    readonly property var floors: visible ? Space.floors(workspaces, windows, Quickshell.screens.map(s => s.name)) : []

    signal opened

    function toggle() {
        if (locked)
            return;
        if (open) {
            open = false;
        } else if (art === "") {
            Quickshell.execDetached(["niri", "msg", "action", "toggle-overview"]);
        } else {
            output = focusedOutput;
            const all = Space.floors(workspaces, windows, Quickshell.screens.map(s => s.name));
            const here = all[Space.at(all, -1)];
            if (!here)
                return;
            chosen = here.id;
            pick = here.front;
            opened();
            open = true;
        }
    }
    function choose(id) {
        chosen = id;
        const floor = floors[Space.at(floors, id)];
        pick = floor ? floor.front : 0;
    }
    function go() {
        const floor = floors[Space.at(floors, chosen)];
        if (!open || !floor)
            return;
        open = false;
        Quickshell.execDetached(Space.travel(floor, pick));
    }
    onLockedChanged: if (locked) open = false

    screen: Quickshell.screens.find(s => s.name === output) || Quickshell.screens[0]
    anchors { top: true; left: true; right: true; bottom: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "p3r-space"
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: "transparent"
    visible: open || show > 0
    Behavior on show { NumberAnimation { duration: 380 } }

    // The desktop goes black, then the tower comes out of the black; closing runs the other way.
    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: win.open ? 1 : Math.min(1, win.show * 3)
    }
    Item {
        anchors.fill: parent
        focus: true
        opacity: Math.max(0, win.show * 1.5 - 0.5)
        Keys.onPressed: event => {
            const floor = win.floors[Space.at(win.floors, win.chosen)], n = floor ? floor.windows.length : 0;
            if (event.key === Qt.Key_Escape || event.key === Qt.Key_Q)
                win.open = false;
            else if (event.key === Qt.Key_Up || event.key === Qt.Key_K)
                win.choose(Space.step(win.floors, win.chosen, 1));
            else if (event.key === Qt.Key_Down || event.key === Qt.Key_J)
                win.choose(Space.step(win.floors, win.chosen, -1));
            else if ((event.key === Qt.Key_Right || event.key === Qt.Key_L) && n)
                win.pick = (win.pick + 1) % n;
            else if ((event.key === Qt.Key_Left || event.key === Qt.Key_H) && n)
                win.pick = (win.pick + n - 1) % n;
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                win.go();
            else
                return;
            event.accepted = true;
        }
        Loader {
            id: scene
            readonly property bool ready: !!item && item.ready
            anchors.fill: parent
            active: win.visible
            sourceComponent: SpaceScene {
                art: win.art
                floors: win.floors
                chosen: win.chosen
                pick: win.pick
                nowDate: win.nowDate
                onFloorPressed: id => { win.choose(id); win.go(); }
                onStepped: by => win.choose(Space.step(win.floors, win.chosen, by))
            }
        }
    }
}
