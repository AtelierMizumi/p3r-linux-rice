import QtQuick

// A number as the party's HP and SP: thin leaning figures on their own bold black shape, always three, the empty ones faint.
Item {
    id: figure
    required property var theme
    required property string art
    property int value: 0
    property color color: "white"
    readonly property string text: ("00" + Math.max(0, Math.min(999, value))).slice(-3)
    readonly property int blank: value >= 100 ? 0 : value >= 10 ? 1 : 2
    width: 3 * 34 + 20
    height: 52
    Stamp { visible: figure.art === ""; theme: figure.theme; x: 14; y: -2; size: 46; text: figure.value; color: figure.color; shade: "black" }
    Repeater {
        model: figure.art === "" ? 0 : 3
        Image { required property int index; x: index * 34; source: "file://" + figure.art + "/bold-" + figure.text[index] + ".png"; smooth: true; mipmap: true }
    }
    Repeater {
        model: figure.art === "" ? 0 : 3
        Item {
            required property int index
            x: index * 34
            y: 4
            width: 53
            height: 44
            opacity: index < figure.blank ? 0.32 : 1
            Image { id: thin; source: "file://" + figure.art + "/thin-" + figure.text[parent.index] + ".png"; smooth: true; mipmap: true; visible: figure.color == "#ffffff" }
            Tint { source: thin; color: figure.color; visible: !thin.visible }
        }
    }
}
