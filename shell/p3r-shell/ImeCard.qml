import QtQuick
import Quickshell
import Quickshell.Wayland
import "Hud.js" as Hud

// The typing language after a switch: every language of the owner's list in its order, and the game's white plane over a
// blue one sliding to the one now in use. The next press goes one to the right.
PanelWindow {
    id: card
    required property var theme
    property var items: []
    property int at: 0
    property bool open: false
    property real shown: 0 // 0 folded away to the left, 1 in place

    function show(list, engine) {
        const fresh = shown === 0 || list.length !== items.length;
        // On a card that is not there yet the plane starts in its place; on one already up it slides.
        slide.enabled = !fresh;
        items = list;
        at = Math.max(0, list.indexOf(engine || "keyboard-us"));
        slide.enabled = true;
        open = true;
        hold.restart();
    }
    function hide() {
        hold.stop();
        open = false;
    }

    readonly property int narrow: 84
    readonly property int wide: 236
    readonly property int slant: 16
    readonly property int tall: 56

    anchors.bottom: true
    margins.bottom: 72
    implicitWidth: strip.width + 24
    implicitHeight: tall + 24
    visible: open || shown > 0
    exclusiveZone: 0
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "p3r-ime"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    color: "transparent"
    mask: Region {}

    Timer {
        id: hold
        interval: 1400
        onTriggered: card.open = false
    }

    Item {
        width: parent.width * card.shown
        height: parent.height
        clip: true

        states: State {
            when: card.open
            PropertyChanges { card.shown: 1 }
        }
        transitions: [
            Transition {
                to: ""
                NumberAnimation { target: card; property: "shown"; duration: 180; easing.type: Easing.InQuart }
            },
            Transition {
                NumberAnimation { target: card; property: "shown"; duration: 240; easing.type: Easing.OutQuart }
            }
        ]

        Slab {
            id: strip
            x: 10
            y: 10
            width: Math.max(0, card.items.length - 1) * card.narrow + card.wide + card.slant
            height: card.tall
            slant: card.slant
            color: card.theme.strip
        }

        // The plane in use. Everything on it moves with it.
        Item {
            id: plane
            property real place: card.at
            Behavior on place {
                id: slide
                NumberAnimation { duration: 200; easing.type: Easing.OutQuart }
            }
            x: 10 + place * card.narrow
            y: 6
            width: card.wide + card.slant
            height: card.tall + 8
            Slab { x: 7; y: 6; width: parent.width; height: parent.height; slant: card.slant; color: card.theme.main }
            Slab { width: parent.width; height: parent.height; slant: card.slant; color: card.theme.white }
        }

        Repeater {
            model: card.items
            Item {
                id: cell
                required property string modelData
                required property int index
                // 1 under the plane, 0 away from it: the cell opens as the plane arrives.
                readonly property real lit: Math.max(0, 1 - Math.abs(plane.place - index))
                // Cells before the plane stand at their number, those behind it are pushed right by its extra width
                // and the blue edge.
                x: 10 + index * card.narrow + (card.wide - card.narrow + 8) * Math.max(0, Math.min(1, index - plane.place))
                y: 10
                width: card.narrow + (card.wide - card.narrow) * lit
                height: card.tall

                Stamp {
                    id: code
                    theme: card.theme
                    text: Hud.imeLabel(cell.modelData)
                    size: 40
                    x: card.slant / 2 + 18
                    anchors.verticalCenter: parent.verticalCenter
                    color: cell.lit > 0.5 ? card.theme.ink : card.theme.dim
                }
                Text {
                    x: code.x + code.width + 16
                    width: card.wide - x - 6
                    anchors.verticalCenter: parent.verticalCenter
                    visible: cell.lit > 0.5
                    opacity: cell.lit * 2 - 1
                    text: Hud.imeName(cell.modelData)
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.family: card.theme.mainFont
                    font.pixelSize: 23
                    font.weight: Font.Bold
                    color: card.theme.main
                }
            }
        }
    }
}
