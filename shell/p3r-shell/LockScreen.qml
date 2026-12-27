import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pam
import "Lock.js" as Lock

Item {
    id: lockRoot

    property bool locked: false
    /// Folder of build-title.py, or empty.
    property string dir: ""
    /// False on battery: the scene stands still.
    property bool mayMove: true
    /// Tells the time; previews hand in a fixed one.
    property var clock: () => new Date()
    property var face: Lock.start()
    /// Called with the function that takes the lock away, once the password was right.
    property var beforeOpen: letGo => letGo()
    property real sceneClock: 0
    signal fieldOpened
    /// Back at the title without an unlock.
    signal fieldClosed
    /// A lock was asked for while the last password was still being answered: the answer must not open the screen.
    property bool lockAgain: false
    property string pendingPassword: ""
    property string pamWords: ""
    property date nowDate: new Date()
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
            face = Lock.start();
            nowDate = clock();
            locked = true;
            stir.restart();
        } else if (face.phase === "checking") {
            lockAgain = true;
        }
    }

    // The scene moves for a while after the lock and after every key, then rests. Longer without a key: back to the title.
    Timer { id: stir; interval: 10000 }
    Timer { id: idle; interval: 20000; onTriggered: lockRoot.tell({ type: "idle" }) }

    function tell(event) {
        const before = face;
        const typed = face.text;
        if (event.type !== "idle") stir.restart(); // first: at rest the camera would jump instead of turn
        face = Lock.step(face, event);
        if (face.phase === "entry") idle.restart(); else idle.stop();
        if (before.phase === "title" && face.phase === "entry")
            fieldOpened();
        if (before.phase === "entry" && face.phase === "title")
            fieldClosed();
        if (before.phase !== "checking" && face.phase === "checking")
            check(typed);
    }

    function stayLocked() {
        lockAgain = false;
        tell({ type: "ok" }); // to the title, with the lock still there
        fieldClosed();
    }

    function check(password) {
        pamWords = "";
        pendingPassword = password;
        if (!pam.start()) {
            pendingPassword = "";
            tell({ type: "fail", pam: "The password check did not start. Try again." });
        }
    }

    Timer {
        interval: 1000
        running: lockRoot.locked
        repeat: true
        onTriggered: {
            const t = lockRoot.clock();
            if (Math.floor(t.getTime() / 60000) !== Math.floor(lockRoot.nowDate.getTime() / 60000))
                lockRoot.nowDate = t;
        }
    }

    PamContext {
        id: pam
        // Named otherwise on Debian and openSUSE; the session script looks for it. A wrong name is a lock nobody opens.
        config: Quickshell.env("P3R_PAM_CONFIG") || "system-auth"
        configDirectory: Quickshell.env("P3R_PAM_DIR") || "/etc/pam.d"
        user: Quickshell.env("USER") || ""

        onResponseRequiredChanged: {
            if (pam.responseRequired && lockRoot.pendingPassword !== "") {
                var pw = lockRoot.pendingPassword;
                lockRoot.pendingPassword = "";
                pam.respond(pw);
            }
        }

        onPamMessage: {
            // Also what is no error to PAM: a locked account is told as plain information.
            if (pam.message !== "" && !pam.responseRequired)
                lockRoot.pamWords = (lockRoot.pamWords + " " + pam.message.trim()).trim();
        }

        onCompleted: function(result) {
            lockRoot.pendingPassword = "";
            if (result === PamResult.Success) {
                // The face stays as it is until the lock is gone.
                if (lockRoot.lockAgain)
                    lockRoot.stayLocked();
                else
                    lockRoot.beforeOpen(() => {
                        if (lockRoot.lockAgain) {
                            lockRoot.stayLocked();
                            return;
                        }
                        lockRoot.locked = false;
                        lockRoot.tell({ type: "ok" });
                    });
            } else {
                lockRoot.lockAgain = false;
                lockRoot.tell({ type: "fail", pam: lockRoot.pamWords });
            }
        }

        onError: function(err) {
            lockRoot.pendingPassword = "";
            lockRoot.lockAgain = false;
            lockRoot.tell({ type: "fail", pam: "The password check failed: " + PamError.toString(err) });
        }
    }

    WlSessionLock {
        id: sessionLock
        locked: lockRoot.locked

        WlSessionLockSurface {
            id: lockSurface
            color: "#050a26"

            TitleScene {
                anchors.fill: parent
                dir: lockRoot.dir
                scene: Lock.scene(lockRoot.nowDate)
                face: lockRoot.face
                now: lockRoot.nowDate
                mayMove: lockRoot.mayMove && stir.running
                onClockChanged: lockRoot.sceneClock = clock
                onPrompted: lockRoot.tell({ type: "open" })
            }

            // Takes the keys and is never seen; every screen has one, and all follow the one state.
            TextInput {
                id: keys
                width: 1
                height: 1
                opacity: 0
                focus: true
                echoMode: TextInput.Password
                inputMethodHints: Qt.ImhSensitiveData | Qt.ImhHiddenText | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                activeFocusOnPress: false
                cursorDelegate: Item {} // the built-in one blinks, and redraws the screen, even unseen
                Component.onCompleted: { text = lockRoot.face.text; forceActiveFocus(); }
                onTextChanged: {
                    lockRoot.tell({ type: "text", text: text });
                    text = lockRoot.face.text; // letters typed while PAM checks are dropped
                }
                Keys.onReturnPressed: lockRoot.tell({ type: "submit" })
                Keys.onEnterPressed: lockRoot.tell({ type: "submit" })
                Keys.onEscapePressed: lockRoot.tell({ type: "escape" })
                Connections {
                    target: lockRoot
                    function onFaceChanged() { if (keys.text !== lockRoot.face.text) keys.text = lockRoot.face.text; }
                }
            }
        }
    }
}
