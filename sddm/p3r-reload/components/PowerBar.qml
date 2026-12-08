import QtQuick

Item {
    id: powerRoot
    property string fontFamily: "Be Vietnam Pro"
    property real uiScale: 1.0

    property bool canSuspend: (typeof sddm !== "undefined" && sddm.canSuspend !== undefined) ? sddm.canSuspend : false
    property bool canReboot: (typeof sddm !== "undefined" && sddm.canReboot !== undefined) ? sddm.canReboot : false
    property bool canPowerOff: (typeof sddm !== "undefined" && sddm.canPowerOff !== undefined) ? sddm.canPowerOff : false

    // Inline confirmation state ("reboot" or "poweroff" or "")
    property string pendingAction: ""

    implicitWidth: Math.round(460 * uiScale)
    implicitHeight: Math.round(48 * uiScale)

    function clearPending() {
        pendingAction = "";
    }

    function executeConfirmed() {
        if (pendingAction === "reboot") {
            pendingAction = "";
            sddm.reboot();
        } else if (pendingAction === "poweroff") {
            pendingAction = "";
            sddm.powerOff();
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(12/255, 22/255, 56/255, 0.92)
        border.width: 1
        border.color: powerRoot.pendingAction !== "" ? "#FA1D49" : Qt.rgba(106/255, 248/255, 253/255, 0.35)

        // Normal power actions row
        Row {
            visible: powerRoot.pendingAction === ""
            anchors.centerIn: parent
            spacing: Math.round(14 * powerRoot.uiScale)

            Repeater {
                model: [
                    { key: "suspend", label: "SLEEP", enabled: powerRoot.canSuspend, danger: false },
                    { key: "reboot", label: "RESTART", enabled: powerRoot.canReboot, danger: true },
                    { key: "poweroff", label: "SHUT DOWN", enabled: powerRoot.canPowerOff, danger: true }
                ]

                delegate: Rectangle {
                    required property var modelData
                    width: Math.round(132 * powerRoot.uiScale)
                    height: Math.round(34 * powerRoot.uiScale)
                    opacity: modelData.enabled ? 1.0 : 0.38
                    color: btnMouse.containsMouse && modelData.enabled
                        ? (modelData.danger ? "#FA1D49" : "#FFFFFF")
                        : Qt.rgba(22/255, 34/255, 73/255, 0.9)

                    Text {
                        anchors.centerIn: parent
                        text: modelData.label
                        font.family: powerRoot.fontFamily
                        font.pixelSize: Math.round(15 * powerRoot.uiScale)
                        font.weight: Font.ExtraBold
                        font.letterSpacing: 1 * powerRoot.uiScale
                        color: btnMouse.containsMouse && modelData.enabled
                            ? (modelData.danger ? "#FFFFFF" : "#000000")
                            : "#6AF8FD"
                    }

                    MouseArea {
                        id: btnMouse
                        anchors.fill: parent
                        enabled: modelData.enabled
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            if (modelData.key === "suspend") {
                                sddm.suspend();
                            } else {
                                powerRoot.pendingAction = modelData.key;
                            }
                        }
                    }
                }
            }
        }

        // Confirmation bar for destructive actions
        Row {
            visible: powerRoot.pendingAction !== ""
            anchors.centerIn: parent
            spacing: Math.round(12 * powerRoot.uiScale)

            Text {
                text: powerRoot.pendingAction === "reboot" ? "Restart computer?" : "Shut down computer?"
                font.family: powerRoot.fontFamily
                font.pixelSize: Math.round(15 * powerRoot.uiScale)
                font.weight: Font.Bold
                color: "#FFFFFF"
                anchors.verticalCenter: parent.verticalCenter
            }

            Rectangle {
                width: Math.round(92 * powerRoot.uiScale)
                height: Math.round(32 * powerRoot.uiScale)
                color: confirmMouse.containsMouse ? "#FFFFFF" : "#FA1D49"
                anchors.verticalCenter: parent.verticalCenter

                Text {
                    anchors.centerIn: parent
                    text: "CONFIRM"
                    font.family: powerRoot.fontFamily
                    font.pixelSize: Math.round(13 * powerRoot.uiScale)
                    font.weight: Font.Black
                    color: confirmMouse.containsMouse ? "#FE0000" : "#FFFFFF"
                }

                MouseArea {
                    id: confirmMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerRoot.executeConfirmed()
                }
            }

            Rectangle {
                width: Math.round(84 * powerRoot.uiScale)
                height: Math.round(32 * powerRoot.uiScale)
                color: cancelMouse.containsMouse ? "#FFFFFF" : Qt.rgba(22/255, 34/255, 73/255, 0.9)
                anchors.verticalCenter: parent.verticalCenter

                Text {
                    anchors.centerIn: parent
                    text: "CANCEL"
                    font.family: powerRoot.fontFamily
                    font.pixelSize: Math.round(13 * powerRoot.uiScale)
                    font.weight: Font.Bold
                    color: cancelMouse.containsMouse ? "#000000" : "#6AF8FD"
                }

                MouseArea {
                    id: cancelMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerRoot.clearPending()
                }
            }
        }
    }
}
