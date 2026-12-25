import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pam

Item {
    id: lockRoot

    required property var theme
    property bool locked: false
    property string pendingPassword: ""
    property string statusMsg: ""
    property bool isError: false
    property bool busy: false
    property var nowDate: new Date()
    /// The compositor confirmed that every screen is covered.
    readonly property bool secure: sessionLock.secure

    // niri stays locked when the shell dies, with nobody left to ask for the password. The mark tells the next shell
    // to lock again and show the field.
    readonly property string markPath: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/p3r-locked-" + (Quickshell.env("WAYLAND_DISPLAY") || "").split("/").pop()
    FileView { id: mark; path: lockRoot.markPath; blockLoading: true; printErrors: false }
    Component.onCompleted: if (mark.text() !== "") lockNow()
    onLockedChanged: Quickshell.execDetached(["sh", "-c", locked ? 'echo locked > "$1"' : 'rm -f -- "$1"', "sh", markPath])

    function lockNow() {
        if (!locked) {
            pendingPassword = "";
            statusMsg = "";
            isError = false;
            busy = false;
            nowDate = new Date();
            locked = true;
        }
    }

    Timer {
        interval: 1000
        running: lockRoot.locked
        repeat: true
        onTriggered: lockRoot.nowDate = new Date()
    }

    PamContext {
        id: pam
        config: "system-auth"
        user: Quickshell.env("USER") || ""

        onResponseRequiredChanged: {
            if (pam.responseRequired && lockRoot.pendingPassword !== "") {
                var pw = lockRoot.pendingPassword;
                lockRoot.pendingPassword = "";
                pam.respond(pw);
            }
        }

        onPamMessage: {
            if (pam.message !== "" && pam.messageIsError) {
                lockRoot.isError = true;
                lockRoot.statusMsg = pam.message;
            }
        }

        onCompleted: function(result) {
            lockRoot.busy = false;
            if (result === PamResult.Success) {
                lockRoot.pendingPassword = "";
                lockRoot.statusMsg = "";
                lockRoot.isError = false;
                lockRoot.locked = false;
            } else {
                lockRoot.pendingPassword = "";
                lockRoot.isError = true;
                lockRoot.statusMsg = "INVALID CREDENTIALS — TRY AGAIN";
            }
        }

        onError: function(err) {
            lockRoot.busy = false;
            lockRoot.pendingPassword = "";
            lockRoot.isError = true;
            lockRoot.statusMsg = "PAM ERROR: " + PamError.toString(err);
        }
    }

    WlSessionLock {
        id: sessionLock
        locked: lockRoot.locked

        WlSessionLockSurface {
            id: lockSurface
            color: theme.navyBg

            function submitPassword() {
                if (lockRoot.busy) return;
                if (passInput.text.length === 0) {
                    lockRoot.isError = true;
                    lockRoot.statusMsg = "ENTER PASSWORD TO UNLOCK";
                    return;
                }
                lockRoot.pendingPassword = passInput.text;
                passInput.text = "";
                lockRoot.isError = false;
                lockRoot.statusMsg = "VERIFYING...";
                lockRoot.busy = true;
                if (!pam.start()) {
                    lockRoot.busy = false;
                    lockRoot.pendingPassword = "";
                    lockRoot.isError = true;
                    lockRoot.statusMsg = "PAM START FAILED";
                }
            }

            // Background P3R diagonal geometry matching SDDM greeter
            Canvas {
                anchors.fill: parent
                onPaint: {
                    var ctx = getContext("2d");
                    var w = width;
                    var h = height;
                    var grad = ctx.createLinearGradient(0, 0, 0, h);
                    grad.addColorStop(0.0, "#091230");
                    grad.addColorStop(0.5, "#0E2464");
                    grad.addColorStop(1.0, "#070E24");
                    ctx.fillStyle = grad;
                    ctx.fillRect(0, 0, w, h);

                    ctx.fillStyle = "rgba(7, 15, 44, 0.72)";
                    ctx.beginPath();
                    ctx.moveTo(0, 0);
                    ctx.lineTo(w * 0.42, 0);
                    ctx.lineTo(w * 0.56, h);
                    ctx.lineTo(0, h);
                    ctx.closePath();
                    ctx.fill();

                    ctx.fillStyle = "#FA1D49";
                    ctx.beginPath();
                    ctx.moveTo(0, h * 0.21);
                    ctx.lineTo(w * 0.46, h);
                    ctx.lineTo(w * 0.44, h);
                    ctx.lineTo(0, h * 0.24);
                    ctx.closePath();
                    ctx.fill();

                    ctx.fillStyle = "#FFFFFF";
                    ctx.beginPath();
                    ctx.moveTo(0, h * 0.23);
                    ctx.lineTo(w * 0.445, h);
                    ctx.lineTo(0, h);
                    ctx.closePath();
                    ctx.fill();
                }
            }

            // Bottom-left rotated watermark inside white shard
            Text {
                anchors.left: parent.left
                anchors.leftMargin: 36
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 70
                text: "LOCKED"
                rotation: 33
                font.family: theme.mainFont
                font.pixelSize: 96
                font.weight: Font.Black
                color: theme.ink
            }

            // Top-left P3R Date & Clock HUD
            Column {
                anchors.left: parent.left
                anchors.leftMargin: 44
                anchors.top: parent.top
                anchors.topMargin: 36
                spacing: 6

                Rectangle {
                    width: dateTxt.implicitWidth + 24
                    height: 28
                    color: theme.white
                    Rectangle {
                        anchors.top: parent.top
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 3
                        color: theme.crimson
                    }
                    Text {
                        id: dateTxt
                        anchors.centerIn: parent
                        text: theme.dateLabel(lockRoot.nowDate)
                        font.family: theme.monoFont
                        font.pixelSize: 13
                        font.weight: Font.Black
                        color: theme.ink
                    }
                }

                Text {
                    text: theme.timeLabel(lockRoot.nowDate)
                    font.family: theme.mainFont
                    font.pixelSize: 52
                    font.weight: Font.Black
                    color: theme.white
                }

                Text {
                    text: theme.periodLabel(lockRoot.nowDate) + " // " + theme.moonPhaseName(lockRoot.nowDate)
                    font.family: theme.monoFont
                    font.pixelSize: 12
                    font.weight: Font.Bold
                    color: theme.cyan
                }
            }

            // Centered Unlock Panel
            Column {
                anchors.centerIn: parent
                width: 420
                spacing: 14

                Row {
                    spacing: 8
                    Rectangle {
                        width: 4
                        height: 16
                        color: theme.crimson
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: "ACCESS TERMINAL // " + (Quickshell.env("USER") || "USER").toUpperCase()
                        font.family: theme.monoFont
                        font.pixelSize: 13
                        font.weight: Font.Bold
                        color: theme.cyan
                    }
                }

                Rectangle {
                    width: parent.width
                    height: 50
                    color: theme.white
                    border.width: 2
                    border.color: lockRoot.isError ? theme.crimson : theme.cyan

                    Rectangle {
                        anchors.top: parent.top
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 3
                        color: theme.crimson
                    }

                    TextInput {
                        id: passInput
                        anchors.fill: parent
                        anchors.leftMargin: 16
                        anchors.rightMargin: 16
                        verticalAlignment: Text.AlignVCenter
                        echoMode: TextInput.Password
                        color: theme.ink
                        font.family: theme.monoFont
                        font.pixelSize: 16
                        font.weight: Font.Bold
                        focus: true
                        Component.onCompleted: forceActiveFocus()
                        Keys.onReturnPressed: lockSurface.submitPassword()
                        Keys.onEnterPressed: lockSurface.submitPassword()
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.leftMargin: 16
                        visible: passInput.text.length === 0
                        text: "PASSWORD"
                        font.family: theme.monoFont
                        font.pixelSize: 14
                        font.weight: Font.Bold
                        color: "#77091230"
                    }
                }

                Text {
                    width: parent.width
                    visible: lockRoot.statusMsg !== ""
                    text: lockRoot.statusMsg
                    font.family: theme.monoFont
                    font.pixelSize: 12
                    font.weight: Font.Bold
                    color: lockRoot.isError ? theme.crimson : theme.cyan
                }

                Text {
                    text: "ENTER: UNLOCK SESSION"
                    font.family: theme.monoFont
                    font.pixelSize: 11
                    color: "#99E8F6FF"
                }
            }
        }
    }
}
