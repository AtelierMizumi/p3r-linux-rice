import QtQuick

// A flat slanted plane: the top edge is `slant` px right of the bottom edge. Planes of one block share a slant.
Item {
    id: slab
    property color color: "white"
    property real slant: 14

    Rectangle {
        x: slab.slant
        width: Math.max(0, slab.width - slab.slant)
        height: slab.height
        color: slab.color
        antialiasing: true
        transform: Matrix4x4 {
            matrix: Qt.matrix4x4(1, slab.height > 0 ? -slab.slant / slab.height : 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)
        }
    }
}
