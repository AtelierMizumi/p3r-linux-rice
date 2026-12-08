import QtQuick
import Quickshell
import Quickshell.Io

ShellRoot {
    id: root

    readonly property string wallpaperPath: Quickshell.env("P3R_WALLPAPER") || ""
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
    property string imeLabel: "EN"
    property date nowDate: new Date()
    property bool pendingVolOsd: false
    property bool pendingBrightOsd: false

    Theme {
        id: theme
    }

    WallpaperLayer {
        theme: theme
        wallpaperPath: root.wallpaperPath
    }

    HudBar {
        theme: theme
        workspaces: root.workspaces
        windows: root.windows
        focusedOutput: root.focusedOutput
        volumePct: root.volumePct
        muted: root.muted
        brightnessPct: root.brightnessPct
        batteryPct: root.batteryPct
        batteryStatus: root.batteryStatus
        imeLabel: root.imeLabel
        nowDate: root.nowDate
        sessionBin: root.sessionBin
    }

    OsdOverlay {
        id: osd
        theme: theme
    }

    LockScreen {
        id: lockScreen
        theme: theme
    }

    // 15s clock tick (zero idle 60fps animations)
    Timer {
        interval: 15000
        running: true
        repeat: true
        onTriggered: {
            root.nowDate = new Date();
            if (!statusPoll.running) {
                statusPoll.running = true;
            }
        }
    }

    // Event-driven Niri IPC state sync (workspaces & windows)
    function refreshNiriState() {
        if (!wsQuery.running) wsQuery.running = true;
        if (!winQuery.running) winQuery.running = true;
    }

    Process {
        id: wsQuery
        command: ["niri", "msg", "--json", "workspaces"]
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
                    } else if (ev.WorkspaceActivated || ev.WindowFocusChanged || ev.WindowsChanged || ev.WindowOpenedOrChanged || ev.WindowClosed || ev.WorkspaceUrgencyChanged) {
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
            "bat=$(cat /sys/class/power_supply/BAT0/capacity 2>/dev/null || echo -1); " +
            "bs=$(cat /sys/class/power_supply/BAT0/status 2>/dev/null || echo ''); " +
            "ime=$(fcitx5-remote 2>/dev/null || echo 1); " +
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

                var imeVal = parts[5].trim();
                root.imeLabel = imeVal === "2" ? "IME" : "EN";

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
        command: ["dbus-monitor", "--system", "type='signal',interface='org.freedesktop.login1.Session',member='Lock'"]
        running: true
        stdout: SplitParser {
            onRead: function(line) {
                if (line.indexOf("member=Lock") !== -1) {
                    lockScreen.lockNow();
                }
            }
        }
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
                    } else if (cmd === "osd-vol") {
                        root.pendingVolOsd = true;
                        statusPoll.running = false;
                        statusPoll.running = true;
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
