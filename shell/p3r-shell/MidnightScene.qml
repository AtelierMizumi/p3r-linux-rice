import QtQuick
import QtQuick3D
import QtQuick3D.Helpers
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "Midnight.js" as Midnight

// The game's clocks at midnight, over every screen. A program of its own, started by Midnight.qml and gone when it ends.
// P3R_MIDNIGHT_FLIP is the moment of the flip in epoch milliseconds, P3R_MIDNIGHT_DIR holds what build-midnight.py made.
ShellRoot {
    id: root

    readonly property string dir: Quickshell.env("P3R_MIDNIGHT_DIR") || ""
    readonly property real flip: Number(Quickshell.env("P3R_MIDNIGHT_FLIP")) || 0
    property real t: 0
    property var meta: null
    property var positions: []
    property var bones: []
    property var indexes: []
    property var poses: null

    FileView { id: metaFile; path: root.dir + "/clock.json"; blockLoading: true }
    FileView { id: binFile; path: root.dir + "/clock.bin"; blockLoading: true }

    Component.onCompleted: {
        Quickshell.watchFiles = false;
        try {
            const m = JSON.parse(metaFile.text()), raw = binFile.data();
            const n = m.vertices, rows = m.frames[0] + m.frames[1];
            const at = [0, n * 12, n * 20, n * 20 + m.indices * 4];
            if (raw.byteLength !== at[3] + rows * m.joints * 48)
                throw new Error("clock.bin does not fit clock.json");
            const p = new Float32Array(raw, at[0], n * 3), b = new Float32Array(raw, at[1], n * 2);
            const pos = new Array(n), bone = new Array(n);
            for (let i = 0; i < n; i++) {
                pos[i] = Qt.vector3d(p[3 * i], p[3 * i + 1], p[3 * i + 2]);
                bone[i] = Qt.vector2d(b[2 * i], b[2 * i + 1]);
            }
            root.positions = pos;
            root.bones = bone;
            root.indexes = Array.from(new Uint32Array(raw, at[2], m.indices));
            root.poses = raw.slice(at[3]);
            root.meta = m;
        } catch (e) {
            console.error("midnight: " + e);
            Qt.exit(1);
        }
        const left = root.flip - Date.now();
        console.info("midnight: ready " + Math.round(left) + " ms before the flip");
        if (left < Midnight.LEAD * 1000 - 500 || left > 60000)
            Qt.exit(2); // too late to begin, or a wrong moment
    }

    // The wall clock drives the scene, so the digits turn on time even if pictures are dropped.
    FrameAnimation {
        running: true
        onTriggered: {
            root.t = (Date.now() - root.flip) / 1000 + Midnight.LEAD;
            if (root.t > Midnight.END)
                Qt.quit();
        }
    }

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: win
            required property var modelData
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "p3r-midnight"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"

            ShaderEffect {
                anchors.fill: parent
                property real cover: Midnight.cover(root.t)
                property real bend: Midnight.bend(root.t - Midnight.REVEAL)
                property real aspect: width / Math.max(1, height)
                property point rings: { const r = Midnight.rings(root.t - Midnight.REVEAL); return Qt.point(r[0], r[1]); }
                property point centre: Qt.point(Midnight.CENTRE_X, Midnight.CENTRE_Y)
                fragmentShader: Qt.resolvedUrl("shaders/veil.frag.qsb")
            }

            View3D {
                anchors.fill: parent
                visible: root.meta !== null && root.t >= Midnight.CLOCKS_FROM - 1
                environment: SceneEnvironment {
                    backgroundMode: SceneEnvironment.Transparent
                    tonemapMode: SceneEnvironment.TonemapModeNone
                    antialiasingMode: SceneEnvironment.MSAA
                    antialiasingQuality: SceneEnvironment.High
                }
                // Lens from the game's scene capture; place fitted to a still of the footage.
                camera: PerspectiveCamera {
                    position: Qt.vector3d(0.107, 0.169, 3.007)
                    fieldOfViewOrientation: PerspectiveCamera.Horizontal
                    fieldOfView: 65.4
                    clipNear: 0.02
                    clipFar: 60
                }
                Model {
                    // Before the first grey there is nothing to see: the whole clock is black, not absent.
                    visible: root.t >= Midnight.CLOCKS_FROM
                    geometry: ProceduralMesh {
                        positions: root.positions
                        uv0s: root.bones
                        indexes: root.indexes
                    }
                    materials: CustomMaterial {
                        shadingMode: CustomMaterial.Unshaded
                        cullMode: Material.NoCulling
                        vertexShader: "shaders/clock.vert"
                        fragmentShader: "shaders/clock.frag"
                        property real frame: root.meta ? Midnight.frameAt(root.t, root.meta.frames) : 0
                        property int lastFrame: root.meta ? root.meta.frames[0] + root.meta.frames[1] - 1 : 0
                        property real light: Midnight.clockLight(root.t)
                        property real green: Midnight.green(root.t)
                        property TextureInput poses: TextureInput {
                            texture: Texture {
                                minFilter: Texture.Nearest
                                magFilter: Texture.Nearest
                                mipFilter: Texture.None
                                textureData: ProceduralTextureData {
                                    format: TextureData.RGBA32F
                                    width: root.meta ? root.meta.joints * 3 : 1
                                    height: root.meta ? root.meta.frames[0] + root.meta.frames[1] : 1
                                    textureData: root.poses ? root.poses : new ArrayBuffer(16)
                                }
                            }
                        }
                    }
                }
            }

            // Any click is "not now".
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: Qt.quit()
            }
        }
    }
}
