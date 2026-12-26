import QtQuick
import Quickshell
import Quickshell.Wayland
import "Hud.js" as Hud
import "Notes.js" as Notes

// The top of every screen: floors, notifications, vitals, date and moon. While windows are open it is a strip, drawn in
// a space 64 units high and scaled to `stripHeight`. On a bare desktop the strip leaves and the floor and the date stand
// free at the game's own size. Without the game's art (`art` empty) it is always the strip, with a drawn date.
Variants {
    id: hud
    model: Quickshell.screens

    required property var theme
    required property var workspaces
    required property var windows
    required property string focusedOutput
    required property int volumePct
    required property bool muted
    required property int cpuPct
    required property int memPct
    required property int batteryPct
    required property string batteryStatus
    required property string imeLabel
    required property var nowDate
    required property string sessionBin
    required property var notes
    property bool darkHour: true
    property string art: ""
    property bool mayMove: true // false on battery or behind the lock: the water stands still
    readonly property int stripHeight: 56

    function open(screen) {
        Quickshell.execDetached([sessionBin, "--toggle", screen]);
    }

    PanelWindow {
        id: bar
        required property var modelData
        screen: modelData

        anchors { top: true; left: true; right: true }
        // Taller than the strip so ripples and hard shadows can fall over the windows; clicks there go through.
        implicitHeight: 176
        exclusiveZone: hud.stripHeight
        exclusionMode: ExclusionMode.Normal
        // An urgent message is seen over a fullscreen window too; everything else stays under it.
        WlrLayershell.layer: speaks && hud.notes.current && hud.notes.current.urgent ? WlrLayer.Overlay : WlrLayer.Top
        WlrLayershell.namespace: "p3r-hud"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        color: "transparent"
        mask: Region {
            width: bar.width
            height: hud.stripHeight
            Region { x: bar.width - (bar.bare ? 550 : 0); width: bar.bare ? 550 : 0; height: bar.bare ? 136 : 0 }
        }

        readonly property string outputName: modelData && modelData.name ? modelData.name : ""
        readonly property bool speaks: hud.focusedOutput === "" || hud.focusedOutput === outputName
        readonly property bool bare: hud.art !== "" && Hud.outputEmpty(hud.workspaces, hud.windows, outputName)
        // 1: the strip is in place, 0: the bare desktop.
        property real tuck: bare ? 0 : 1
        Behavior on tuck { NumberAnimation { duration: 450; easing.type: Easing.OutCubic } }
        readonly property var floors: {
            const mine = hud.workspaces.filter(w => !w.output || outputName === "" || w.output === outputName);
            return mine.filter(w => w.is_active || w.is_urgent || w.name || w.active_window_id !== null)
                .sort((a, b) => a.idx - b.idx);
        }

        // What a floor holds: its own name, or the program in front on it.
        function floorName(ws) {
            if (ws.name)
                return ws.name;
            const w = hud.windows.find(w => w.id === ws.active_window_id) || hud.windows.find(w => w.workspace_id === ws.id);
            if (!w)
                return "";
            const last = (w.app_id || "").split(".").pop().replace(/[-_]/g, " ");
            return last.charAt(0).toUpperCase() + last.slice(1);
        }

        Item {
            id: strip
            readonly property real k: hud.stripHeight / 64
            width: bar.width / k
            height: 64
            scale: k
            transformOrigin: Item.TopLeft

            Item {
                y: -72 * (1 - bar.tuck)
                width: parent.width
                Rectangle { y: 64; width: parent.width; height: 7; color: hud.theme.shadow; opacity: 0.6 }
                Rectangle { width: parent.width; height: 64; color: hud.theme.strip }
                Rectangle { y: 62; width: parent.width; height: 2; color: hud.theme.main; opacity: 0.45 }
            }

            Row {
                id: floorRow
                height: 64
                Repeater {
                    model: ScriptModel { values: bar.floors; objectProp: "id" }
                    Item {
                        id: floor
                        required property var modelData
                        required property int index
                        readonly property bool here: modelData.is_active
                        readonly property string name: bar.floorName(modelData)
                        readonly property bool first: index === 0
                        readonly property bool plated: here && hud.art !== ""
                        readonly property bool drawn: here && !plated
                        width: plated ? plate.width : here ? num.implicitWidth + title.width + 62 : small.implicitWidth + 30
                        height: 64

                        // "Thebel 16F" as in the game's dungeon: the digits stand over the plate's upper edge.
                        Rectangle {
                            id: plate
                            visible: floor.plated
                            readonly property real size: 0.62 - 0.22 * bar.tuck
                            readonly property real numbers: Hud.floorWidth(floor.modelData.idx)
                            x: floor.first ? -4 : 0
                            y: 29 - 21 * bar.tuck
                            width: plateName.x + (plateName.text === "" ? 0 : plateName.width + 14) + (numbers + 60) * size + 16
                            height: 64 - 13 * bar.tuck
                            topRightRadius: 6
                            topLeftRadius: floor.first ? 0 : 6
                            color: Hud.period(hud.nowDate, hud.darkHour).key === "dark" ? "#0a3a1c" : "#191a5c"
                            Text {
                                id: plateName
                                x: 34 - 14 * bar.tuck
                                y: digits.y + 112 * plate.size - baselineOffset
                                width: Math.min(implicitWidth, 190)
                                elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: floor.name
                                font.family: hud.theme.mainFont
                                font.pixelSize: 28 - 7 * bar.tuck
                                font.weight: Font.DemiBold
                                color: "white"
                            }
                            Item {
                                id: digits
                                x: plateName.x + (plateName.text === "" ? 0 : plateName.width + 14)
                                y: parent.height * 0.76 - 112 * plate.size
                                scale: plate.size
                                transformOrigin: Item.TopLeft
                                component Glyph: Image { smooth: true; mipmap: true }
                                Repeater {
                                    model: floor.plated ? Hud.floorDigits(floor.modelData.idx) : []
                                    Glyph { required property var modelData; x: modelData.x; source: "file://" + hud.art + "/floor-" + modelData.name + ".png" }
                                }
                                Glyph { x: plate.numbers; y: 45; source: floor.plated ? "file://" + hud.art + "/floor-F.png" : "" }
                            }
                        }
                        Slab { visible: floor.drawn; x: floor.first ? -30 : 6; y: 5; width: parent.width + (floor.first ? 38 : 2); height: 59; slant: 24; color: hud.theme.main }
                        Slab { visible: floor.drawn; x: floor.first ? -30 : 0; width: parent.width + (floor.first ? 24 : -6); height: 58; slant: 24; color: "white" }
                        Rectangle { visible: floor.drawn; x: floor.first ? 0 : 23; width: parent.width - (floor.first ? 6 : 29); height: 4; color: hud.theme.red }
                        Stamp {
                            id: num
                            visible: floor.drawn
                            theme: hud.theme
                            x: floor.first ? 16 : 28
                            anchors.baseline: parent.top
                            anchors.baselineOffset: 43
                            size: 36
                            text: floor.modelData.idx + "F"
                            color: "black"
                        }
                        Text {
                            id: title
                            visible: floor.drawn
                            anchors.left: num.right
                            anchors.leftMargin: 9
                            anchors.baseline: num.baseline
                            width: Math.min(implicitWidth, 150)
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: floor.name
                            font.family: hud.theme.mainFont
                            font.pixelSize: 20
                            font.weight: Font.DemiBold
                            color: "black"
                        }
                        Slab { visible: !floor.here && floor.modelData.is_urgent; x: 4; y: 12 + (hud.art === "" ? 0 : 27 * (1 - bar.tuck)); width: parent.width - 4; height: 38; slant: 10; color: hud.theme.red }
                        Text {
                            id: small
                            visible: !floor.here
                            x: 18
                            y: 21 + (hud.art === "" ? 0 : 27 * (1 - bar.tuck))
                            style: bar.tuck < 0.5 ? Text.Raised : Text.Normal
                            styleColor: "#c0000014"
                            textFormat: Text.PlainText
                            text: floor.modelData.idx + "F" + (floor.name ? " " + (floor.name.length > 14 ? floor.name.slice(0, 13) + "…" : floor.name) : "")
                            font.family: hud.theme.mainFont
                            font.pixelSize: 18
                            font.weight: Font.Medium
                            color: floor.modelData.is_urgent ? "white" : over.containsMouse ? hud.theme.hi : hud.theme.dim
                        }
                        MouseArea {
                            id: over
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (floor.here)
                                    hud.open("root");
                                else {
                                    // Floors are counted per screen, so the screen has to be chosen first.
                                    Quickshell.execDetached(["sh", "-c", "niri msg action focus-monitor \"$1\"; niri msg action focus-workspace \"$2\"", "sh", floor.modelData.output || bar.outputName, "" + floor.modelData.idx]);
                                }
                            }
                        }
                    }
                }
            }

            // Unread messages wait here; the call-out folds into this very spot.
            Item {
                id: count
                anchors.left: floorRow.right
                anchors.leftMargin: 14
                width: hud.notes.unread > 0 || hud.notes.quiet ? 48 : 0
                height: 64
                readonly property bool on: hud.notes.unread > 0 && !(bar.speaks && hud.notes.current)
                Slab { x: 5; y: 18; width: 44; height: 36; slant: 8; color: hud.theme.shadow; visible: count.on }
                Slab { x: 0; y: 14; width: 44; height: 36; slant: 8; color: hud.notes.quiet ? hud.theme.mid : hud.theme.red; visible: count.on }
                Stamp {
                    theme: hud.theme
                    visible: count.on
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.baseline: parent.top
                    anchors.baselineOffset: 42
                    size: hud.notes.unread > 99 ? 18 : hud.notes.unread > 9 ? 23 : 27
                    text: Notes.countLabel(hud.notes.unread)
                }
                Text {
                    visible: hud.notes.quiet && hud.notes.unread === 0
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Quiet"
                    font.family: hud.theme.mainFont
                    font.pixelSize: 15
                    font.weight: Font.Medium
                    color: hud.theme.dim
                }
                Ripple { id: landed; x: 22; y: 32; reach: 46; duration: 600; color: hud.theme.hi }
                onOnChanged: if (on && bar.speaks) landed.start()
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: hud.notes.toggleLog()
                }
            }

            CallOut {
                theme: hud.theme
                anchors.left: floorRow.right
                anchors.leftMargin: 10
                room: right.x - x - 24
                note: bar.speaks ? hud.notes.current : null
                beat: hud.notes.beat
                onFinished: hud.notes.fold()
                onChosen: id => hud.notes.choose(id)
                onClosed: id => hud.notes.close(id)
            }

            Row {
                id: right
                anchors.right: date.left
                anchors.rightMargin: 2 + (hud.art === "" ? 0 : 230 * (1 - bar.tuck))
                // On a bare desktop only what is in danger stays.
                readonly property real away: -72 * (1 - bar.tuck)
                height: 64
                spacing: 12

                // Sound and input language: two quiet lines, wheel and click as before.
                Column {
                    y: 11 + right.away
                    width: 70
                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignRight
                        text: hud.muted ? "Muted" : "Vol " + hud.volumePct
                        font.family: hud.theme.mainFont
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: hud.muted ? "#ff8fa6" : hud.theme.dim
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: hud.open("equip")
                            onWheel: wheel => Quickshell.execDetached([hud.sessionBin, "--vol", wheel.angleDelta.y > 0 ? "+5%" : "-5%"])
                        }
                    }
                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignRight
                        text: hud.imeLabel === "IME" ? "VI" : "EN"
                        font.family: hud.theme.mainFont
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: hud.imeLabel === "IME" ? hud.theme.hi : hud.theme.dim
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Quickshell.execDetached(["fcitx5-remote", "-t"])
                        }
                    }
                }
                Vital { visible: hud.cpuPct >= 0 && strip.width >= 1500; theme: hud.theme; y: danger ? 0 : right.away; kind: "cpu"; label: "CPU"; value: Math.max(0, hud.cpuPct); onClicked: hud.open("status") }
                Vital { visible: hud.memPct >= 0 && strip.width >= 1500; theme: hud.theme; y: danger ? 0 : right.away; kind: "memory"; label: "RAM"; value: Math.max(0, hud.memPct); onClicked: hud.open("status") }
                Vital { visible: hud.batteryPct >= 0; theme: hud.theme; y: danger ? 0 : right.away; kind: "battery"; label: "BAT"; value: Math.max(0, hud.batteryPct); charging: hud.batteryStatus === "Charging" || hud.batteryStatus === "Full"; onClicked: hud.open("status") }
            }

            Item {
                id: date // the drawn date, for a desktop without the game's art; its place is kept either way
                visible: hud.art === ""
                anchors.right: parent.right
                width: 396
                height: 64
                clip: true
                Slab { width: parent.width + 40; height: 64; slant: 24; color: hud.theme.mid }
                Repeater {
                    model: 7
                    Slab { required property int index; x: 18 + index * 60; width: 46; height: 64; slant: 24; color: hud.theme.main; opacity: 0.18 }
                }
                WaterWord {
                    x: 26
                    y: 5
                    width: 360
                    height: 56
                    family: hud.theme.titleFont
                    text: Hud.dayWord(hud.nowDate, hud.darkHour)
                    above: Qt.alpha(hud.theme.main, 0.55)
                    below: Qt.lighter(hud.theme.main, 1.3)
                }
                Stamp {
                    id: dayText
                    theme: hud.theme
                    anchors.right: week.left
                    anchors.rightMargin: 4
                    anchors.baseline: parent.top
                    anchors.baselineOffset: 37
                    size: 44
                    drop: 2.5
                    upright: true
                    text: (hud.nowDate.getMonth() + 1) + "/" + hud.nowDate.getDate()
                    shade: hud.theme.shadow
                }
                // The weekday hangs in a downward triangle: Saturday blue, Sunday red, other days dark.
                Canvas {
                    id: week
                    anchors.right: parent.right
                    anchors.rightMargin: 68
                    y: 5
                    width: 46
                    height: 34
                    property color plate: hud.nowDate.getDay() === 0 ? hud.theme.red : hud.nowDate.getDay() === 6 ? "#1b86d8" : hud.theme.shadow
                    onPlateChanged: requestPaint()
                    onPaint: {
                        const g = getContext("2d");
                        g.reset();
                        g.fillStyle = plate;
                        g.beginPath();
                        g.moveTo(0, 0);
                        g.lineTo(width, 0);
                        g.lineTo(width / 2, height);
                        g.closePath();
                        g.fill();
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: -1
                        text: hud.theme.dayName(hud.nowDate)
                        font.family: hud.theme.titleFont
                        font.pixelSize: 20
                        font.weight: Font.Bold
                        color: "white"
                    }
                }
                Text {
                    anchors.right: week.right
                    anchors.rightMargin: 2
                    anchors.baseline: parent.top
                    anchors.baselineOffset: 57
                    text: hud.theme.timeLabel(hud.nowDate) + "  " + Hud.period(hud.nowDate, hud.darkHour).label
                    font.family: hud.theme.mainFont
                    font.pixelSize: 16
                    font.weight: Font.Bold
                    color: hud.theme.hi
                    style: Text.Outline
                    styleColor: hud.theme.body
                }
                Rectangle { x: parent.width - 57; y: 11; width: 48; height: 48; radius: 24; color: hud.theme.shadow }
                Rectangle { x: parent.width - 60; y: 8; width: 48; height: 48; radius: 24; color: "#e9c52c" }
                Moon {
                    x: parent.width - 58; y: 10; width: 44; height: 44
                    phase: Hud.moonFraction(hud.nowDate)
                    lit: "#ffd23a"
                    dark: "#141428"
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: hud.open("calendar")
                }
            }
        }

        Loader {
            active: hud.art !== ""
            anchors.right: parent.right
            sourceComponent: GameDate {
                art: hud.art
                now: hud.nowDate
                darkHour: hud.darkHour
                tuck: bar.tuck
                stripHeight: hud.stripHeight
                moving: hud.mayMove
                onClicked: hud.open("calendar")
            }
        }
    }
}
