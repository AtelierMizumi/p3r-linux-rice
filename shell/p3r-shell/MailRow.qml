import QtQuick

// One message, set as a row of the game's TODAY'S MAIL list: the sender's picture, an envelope and the name on a line, the
// words below, a blue mark in front while it is new. Sizes are the game's own in a 1920 x 1080 frame.
Item {
    id: row
    required property var theme
    required property string art
    property var note: null
    property bool lit: true // the chosen row is white, the others grey
    property bool fresh: true
    property string time: ""
    property real letters: 1 // how much of the words is there
    readonly property bool urgent: note !== null && note.urgent
    readonly property color accent: urgent ? "#e8143c" : "#1b2fe6"
    readonly property string words: note === null ? "" : note.body !== "" ? note.body : note.title
    readonly property string name: note === null ? "" : note.body !== "" && note.title !== "" && note.title !== note.app ? note.title : note.app

    width: 732
    height: 126

    // The game sets its lists in Amrys, which has no Vietnamese letters: such a line is set in the shell's own face, whole.
    FontLoader { id: amrys; source: row.art === "" ? "" : "file://" + row.art + "/../login/Amrys-Medium.otf" }
    function face(text) {
        return amrys.status === FontLoader.Ready && /^[\x20-\x7e\u2018-\u201d\u2026]*$/.test(text) ? amrys.name : row.theme.mainFont;
    }

    Rectangle { visible: row.lit; x: 8; y: -2; width: parent.width; height: parent.height + 6; radius: 3; color: row.accent }
    Rectangle { anchors.fill: parent; radius: 3; color: row.lit ? "white" : "#3a3a3c" }

    SenderPicture {
        x: 1
        y: 1
        art: row.art
        icon: row.note ? row.note.icon : ""
        photo: row.note !== null && row.note.photo === true
        urgent: row.urgent
        opacity: row.lit ? 1 : 0.55
    }

    Item {
        id: head
        x: 208
        y: 9
        width: parent.width - x - 22
        height: 44
        Image { id: envelope; y: 2; width: 54; height: 34; source: row.art === "" ? "" : "file://" + row.art + "/mail-envelope.png"; visible: false; smooth: true; mipmap: true }
        Tint { source: envelope; color: row.lit ? row.accent : "#b9b9bb" }
        Text {
            x: 64
            width: parent.width - 64 - (when.visible ? when.width + 12 : 0)
            anchors.verticalCenter: envelope.verticalCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: row.name
            font.family: row.face(row.name)
            font.pixelSize: 28
            font.weight: Font.DemiBold
            color: row.lit ? row.accent : "#a9a9ac"
        }
        Text {
            id: when
            visible: row.time !== ""
            anchors.right: parent.right
            anchors.verticalCenter: envelope.verticalCenter
            text: row.time
            font.family: row.theme.mainFont
            font.pixelSize: 23
            font.weight: Font.Medium
            color: row.lit ? row.accent : "#a9a9ac"
        }
        Rectangle { y: 41; width: parent.width; height: 2.5; color: row.lit ? row.accent : "#77777a" }
    }
    Text {
        x: 190
        y: 54
        width: parent.width - x - 20
        height: 66
        horizontalAlignment: row.words.length > 34 ? Text.AlignLeft : Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        wrapMode: Text.Wrap
        maximumLineCount: 2
        textFormat: Text.PlainText
        text: row.letters >= 1 ? row.words : row.words.slice(0, Math.ceil(row.words.length * row.letters))
        font.family: row.face(row.words)
        font.pixelSize: row.words.length > 34 ? 26 : 34
        font.weight: Font.DemiBold
        lineHeight: 0.92
        color: row.lit ? "#0a0a10" : "#f0f0f2"
    }

    Item {
        id: mark
        visible: row.fresh
        x: -62
        y: 24
        width: 68
        height: 68
        Rectangle { anchors.fill: parent; anchors.margins: -4; radius: 40; color: row.accent; opacity: 0.35 }
        Rectangle { anchors.fill: parent; radius: 34; color: row.accent }
        Image { anchors.centerIn: parent; width: 24; height: 44; source: row.art === "" ? "" : "file://" + row.art + "/mail-bang.png"; smooth: true; mipmap: true }
    }
}
