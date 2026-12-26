import QtQuick
import QtQuick.Controls
import SddmComponents 2.0
import "./components"
import "./components/Slots.js" as Slots

Item {
    id: root
    width: 1920
    height: 1080

    readonly property string mainFont: (config.FontFamily || config.fontFamily || "Be Vietnam Pro").toString()
    readonly property string monoFont: (config.MonoFontFamily || config.monoFontFamily || "JetBrains Mono").toString()
    readonly property string bgPath: (config.Background || config.background || "").toString()
    readonly property string watermark: (config.HeaderLabel || config.headerLabel || "SYSTEM").toString()
    readonly property string subHudLabel: (config.SubLabel || config.subLabel || "PERSONA 3 RELOAD").toString()
    readonly property bool showClock: ((config.ShowClock !== undefined ? config.ShowClock : config.showClock) + "") !== "false"
    readonly property bool clock24h: ((config.Clock24h !== undefined ? config.Clock24h : config.clock24h) + "") !== "false"
    readonly property bool showSeconds: ((config.ShowSeconds !== undefined ? config.ShowSeconds : config.showSeconds) + "") === "true"

    property int currentUserIndex: 0
    property string statusMessage: ""
    property bool isError: false
    property bool busy: false
    property string pamWords: "" // what PAM itself said, such as a locked account

    readonly property int userCount: (typeof userModel !== "undefined" && userModel && userModel.count !== undefined) ? userModel.count : 0

    function userNameAt(idx) {
        if (typeof userModel === "undefined" || !userModel || userCount <= 0 || idx < 0 || idx >= userCount) {
            return (userModel && userModel.lastUser) ? userModel.lastUser : "";
        }
        var modelIdx = userModel.index(idx, 0);
        // SDDM UserModel: NameRole = 257, RealNameRole = 258
        var n = userModel.data(modelIdx, 257);
        if (n !== undefined && n !== null && n !== "") return n.toString();
        var d = userModel.data(modelIdx, Qt.DisplayRole);
        return (d !== undefined && d !== null) ? d.toString() : "";
    }

    function userDisplayAt(idx) {
        if (typeof userModel === "undefined" || !userModel || userCount <= 0 || idx < 0 || idx >= userCount) {
            return userNameAt(idx);
        }
        var modelIdx = userModel.index(idx, 0);
        var rn = userModel.data(modelIdx, 258);
        if (rn !== undefined && rn !== null && rn !== "") return rn.toString();
        return userNameAt(idx);
    }

    function cycleUser(delta) {
        if (userCount <= 1) return;
        currentUserIndex = (currentUserIndex + delta + userCount) % userCount;
        statusMessage = "";
        isError = false;
    }

    function submitLogin(password, session) {
        if (busy) return;
        var uname = userNameAt(currentUserIndex);
        if (!uname || password.length === 0) {
            statusMessage = uname ? (loadScreen.ready ? "Enter your password." : "Enter password to unlock session") : "No user selected";
            isError = true;
            takeKeyboard();
            return;
        }
        busy = true;
        pamWords = "";
        isError = false;
        statusMessage = "Starting session...";
        sddm.login(uname, password, session);
    }

    function takeKeyboard() {
        if (loadScreen.ready) loadScreen.forceActiveFocus();
        else passwordInput.forceActiveFocus();
    }

    Component.onCompleted: {
        if (typeof userModel !== "undefined" && userModel) {
            if (userModel.lastIndex >= 0 && userModel.lastIndex < userModel.count) {
                currentUserIndex = userModel.lastIndex;
            }
        }
        loadScreen.selected = Slots.initial(typeof sessionModel !== "undefined" && sessionModel ? sessionModel.lastIndex : -1, sessionNames.count);
        takeKeyboard();
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.busy = false;
            root.isError = true;
            root.statusMessage = root.pamWords !== "" ? root.pamWords : loadScreen.ready ? "Wrong password. Try again." : "Authentication failed — check your password";
            passwordInput.text = "";
            if (loadScreen.ready) loadScreen.refused();
            root.takeKeyboard();
            shakeAnim.restart();
        }
        function onInformationMessage(message) {
            root.pamWords = message.trim();
        }
        function onLoginSucceeded() {
            root.busy = loadScreen.ready; // nothing more to type: the session is starting
            root.isError = false;
            root.statusMessage = loadScreen.ready ? "Loading..." : "Authenticated";
        }
    }

    // Background + static HUD across primary (and mirror displays if screenModel exists)
    BackdropLayer {
        visible: !loadScreen.ready
        anchors.fill: parent
        backgroundSource: root.bgPath
        watermarkText: root.watermark
        fontFamily: root.mainFont
        uiScale: Math.max(0.65, Math.min(2.5, Math.min(width / 1920.0, height / 1080.0)))
    }

    // Active primary stage geometry (handles multi-monitor via screenModel or full window in test-mode)
    Item {
        id: primaryStage
        visible: !loadScreen.ready
        readonly property int primIdx: (typeof screenModel !== "undefined" && screenModel && screenModel.primary !== undefined) ? screenModel.primary : 0
        readonly property rect primRect: (typeof screenModel !== "undefined" && screenModel && screenModel.count > 0 && screenModel.geometry !== undefined)
            ? screenModel.geometry(primIdx)
            : Qt.rect(0, 0, root.width, root.height)

        x: primRect.width > 0 ? primRect.x : 0
        y: primRect.height > 0 ? primRect.y : 0
        width: primRect.width > 0 ? primRect.width : root.width
        height: primRect.height > 0 ? primRect.height : root.height

        readonly property real uiScale: Math.max(0.65, Math.min(2.5, Math.min(width / 1920.0, height / 1080.0)))

        ClockHud {
            visible: root.showClock
            x: Math.round(56 * primaryStage.uiScale)
            y: Math.round(44 * primaryStage.uiScale)
            fontFamily: root.mainFont
            monoFontFamily: root.monoFont
            use24h: root.clock24h
            showSeconds: root.showSeconds
            subLabel: root.subHudLabel
            uiScale: primaryStage.uiScale
        }

        // Center-right interactive P3R login column (clamped cleanly inside narrow/any aspect windows)
        Item {
            id: loginColumn
            readonly property real colWidth: Math.min(Math.round(560 * primaryStage.uiScale), Math.max(280, primaryStage.width - Math.round(72 * primaryStage.uiScale)))
            readonly property real desiredX: Math.round(Math.max(primaryStage.width * 0.48, primaryStage.width - 740 * primaryStage.uiScale))
            readonly property real baseX: Math.max(Math.round(36 * primaryStage.uiScale), Math.min(desiredX, primaryStage.width - colWidth - Math.round(36 * primaryStage.uiScale)))
            property real shakeOffset: 0
            x: baseX + shakeOffset
            y: Math.round((primaryStage.height - colLayout.height) * 0.46)
            width: colWidth
            height: colLayout.height

            SequentialAnimation {
                id: shakeAnim
                NumberAnimation { target: loginColumn; property: "shakeOffset"; to: -14; duration: 45 }
                NumberAnimation { target: loginColumn; property: "shakeOffset"; to: 12; duration: 45 }
                NumberAnimation { target: loginColumn; property: "shakeOffset"; to: -6; duration: 40 }
                NumberAnimation { target: loginColumn; property: "shakeOffset"; to: 0; duration: 40 }
            }

            Column {
                id: colLayout
                width: parent.width
                spacing: Math.round(18 * primaryStage.uiScale)

                // Screen heading tag ("CONFIG / SESSION ACCESS")
                Row {
                    spacing: Math.round(10 * primaryStage.uiScale)
                    Rectangle {
                        width: Math.max(4, Math.round(6 * primaryStage.uiScale))
                        height: Math.round(28 * primaryStage.uiScale)
                        color: "#FA1D49"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: "ACCESS TERMINAL"
                        font.family: root.mainFont
                        font.pixelSize: Math.round(16 * primaryStage.uiScale)
                        font.weight: Font.ExtraBold
                        font.letterSpacing: 3 * primaryStage.uiScale
                        color: "#6AF8FD"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }

                // Active user selector row
                Rectangle {
                    id: userRow
                    width: parent.width
                    height: Math.round(64 * primaryStage.uiScale)
                    color: Qt.rgba(12/255, 24/255, 64/255, 0.88)
                    border.width: 1
                    border.color: Qt.rgba(106/255, 248/255, 253/255, 0.35)

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: Math.round(20 * primaryStage.uiScale)
                        anchors.rightMargin: Math.round(16 * primaryStage.uiScale)
                        spacing: Math.round(14 * primaryStage.uiScale)

                        Rectangle {
                            width: Math.round(36 * primaryStage.uiScale)
                            height: width
                            radius: width / 2
                            color: "#FFFFFF"
                            anchors.verticalCenter: parent.verticalCenter

                            Text {
                                anchors.centerIn: parent
                                text: root.userDisplayAt(root.currentUserIndex).slice(0, 1).toUpperCase()
                                font.family: root.mainFont
                                font.pixelSize: Math.round(18 * primaryStage.uiScale)
                                font.weight: Font.Black
                                color: "#FE0000"
                            }
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - Math.round(140 * primaryStage.uiScale)

                            Text {
                                text: root.userDisplayAt(root.currentUserIndex)
                                elide: Text.ElideRight
                                width: parent.width
                                font.family: root.mainFont
                                font.pixelSize: Math.round(24 * primaryStage.uiScale)
                                font.weight: Font.ExtraBold
                                color: "#FFFFFF"
                            }
                            Text {
                                visible: root.userNameAt(root.currentUserIndex) !== root.userDisplayAt(root.currentUserIndex)
                                text: "@" + root.userNameAt(root.currentUserIndex)
                                font.family: root.monoFont
                                font.pixelSize: Math.round(12 * primaryStage.uiScale)
                                color: "#6AF8FD"
                            }
                        }

                        Row {
                            visible: root.userCount > 1
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: Math.round(6 * primaryStage.uiScale)

                            Rectangle {
                                width: Math.round(30 * primaryStage.uiScale)
                                height: Math.round(30 * primaryStage.uiScale)
                                color: "#162249"
                                Text { anchors.centerIn: parent; text: "◀"; color: "#6AF8FD"; font.pixelSize: Math.round(14 * primaryStage.uiScale) }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.cycleUser(-1) }
                            }
                            Rectangle {
                                width: Math.round(30 * primaryStage.uiScale)
                                height: Math.round(30 * primaryStage.uiScale)
                                color: "#162249"
                                Text { anchors.centerIn: parent; text: "▶"; color: "#6AF8FD"; font.pixelSize: Math.round(14 * primaryStage.uiScale) }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.cycleUser(1) }
                            }
                        }
                    }
                }

                // Selected-bar Password input (#FFFFFF bar + #FA1D49 top stripe + #000000 ink)
                Rectangle {
                    id: passBox
                    width: parent.width
                    height: Math.round(68 * primaryStage.uiScale)
                    color: "#FFFFFF"

                    Rectangle {
                        anchors.top: parent.top
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: Math.max(3, Math.round(5 * primaryStage.uiScale))
                        color: root.isError || passwordInput.activeFocus ? "#FA1D49" : "#6AF8FD"
                    }

                    TextInput {
                        id: passwordInput
                        anchors.fill: parent
                        anchors.topMargin: Math.round(5 * primaryStage.uiScale)
                        anchors.leftMargin: Math.round(20 * primaryStage.uiScale)
                        anchors.rightMargin: Math.round(115 * primaryStage.uiScale)
                        verticalAlignment: Text.AlignVCenter
                        echoMode: TextInput.Password
                        passwordCharacter: "●"
                        font.family: root.monoFont
                        font.pixelSize: Math.round(24 * primaryStage.uiScale)
                        font.letterSpacing: 3 * primaryStage.uiScale
                        color: "#000000"
                        selectionColor: "#6AF8FD"
                        selectedTextColor: "#000000"
                        focus: true

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            text: "PASSWORD"
                            font.family: root.mainFont
                            font.pixelSize: Math.round(18 * primaryStage.uiScale)
                            font.weight: Font.Bold
                            font.letterSpacing: 2 * primaryStage.uiScale
                            color: Qt.rgba(0, 0, 0, 0.38)
                            visible: passwordInput.text.length === 0
                        }

                        Keys.onReturnPressed: root.submitLogin(passwordInput.text, sessionPicker.currentIndex)
                        Keys.onEnterPressed: root.submitLogin(passwordInput.text, sessionPicker.currentIndex)
                        Keys.onEscapePressed: {
                            if (powerBar.pendingAction !== "") {
                                powerBar.clearPending();
                            } else if (sessionPicker.expanded) {
                                sessionPicker.expanded = false;
                            } else {
                                passwordInput.text = "";
                                root.statusMessage = "";
                                root.isError = false;
                            }
                        }
                        Keys.onPressed: function(event) {
                            if (event.key === Qt.Key_F2 || ((event.modifiers & Qt.AltModifier) && event.key === Qt.Key_S)) {
                                sessionPicker.cycleNext();
                                event.accepted = true;
                            } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_Up) {
                                root.cycleUser(-1);
                                event.accepted = true;
                            } else if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_Down) {
                                root.cycleUser(1);
                                event.accepted = true;
                            }
                        }
                    }

                    // Caps Lock warning pill inside input bar
                    Rectangle {
                        visible: typeof keyboard !== "undefined" && keyboard.capsLock === true
                        anchors.right: parent.right
                        anchors.rightMargin: Math.round(14 * primaryStage.uiScale)
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: Math.round(2 * primaryStage.uiScale)
                        width: Math.round(92 * primaryStage.uiScale)
                        height: Math.round(28 * primaryStage.uiScale)
                        color: "#0C1638"

                        Text {
                            anchors.centerIn: parent
                            text: "CAPS ON"
                            font.family: root.monoFont
                            font.pixelSize: Math.round(12 * primaryStage.uiScale)
                            font.weight: Font.Bold
                            color: "#FFD67A"
                        }
                    }
                }

                // Login wedge CTA + inline keyboard hint
                Row {
                    width: parent.width
                    spacing: Math.round(18 * primaryStage.uiScale)

                    // P3R cursor wedge button (_R crimson outer rim behind _W white wedge + #FE0000 text)
                    Item {
                        id: loginWedge
                        width: Math.round(244 * primaryStage.uiScale)
                        height: Math.round(64 * primaryStage.uiScale)

                        Canvas {
                            anchors.fill: parent
                            onWidthChanged: requestPaint()
                            onHeightChanged: requestPaint()
                            onPaint: {
                                var ctx = getContext("2d");
                                var w = width;
                                var h = height;
                                ctx.clearRect(0, 0, w, h);

                                // Outer _R crimson rim wedge
                                ctx.fillStyle = "#FA1D49";
                                ctx.beginPath();
                                ctx.moveTo(0, h * 0.56);
                                ctx.lineTo(w, 0);
                                ctx.lineTo(w * 0.92, h);
                                ctx.lineTo(w * 0.08, h * 0.94);
                                ctx.closePath();
                                ctx.fill();

                                // Inner _W white wedge
                                ctx.fillStyle = loginMouse.containsMouse ? "#FFFFFF" : "#F8FAFF";
                                ctx.beginPath();
                                ctx.moveTo(w * 0.03, h * 0.55);
                                ctx.lineTo(w * 0.96, h * 0.04);
                                ctx.lineTo(w * 0.89, h * 0.92);
                                ctx.lineTo(w * 0.09, h * 0.88);
                                ctx.closePath();
                                ctx.fill();
                            }
                        }

                        Text {
                            anchors.centerIn: parent
                            anchors.horizontalCenterOffset: Math.round(18 * primaryStage.uiScale)
                            anchors.verticalCenterOffset: Math.round(-1 * primaryStage.uiScale)
                            text: root.busy ? "SIGNING IN..." : "LOGIN"
                            font.family: root.mainFont
                            font.pixelSize: Math.round(25 * primaryStage.uiScale)
                            font.weight: Font.Black
                            font.letterSpacing: 1.5 * primaryStage.uiScale
                            color: "#FE0000"
                        }

                        MouseArea {
                            id: loginMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.submitLogin(passwordInput.text, sessionPicker.currentIndex)
                        }
                    }

                    // Inline keyboard shortcuts beside the LOGIN wedge
                    Item {
                        width: parent.width - loginWedge.width - Math.round(18 * primaryStage.uiScale)
                        height: loginWedge.height

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            wrapMode: Text.Wrap
                            text: "Enter: Sign in   F2: Switch session\nCtrl+Up/Down: Switch user"
                            font.family: root.mainFont
                            font.pixelSize: Math.round(15 * primaryStage.uiScale)
                            color: "#6AF8FD"
                        }
                    }
                }

                // Session Picker (shows P3R Desktop (Niri), Safe Mode, Plasma, Niri, etc.)
                SessionPicker {
                    id: sessionPicker
                    width: parent.width
                    modelDataSource: typeof sessionModel !== "undefined" ? sessionModel : null
                    fontFamily: root.mainFont
                    uiScale: primaryStage.uiScale
                    onSessionActivated: passwordInput.forceActiveFocus()
                }

                // Error / Status Banner (#0C1638 pill + #FFD67A text)
                Rectangle {
                    visible: root.statusMessage !== ""
                    width: parent.width
                    height: Math.round(44 * primaryStage.uiScale)
                    color: Qt.rgba(12/255, 22/255, 56/255, 0.94)
                    border.width: 1
                    border.color: root.isError ? "#FFD67A" : "#6AF8FD"

                    Text {
                        anchors.fill: parent
                        anchors.leftMargin: Math.round(16 * primaryStage.uiScale)
                        anchors.rightMargin: Math.round(16 * primaryStage.uiScale)
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                        text: root.statusMessage
                        font.family: root.mainFont
                        font.pixelSize: Math.round(17 * primaryStage.uiScale)
                        font.weight: Font.DemiBold
                        color: root.isError ? "#FFD67A" : "#6AF8FD"
                    }
                }
            }
        }

        // Bottom-right Power & Session controls bar
        PowerBar {
            id: powerBar
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.rightMargin: Math.round(36 * primaryStage.uiScale)
            anchors.bottomMargin: Math.round(28 * primaryStage.uiScale)
            fontFamily: root.mainFont
            uiScale: primaryStage.uiScale
        }
    }

    Instantiator {
        id: sessionNames
        model: typeof sessionModel !== "undefined" ? sessionModel : null
        delegate: QtObject { required property string name }
    }

    // The game's Load screen, where scripts/build-login.py made its art; the plain screen above otherwise.
    LoadScreen {
        id: loadScreen
        anchors.fill: parent
        visible: ready
        focus: ready
        sessions: Array.from({ length: sessionNames.count }, (_, i) => ({ name: sessionNames.objectAt(i) ? sessionNames.objectAt(i).name : "" }))
        userName: root.userDisplayAt(root.currentUserIndex)
        severalUsers: root.userCount > 1
        message: root.isError || root.busy ? root.statusMessage : ""
        error: root.isError
        busy: root.busy
        capsLock: typeof keyboard !== "undefined" && keyboard.capsLock === true
        powerBar: loadPower
        onLogin: password => root.submitLogin(password, selected)
        onPowerRequested: loadPower.open()
        onUserRequested: root.cycleUser(1)
        onEdited: { root.isError = false; if (!root.busy) root.statusMessage = ""; }
    }
    PowerBar {
        id: loadPower
        visible: false
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 52 * loadScreen.unit
        anchors.bottomMargin: 104 * loadScreen.unit
        fontFamily: "Adwaita Sans"
        uiScale: loadScreen.unit
    }
}
