import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import "Hud.js" as Hud
import "Sound.js" as Sound

ShellRoot {
    id: root

    // P3R_WALLPAPER_STYLE=picture shows P3R_WALLPAPER (the session sets it when the owner has a wallpaper of their own);
    // otherwise the game's title scene is shown.
    // Files change under a running shell when a new version is installed; reloading then would drop a standing lock.
    Component.onCompleted: Quickshell.watchFiles = false
    readonly property string picturePath: Quickshell.env("P3R_WALLPAPER_STYLE") === "picture" ? (Quickshell.env("P3R_WALLPAPER") || "") : ""
    readonly property bool darkHour: Quickshell.env("P3R_DARK_HOUR") !== "0"
    // The game's own message sound when the owner has it (install-assets.sh), else the bundled chime.
    readonly property string ownSound: Quickshell.env("P3R_NOTIFY_SOUND") || ""
    readonly property string chime: Quickshell.env("P3R_NO_AUDIO") === "1" ? "" : ownSound || Quickshell.shellPath("chime.wav")
    readonly property string sessionBin: Quickshell.env("P3R_SESSION_BIN") || "/usr/local/bin/p3r-niri-session"
    readonly property string runtimeDir: Quickshell.env("XDG_RUNTIME_DIR") || "/tmp"

    property var workspaces: []
    property var windows: []
    property string focusedOutput: ""

    property int volumePct: 50
    property bool muted: false
    property int brightnessPct: -1
    property int batteryPct: -1
    property string batteryStatus: ""
    property string imeEngine: ""
    readonly property string imeLabel: Hud.imeLabel(imeEngine)
    property date nowDate: now()
    property bool pendingVolOsd: false
    property bool pendingBrightOsd: false
    property bool pendingImeOsd: false

    property int cpuPct: -1
    property int memPct: -1
    property string lastStat: ""

    // Previews and tests set a fixed moment, for example P3R_FAKE_TIME=2026-12-24T00:10.
    // With P3R_FAKE_RUN=1 that clock goes on from there.
    readonly property string fakeTime: Quickshell.env("P3R_FAKE_TIME") || ""
    readonly property bool fakeRun: Quickshell.env("P3R_FAKE_RUN") === "1"
    property real clockShift: fakeTime !== "" && fakeRun ? new Date(fakeTime).getTime() - Date.now() : 0
    function now() {
        return fakeTime !== "" && !fakeRun ? new Date(fakeTime) : new Date(Date.now() + clockShift);
    }
    function minuteTick() {
        const t = now();
        if (Math.floor(t.getTime() / 60000) !== Math.floor(nowDate.getTime() / 60000))
            nowDate = t;
        if (fakeTime === "" || fakeRun)
            midnight.tick(t);
    }

    Midnight {
        id: midnight
        darkHour: root.darkHour
        locked: lockScreen.locked
        workspaces: root.workspaces
        windows: root.windows
        dir: Quickshell.env("P3R_MIDNIGHT_DIR") || ""
        clock: root.now
        onStruck: root.minuteTick()
        onRehearsed: {
            root.clockShift = 0;
            root.minuteTick();
        }
    }
    // Plays the scene now: the shell's clock jumps to shortly before midnight and comes back afterwards.
    function rehearseMidnight() {
        if (midnight.rehearsing || midnight.playing || fakeTime !== "" || midnight.dir === "")
            return;
        midnight.rehearse();
        const t = new Date();
        clockShift = new Date(t.getFullYear(), t.getMonth(), t.getDate(), 23, 59, 47).getTime() - t.getTime();
        minuteTick();
    }

    Theme {
        id: theme
        periodKey: Hud.period(root.nowDate, root.darkHour).key
    }

    WallpaperLayer {
        id: wallpaper
        theme: theme
        nowDate: root.nowDate
        workspaces: root.workspaces
        windows: root.windows
        mayMove: root.batteryStatus !== "Discharging" && !lockScreen.locked
        picturePath: root.picturePath
        titleDir: lockScreen.dir
        ringTime: midnight.ringTime
        sudden: midnight.playing
    }

    PwObjectTracker { objects: [Pipewire.defaultAudioSink] }

    NoteServer {
        id: notes
        darkHourNow: theme.periodKey === "dark"
        // Milliseconds between the sound's two notes: the game's message 270, the chime 140.
        beat: root.ownSound !== "" ? 270 : 140
        onChimed: {
            menuSettings.reload();
            const volume = Sound.chimeVolume(menuSettings.text(), root.ownSound !== "");
            if (root.chime !== "" && volume > 0)
                Quickshell.execDetached(["pw-play", "--volume", volume.toFixed(4), root.chime]);
        }
    }

    Net {
        id: net
        onNews: (title, body) => notes.tell("Network", title, body, () => Quickshell.execDetached([root.sessionBin, "--toggle", "commu"]))
    }

    TrayMenu {
        id: trayMenu
        theme: theme
    }

    FileView {
        id: menuSettings
        path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/p3r-desktop/settings.json"
        blockLoading: true
        printErrors: false
    }

    NoteLog {
        art: Quickshell.env("P3R_HUD_DIR") || ""
        theme: theme
        notes: notes
        output: root.focusedOutput
    }

    HudBar {
        theme: theme
        workspaces: root.workspaces
        windows: root.windows
        focusedOutput: root.focusedOutput
        volumePct: root.volumePct
        muted: root.muted
        cpuPct: root.cpuPct
        memPct: root.memPct
        notes: notes
        net: net.now
        onTrayMenu: (item, x, screen) => {
            trayMenu.screen = screen;
            trayMenu.show(item, x);
        }
        darkHour: root.darkHour
        art: Quickshell.env("P3R_HUD_DIR") || ""
        mayMove: root.batteryStatus !== "Discharging" && !lockScreen.locked
        batteryPct: root.batteryPct
        batteryStatus: root.batteryStatus
        imeLabel: root.imeLabel
        nowDate: root.nowDate
        sessionBin: root.sessionBin
    }

    DisplayMenu {
        id: displayMenu
        theme: theme
        output: root.focusedOutput
        onChosen: mode => Quickshell.execDetached([root.sessionBin, "--display", mode])
    }

    SpaceScreen {
        id: space
        art: Quickshell.env("P3R_SPACE_DIR") || ""
        workspaces: root.workspaces
        windows: root.windows
        focusedOutput: root.focusedOutput
        nowDate: root.nowDate
        locked: lockScreen.locked
        onOpened: {
            notes.logOpen = false;
            displayMenu.open = false;
        }
    }

    OsdOverlay {
        id: osd
        theme: theme
        onOsdVisibleChanged: if (osdVisible) imeCard.hide()
    }

    // Plasma shares this file: it is only read.
    FileView {
        id: imeProfile
        path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/fcitx5/profile"
        blockLoading: true
        printErrors: false
    }
    ImeCard {
        id: imeCard
        theme: theme
    }

    LockScreen {
        id: lockScreen
        dir: Quickshell.env("P3R_TITLE_DIR") || ""
        clock: root.now
        mayMove: root.batteryStatus !== "Discharging"
        beforeOpen: letGo => dayChange.unlock(letGo)
        onFieldOpened: dayChange.prepare()
        onFieldClosed: dayChange.drop()
    }

    DayChange {
        id: dayChange
        dir: Quickshell.env("P3R_DAY_DIR") || ""
        titleDir: lockScreen.dir
        titleClock: lockScreen.sceneClock
        locked: lockScreen.locked
        darkHour: root.darkHour
        workspaces: root.workspaces
        windows: root.windows
        clock: root.now
    }

    // Load of the machine, read from /proc without starting a program. Nothing is redrawn while the numbers stay.
    FileView { id: statFile; path: "/proc/stat"; blockLoading: true }
    FileView { id: memFile; path: "/proc/meminfo"; blockLoading: true }
    Timer {
        // The second sample comes soon, so the CPU plate does not appear seconds after the others.
        interval: root.cpuPct < 0 ? 800 : 4000
        running: !lockScreen.locked
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            statFile.reload();
            memFile.reload();
            const stat = statFile.text();
            const cpu = Hud.cpuPercent(root.lastStat, stat);
            root.lastStat = stat;
            // One or two points up and down are noise, not news.
            if (cpu >= 0 && (root.cpuPct < 0 || Math.abs(cpu - root.cpuPct) > 2))
                root.cpuPct = cpu;
            const mem = Hud.memPercent(memFile.text());
            if (mem >= 0)
                root.memPct = mem;
        }
    }

    // Slow tick for the clock and the states no event reports. The clock changes only when the minute does.
    Timer {
        interval: 15000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            root.minuteTick();
            if (!statusPoll.running) {
                statusPoll.running = true;
            }
        }
    }

    // Event-driven Niri IPC state sync (workspaces & windows)
    // An event during a query means its answer may already be old: ask once more afterwards.
    property bool askAgain: false
    function refreshNiriState() {
        if (wsQuery.running || winQuery.running) {
            askAgain = true;
            return;
        }
        askAgain = false;
        wsQuery.running = true;
        winQuery.running = true;
    }
    function queryDone() {
        if (askAgain && !wsQuery.running && !winQuery.running)
            Qt.callLater(refreshNiriState);
    }

    Process {
        id: wsQuery
        command: ["niri", "msg", "--json", "workspaces"]
        onExited: root.queryDone()
        running: true
        stdout: SplitParser {
            onRead: function(line) {
                try {
                    var parsed = JSON.parse(line);
                    if (Array.isArray(parsed)) {
                        root.workspaces = parsed;
                        for (var i = 0; i < parsed.length; i++) {
                            if (parsed[i].is_focused && parsed[i].output) {
                                root.focusedOutput = parsed[i].output;
                            }
                        }
                    }
                } catch (e) {}
            }
        }
    }

    Process {
        id: winQuery
        command: ["niri", "msg", "--json", "windows"]
        onExited: root.queryDone()
        running: true
        stdout: SplitParser {
            onRead: function(line) {
                try {
                    var parsed = JSON.parse(line);
                    if (Array.isArray(parsed)) {
                        root.windows = parsed;
                    }
                } catch (e) {}
            }
        }
    }

    Process {
        id: eventStream
        command: ["niri", "msg", "--json", "event-stream"]
        running: true
        stdout: SplitParser {
            onRead: function(line) {
                try {
                    var ev = JSON.parse(line);
                    if (ev.WorkspacesChanged && ev.WorkspacesChanged.workspaces) {
                        root.workspaces = ev.WorkspacesChanged.workspaces;
                        const front = root.workspaces.find(w => w.is_focused);
                        root.focusedOutput = front && front.output || "";
                    } else if (ev.WorkspaceActivated || ev.WorkspaceActiveWindowChanged || ev.WindowFocusChanged || ev.WindowsChanged || ev.WindowOpenedOrChanged || ev.WindowClosed || ev.WorkspaceUrgencyChanged) {
                        root.refreshNiriState();
                    }
                } catch (e) {}
            }
        }
        onExited: function() {
            eventRestart.restart();
        }
    }

    Timer {
        id: eventRestart
        interval: 2000
        repeat: false
        onTriggered: eventStream.running = true
    }

    // Lightweight single-shot status reader (audio, brightness, battery, IME)
    Process {
        id: statusPoll
        command: [
            "sh", "-c",
            "v=$(wpctl get-volume @DEFAULT_AUDIO_SINK@ 2>/dev/null || echo 'Volume: 0.50'); " +
            "b=$(brightnessctl get 2>/dev/null || echo -1); " +
            "bm=$(brightnessctl max 2>/dev/null || echo 1); " +
            "p=$(ls -d /sys/class/power_supply/BAT* 2>/dev/null | head -n1); " + // BAT0 or BAT1, by machine
            "bat=$(cat \"$p/capacity\" 2>/dev/null || echo -1); " +
            "bs=$(cat \"$p/status\" 2>/dev/null || echo ''); " +
            "ime=$(fcitx5-remote -n 2>/dev/null); " +
            "printf '%s|%s|%s|%s|%s|%s\\n' \"$v\" \"$b\" \"$bm\" \"$bat\" \"$bs\" \"$ime\""
        ]
        running: true
        stdout: SplitParser {
            onRead: function(line) {
                var parts = line.split("|");
                if (parts.length < 6) return;

                var vStr = parts[0].trim();
                var isMuted = vStr.indexOf("[MUTED]") !== -1;
                var m = vStr.match(/Volume:\s*([0-9.]+)/);
                var vPct = m ? Math.round(parseFloat(m[1]) * 100) : root.volumePct;
                root.muted = isMuted;
                root.volumePct = vPct;

                var bCur = parseInt(parts[1], 10);
                var bMax = parseInt(parts[2], 10);
                if (!isNaN(bCur) && !isNaN(bMax) && bCur >= 0 && bMax > 0) {
                    root.brightnessPct = Math.round((bCur * 100) / bMax);
                } else {
                    root.brightnessPct = -1;
                }

                var batVal = parseInt(parts[3], 10);
                root.batteryPct = (!isNaN(batVal) && batVal >= 0) ? batVal : -1;
                root.batteryStatus = parts[4].trim();

                root.imeEngine = parts[5].trim();
                if (root.pendingImeOsd) {
                    root.pendingImeOsd = false;
                    imeProfile.reload();
                    osd.osdVisible = false; // both cards stand in the same place
                    imeCard.show(Hud.imeItems(imeProfile.text(), root.imeEngine), root.imeEngine);
                }

                if (root.pendingVolOsd) {
                    root.pendingVolOsd = false;
                    osd.trigger(
                        isMuted ? "AUDIO MUTED" : "AUDIO VOLUME",
                        isMuted ? "MUTED" : (vPct + "%"),
                        Math.min(1.0, vPct / 100.0),
                        isMuted
                    );
                }
                if (root.pendingBrightOsd) {
                    root.pendingBrightOsd = false;
                    if (root.brightnessPct >= 0) {
                        osd.trigger(
                            "DISPLAY BRIGHTNESS",
                            root.brightnessPct + "%",
                            root.brightnessPct / 100.0,
                            false
                        );
                    }
                }
            }
        }
    }

    // Listen for systemd-logind Lock signal so `loginctl lock-session` (SYSTEM -> LOCK) triggers LockScreen.
    Process {
        id: logindMonitor
        command: ["dbus-monitor", "--system", "type='signal',interface='org.freedesktop.login1.Session',member='Lock'",
            "type='signal',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'"]
        running: true
        stdout: SplitParser {
            onRead: function(line) {
                // Before sleep, and once more on waking, where it does nothing if the lock already stands.
                if (/member=(Lock|PrepareForSleep)\b/.test(line)) {
                    lockScreen.lockNow();
                }
            }
        }
        onExited: logindRestart.restart()
    }
    Timer {
        id: logindRestart
        interval: 2000
        onTriggered: logindMonitor.running = true
    }

    // Sleep waits (logind allows about five seconds) until the lock covers the screen, so waking never shows the desktop.
    Process {
        command: ["systemd-inhibit", "--what=sleep", "--mode=delay", "--who=P3R Desktop", "--why=Locks the screen first", "cat"]
        stdinEnabled: true // cat ends with this shell, however it ends: a leftover would delay every sleep
        running: !lockScreen.secure
    }

    // IPC control socket for p3r-niri-session (--lock, --vol, --bright)
    SocketServer {
        id: shellIpc
        active: true
        path: root.runtimeDir + "/p3r-shell.sock"
        handler: Socket {
            id: clientSock
            parser: SplitParser {
                onRead: function(raw) {
                    var cmd = raw.trim();
                    if (cmd === "ping") {
                        clientSock.write("pong\n");
                        clientSock.flush();
                    } else if (cmd === "lock") {
                        lockScreen.lockNow();
                    } else if (cmd === "midnight") {
                        root.rehearseMidnight();
                    } else if (cmd === "day-change") {
                        dayChange.rehearse();
                    } else if (cmd === "day-ready") {
                        dayChange.ready(clientSock);
                    } else if (cmd === "space") {
                        space.toggle();
                    } else if (cmd === "notes") {
                        space.open = false;
                        notes.toggleLog();
                    } else if (cmd === "notes-close") {
                        notes.logOpen = false;
                        space.open = false;
                    } else if (cmd === "quiet") {
                        notes.quietByHand = !notes.quietByHand;
                    } else if (cmd.startsWith("display")) {
                        notes.logOpen = false;
                        space.open = false;
                        displayMenu.press(cmd.split(" ")[1] || "extend");
                    } else if (cmd === "osd-ime") {
                        root.pendingImeOsd = true;
                        statusPoll.running = false;
                        statusPoll.running = true;
                    } else if (cmd === "osd-vol") {
                        root.pendingVolOsd = true;
                        statusPoll.running = false;
                        statusPoll.running = true;
                    } else if (/^osd-bright \d+$/.test(cmd)) {
                        // Of all screens together, as p3r-daemon set it.
                        var pct = Math.min(100, parseInt(cmd.split(" ")[1], 10));
                        osd.trigger("DISPLAY BRIGHTNESS", pct + "%", pct / 100.0, false);
                    } else if (cmd === "osd-bright") {
                        root.pendingBrightOsd = true;
                        statusPoll.running = false;
                        statusPoll.running = true;
                    }
                }
            }
        }
    }
}
