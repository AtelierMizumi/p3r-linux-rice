import QtQuick
import Quickshell
import Quickshell.Wayland

Variants {
    id: hudVariants
    model: Quickshell.screens

    required property var theme
    required property var workspaces
    required property var windows
    required property string focusedOutput
    required property int volumePct
    required property bool muted
    required property int brightnessPct
    required property int batteryPct
    required property string batteryStatus
    required property string imeLabel
    required property var nowDate
    required property string sessionBin

    PanelWindow {
        id: bar
        required property var modelData
        screen: modelData

        anchors {
            top: true
            left: true
            right: true
        }
        implicitHeight: 44
        exclusiveZone: 44
        exclusionMode: ExclusionMode.Normal
        WlrLayershell.layer: WlrLayer.Top
        WlrLayershell.namespace: "p3r-hud"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        color: "transparent"

        readonly property string outputName: (modelData && modelData.name) ? modelData.name : ""

        function screenWorkspaces() {
            var list = [];
            for (var i = 0; i < workspaces.length; i++) {
                var ws = workspaces[i];
                if (!ws.output || outputName === "" || ws.output === outputName) {
                    list.push(ws);
                }
            }
            if (list.length === 0) {
                list = workspaces.slice(0);
            }
            list.sort(function(a, b) { return a.idx - b.idx; });
            return list;
        }

        function activeTitle() {
            var activeWsId = -1;
            var activeWinId = -1;
            for (var i = 0; i < workspaces.length; i++) {
                var ws = workspaces[i];
                if ((outputName === "" || ws.output === outputName) && ws.is_active) {
                    activeWsId = ws.id;
                    activeWinId = ws.active_window_id !== null && ws.active_window_id !== undefined ? ws.active_window_id : -1;
                    break;
                }
            }
            for (var j = 0; j < windows.length; j++) {
                var win = windows[j];
                if (activeWinId !== -1 && win.id === activeWinId) {
                    return win.title || win.app_id || "";
                }
            }
            for (var k = 0; k < windows.length; k++) {
                var w2 = windows[k];
                if (activeWsId !== -1 && w2.workspace_id === activeWsId && w2.is_focused) {
                    return w2.title || w2.app_id || "";
                }
            }
            return "";
        }

        Rectangle {
            anchors.fill: parent
            color: theme.navyPanel

            // Subtle slanted top-left dark navy wing
            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: Math.min(parent.width * 0.42, 620)
                color: "#220E2464"
            }

            // Bottom cyan hairline
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 2
                color: "#556AF8FD"
            }

            // Left Cluster: CAMP button + Workspaces + Active Window Title
            Row {
                id: leftCluster
                anchors.left: parent.left
                anchors.leftMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8

                // CAMP Menu Launcher Button
                Item {
                    width: 96
                    height: 30
                    anchors.verticalCenter: parent.verticalCenter

                    Rectangle {
                        anchors.fill: parent
                        color: campMouse.containsMouse ? theme.cyan : theme.white
                        transform: Matrix4x4 {
                            matrix: Qt.matrix4x4(
                                1, -0.18, 0, 0,
                                0, 1, 0, 0,
                                0, 0, 1, 0,
                                0, 0, 0, 1
                            )
                        }
                        Rectangle {
                            anchors.left: parent.left
                            anchors.top: parent.top
                            anchors.bottom: parent.bottom
                            width: 5
                            color: theme.crimson
                        }
                    }

                    Text {
                        anchors.centerIn: parent
                        text: "CAMP"
                        font.family: theme.mainFont
                        font.pixelSize: 13
                        font.weight: Font.Black
                        font.letterSpacing: 1.4
                        color: theme.ink
                    }

                    MouseArea {
                        id: campMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Quickshell.execDetached([sessionBin, "--toggle"])
                    }
                }

                // Dynamic Niri Workspaces
                Row {
                    id: wsRow
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4

                    Repeater {
                        model: bar.screenWorkspaces()
                        delegate: Item {
                            required property var modelData
                            readonly property var ws: modelData
                            width: ws.name ? Math.min(92, Math.max(34, wsLabel.implicitWidth + 18)) : 32
                            height: 28
                            anchors.verticalCenter: parent.verticalCenter

                            Rectangle {
                                anchors.fill: parent
                                color: ws.is_active ? theme.white : (ws.is_urgent ? theme.crimson : "#BB11255C")
                                border.width: ws.is_active ? 0 : 1
                                border.color: ws.is_focused ? theme.cyan : "#446AF8FD"
                                transform: Matrix4x4 {
                                    matrix: Qt.matrix4x4(
                                        1, -0.16, 0, 0,
                                        0, 1, 0, 0,
                                        0, 0, 1, 0,
                                        0, 0, 0, 1
                                    )
                                }
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    height: ws.is_active ? 3 : 0
                                    color: theme.crimson
                                }
                            }

                            Text {
                                id: wsLabel
                                anchors.centerIn: parent
                                text: ws.name ? (ws.idx + " " + ws.name.toUpperCase()) : ("" + ws.idx)
                                elide: Text.ElideRight
                                maximumLineCount: 1
                                width: parent.width - 8
                                horizontalAlignment: Text.AlignHCenter
                                font.family: theme.monoFont
                                font.pixelSize: 11
                                font.weight: ws.is_active ? Font.Black : Font.Bold
                                color: ws.is_active ? theme.red : (ws.active_window_id !== null ? theme.cyan : "#88E8F6FF")
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Quickshell.execDetached(["niri", "msg", "action", "focus-workspace", "" + ws.idx])
                            }
                        }
                    }
                }

                // Active Window Title (single-line elided, responsive so left/right clusters never collide)
                readonly property int availTitleW: Math.max(0, Math.floor(rightCluster.x - leftCluster.x - 104 - wsRow.width - 28))
                Rectangle {
                    visible: bar.activeTitle() !== "" && leftCluster.availTitleW >= 90
                    height: 26
                    width: Math.min(340, leftCluster.availTitleW, Math.max(80, winTitleText.implicitWidth + 18))
                    anchors.verticalCenter: parent.verticalCenter
                    color: "#660E2464"
                    border.width: 1
                    border.color: "#336AF8FD"
                    radius: 2

                    Text {
                        id: winTitleText
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.leftMargin: 9
                        anchors.rightMargin: 9
                        text: bar.activeTitle()
                        elide: Text.ElideRight
                        maximumLineCount: 1
                        font.family: theme.mainFont
                        font.pixelSize: 12
                        font.weight: Font.Medium
                        color: theme.textLight
                    }
                }
            }

            // Right Cluster: Status Pills + Signature P3R Date / Clock / Moon HUD
            Row {
                id: rightCluster
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6

                // Audio Pill
                Rectangle {
                    height: 26
                    width: volText.implicitWidth + 16
                    anchors.verticalCenter: parent.verticalCenter
                    color: volMouse.containsMouse ? "#446AF8FD" : "#AA102256"
                    border.width: 1
                    border.color: muted ? theme.crimson : "#556AF8FD"
                    radius: 2

                    Text {
                        id: volText
                        anchors.centerIn: parent
                        text: muted ? "VOL MUTE" : ("VOL " + volumePct + "%")
                        font.family: theme.monoFont
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: muted ? theme.crimson : theme.cyan
                    }

                    MouseArea {
                        id: volMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Quickshell.execDetached([sessionBin, "--vol", "mute"])
                        onWheel: function(wheel) {
                            if (wheel.angleDelta.y > 0) {
                                Quickshell.execDetached([sessionBin, "--vol", "+5%"]);
                            } else if (wheel.angleDelta.y < 0) {
                                Quickshell.execDetached([sessionBin, "--vol", "-5%"]);
                            }
                        }
                    }
                }

                // Brightness Pill
                Rectangle {
                    visible: brightnessPct >= 0
                    height: 26
                    width: brtText.implicitWidth + 16
                    anchors.verticalCenter: parent.verticalCenter
                    color: brtMouse.containsMouse ? "#446AF8FD" : "#AA102256"
                    border.width: 1
                    border.color: "#556AF8FD"
                    radius: 2

                    Text {
                        id: brtText
                        anchors.centerIn: parent
                        text: "BRT " + brightnessPct + "%"
                        font.family: theme.monoFont
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: theme.textLight
                    }

                    MouseArea {
                        id: brtMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onWheel: function(wheel) {
                            if (wheel.angleDelta.y > 0) {
                                Quickshell.execDetached([sessionBin, "--bright", "+5%"]);
                            } else if (wheel.angleDelta.y < 0) {
                                Quickshell.execDetached([sessionBin, "--bright", "-5%"]);
                            }
                        }
                    }
                }

                // Battery Pill
                Rectangle {
                    visible: batteryPct >= 0
                    height: 26
                    width: batText.implicitWidth + 16
                    anchors.verticalCenter: parent.verticalCenter
                    color: "#AA102256"
                    border.width: 1
                    border.color: (batteryPct <= 20 && batteryStatus !== "Charging") ? theme.crimson : "#556AF8FD"
                    radius: 2

                    Text {
                        id: batText
                        anchors.centerIn: parent
                        text: "BAT " + batteryPct + "%" + (batteryStatus === "Charging" ? "+" : "")
                        font.family: theme.monoFont
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: (batteryPct <= 20 && batteryStatus !== "Charging") ? theme.crimson : theme.textLight
                    }
                }

                // IME Pill
                Rectangle {
                    height: 26
                    width: imeText.implicitWidth + 14
                    anchors.verticalCenter: parent.verticalCenter
                    color: imeMouse.containsMouse ? "#446AF8FD" : "#AA102256"
                    border.width: 1
                    border.color: imeLabel === "IME" ? theme.cyan : "#556AF8FD"
                    radius: 2

                    Text {
                        id: imeText
                        anchors.centerIn: parent
                        text: imeLabel
                        font.family: theme.monoFont
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: imeLabel === "IME" ? theme.cyan : theme.textLight
                    }

                    MouseArea {
                        id: imeMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Quickshell.execDetached(["fcitx5-remote", "-t"])
                    }
                }

                // Keys Quick Reference Pill
                Rectangle {
                    height: 26
                    width: keysText.implicitWidth + 14
                    anchors.verticalCenter: parent.verticalCenter
                    color: keysMouse.containsMouse ? "#446AF8FD" : "#AA102256"
                    border.width: 1
                    border.color: "#556AF8FD"
                    radius: 2

                    Text {
                        id: keysText
                        anchors.centerIn: parent
                        text: "KEYS"
                        font.family: theme.monoFont
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: theme.textLight
                    }

                    MouseArea {
                        id: keysMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Quickshell.execDetached(["niri", "msg", "action", "show-hotkey-overlay"])
                    }
                }

                // Signature P3R Date + Time + Moon Phase HUD Block
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    // Slanted White Date Badge
                    Item {
                        width: dateBadgeText.implicitWidth + 18
                        height: 28
                        anchors.verticalCenter: parent.verticalCenter

                        Rectangle {
                            anchors.fill: parent
                            color: theme.white
                            transform: Matrix4x4 {
                                matrix: Qt.matrix4x4(
                                    1, -0.18, 0, 0,
                                    0, 1, 0, 0,
                                    0, 0, 1, 0,
                                    0, 0, 0, 1
                                )
                            }
                            Rectangle {
                                anchors.top: parent.top
                                anchors.left: parent.left
                                anchors.right: parent.right
                                height: 3
                                color: theme.crimson
                            }
                        }

                        Text {
                            id: dateBadgeText
                            anchors.centerIn: parent
                            text: theme.dateLabel(nowDate)
                            font.family: theme.monoFont
                            font.pixelSize: 12
                            font.weight: Font.Black
                            color: theme.ink
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: theme.timeLabel(nowDate)
                        font.family: theme.monoFont
                        font.pixelSize: 16
                        font.weight: Font.Black
                        color: theme.white
                    }

                    Text {
                        visible: bar.width >= 1280
                        anchors.verticalCenter: parent.verticalCenter
                        text: theme.periodLabel(nowDate) + " · " + theme.moonPhaseName(nowDate)
                        font.family: theme.monoFont
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: theme.cyan
                        maximumLineCount: 1
                    }
                }
            }
        }
    }
}
