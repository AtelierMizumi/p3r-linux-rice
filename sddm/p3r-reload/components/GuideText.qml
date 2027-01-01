import QtQuick
import QtQuick.Effects
import QtQuick.Shapes

// The guide's letters: white, a thick navy rim and a soft light round it. `right` and `base` place the end of the line.
Item {
    id: guide
    property string text: ""
    property real size: 43
    property real squeeze: .8
    property color ink: "#0d0a44"
    readonly property real advance: metrics.advanceWidth * squeeze

    implicitWidth: advance
    implicitHeight: letters.height

    TextMetrics { id: metrics; font: letters.font; text: guide.text }

    Item {
        x: -20 * guide.squeeze
        y: -20
        width: metrics.advanceWidth + 60
        height: letters.height + 40
        transform: Scale { xScale: guide.squeeze }
        layer.enabled: true
        layer.smooth: true
        layer.effect: MultiEffect {
            shadowEnabled: true
            shadowColor: "#78beff"
            shadowOpacity: .9
            shadowBlur: .3
            shadowVerticalOffset: 0
            shadowHorizontalOffset: 0
        }
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: 9
                strokeColor: guide.ink
                fillColor: guide.ink
                joinStyle: ShapePath.RoundJoin
                fillRule: ShapePath.WindingFill
                // PathText puts the top of the ink at y.
                PathText { x: 20; y: 20 + letters.baselineOffset + metrics.tightBoundingRect.y; font: letters.font; text: guide.text }
            }
        }
    }
    Text {
        id: letters
        text: guide.text
        font.family: "Adwaita Sans"
        font.italic: true
        font.weight: 600
        font.variableAxes: ({ opsz: Math.max(14, Math.min(32, guide.size)) })
        font.pixelSize: guide.size
        color: "#ffffff"
        renderTypeQuality: Text.VeryHighRenderTypeQuality
        transform: Scale { xScale: guide.squeeze }
    }
    readonly property real rise: letters.baselineOffset
}
