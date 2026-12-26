import QtQuick
import Quickshell
import Quickshell.Wayland
import "Hud.js" as Hud
import "Midnight.js" as Midnight

// The desktop itself: the day's number on a white slab over the sea, tonight's moon beside it. The water moves only
// where nothing covers it (`awake`); otherwise the last picture stays and no frame is drawn.
// `picturePath` replaces all of it by a picture of the owner's choice.
Variants {
    id: wallpaper
    model: Quickshell.screens

    required property var theme
    required property var nowDate
    required property var workspaces
    required property var windows
    required property bool mayMove
    property string picturePath: ""
    property real beat: 0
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
        color: wallpaper.theme.p.deep

        // From the start, so the drawn desktop never flashes while the picture loads; it comes back if loading fails.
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
        readonly property string menuKey: [wallpaper.theme.periodKey, wallpaper.nowDate.toDateString(), wallpaper.picturePath, picture.status, width, height].join("|")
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

        Item {
        id: backdrop
        anchors.fill: parent

        Image {
            id: picture
            anchors.fill: parent
            source: wallpaper.picturePath !== "" ? "file://" + wallpaper.picturePath : ""
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            mipmap: true

            // The Dark Hour falls on the owner's picture too. Outside it the picture is drawn as it is.
            property real night: wallpaper.theme.periodKey === "dark" ? 1 : 0
            Behavior on night {
                enabled: !wallpaper.sudden
                NumberAnimation { duration: 900; easing.type: Easing.OutQuart }
            }
            layer.enabled: win.pictured && night > 0
            layer.effect: ShaderEffect {
                property real night: picture.night
                property real bend: Midnight.bend(wallpaper.ringTime)
                property real aspect: width / Math.max(1, height)
                property point rings: { const r = Midnight.rings(wallpaper.ringTime); return Qt.point(r[0], r[1]); }
                property point centre: Qt.point(Midnight.CENTRE_X, Midnight.CENTRE_Y)
                fragmentShader: Qt.resolvedUrl("shaders/night.frag.qsb")
            }
        }

        Item {
            id: scene
            anchors.fill: parent
            visible: !win.pictured
            // Drawn for a screen 1080 high; wider screens show more sea.
            readonly property real k: height / 1080

            ShaderEffect {
                id: sea
                width: parent.width
                height: parent.height
                layer.enabled: true
                layer.smooth: true
                layer.textureSize: Qt.size(640, 360)
                property real time: 0
                property real beat: win.awake ? wallpaper.beat : 0
                property real reveal: 2.2
                property color deep: wallpaper.theme.p.deep
                property color lit: wallpaper.theme.p.lit
                property color deepOld: deep
                property color litOld: lit
                fragmentShader: Qt.resolvedUrl("shaders/sea.frag.qsb")

                property string shownPeriod: wallpaper.theme.periodKey
                Component.onCompleted: shownPeriod = wallpaper.theme.periodKey
                Connections {
                    target: wallpaper.theme
                    function onPeriodKeyChanged() {
                        const old = Hud.palette(sea.shownPeriod);
                        sea.deepOld = old.deep;
                        sea.litOld = old.lit;
                        sea.shownPeriod = wallpaper.theme.periodKey;
                        spread.restart();
                    }
                }
                NumberAnimation { id: spread; target: sea; property: "reveal"; from: 0; to: 2.2; duration: 900; easing.type: Easing.OutQuart }
            }
            // Thirty steps a second is enough for water and half the work.
            Timer {
                interval: 33
                repeat: true
                running: win.awake
                onTriggered: {
                    sea.time += 0.033;
                    shards.t += 0.033;
                }
            }

            Item {
                scale: scene.k
                transformOrigin: Item.TopLeft
                width: scene.width / scene.k
                height: 1080

                // Moon: hard shadow, colour plane, disc with flat seas, halftone on the far side.
                Item {
                    id: moonBlock
                    readonly property int r: 250
                    x: Math.max(900, parent.width - 500) - r
                    y: 430 - r
                    Rectangle { x: 26; y: 30; width: 500; height: 500; radius: 250; color: wallpaper.theme.shadow; opacity: 0.4 }
                    Rectangle { x: -28; y: -16; width: 512; height: 512; radius: 256; color: wallpaper.theme.main; opacity: 0.55 }
                    Moon {
                        id: disc
                        width: 500; height: 500
                        phase: Hud.moonFraction(wallpaper.nowDate)
                        lit: wallpaper.theme.p.moon
                        dark: wallpaper.theme.p.moonDark
                    }
                    Canvas {
                        id: seas
                        width: 500; height: 500
                        opacity: 0.8
                        property string key: wallpaper.theme.periodKey
                        property real phase: disc.phase
                        onKeyChanged: requestPaint()
                        onPhaseChanged: requestPaint()
                        onPaint: {
                            const g = getContext("2d"), p = wallpaper.theme.p, r = 250;
                            g.reset();
                            g.translate(r, r);
                            // Seas and halftone belong to the lit part only.
                            const side = disc.phase < 0.5 ? 1 : -1;
                            g.scale(side, 1);
                            disc.litPath(g, r - 1);
                            g.clip();
                            g.scale(side, 1);
                            const blot = (x, y, w, h, a, c) => {
                                g.save();
                                g.translate(x, y);
                                g.rotate(a);
                                g.scale(w, h);
                                g.fillStyle = c;
                                g.beginPath();
                                g.arc(0, 0, 1, 0, 2 * Math.PI);
                                g.fill();
                                g.restore();
                            };
                            // Flat seas roughly where the real ones are (Imbrium, Serenitatis, Tranquillitatis, ...).
                            const sea = Qt.tint(p.moon, Qt.alpha(p.deep, 0.22));
                            [[-88, -92, 88, 70, .3], [-140, 10, 62, 96, .15], [22, -78, 50, 44, 0], [78, -22, 62, 48, .5], [112, 34, 34, 44, .3], [-70, 92, 60, 40, -.2], [150, -74, 24, 32, .1]]
                                .forEach(q => blot(q[0], q[1], q[2], q[3], q[4], sea));
                            g.fillStyle = p.moonDark;
                            for (let i = 0; i < 26; i++) {
                                for (let j = 0; j < 26; j++) {
                                    const x = -r + i * 20 + (j % 2) * 10, y = -r + j * 20, k = (x * 0.75 + y) / r;
                                    if (k > 0.35) {
                                        g.beginPath();
                                        g.arc(x, y, Math.min(9, (k - 0.35) * 9), 0, 2 * Math.PI);
                                        g.fill();
                                    }
                                }
                            }
                        }
                    }
                    Rectangle { x: -16; y: -16; width: 532; height: 532; radius: 266; color: "transparent"; border.width: 2; border.color: "#70ffffff" }
                }

                // Shards drift upwards with the water.
                Item {
                    id: shards
                    property real t: 0
                    width: parent.width
                    height: parent.height
                    Repeater {
                        model: 9
                        Slab {
                            required property int index
                            readonly property real u: (shards.t * 0.05 + index * 0.37) % 1
                            readonly property real s: 20 + index % 3 * 14
                            x: 700 + index * 140 + Math.sin(shards.t + index) * 20
                            y: 1080 - u * 1000
                            width: s; height: s * 0.9; slant: s * 0.35
                            rotation: shards.t * 34 + index * 57
                            color: index % 3 ? wallpaper.theme.hi : wallpaper.theme.pink
                            opacity: index % 3 ? 0.5 : 0.7
                        }
                    }
                }

                // The day, too big for its plane, on three stacked planes.
                Item {
                    width: 620
                    height: 1080
                    Slab { x: -300; width: 890; height: 1080; slant: 285; color: wallpaper.theme.shadow; opacity: 0.4 }
                    Item {
                        width: 545
                        height: 1080
                        Slab { id: page; x: -300; width: 838; height: 1080; slant: 285; color: "#f7fbff" }
                        // Clipped by the slanted plane: the clip leans with the page, its content leans back.
                        Item {
                            x: -15
                            width: 553
                            height: 1080
                            clip: true
                            transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -285 / 1080, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
                            Item {
                                x: 15
                                transform: Matrix4x4 { matrix: Qt.matrix4x4(1, 285 / 1080, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
                                Stamp {
                                    theme: wallpaper.theme
                                    x: -8; y: 24
                                    size: 560
                                    spacing: -0.04
                                    rotation: -6
                                    text: "" + wallpaper.nowDate.getDate()
                                    color: "#04070f"
                                }
                                Stamp {
                                    theme: wallpaper.theme
                                    x: 20; y: 606
                                    size: 170
                                    spacing: -0.02
                                    rotation: -6
                                    text: wallpaper.theme.dayName(wallpaper.nowDate).toUpperCase()
                                    color: "#b9c3d6"
                                }
                            }
                        }
                    }
                    // On top, so it also covers the edge where the number is cut.
                    Slab { x: 252; width: 306; height: 1080; slant: 285; color: wallpaper.theme.red }
                }
            }
        }
        }
    }
}
