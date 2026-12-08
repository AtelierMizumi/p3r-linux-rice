import QtQuick
import QtQuick.Controls

Item {
    id: pickerRoot
    property var modelDataSource
    property int currentIndex: 0
    property string fontFamily: "Be Vietnam Pro"
    property real uiScale: 1.0
    property bool expanded: false

    readonly property int sessionCount: (modelDataSource && modelDataSource.count !== undefined) ? modelDataSource.count : 0
    readonly property string currentName: {
        if (nameLookup.count > 0 && currentIndex >= 0 && currentIndex < nameLookup.count) {
            var obj = nameLookup.objectAt(currentIndex);
            if (obj && obj.name) return obj.name;
        }
        return "P3R Desktop (Niri)";
    }

    signal sessionActivated()

    implicitWidth: Math.round(480 * uiScale)
    implicitHeight: Math.round(52 * uiScale)

    Instantiator {
        id: nameLookup
        active: true
        model: pickerRoot.modelDataSource
        delegate: QtObject {
            property string name: model.name !== undefined ? model.name : ""
        }
    }

    function cycleNext() {
        if (sessionCount <= 0) return;
        currentIndex = (currentIndex + 1) % sessionCount;
    }

    function selectIndex(idx) {
        if (idx >= 0 && idx < sessionCount) {
            currentIndex = idx;
        }
        expanded = false;
        sessionActivated();
    }

    Component.onCompleted: {
        if (modelDataSource && modelDataSource.lastIndex !== undefined && modelDataSource.lastIndex >= 0) {
            currentIndex = modelDataSource.lastIndex;
        }
    }

    // Active trigger bar (matches Skill/Config row aesthetic)
    Rectangle {
        id: triggerBar
        anchors.fill: parent
        color: pickerRoot.expanded ? "#FFFFFF" : Qt.rgba(5/255, 20/255, 90/255, 0.76)
        border.width: pickerRoot.expanded ? 0 : 1
        border.color: Qt.rgba(106/255, 248/255, 253/255, 0.45)

        Rectangle {
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: Math.max(2, Math.round(4 * pickerRoot.uiScale))
            color: pickerRoot.expanded ? "#FA1D49" : "#6AF8FD"
        }

        Row {
            anchors.fill: parent
            anchors.leftMargin: Math.round(18 * pickerRoot.uiScale)
            anchors.rightMargin: Math.round(16 * pickerRoot.uiScale)
            spacing: Math.round(12 * pickerRoot.uiScale)

            Text {
                text: "SESSION"
                font.family: pickerRoot.fontFamily
                font.pixelSize: Math.round(13 * pickerRoot.uiScale)
                font.weight: Font.ExtraBold
                font.letterSpacing: 1.5 * pickerRoot.uiScale
                color: pickerRoot.expanded ? "#FA1D49" : "#6AF8FD"
                anchors.verticalCenter: parent.verticalCenter
            }

            Text {
                width: Math.max(80, parent.width - Math.round(160 * pickerRoot.uiScale))
                text: pickerRoot.currentName
                elide: Text.ElideRight
                font.family: pickerRoot.fontFamily
                font.pixelSize: Math.round(20 * pickerRoot.uiScale)
                font.weight: Font.Bold
                color: pickerRoot.expanded ? "#000000" : "#FFFFFF"
                anchors.verticalCenter: parent.verticalCenter
            }

            Text {
                text: pickerRoot.expanded ? "▲ F2" : "▼ F2"
                font.family: pickerRoot.fontFamily
                font.pixelSize: Math.round(13 * pickerRoot.uiScale)
                font.weight: Font.Bold
                color: pickerRoot.expanded ? "#000000" : "#6AF8FD"
                anchors.verticalCenter: parent.verticalCenter
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: pickerRoot.expanded = !pickerRoot.expanded
        }
    }

    // Slanted P3R dropdown list
    Rectangle {
        id: popupBox
        visible: pickerRoot.expanded && pickerRoot.sessionCount > 0
        z: 50
        anchors.top: triggerBar.bottom
        anchors.topMargin: Math.round(6 * pickerRoot.uiScale)
        anchors.left: parent.left
        anchors.right: parent.right
        height: Math.min(Math.round(300 * pickerRoot.uiScale), listCol.height + Math.round(12 * pickerRoot.uiScale))
        color: "#0C1638"
        border.width: 2
        border.color: "#6AF8FD"

        Flickable {
            anchors.fill: parent
            anchors.margins: Math.round(6 * pickerRoot.uiScale)
            contentHeight: listCol.height
            clip: true

            Column {
                id: listCol
                width: parent.width
                spacing: Math.round(4 * pickerRoot.uiScale)

                Repeater {
                    model: pickerRoot.modelDataSource
                    delegate: Rectangle {
                        required property int index
                        required property string name

                        readonly property bool isCurrent: index === pickerRoot.currentIndex
                        width: listCol.width
                        height: Math.round(42 * pickerRoot.uiScale)
                        color: isCurrent ? "#FFFFFF" : (rowMouse.containsMouse ? Qt.rgba(22/255, 34/255, 73/255, 0.95) : Qt.rgba(12/255, 24/255, 64/255, 0.85))

                        Rectangle {
                            visible: isCurrent
                            anchors.left: parent.left
                            anchors.top: parent.top
                            anchors.bottom: parent.bottom
                            width: Math.max(3, Math.round(5 * pickerRoot.uiScale))
                            color: "#FA1D49"
                        }

                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: Math.round(16 * pickerRoot.uiScale)
                            anchors.rightMargin: Math.round(12 * pickerRoot.uiScale)
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            text: name
                            font.family: pickerRoot.fontFamily
                            font.pixelSize: Math.round(18 * pickerRoot.uiScale)
                            font.weight: isCurrent ? Font.ExtraBold : Font.Medium
                            color: isCurrent ? "#000000" : "#6AF8FD"
                        }

                        MouseArea {
                            id: rowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: pickerRoot.selectIndex(index)
                        }
                    }
                }
            }
        }
    }
}
