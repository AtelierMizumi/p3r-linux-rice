import QtQuick

// Who a message is from, cut and coloured as in the game's mail: people cyan, programs pale blue like its shops, an urgent
// one red, and the game's own stranger where no picture came along. 212 x 124.
Item {
    id: sender
    required property string art
    property string icon: ""
    property bool photo: false
    property bool urgent: false
    width: 212
    height: 124

    Image { anchors.fill: parent; source: sender.art === "" ? "" : "file://" + sender.art + "/mail-stranger.png"; visible: !toned.visible; smooth: true; mipmap: true }
    Rectangle { visible: sender.art === ""; width: 124; height: 124; color: sender.urgent ? "#f5265b" : "#b7d2ef" }

    Item {
        id: sheet
        anchors.fill: parent
        visible: false
        layer.enabled: true
        Image {
            id: picture
            // A face fills the shape; the sign of a program is larger than it, as the shops' signs are.
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: sender.photo ? -8 : -26
            width: sender.photo ? 230 : 128
            height: sender.photo ? 230 : 128
            source: sender.icon
            sourceSize: Qt.size(256, 256)
            fillMode: sender.photo ? Image.PreserveAspectCrop : Image.PreserveAspectFit
            asynchronous: true
            smooth: true
            mipmap: true
        }
    }
    Image { id: cut; source: sender.art === "" ? "" : "file://" + sender.art + "/mail-chip.png"; visible: false; smooth: true; mipmap: true }

    ShaderEffect {
        id: toned
        anchors.fill: parent
        visible: picture.status === Image.Ready && cut.status === Image.Ready
        property var picture: sheet
        property var shape: cut
        property color deep: sender.urgent ? "#3d0716" : sender.photo ? "#0b3152" : "#1b4a7e"
        property color middle: sender.urgent ? "#a81336" : sender.photo ? "#2487b0" : "#235a94"
        property color light: sender.urgent ? "#f5265b" : sender.photo ? "#38e8ff" : "#8fb3dd"
        property color paper: sender.urgent ? "#f5265b" : sender.photo ? "#42afd9" : "#b7d2ef"
        fragmentShader: "shaders/duotone.frag.qsb"
    }
}
