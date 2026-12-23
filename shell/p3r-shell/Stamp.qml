import QtQuick

// Heavy condensed title or number with a hard, unblurred shadow.
Item {
    id: stamp
    required property var theme
    property alias text: face.text
    property alias color: face.color
    property color shade: "transparent"
    property real size: 34
    property real drop: 2.5
    property real spacing: -0.01
    property bool upright: false
    implicitWidth: face.implicitWidth
    implicitHeight: face.implicitHeight
    baselineOffset: face.baselineOffset

    Text {
        x: stamp.drop
        y: stamp.drop
        text: face.text
        font: face.font
        color: stamp.shade
        visible: stamp.shade.a > 0
        textFormat: Text.PlainText
    }
    Text {
        id: face
        color: "white"
        textFormat: Text.PlainText
        font.family: stamp.theme.titleFont
        font.pixelSize: stamp.size
        font.weight: Font.ExtraBold
        font.italic: !stamp.upright
        font.letterSpacing: stamp.size * stamp.spacing
    }
}
