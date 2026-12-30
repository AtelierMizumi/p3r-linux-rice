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
    required property var net
    signal trayMenu(var item, real x, var screen)
    property real recordingSince: 0
    property bool recordingStops: false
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
            Region { item: callOut.open ? callOut : null } // a message hangs out below the strip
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

        property real plateWidth: 0
        // Up to the readings, less the 90 units of the unread messages. A bare desktop moves the readings, not the names.
        readonly property real nameRoom: Hud.floorRoom(right.x + right.shift - 90, plateWidth, floors.length - 1)

        // A floor is called after the program in front on it. Names given to workspaces in niri's file are for its rules.
        Programs { id: programs }
        function floorName(ws) {
            return programs.nameOf(Hud.frontWindow(ws, hud.windows));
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
                Rectangle { width: parent.width; height: 64; color: hud.theme.strip }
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
                        readonly property real frontWidth: plated ? plate.width : num.implicitWidth + title.width + 62
                        width: here ? frontWidth : small.width + 30
                        height: 64
                        Binding { target: bar; property: "plateWidth"; value: floor.frontWidth; when: floor.here; restoreMode: Binding.RestoreNone }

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
                            width: bar.nameRoom > 0 ? Math.min(implicitWidth, bar.nameRoom) : implicitWidth
                            elide: Text.ElideRight
                            text: floor.modelData.idx + "F" + (floor.name && bar.nameRoom > 0 ? " " + floor.name : "")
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
                width: hud.notes.unread > 0 || hud.notes.quiet ? 66 : 0
                height: 64
                readonly property bool on: hud.notes.unread > 0 && !(bar.speaks && hud.notes.current)
                Image { id: letter; visible: false; y: 17; width: 48; height: 30; source: hud.art === "" ? "" : "file://" + hud.art + "/mail-envelope.png"; smooth: true; mipmap: true }
                Tint { source: letter; color: hud.notes.quiet ? hud.theme.dim : "white"; visible: count.on }
                Rectangle { visible: count.on; x: 34; y: 4; width: Math.max(26, number.implicitWidth + 12); height: 26; radius: 13; color: hud.notes.quiet ? hud.theme.mid : "#19e3f2" }
                Stamp {
                    id: number
                    theme: hud.theme
                    visible: count.on
                    x: 34 + (Math.max(26, implicitWidth + 12) - implicitWidth) / 2 - 1
                    anchors.baseline: parent.top
                    anchors.baselineOffset: 24
                    size: 21
                    text: Notes.countLabel(hud.notes.unread)
                    color: hud.notes.quiet ? "white" : "#0d1a8c"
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
                id: callOut
                theme: hud.theme
                art: hud.art
                anchors.left: floorRow.right
                anchors.leftMargin: 10
                z: 2 // on a small screen it lies over the readings for a moment
                room: Math.max(right.x - x - 24, Math.min(620, strip.width - x - 20))
                note: bar.speaks ? hud.notes.current : null
                beat: hud.notes.beat
                onFinished: hud.notes.fold()
                onChosen: id => hud.notes.choose(id)
                onClosed: id => hud.notes.close(id)
            }

            Row {
                id: right
                anchors.right: date.left
                readonly property real shift: hud.art === "" ? 0 : 230 * (1 - bar.tuck)
                anchors.rightMargin: 2 + shift
                // On a bare desktop only what is in danger stays.
                readonly property real away: -72 * (1 - bar.tuck)
                height: 64
                spacing: 12

                Tray {
                    theme: hud.theme
                    y: right.away
                    most: strip.width >= 1700 ? 4 : 2
                    onMenuAsked: (item, x) => hud.trayMenu(item, x, bar.screen)
                }
                NetPanel {
                    theme: hud.theme
                    net: hud.net
                    wide: strip.width >= 1700
                    y: net.trouble ? 0 : right.away
                    onChosen: hud.open("commu")
                }
                // The language being typed, on the small plate the game puts an item's picture on.
                Item {
                    y: right.away
                    width: 62
                    height: 64
                    Slab { y: 18; width: 58; height: 28; slant: 11; color: hud.imeLabel !== "EN" ? "#1f3fe8" : "#232a78" }
                    Stamp {
                        theme: hud.theme
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.horizontalCenterOffset: -2
                        anchors.baseline: parent.top
                        anchors.baselineOffset: 40
                        size: 23
                        text: hud.imeLabel
                        color: hud.imeLabel !== "EN" ? "white" : hud.theme.dim
                    }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Quickshell.execDetached([hud.sessionBin, "--ime", "next"]) }
                }
                PartyPanel {
                    visible: hud.cpuPct >= 0 && hud.memPct >= 0 && strip.width >= 1500
                    theme: hud.theme
                    art: hud.art
                    y: danger ? 0 : right.away
                    readings: [{ kind: "cpu", label: "CPU", value: Math.max(0, hud.cpuPct), target: "status" }, { kind: "memory", label: "RAM", value: Math.max(0, hud.memPct), target: "status" }]
                    onChosen: target => hud.open(target)
                }
                PartyPanel {
                    theme: hud.theme
                    art: hud.art
                    y: danger ? 0 : right.away
                    readonly property var sound: ({ kind: "sound", label: hud.muted ? "MUTE" : "VOL", value: hud.muted ? 0 : hud.volumePct, target: "equip" })
                    readings: hud.batteryPct >= 0 ? [{ kind: "battery", label: "BAT", value: hud.batteryPct, charging: hud.batteryStatus === "Charging" || hud.batteryStatus === "Full", target: "status" }, sound] : [sound]
                    onChosen: target => hud.open(target)
                    onTurned: up => Quickshell.execDetached([hud.sessionBin, "--vol", up ? "+5%" : "-5%"])
                }
                // Last, beside the date: a message that slides in from the left does not reach it.
                RecordPlate {
                    theme: hud.theme
                    since: hud.recordingSince
                    stopping: hud.recordingStops
                    onStopAsked: Quickshell.execDetached([hud.sessionBin, "--record"])
                }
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
                // In the strip the water rests: with windows open the bar costs nothing.
                moving: hud.mayMove && bar.tuck < 1
                onClicked: hud.open("calendar")
            }
        }
    }
}
