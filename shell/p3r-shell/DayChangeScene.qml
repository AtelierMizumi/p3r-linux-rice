import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "DayChange.js" as Day
import "Hud.js" as Hud

// The game's change of day, over every screen. A program of its own, started by DayChange.qml while the lock still stands: it
// shows the lock's picture, tells the shell it is ready, and moves at the word "go". Gone when it ends.
// P3R_DAY_DIR holds what build-day-change.py made, P3R_DAY_DATE is the new date.
ShellRoot {
    id: root

    readonly property string dir: Quickshell.env("P3R_DAY_DIR") || ""
    readonly property var today: Day.fromKey(Quickshell.env("P3R_DAY_DATE") || "")
    /// Previews hold the scene at one moment.
    readonly property real still: Number(Quickshell.env("P3R_DAY_STILL") || -1)
    property var made: null
    property bool going: false
    property real began: 0
    property real t: 0

    readonly property var curves: made ? made.curves : null
    readonly property real o: t - Day.T.open
    readonly property real out: t - Day.T.out
    readonly property bool open: o >= 0
    function cv(name, at, channel) { return Day.curve(curves[name][channel || 0], at); }
    function moon(date) { return Hud.moonPicture(Hud.moonFraction(date)); }

    FileView { id: file; path: root.dir + "/day.json"; blockLoading: true }
    Component.onCompleted: {
        Quickshell.watchFiles = false;
        try {
            if (!today)
                throw new Error("no date");
            root.made = JSON.parse(file.text());
        } catch (e) {
            console.error("day change: " + e);
            Qt.callLater(() => Qt.exit(1)); // before the event loop runs, an exit is forgotten
        }
        if (still >= 0)
            t = still;
    }

    // The shell's socket: its end is the end of the scene too.
    property int drawn: 0
    onDrawnChanged: if (drawn === Quickshell.screens.length) { line.write("day-ready\n"); line.flush(); }
    Socket {
        id: line
        path: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/p3r-shell.sock"
        connected: true
        parser: SplitParser { onRead: word => { if (word.trim() === "go") root.going = true; } }
        onConnectedChanged: if (!connected) Qt.quit()
        onError: Qt.exit(3)
    }

    FrameAnimation {
        running: root.going && root.still < 0
        onTriggered: {
            if (root.began === 0)
                root.began = Date.now();
            root.t = (Date.now() - root.began) / 1000;
            if (root.t > Day.T.end)
                Qt.quit();
        }
    }

    component Sprite: ShaderEffect {
        property string name
        property real px // where the shape's own origin stands
        property real py
        property real k: 1
        property color col: "white"
        property real bars: 1
        readonly property var box: root.made && root.made.sprites[name] || [0, 0, 0, 0]
        x: px + box[0] * k
        y: py + box[1] * k
        width: box[2] * k
        height: box[3] * k
        property point place: Qt.point(x, y)
        property size size: Qt.size(width, height)
        property var src: Image { source: name === "" ? "" : "file://" + root.dir + "/" + name + ".png"; mipmap: true }
        fragmentShader: "shaders/tint.frag.qsb"
    }
    // A strip across the screen that falls to the right with the game's slope; `from` and `to` are its edges at the left.
    component Slant: Rectangle {
        property real from
        property real to
        x: -9
        y: from
        width: 1938
        height: Math.max(0, to - from)
        antialiasing: true
        transform: Matrix4x4 { matrix: Qt.matrix4x4(1, 0, 0, 0, Day.SLOPE, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
    }

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: win
            required property var modelData
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "p3r-day-change"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
            color: "transparent"

            Item {
                id: all
                anchors.fill: parent
                focus: true
                // The Enter that opened the lock may still be on its way.
                Keys.onPressed: event => { event.accepted = true; if (!event.isAutoRepeat && root.t > 0.25) Qt.quit(); }

                readonly property real k: width / 1920
                readonly property real rest: (height / k - 1080) / 2 // above and below the frame

                layer.enabled: true
                layer.samples: 4
                layer.effect: ShaderEffect {
                    property var src
                    property real edge: 2573 - (root.t - Day.T.wipe) * 5568
                    property size size: Qt.size(1920, all.height / all.k)
                    property real above: all.rest
                    fragmentShader: "shaders/wipe.frag.qsb"
                }
                layer.samplerName: "src"

                // What the lock shows at this moment, until the blue has covered it.
                Rectangle { anchors.fill: parent; color: "#050a26"; visible: !root.open }
                TitleScene {
                    id: title
                    anchors.fill: parent
                    visible: !root.open
                    dir: Quickshell.env("P3R_TITLE_DIR") || ""
                    scene: Quickshell.env("P3R_TITLE_SCENE") || "day"
                    face: ({ phase: "checking", text: "", message: "Checking…", error: false })
                    now: new Date(Number(Quickshell.env("P3R_TITLE_NOW")) || Date.now())
                    clock: Number(Quickshell.env("P3R_TITLE_CLOCK")) || 0
                    mayMove: false
                }
                property bool told: false
                readonly property bool complete: root.made !== null && (title.pictured || title.dir === "")
                Connections {
                    target: all.Window.window
                    enabled: all.complete && !all.told
                    function onFrameSwapped() { all.told = true; root.drawn++; }
                }
                Timer { interval: 30; repeat: true; running: all.complete && !all.told; onTriggered: all.Window.window.update() }

                Rectangle { anchors.fill: parent; color: "#084b9c"; visible: root.open }
                Loader {
                    active: root.curves !== null
                    y: all.rest * all.k
                    scale: all.k
                    transformOrigin: Item.TopLeft
                    width: 1920
                    height: 1080
                    sourceComponent: Frame { }
                }
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.AllButtons
                    onPressed: if (root.t > 0.25) Qt.quit()
                }
            }
        }
    }

    component Great: Sprite {
        property real aside
        px: 1688 + aside
        py: 844
        k: 0.945
        col: "#fffbd8"
    }

    component Frame: Item {
        id: f
        readonly property real t: root.t
        readonly property real up: root.cv("CenterBlueBand_Out", root.out) * 1100
        readonly property real mask: root.cv("InRect_Mask", root.o)
        readonly property real gap: 420 * (1 - mask) // the planes start inside the band's place and open to its edges
        readonly property real thick: mask >= 1 ? 6000 : mask * 1500
        readonly property real light: Day.unit((root.o - 0.1) / 0.3)
        readonly property real aside: root.out > 0.1 ? 700 * Math.pow(Day.unit((root.out - 0.1) / 0.45), 1.6) : 0
        readonly property var yesterday: Day.addDays(root.today, -1)

        // The blue rises from below, then two dark planes open out of it and leave the band.
        Slant { visible: !root.open; from: Day.mix(1090, -580, root.cv("InRect", f.t)); to: 4000; color: "#084b9c" }
        Slant { visible: root.open; from: 152 - f.gap - f.up - f.thick; to: 152 - f.gap - f.up; color: "#1a1927" }
        Slant { visible: root.open; from: 417 + f.gap - f.up; to: 417 + f.gap - f.up + f.thick; color: "#1a1927" }

        // The great moon stands behind the band.
        Item {
            visible: root.open
            Great { aside: f.aside; name: "big-body"; col: "white"; opacity: 0.19 * f.light }
            Repeater {
                model: [f.yesterday, root.today]
                Great {
                    aside: f.aside
                    required property var modelData
                    required property int index
                    readonly property int phase: root.moon(modelData)
                    name: phase === 29 ? "" : "big-" + phase
                    opacity: 0.21 * f.light * Day.unit(root.cv("BigMoonAge_InOut", f.t - Day.T.move, 1 - index))
                }
            }
        }
        Slant { visible: root.open; from: 152 - f.up; to: 417 - f.up; color: "#084b9c" }

        // Inside the band: year, month, days to the full moon, the rings.
        Slant {
            id: band
            readonly property real w: Day.unit((root.o - 0.03) / 0.13)
            visible: root.open && w > 0
            from: Math.max(152 - f.up, w < 1 ? 287 - 150 * w : -9999)
            to: Math.min(417 - f.up, w < 1 ? 287 + 150 * w : 9999)
            color: "transparent"
            clip: true
            Item {
                transform: Matrix4x4 { matrix: Qt.matrix4x4(1, 0, 0, 9, -Day.SLOPE, 1, 0, -band.from - 9 * Day.SLOPE, 0, 0, 1, 0, 0, 0, 0, 1) }
                Repeater {
                    model: String(root.today.getFullYear()).split("")
                    Sprite {
                        required property string modelData
                        required property int index
                        name: "year-" + modelData
                        px: 187 + index * 38.6 - (modelData === "0" ? 11.8 : 0)
                        py: 342.5
                        k: 0.083
                    }
                }
                Image { x: 165; y: 376; source: "file://" + root.dir + "/name-" + root.today.getMonth() + ".png" }
                Sprite { name: "month-" + root.today.getMonth(); px: 475; py: 431; k: 0.3846 }
                Image { x: 1510; y: 640; opacity: 0.17 * f.light; source: "file://" + root.dir + "/limit-word.png" }
                Repeater {
                    model: [f.yesterday, root.today]
                    Item {
                        id: limit
                        required property var modelData
                        required property int index
                        readonly property real come: Day.unit((f.t - Day.T.limit) / 0.2)
                        visible: index === 0 ? come <= 0 : come > 0
                        opacity: 0.3 * f.light
                        readonly property int phase: root.moon(modelData)
                        readonly property string word: phase === 14 ? "limit-full" : phase === 29 ? "limit-new" : phase === 6 || phase === 22 ? "limit-half" : ""
                        Repeater {
                            model: limit.word !== "" ? [limit.word] : String(Hud.daysToFullMoon(limit.modelData)).padStart(2, " ").split("")
                            Sprite {
                                required property string modelData
                                required property int index
                                name: limit.word !== "" ? modelData : modelData === " " ? "" : "limit-" + modelData
                                px: limit.word !== "" ? 1694 : 1621 + index * 209
                                py: limit.word !== "" ? 786 : 789
                                k: limit.word === "limit-half" ? 0.5 : limit.word !== "" ? 0.54 : 0.533
                                col: "#bc8eba"
                                bars: limit.index === 0 ? 1 : limit.come
                            }
                        }
                    }
                }
                Repeater {
                    model: [0, 2]
                    Rectangle {
                        required property int modelData
                        readonly property real r: f.t - Day.T.rip
                        readonly property real outer: 226 * root.cv("Ripple", r, modelData)
                        readonly property real inner: Math.max(0, 226 * root.cv("Ripple", r, modelData + 1))
                        visible: r > (modelData ? 0.1 : 0.02) && r < 1.05 && outer - inner > 0.3
                        opacity: Day.unit(r / 0.2667)
                        x: 1068 - outer
                        y: 606 - outer
                        width: 2 * outer
                        height: 2 * outer
                        radius: outer
                        color: "transparent"
                        border.width: outer - inner
                        border.pixelAligned: false
                        border.color: "#4f8ff2"
                        antialiasing: true
                    }
                }
            }
        }

        // The line runs in from below left and goes back the same way.
        Rectangle {
            readonly property real end: Math.min(1960, root.out > 0.2 ? 1874 - 3510 * (root.out - 0.27) : 1140 + 3550 * (root.o - 0.03))
            visible: root.open && end > 560
            x: 560
            y: 1080 + 80 * 0.682 - 4
            width: (end - 560) * Math.hypot(1, 0.682)
            height: 8
            color: "white"
            antialiasing: true
            transformOrigin: Item.Left
            rotation: -Math.atan(0.682) * 180 / Math.PI
        }

        // The ladder of days.
        Repeater {
            model: 12
            Item {
                id: step
                required property int index
                readonly property var r: Day.row(index - 5, f.t, root.curves)
                readonly property var shown: r || ({ alpha: 0, x: 0, y: 0, drop: 0, sel: 0, big: 1, rise: 0, moonX: 0, moonY: 0 })
                readonly property date day: Day.addDays(root.today, index - 6)
                readonly property int n: day.getDate()
                readonly property int week: day.getDay()
                readonly property bool free: week === 0 || week === 6
                readonly property int phase: root.moon(day)
                visible: r !== null
                opacity: shown.alpha
                Sprite { name: step.n > 9 ? "digit-" + Math.floor(step.n / 10) : ""; px: step.shown.x - 66.5 * step.shown.big; py: step.shown.y; k: 0.104 * step.shown.big }
                Sprite { name: "digit-" + step.n % 10; px: step.shown.x; py: step.shown.y; k: 0.104 * step.shown.big }
                Sprite { name: "week-" + step.week; px: step.shown.x + 103.5; py: step.shown.y + (step.free ? 10 : 24) + step.shown.rise + step.shown.drop; k: 0.32 }
                Rectangle {
                    visible: step.free
                    x: step.shown.x + 55.5
                    y: step.shown.y + 28 + step.shown.rise + step.shown.drop
                    width: 95
                    height: 12
                    color: step.week === 0 ? "#e02b22" : "#2fb2dd"
                }
                readonly property real sel: shown.sel
                function between(a, b) { return Qt.rgba(Day.mix(a[0], b[0], sel) / 255, Day.mix(a[1], b[1], sel) / 255, Day.mix(a[2], b[2], sel) / 255, 1); }
                Sprite { name: "disc"; px: step.shown.moonX + 14; py: step.shown.moonY + 15; k: 0.335; col: "#053f7e"; opacity: step.sel }
                Sprite { name: "mini-body"; px: step.shown.moonX; py: step.shown.moonY; k: 0.312; col: step.between([142, 141, 147], [26, 25, 39]) }
                Sprite { name: step.phase === 29 ? "" : "mini-" + step.phase; px: step.shown.moonX; py: step.shown.moonY; k: 0.312; col: step.between([255, 255, 255], [227, 220, 8]) }
                Sprite { name: "rim"; px: step.shown.moonX + 1.5; py: step.shown.moonY + 1.5; k: 0.312; opacity: step.sel }
            }
        }
    }
}
