import QtQuick
import Quickshell
import Quickshell.Io
import "DayChange.js" as Day
import "Hud.js" as Hud
import "Lock.js" as Lock

// Plays DayChangeScene.qml at the first unlock of a new day. The scene is started when the password field opens and waits
// behind the lock, so its first picture stands before the lock leaves. The lock is let go after WAIT_MS at the latest,
// whatever the scene does.
Scope {
    id: root

    required property bool darkHour // the setting; whether it is now is asked at each decision
    required property bool locked
    required property var workspaces
    required property var windows
    property string dir: ""
    property string titleDir: ""
    property real titleClock: 0 // where the lock's clouds stand
    property var clock: () => new Date()

    readonly property string markPath: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/p3r-desktop/day-shown"
    property string marked: "" // what this shell stored: the file may be written a moment later
    property var release: null // the lock's, while it waits
    property var line: null // the scene's connection, once it is ready
    property string prepared: "" // the day the scene was started for
    property bool playing: false
    property bool rehearsing: false

    FileView { id: mark; path: root.markPath; blockLoading: true; printErrors: false }

    function decide() {
        mark.reload();
        const now = clock();
        return Day.decide({
            shown: marked !== "" ? marked : mark.text(), now: now, darkHour: Hud.period(now, darkHour).key === "dark", workspaces: workspaces, windows: windows
        });
    }

    /// The password field opened: get the scene ready if this unlock is going to show it.
    function prepare() {
        if (dir !== "" && decide().play)
            start(); // one that is still ending is followed by the new one
    }
    /// The field closed without a password: the next one may open on another day.
    function drop() {
        scene.running = false;
    }
    function start() {
        line = null;
        const now = clock();
        prepared = Day.key(now);
        scene.environment = {
            P3R_DAY_DIR: dir, P3R_DAY_DATE: Day.key(now), P3R_TITLE_DIR: titleDir, P3R_TITLE_SCENE: Lock.scene(now),
            P3R_TITLE_NOW: String(now.getTime()), P3R_TITLE_CLOCK: String(titleClock)
        };
        scene.running = true;
    }

    /// The password was right. `letGo` takes the lock away; it is called exactly once.
    function unlock(letGo) {
        const d = decide();
        if (d.mark) {
            marked = Day.key(clock());
            Quickshell.execDetached(["sh", "-c", 'mkdir -p "${1%/*}" && printf "%s\\n" "$2" > "$1.part" && mv -f "$1.part" "$1"', "sh", markPath, marked]);
        }
        if (!d.play || !scene.running || prepared !== Day.key(clock())) {
            scene.running = false;
            letGo();
            return;
        }
        release = letGo;
        if (line)
            go();
        else
            patience.restart();
    }

    /// `p3r-niri-session --day-change`: any time, and nothing is stored.
    function rehearse() {
        if (dir === "" || locked || scene.running)
            return;
        rehearsing = true;
        start();
        limit.restart();
    }

    /// The scene says that its first picture stands.
    function ready(socket) {
        line = socket;
        if (release !== null || rehearsing)
            go();
    }
    function go() {
        playing = true;
        limit.restart();
        line.write("go\n");
        line.flush();
        letGo();
    }
    function letGo() {
        patience.stop();
        const f = release;
        release = null;
        if (f)
            f();
    }

    Timer {
        id: patience
        interval: Day.WAIT_MS
        onTriggered: {
            console.warn("day change: the scene was not ready in time");
            scene.signal(9); // it may not listen to a polite word
            root.letGo();
        }
    }
    Timer { id: limit; interval: Day.LIMIT_MS; onTriggered: scene.signal(9) }

    // A new lock comes first; and a scene that only waits must never outlive the lock.
    onLockedChanged: if (locked || !playing) scene.running = false

    Process {
        id: scene
        command: ["quickshell", "-p", Quickshell.shellPath("DayChangeScene.qml")]
        onExited: code => {
            limit.stop();
            root.line = null;
            root.playing = false;
            root.rehearsing = false;
            if (code !== 0)
                console.warn("day change: the scene ended with code " + code);
            root.letGo();
        }
    }
}
