import QtQuick
import Quickshell
import Quickshell.Wayland
import "Lock.js" as Lock
import "Midnight.js" as Midnight

// The desktop itself: the game's title screen without its words. At night the hero stands at the classroom window in front of
// the moon, by day the same window shows the cherry tree. The sky drifts only where nothing covers it (`awake`); otherwise
// the last picture stays and no frame is drawn. `picturePath` replaces all of it by a picture of the owner's choice.
Variants {
    id: wallpaper
    model: Quickshell.screens

    required property var theme
    required property var nowDate
    required property var workspaces
    required property var windows
    required property bool mayMove
    /// Folder of build-title.py; without it the desktop is a plain colour.
    property string titleDir: ""
    property string picturePath: ""
    property real ringTime: -1 // the rings that open the desktop at midnight, in seconds
    property bool sudden: false // the scene covers the screens: no need to fade

    PanelWindow {
        id: win
        required property var modelData
        screen: modelData
        anchors { top: true; bottom: true; left: true; right: true }
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Background
        WlrLayershell.namespace: "p3r-wallpaper"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        color: wallpaper.theme.p.body

        // From the start, so the title never flashes while the picture loads; it comes back if loading fails.
        readonly property bool pictured: wallpaper.picturePath !== "" && picture.status !== Image.Error
        readonly property bool covered: {
            const ws = wallpaper.workspaces.find(w => w.is_active && (!w.output || w.output === modelData.name));
            return ws !== undefined && wallpaper.windows.some(w => w.workspace_id === ws.id);
        }
        readonly property bool awake: wallpaper.mayMove && !covered && !pictured

        // The menu puts this picture under its water (crates/p3r-daemon/src/wallpaper.rs builds the same name).
        readonly property string menuFile: {
            const safe = s => ("" + s).replace(/[^A-Za-z0-9-]/g, "_");
            return Quickshell.env("XDG_RUNTIME_DIR") + "/p3r-wallpaper-" + safe(Quickshell.env("WAYLAND_DISPLAY")) + "-" + safe(modelData.name) + ".png";
        }
        readonly property string menuKey: [wallpaper.theme.periodKey, title.shown, wallpaper.picturePath, picture.status, width, height].join("|")
        onMenuKeyChanged: menuDelay.restart()
        Component.onCompleted: menuDelay.restart()
        // After the colours have spread, and only when something changed.
        Timer {
            id: menuDelay
            interval: 1500
            onTriggered: {
                if (win.width < 1 || win.height < 1)
                    return;
                const part = win.menuFile + ".part.png";
                backdrop.grabToImage(result => {
                    if (result.saveToFile(part))
                        Quickshell.execDetached(["mv", "-f", part, win.menuFile]);
                }, Qt.size(Math.round(720 * win.width / win.height), 720));
            }
        }

        // grabToImage leaves out an item's own effect, so the green belongs to the item inside.
        Item {
            id: backdrop
            anchors.fill: parent

            Item {
                id: graded
                anchors.fill: parent

                // The Dark Hour falls on whatever stands here. Outside it the picture is drawn as it is.
                property real night: wallpaper.theme.periodKey === "dark" ? 1 : 0
                Behavior on night {
                    enabled: !wallpaper.sudden
                    NumberAnimation { duration: 900; easing.type: Easing.OutQuart }
                }
                layer.enabled: night > 0
                layer.effect: ShaderEffect {
                    property real night: graded.night
                    property real bend: Midnight.bend(wallpaper.ringTime)
                    property real aspect: width / Math.max(1, height)
                    property point rings: { const r = Midnight.rings(wallpaper.ringTime); return Qt.point(r[0], r[1]); }
                    property point centre: Qt.point(Midnight.CENTRE_X, Midnight.CENTRE_Y)
                    // A photo must not dazzle at night; the title has a moon that shines.
                    property vector4d glow: win.pictured ? Qt.vector4d(0.36, 0.60, 0.33, 0.25) : Qt.vector4d(0.74, 1.0, 0.50, 0.12)
                    fragmentShader: Qt.resolvedUrl("shaders/night.frag.qsb")
                }

                Image {
                    id: picture
                    anchors.fill: parent
                    source: wallpaper.picturePath !== "" ? "file://" + wallpaper.picturePath : ""
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    mipmap: true
                }

                Item {
                    id: title
                    // The pictures cover the screen whatever its shape.
                    readonly property real k: Math.max(parent.width / 1920, parent.height / 1080)
                    readonly property string wanted: Lock.scene(wallpaper.nowDate)
                    /// The scene that stands alone on the screen now; empty while there is none.
                    property string shown: ""
                    property real clock: 0
                    width: 1920 * k
                    height: 1080 * k
                    anchors.centerIn: parent
                    visible: !win.pictured

                    // The old scene stays below until the new one is complete and has faded in.
                    Repeater {
                        model: ["day", "night"]
                        Loader {
                            id: part
                            required property string modelData
                            readonly property bool chosen: title.wanted === modelData
                            readonly property bool ready: item !== null && item.good
                            anchors.fill: parent
                            z: chosen ? 1 : 0
                            active: !win.pictured && (chosen || title.shown === modelData)
                            opacity: ready && (chosen || title.shown === modelData) ? 1 : 0
                            Behavior on opacity {
                                enabled: part.chosen && title.shown !== "" && !wallpaper.sudden
                                NumberAnimation { duration: 900 }
                            }
                            function settle() { if (chosen && ready && opacity === 1) title.shown = modelData; }
                            onOpacityChanged: settle()
                            onChosenChanged: settle()
                            sourceComponent: TitleLayers {
                                dir: wallpaper.titleDir
                                scene: part.modelData
                                shot: "press"
                                clock: title.clock
                            }
                        }
                    }
                    // Four pixels a second: fifteen steps are smooth and a quarter of the work.
                    Timer {
                        interval: 66
                        repeat: true
                        running: win.awake
                        onTriggered: title.clock += 0.066
                    }
                }
            }
        }
    }
}
