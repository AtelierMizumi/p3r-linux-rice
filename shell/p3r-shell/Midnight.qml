import QtQuick
import Quickshell
import Quickshell.Io
import "Midnight.js" as Midnight

// Starts MidnightScene.qml in time for the real midnight and turns the desktop green behind its black.
Scope {
    id: midnight

    required property bool darkHour
    required property bool locked
    required property var workspaces
    required property var windows
    property string dir: ""
    property bool rehearsing: false // the owner asked for it: windows do not matter
    property real flip: 0
    readonly property bool playing: scene.running
    property real ringTime: -1 // seconds since the rings started, for the wallpaper

    signal struck // it is midnight now
    signal rehearsed

    // Called by the shell's slow tick with its idea of the time.
    function tick(date) {
        const wait = Midnight.launchDelay(date);
        if (wait >= 0 && !launch.running && !scene.running) {
            launch.interval = wait;
            launch.restart();
        }
        const left = Midnight.msToFlip(date);
        if (left <= Midnight.TICK_MS && !strike.running) {
            strike.interval = left + 20;
            strike.restart();
        }
    }
    property var clock: () => new Date()

    Timer {
        id: launch
        onTriggered: {
            if (Midnight.inTime(midnight.clock()))
                layers.running = true;
        }
    }
    Timer {
        id: strike
        onTriggered: midnight.struck()
    }

    // Is the camp menu open? Asked once, at the moment of deciding.
    Process {
        id: layers
        command: ["niri", "msg", "--json", "layers"]
        stdout: StdioCollector {
            onStreamFinished: {
                const now = midnight.clock();
                const free = midnight.rehearsing
                    ? { workspaces: [{ id: 0, is_active: true }], windows: [] }
                    : { workspaces: midnight.workspaces, windows: midnight.windows };
                if (!Midnight.inTime(now) || !Midnight.mayPlay({
                    darkHour: midnight.darkHour, hasClock: midnight.dir !== "", locked: midnight.locked,
                    menuOpen: Midnight.menuOpen(text), workspaces: free.workspaces, windows: free.windows
                }))
                    return;
                midnight.flip = Date.now() + Midnight.msToFlip(now);
                scene.running = true;
            }
        }
    }

    Process {
        id: scene
        command: ["quickshell", "-p", Quickshell.shellPath("MidnightScene.qml")]
        environment: ({ P3R_MIDNIGHT_FLIP: String(midnight.flip), P3R_MIDNIGHT_DIR: midnight.dir })
        onExited: code => {
            midnight.ringTime = -1;
            if (code !== 0 && !midnight.inTheWay)
                console.warn("midnight: the scene ended with code " + code);
        }
    }

    // Work, or a lock, comes first.
    readonly property bool inTheWay: locked || (!rehearsing && !Midnight.desktopEmpty(workspaces, windows))
    onInTheWayChanged: if (inTheWay) scene.running = false

    FrameAnimation {
        running: scene.running
        onTriggered: {
            const s = (Date.now() - midnight.flip) / 1000 + Midnight.LEAD - Midnight.REVEAL;
            midnight.ringTime = s < 0 || s > Midnight.RING_S ? -1 : s;
        }
    }

    function rehearse() {
        rehearsing = true;
        back.restart();
    }
    Timer {
        id: back
        interval: Midnight.LAUNCH_MS + 14000
        onTriggered: {
            midnight.rehearsing = false;
            midnight.rehearsed();
        }
    }
}
