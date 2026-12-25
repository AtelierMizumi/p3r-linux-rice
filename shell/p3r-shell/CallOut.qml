import QtQuick
import "Notes.js" as Notes

// A notification inside the strip: the sender's card drops in, three planes follow 50 ms apart, two ripples answer the
// two notes of the message sound, the text appears, and it folds into the red count. Units are the strip's own (64 high).
Item {
    id: call
    required property var theme
    property var note: null
    property int beat: 140
    property real room: 620
    readonly property real span: Math.max(300, Math.min(620, room))
    readonly property bool open: note !== null
    signal finished()
    signal chosen(int id)
    signal closed(int id)

    height: 64
    width: open || planeA.width > 60 ? span : 0

    // The drawing keeps the last note while it folds away.
    property var shown: null
    property string typed: ""

    onNoteChanged: {
        hold.stop();
        if (note === null) {
            leave.restart();
            enter.stop();
            return;
        }
        const same = shown !== null && shown.id === note.id && enter.reached;
        shown = note;
        const line = note.body !== "" ? (note.title !== "" && note.title !== note.app ? note.title + ": " : "") + note.body : note.title;
        typed = line;
        if (!same) {
            leave.stop();
            enter.reached = false;
            enter.restart();
        }
        if (!note.urgent) {
            hold.interval = 3600 + Math.min(3400, line.length * 40);
            hold.restart();
        }
    }

    Timer {
        id: hold
        onTriggered: {
            if (mouse.containsMouse)
                restart();
            else
                call.finished();
        }
    }

    property real a: 0
    property real b: 0
    property real c: 0
    property real card: 0
    property real letters: 0

    ParallelAnimation {
        id: enter
        property bool reached: false
        ScriptAction { script: { call.a = 0; call.b = 0; call.c = 0; call.card = 0; call.letters = 0; } }
        NumberAnimation { target: call; property: "a"; to: 1; duration: 260; easing.type: Easing.OutQuart }
        SequentialAnimation {
            NumberAnimation { target: call; property: "card"; to: 1.3; duration: 150; easing.type: Easing.OutQuad }
            NumberAnimation { target: call; property: "card"; to: 1; duration: 150; easing.type: Easing.InOutQuad }
        }
        SequentialAnimation {
            PauseAnimation { duration: 50 }
            NumberAnimation { target: call; property: "b"; to: 1; duration: 260; easing.type: Easing.OutQuart }
        }
        SequentialAnimation {
            PauseAnimation { duration: 100 }
            ScriptAction { script: near.start() }
            NumberAnimation { target: call; property: "c"; to: 1; duration: 260; easing.type: Easing.OutQuart }
        }
        SequentialAnimation {
            PauseAnimation { duration: 100 + call.beat }
            ScriptAction { script: far.start() }
        }
        SequentialAnimation {
            PauseAnimation { duration: 240 }
            ScriptAction { script: enter.reached = true }
            NumberAnimation { target: call; property: "letters"; to: 1; duration: 430 }
        }
    }
    ParallelAnimation {
        id: leave
        NumberAnimation { target: call; property: "a"; to: 0; duration: 300; easing.type: Easing.OutQuart }
        NumberAnimation { target: call; property: "b"; to: 0; duration: 240; easing.type: Easing.OutQuart }
        NumberAnimation { target: call; property: "c"; to: 0; duration: 200; easing.type: Easing.OutQuart }
        NumberAnimation { target: call; property: "card"; to: 0; duration: 260; easing.type: Easing.InQuad }
        NumberAnimation { target: call; property: "letters"; to: 0; duration: 120 }
        onFinished: call.shown = null
    }

    readonly property bool urgent: shown !== null && shown.urgent

    Item {
        anchors.fill: parent
        visible: call.shown !== null

        Slab { x: 10; y: 6; height: 58; slant: 22; width: call.a * (call.span - 4); color: call.theme.shadow }
        Slab { id: planeA; y: 1; height: 58; slant: 22; width: call.a * (call.span - 4); color: call.urgent ? call.theme.red : call.theme.main }
        Slab { x: 42; y: 1; height: 58; slant: 22; width: call.b * (call.span - 58); color: call.theme.rim }
        Slab { id: plate; x: 48; y: 3; height: 54; slant: 20; width: call.c * (call.span - 74); color: call.theme.body }

        Item {
            x: 90
            width: Math.max(0, plate.width - 66)
            height: 60
            clip: true
            Text {
                id: from
                y: 7
                width: parent.width - hint.width - 8
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: call.shown ? call.shown.app : ""
                font.family: call.theme.mainFont
                font.pixelSize: 14
                font.weight: Font.DemiBold
                color: call.theme.hi
            }
            Text {
                id: hint
                anchors.right: parent.right
                anchors.baseline: from.baseline
                textFormat: Text.PlainText
                text: call.urgent ? "Click to close" : "Super N"
                font.family: call.theme.mainFont
                font.pixelSize: 13
                font.weight: Font.Medium
                color: call.theme.rim
                opacity: call.c
            }
            Text {
                y: 25
                width: parent.width
                elide: Text.ElideRight
                maximumLineCount: 1
                textFormat: Text.PlainText
                text: call.letters >= 1 ? call.typed : call.typed.slice(0, Math.floor(call.letters * call.typed.length))
                font.family: call.theme.mainFont
                font.pixelSize: 20
                font.weight: Font.Medium
                color: "white"
            }
        }

        // The sender's card: a tilted white square with the first letter, or the picture the program sent along.
        Item {
            x: 4
            y: 0
            width: 62
            height: 60
            scale: call.card
            rotation: -7
            Slab { x: 5; y: 7; width: 60; height: 56; slant: 5; color: call.theme.shadow }
            Slab { x: 0; y: 1; width: 60; height: 56; slant: 5; color: "white" }
            Image {
                id: face
                x: 7; y: 6; width: 46; height: 46
                source: call.shown ? call.shown.icon : ""
                sourceSize: Qt.size(92, 92)
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                visible: status === Image.Ready
            }
            Stamp {
                theme: call.theme
                visible: !face.visible
                anchors.centerIn: parent
                anchors.horizontalCenterOffset: -2
                size: 42
                spacing: 0
                text: call.shown ? (call.shown.app || "?").charAt(0).toUpperCase() : ""
                color: call.urgent ? call.theme.red : "#0a35ff"
            }
        }
    }
    Ripple { id: near; x: 34; y: 30; reach: 92; duration: 750; color: "white" }
    Ripple { id: far; x: 34; y: 30; reach: 150; duration: 850; color: call.theme.hi }

    MouseArea {
        id: mouse
        anchors.fill: parent
        enabled: call.open
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: event => {
            if (!call.note)
                return;
            if (event.button === Qt.RightButton)
                call.closed(call.note.id);
            else
                call.chosen(call.note.id);
        }
    }
}
