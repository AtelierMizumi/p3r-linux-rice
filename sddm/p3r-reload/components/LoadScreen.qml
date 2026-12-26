import QtQuick
import QtQuick.Shapes
import "Slots.js" as Slots
import "Hud.js" as Hud

// The game's Load screen as a login: sessions are the save slots, the chosen slot holds the password.
// All places are for 1920x1080; other sizes scale by height and stay at the left.
FocusScope {
    id: screen
    required property var sessions // [{ name }]
    property int selected: 0
    required property string userName
    property bool severalUsers: false
    property string message: ""
    property bool error: false
    property bool busy: false
    property bool capsLock: false
    readonly property bool ready: background.status === Image.Ready && atlas0.status === Image.Ready && atlas2.status === Image.Ready
        && word.status === Image.Ready && amrys.status === FontLoader.Ready

    signal login(string password)
    signal powerRequested()
    signal userRequested()
    signal edited()

    /** The password was wrong: empty the field, keep the session and the keyboard. */
    function refused() {
        input.text = "";
        input.forceActiveFocus();
        shake.restart();
    }
    /** Keys go to the password; `powerBar` gets them first while it is open. */
    property Item powerBar: null
    readonly property bool powerOpen: powerBar !== null && powerBar.visible

    readonly property color ink: "#0d0a44"
    readonly property color sky: "#70a4f0"
    readonly property real slope: .2955
    readonly property real pitch: 129.7
    // A slot reaches to 1643: narrow screens shrink rather than lose the clock.
    readonly property real unit: Math.max(.1, Math.min(height / 1080, width / 1660))
    readonly property real wide: width / unit
    readonly property real high: height / unit

    property int topRow: 0
    property int previousRow: 0
    readonly property int row: selected - topRow
    property date now: new Date()

    function choose(index) {
        if (busy || index === selected || index < 0 || index >= sessions.length)
            return;
        const old = row;
        selected = index;
        previousRow = Math.max(0, Math.min(old, Slots.VISIBLE - 1));
        moved.restart();
        edited();
    }
    function follow() { topRow = Slots.first(selected, topRow, sessions.length); }
    onSelectedChanged: follow()
    onSessionsChanged: follow()

    // Seconds since the screen opened and since the last move, as in the sketch.
    property real t: 0
    property real dt: 9
    function clamp(v) { return Math.max(0, Math.min(1, v)); }
    function ease(v) { return 1 - Math.pow(1 - clamp(v), 3); }
    function slotY(r) { return 164.8 + r * pitch; }
    onVisibleChanged: if (visible) opening.restart()
    NumberAnimation { id: opening; target: screen; property: "t"; from: 0; to: 1; duration: 1000; running: screen.visible && screen.ready }
    NumberAnimation { id: moved; target: screen; property: "dt"; from: 0; to: .3; duration: 300 }
    property real shakeX: 0
    SequentialAnimation {
        id: shake
        NumberAnimation { target: screen; property: "shakeX"; to: 14; duration: 26 }
        NumberAnimation { target: screen; property: "shakeX"; to: -11; duration: 52 }
        NumberAnimation { target: screen; property: "shakeX"; to: 8; duration: 52 }
        NumberAnimation { target: screen; property: "shakeX"; to: -5; duration: 52 }
        NumberAnimation { target: screen; property: "shakeX"; to: 0; duration: 52 }
    }
    Timer { interval: 1000; repeat: true; running: screen.visible; onTriggered: screen.now = new Date() }

    // The art the installer copies. Loaded at once: `ready` decides between this screen and the plain one.
    Image { id: atlas0; source: "../art/atlas0.png"; visible: false }
    Image { id: atlas2; source: "../art/atlas2.png"; visible: false }
    FontLoader { id: amrys; source: "../art/Amrys-Medium.otf" }

    component Label: Text { // placed like a canvas text: at its baseline
        property real at: 0
        property real base: 0
        property real squeeze: 1
        x: at
        y: base - baselineOffset
        font.family: "Adwaita Sans"
        font.variableAxes: ({ opsz: 32 }) // the narrow cut for large letters; Qt does not choose it by itself
        renderTypeQuality: Text.VeryHighRenderTypeQuality
        textFormat: Text.PlainText
        transform: Scale { xScale: squeeze }
    }
    component Written: Label { // the game's list letters; a word they cannot write changes its font as a whole
        readonly property bool amrysHasIt: /^[\u0020-\u017f]*$/.test(text)
        font.family: amrysHasIt ? amrys.name : "Adwaita Sans"
        font.italic: true
    }
    component Glyph: AtlasPicture { density: screen.unit }

    Image {
        id: background
        anchors.fill: parent
        source: "../art/background.png"
        fillMode: Image.PreserveAspectCrop
    }

    Item {
        id: stage
        width: screen.wide
        height: screen.high
        scale: screen.unit
        transformOrigin: Item.TopLeft

        // White sheet, navy corner, the word.
        Item {
            y: -500 * (1 - screen.ease(screen.t / .3))
            Shape {
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1; fillColor: "#ffffff"
                    PathPolyline { path: [Qt.point(0, -700), Qt.point(stage.width + 700, -700), Qt.point(stage.width + 700, 20 + screen.slope * (stage.width + 700)), Qt.point(0, 20), Qt.point(0, -700)] }
                }
                ShapePath {
                    strokeWidth: -1; fillColor: "#00004a"
                    PathPolyline { path: [Qt.point(1522, 0), Qt.point(1522 - 900 / screen.slope, -900), Qt.point(stage.width + 700, -900), Qt.point(stage.width + 700, screen.slope * (stage.width - 822)), Qt.point(1522, 0)] }
                }
            }
            Image {
                id: word
                readonly property real out: 1 - screen.ease((screen.t - .1) / .35)
                x: 740 + out * 420
                y: out * 124 // along the sheet's edge, so the cut stays on it
                width: 1260
                height: 600
                source: "../art/word.png"
                mipmap: true
            }
        }

        // The other sessions.
        Repeater {
            model: screen.sessions
            Item {
                id: slot
                required property int index
                required property var modelData
                readonly property int place: index - screen.topRow
                readonly property bool cut: place === Slots.VISIBLE
                readonly property real shown: screen.ease((screen.t - .12 - place * .045) / .16)
                visible: place >= 0 && place <= Slots.VISIBLE && index !== screen.selected
                x: 198
                y: 190.8 + place * screen.pitch - (1 - shown) * 46
                width: 1400
                height: cut ? 53 : 120
                opacity: shown
                clip: true
                Rectangle { width: 1400; height: 120; color: screen.ink; opacity: slot.cut ? .86 : 1 }
                Glyph { x: -1; y: -6; atlas: atlas2; box: [512, 811, 606, 881]; colour: screen.sky }
                Label {
                    at: 26 - width / 2
                    base: 29
                    text: slot.index + 1
                    color: screen.ink
                    font.pixelSize: slot.index < 9 ? 37 : 27
                    font.weight: 800
                }
                Label {
                    at: 69
                    base: 90
                    squeeze: .9
                    width: 1290 / .9
                    elide: Text.ElideRight
                    text: slot.modelData.name.toUpperCase()
                    color: screen.sky
                    font.pixelSize: 80
                    font.weight: 760
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: screen.choose(slot.index) }
            }
        }

        // Scroll bar.
        Rectangle {
            x: 1625; y: 367; width: 18; height: 360
            color: screen.ink
            opacity: screen.clamp((screen.t - .3) / .1)
            Rectangle {
                readonly property var thumb: Slots.thumb(screen.topRow, screen.sessions.length)
                x: 3.5
                y: 4 + thumb.y * 352
                width: 11
                height: Math.max(20, thumb.h * 352)
                color: "#ffffff"
            }
        }

        // The chosen session.
        Item {
            id: chosen
            readonly property real shown: screen.ease((screen.t - .08) / .14)
            readonly property real move: screen.ease(screen.dt / .1)
            readonly property real from: screen.slotY(screen.previousRow)
            readonly property real to: screen.slotY(screen.row)
            x: 138 + screen.shakeX
            y: from + (to - from) * move - (1 - shown) * 60
            width: 1400
            height: 170
            opacity: shown

            Rectangle { // where it came from
                readonly property real age: screen.clamp(screen.dt / .3)
                visible: age < 1 && chosen.from !== chosen.to
                x: 11
                y: -10 + (chosen.from - chosen.to) * .55 * (1 - age)
                width: 1400; height: 170
                color: "#ff0a4b"
                opacity: 1 - age * .6
            }
            Item { // a pink shadow: pale on the white sheet, strong below its edge
                x: 11; y: -10; width: 1400; height: 170
                clip: true
                Rectangle { anchors.fill: parent; color: "#ff135b"; opacity: .25 }
                Shape {
                    x: -chosen.x - 11
                    y: -chosen.y + 10
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeWidth: -1; fillColor: "#9eff5a9e"
                        PathPolyline { path: [Qt.point(0, 20), Qt.point(1920, 20 + screen.slope * 1920), Qt.point(1920, 1200), Qt.point(0, 1200), Qt.point(0, 20)] }
                    }
                }
            }
            Rectangle { anchors.fill: parent; color: "#ffffff" }
            Shape {
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1; fillColor: "#0a43e8"
                    PathPolyline { path: [Qt.point(0, 0), Qt.point(725, 0), Qt.point(463, 170), Qt.point(0, 170), Qt.point(0, 0)] }
                }
            }
            Glyph { atlas: atlas2; box: [512, 811, 606, 881] }
            Label {
                at: 29 - width / 2
                base: 35
                text: screen.selected + 1
                color: "#0a43e8"
                font.pixelSize: screen.selected < 9 ? 37 : 27
                font.weight: 800
            }

            // Date, weekday, part of the day, moon: the game's own pictures.
            Glyph {
                readonly property int m: screen.now.getMonth()
                x: 58; y: 44
                atlas: atlas0
                box: m < 6 ? [1, 163 + 73 * m, 131, 235 + 73 * m] : [132, 163 + 73 * (m - 6), 262, 235 + 73 * (m - 6)]
            }
            Repeater {
                model: String(screen.now.getDate()).split("")
                Glyph {
                    required property int index
                    required property string modelData
                    readonly property int n: Number(modelData)
                    x: 194 + index * 46; y: 44
                    atlas: atlas0
                    box: n === 1 ? [270, 236, 310, 308] : n < 5 ? [263, 163 + 73 * n, 315, 235 + 73 * n] : [316, 163 + 73 * (n - 5), 368, 235 + 73 * (n - 5)]
                }
            }
            Glyph { x: 313; y: 55; atlas: atlas2; box: [607, 811, 688, 876] }
            Glyph {
                x: 353 - w / 2; y: 58
                atlas: atlas0
                box: [[957, 44, 1012, 77], [604, 5, 662, 36], [667, 5, 723, 36], [728, 5, 788, 36], [791, 5, 848, 36], [856, 5, 905, 36], [914, 5, 971, 36]][screen.now.getDay()]
                colour: "#0a43e8"
            }
            Glyph {
                x: 455 - w / 2; y: 84 - h / 2
                atlas: atlas0
                box: ({
                    EarlyMorning: [891, 254, 993, 313], Morning: [891, 331, 993, 365], LunchTime: [903, 383, 981, 437], Afternoon: [882, 459, 1001, 489],
                    AfterSchool: [899, 511, 981, 569], Daytime: [887, 735, 993, 769], Evening: [891, 883, 989, 917], LateNight: [759, 951, 874, 981],
                    DarkHour: [883, 951, 1001, 977]
                })[Hud.partOfDay(screen.now)]
            }
            Rectangle { x: 521; y: 43; width: 82; height: 82; radius: 41; color: "#000000" }
            Glyph {
                // This atlas starts at the day after the full moon.
                readonly property int n: (Hud.moonPicture(Hud.moonFraction(screen.now)) + 15) % 30
                x: 523; y: 45
                density: screen.unit * .93
                scale: .93 / density
                atlas: atlas0
                box: [369 + 85 * (n % 6), 163 + 85 * Math.floor(n / 6), 453 + 85 * (n % 6), 247 + 85 * Math.floor(n / 6)]
                colour: "#e3dc09"
            }

            // The password.
            Rectangle {
                id: field
                x: 626; y: 31; width: 738; height: 50
                color: screen.error ? "#e5123f" : "#000000"
                clip: true
                TextInput {
                    id: input
                    anchors.fill: parent
                    opacity: 0
                    focus: true
                    echoMode: TextInput.Password
                    enabled: true
                    readOnly: screen.busy
                    property int before: 0
                    onTextChanged: {
                        if (text.length > before) pop.restart();
                        before = text.length;
                        cursorPosition = text.length;
                    }
                    onTextEdited: screen.edited()
                    Keys.priority: Keys.BeforeItem
                    Keys.onPressed: event => screen.key(event)
                }
                Written {
                    at: 17; base: 36; squeeze: .92
                    visible: input.text.length === 0
                    text: "Password"
                    font.italic: false
                    font.pixelSize: 37
                    color: screen.error ? "#ffffff" : "#8e8e96"
                }
                Row {
                    x: 16
                    height: parent.height
                    Repeater {
                        id: dots
                        model: Math.min(28, input.text.length)
                        Item {
                            required property int index
                            width: 25; height: 50
                            Rectangle {
                                readonly property real r: parent.index === dots.count - 1 ? pop.size : 8
                                x: 12 - r; y: 25 - r; width: 2 * r; height: 2 * r; radius: r
                                color: "#ffffff"
                            }
                        }
                    }
                }
                NumberAnimation { id: pop; property real size: 8; target: pop; property: "size"; from: 12; to: 8; duration: 80 }
                Rectangle {
                    id: caret
                    property bool on: true
                    x: 15 + dots.count * 25; y: 9; width: 3; height: 32
                    visible: on && input.activeFocus && !screen.busy && !screen.powerOpen
                    color: "#ffffff"
                    Timer { interval: 500; repeat: true; running: screen.visible; onTriggered: caret.on = !caret.on }
                }
                MouseArea { anchors.fill: parent; onClicked: input.forceActiveFocus() }
            }

            // Session and user share the line before the clock; the user gives way last.
            Written {
                id: sessionName
                readonly property real room: 580 - Math.min(user.implicitWidth, 220) - 40
                at: 643; base: 127
                width: Math.min(implicitWidth, room)
                elide: Text.ElideRight
                text: screen.sessions.length > 0 ? screen.sessions[screen.selected].name : ""
                font.pixelSize: 35
                color: "#000000"
            }
            Written {
                id: user
                at: Math.max(902, 643 + sessionName.width + 40)
                base: 127
                width: Math.min(implicitWidth, 1223 - at)
                elide: Text.ElideRight
                text: screen.userName
                font.pixelSize: 35
                color: "#000000"
            }
            Repeater {
                model: Qt.formatTime(screen.now, "HH:mm").split("")
                Glyph {
                    required property int index
                    required property string modelData
                    x: [1243, 1270, 1296, 1324, 1351][index]; y: 93
                    atlas: atlas0
                    box: modelData === ":" ? [602, 41, 633, 81] : [634 + 32 * Number(modelData), 41, 665 + 32 * Number(modelData), 81]
                    colour: "#000000"
                }
            }
        }

        // Guide.
        Item {
            id: guide
            anchors.fill: parent
            opacity: screen.clamp((screen.t - .3) / .12)
            GuideText {
                visible: !screen.powerOpen
                x: parent.width - 52 - advance
                y: parent.height - 111 - rise
                text: screen.message !== "" ? screen.message : screen.capsLock ? "Caps Lock is on." : "Enter your password."
            }
            GuideText { x: parent.width - 254; y: parent.height - 90 - rise; text: "Guide"; size: 17; squeeze: .92 }
            Rectangle { x: parent.width - 205; y: parent.height - 95; width: 205; height: 2; color: "#ffffff" }
            Row {
                anchors.right: parent.right
                anchors.rightMargin: 55
                y: parent.height - 67
                spacing: 19
                Repeater {
                    model: screen.powerOpen ? [["←→", "Choose", 0], ["Esc", "Back", Qt.Key_Escape], ["Enter", "OK", Qt.Key_Return]]
                        : (screen.severalUsers ? [["F2", "User", Qt.Key_F2]] : []).concat([["↑↓", "Session", 0], ["F10", "Power", Qt.Key_F10], ["Enter", "Log in", Qt.Key_Return]])
                    Item {
                        id: hint
                        required property var modelData
                        width: box.width + 5 + label.advance
                        height: 38
                        Rectangle {
                            id: box
                            width: Math.max(32, hint.modelData[0].length * 14 + 14) + 6
                            height: 38
                            color: "#8078beff"
                            Rectangle { anchors.fill: parent; anchors.margins: 2; color: "#ffffff" }
                            Rectangle { anchors.fill: parent; anchors.margins: 5; color: screen.ink }
                            Label {
                                at: (box.width - width) / 2; base: 27
                                text: hint.modelData[0]
                                font.pixelSize: 20
                                font.variableAxes: ({ opsz: 20 })
                                font.weight: 800
                                color: "#ffffff"
                            }
                        }
                        GuideText { id: label; x: box.width + 5; y: 31 - rise; text: hint.modelData[1]; size: 33 }
                        MouseArea {
                            anchors.fill: parent
                            enabled: hint.modelData[2] !== 0
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: screen.key({ key: hint.modelData[2], accepted: false })
                        }
                    }
                }
            }
        }
    }

    WheelHandler {
        property real turned: 0
        onWheel: event => {
            turned += event.angleDelta.y;
            if (Math.abs(turned) < 120) return;
            screen.choose(Slots.move(screen.selected, turned > 0 ? -1 : 1, screen.sessions.length));
            turned = 0;
        }
    }

    /** Letters are never looked at here: they always reach the password. */
    function key(event) {
        event.accepted = true;
        if (powerOpen && powerBar.key(event.key))
            return;
        switch (event.key) {
        case Qt.Key_Up: choose(Slots.move(selected, -1, sessions.length)); break;
        case Qt.Key_Down: choose(Slots.move(selected, 1, sessions.length)); break;
        case Qt.Key_Return:
        case Qt.Key_Enter: if (!busy) login(input.text); break;
        case Qt.Key_F10: powerRequested(); break;
        case Qt.Key_F2: userRequested(); break;
        case Qt.Key_Escape: if (!busy) { input.text = ""; edited(); } break;
        case Qt.Key_Left: // the caret stays at the end
        case Qt.Key_Right:
        case Qt.Key_Home:
        case Qt.Key_Tab:
        case Qt.Key_Backtab: break;
        default: event.accepted = false;
        }
    }
    Component.onCompleted: { follow(); previousRow = row; }
}
