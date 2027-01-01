import QtQuick

// A message arriving: a row of the game's mail list. The white plane opens from the left over a blue one, the mark pops up
// with a ring, the words follow; it folds back to the left, into the envelope that counts. Units are the strip's own.
Item {
    id: call
    required property var theme
    required property string art
    property var note: null
    property int beat: 140
    property real room: 620
    readonly property bool open: note !== null
    signal finished()
    signal chosen(int id)
    signal closed(int id)

    readonly property real k: 0.78
    readonly property real span: Math.max(420, Math.min(732, (room - 44) / k))
    width: open || plane > 0 ? 44 + span * k : 0
    height: 110

    // The drawing keeps the last note while it folds away.
    property var shown: null

    onNoteChanged: {
        hold.stop();
        if (note === null) {
            enter.stop();
            leave.restart();
            return;
        }
        const same = shown !== null && shown.id === note.id && enter.reached;
        shown = note;
        if (!same) {
            leave.stop();
            enter.reached = false;
            enter.restart();
        }
        if (!note.urgent) {
            hold.interval = 3600 + Math.min(3400, (note.title.length + note.body.length) * 40);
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

    property real plane: 0
    property real words: 0
    property real pop: 0

    ParallelAnimation {
        id: enter
        property bool reached: false
        ScriptAction { script: { call.plane = 0; call.words = 0; call.pop = 0; } }
        NumberAnimation { target: call; property: "plane"; to: 1; duration: 280; easing.type: Easing.OutQuart }
        SequentialAnimation {
            PauseAnimation { duration: 110 }
            ScriptAction { script: ring.start() }
            NumberAnimation { target: call; property: "pop"; to: 1.25; duration: 110; easing.type: Easing.OutQuad }
            NumberAnimation { target: call; property: "pop"; to: 1; duration: 90; easing.type: Easing.InOutQuad }
        }
        SequentialAnimation {
            PauseAnimation { duration: 200 }
            ScriptAction { script: enter.reached = true }
            NumberAnimation { target: call; property: "words"; to: 1; duration: 320 }
        }
    }
    ParallelAnimation {
        id: leave
        NumberAnimation { target: call; property: "plane"; to: 0; duration: 220; easing.type: Easing.InQuart }
        NumberAnimation { target: call; property: "pop"; to: 0; duration: 160; easing.type: Easing.InQuad }
        onFinished: call.shown = null
    }

    Item {
        x: 48
        y: 6
        width: (call.span + 20) * call.k * call.plane
        height: 118 * call.k + 10
        clip: true
        visible: call.shown !== null
        MailRow {
            id: row
            theme: call.theme
            art: call.art
            note: call.shown
            width: call.span
            y: 4
            scale: call.k
            transformOrigin: Item.TopLeft
            letters: call.words
            fresh: false
        }
    }
    Ripple { id: ring; x: 26; y: 50; reach: 54; duration: 620; color: row.accent }
    Item {
        x: 0
        y: 24
        width: 52
        height: 52
        scale: call.pop
        visible: call.shown !== null && call.pop > 0
        Rectangle { anchors.fill: parent; radius: 26; color: row.accent; border.width: 2; border.color: "white" }
        Image { anchors.centerIn: parent; width: 18; height: 33; source: call.art === "" ? "" : "file://" + call.art + "/mail-bang.png"; smooth: true; mipmap: true }
    }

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
