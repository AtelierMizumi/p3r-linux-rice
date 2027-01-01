import QtQuick
import QtQuick.Effects

// A white picture of the game in another colour.
MultiEffect {
    property color color: "white"
    anchors.fill: source
    colorization: 1
    colorizationColor: color
    brightness: 0
}
