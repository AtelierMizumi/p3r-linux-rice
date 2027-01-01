import QtQuick

// The Wi-Fi in use with its strength, and WARP under it. Red while something is wrong; then it stays on a bare desktop too.
Item {
    id: panel
    required property var theme
    required property var net // what Net.describe says
    property bool wide: true
    signal chosen()

    readonly property bool named: wide || net.trouble
    width: named ? 66 + Math.max(name.width, line.width) : 66
    height: 64

    Slab { visible: panel.net.trouble; y: 6; width: parent.width; height: 52; slant: 14; color: panel.theme.red }
    // Four slanted strokes, in the manner of the plates next to them. Not from the game: it has no such sign.
    Repeater {
        model: 4
        Slab {
            required property int index
            readonly property bool lit: index < panel.net.bars
            x: 14 + index * 7
            y: 31 - height
            width: 8
            height: 7 + index * 5
            slant: 3
            color: lit ? "white" : panel.net.trouble ? "#8c0a24" : "#33406e"
        }
    }
    Text {
        id: name
        visible: panel.named
        x: 50
        y: 9
        width: Math.min(implicitWidth, 190)
        elide: Text.ElideRight
        textFormat: Text.PlainText
        text: panel.net.name
        font.family: panel.theme.mainFont
        font.pixelSize: 17
        font.weight: Font.DemiBold
        color: "white"
    }
    Text {
        id: line
        x: panel.named ? 46 : 12
        y: 33
        textFormat: Text.PlainText
        text: panel.named ? panel.net.line : panel.net.warp === "" ? "" : "WARP"
        font.family: panel.theme.titleFont
        font.pixelSize: 18
        font.weight: Font.Bold
        font.italic: true
        color: panel.net.trouble ? "white" : panel.net.warp === "on" ? "#7feaff" : panel.theme.dim
    }
    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: panel.chosen() }
}
