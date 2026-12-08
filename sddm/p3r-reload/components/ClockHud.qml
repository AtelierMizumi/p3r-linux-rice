import QtQuick

Item {
    id: clockRoot
    property bool use24h: true
    property bool showSeconds: false
    property string fontFamily: "Be Vietnam Pro"
    property string monoFontFamily: "JetBrains Mono"
    property string subLabel: "PERSONA 3 RELOAD"
    property real uiScale: 1.0

    property date currentTime: new Date()

    implicitWidth: Math.round(420 * uiScale)
    implicitHeight: Math.round(160 * uiScale)

    // Tick every second when clock is visible; lightweight property update, zero shaders/60fps loop
    Timer {
        interval: 1000
        running: clockRoot.visible
        repeat: true
        onTriggered: clockRoot.currentTime = new Date()
    }

    // Top-left white/crimson HUD date pill + time display
    Column {
        anchors.left: parent.left
        anchors.top: parent.top
        spacing: Math.round(6 * uiScale)

        Rectangle {
            width: Math.round(300 * uiScale)
            height: Math.round(38 * uiScale)
            color: "#FFFFFF"
            transform: Matrix4x4 {
                matrix: Qt.matrix4x4(
                    1, -0.18, 0, 0,
                    0,  1,    0, 0,
                    0,  0,    1, 0,
                    0,  0,    0, 1
                )
            }

            Rectangle {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                height: Math.max(2, Math.round(4 * uiScale))
                color: "#FA1D49"
            }

            Row {
                anchors.centerIn: parent
                spacing: Math.round(12 * uiScale)

                Text {
                    text: Qt.formatDate(clockRoot.currentTime, "MM / dd").toUpperCase()
                    font.family: clockRoot.monoFontFamily
                    font.pixelSize: Math.round(18 * uiScale)
                    font.weight: Font.Bold
                    color: "#000000"
                    anchors.verticalCenter: parent.verticalCenter
                }

                Text {
                    text: Qt.formatDate(clockRoot.currentTime, "ddd").toUpperCase()
                    font.family: clockRoot.fontFamily
                    font.pixelSize: Math.round(17 * uiScale)
                    font.weight: Font.ExtraBold
                    color: "#FE0000"
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }

        Text {
            text: Qt.formatTime(
                clockRoot.currentTime,
                clockRoot.use24h
                    ? (clockRoot.showSeconds ? "HH:mm:ss" : "HH:mm")
                    : (clockRoot.showSeconds ? "hh:mm:ss AP" : "hh:mm AP")
            )
            font.family: clockRoot.monoFontFamily
            font.pixelSize: Math.round(64 * uiScale)
            font.weight: Font.Black
            color: "#FFFFFF"
            style: Text.Outline
            styleColor: "#091230"
        }

        Text {
            text: clockRoot.subLabel
            font.family: clockRoot.fontFamily
            font.pixelSize: Math.round(13 * uiScale)
            font.weight: Font.Bold
            font.letterSpacing: 3 * uiScale
            color: "#6AF8FD"
        }
    }
}
