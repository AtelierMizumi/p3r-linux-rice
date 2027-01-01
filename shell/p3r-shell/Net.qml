import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Networking
import "Net.js" as Net

// The network as it is this moment, told by NetworkManager and by WARP themselves; nothing here asks again and again.
Item {
    id: net

    // Pictures and tests show a made-up network, so the owner's is on none of them:
    // P3R_FAKE_NET names a file, read again when it changes, with
    // {"radio":true,"name":"Dorm","strength":0.8,"wired":false,"internet":"full","warp":{"state":"on","healthy":true}}
    readonly property string fake: Quickshell.env("P3R_FAKE_NET") || ""
    property var made: ({ radio: true, name: "", strength: 0, wired: true, internet: "full", warp: null })
    FileView {
        path: net.fake
        watchChanges: true
        printErrors: net.fake !== ""
        onFileChanged: reload()
        onLoaded: net.made = JSON.parse(text())
    }
    property var warp: null
    // Read from the start: the module begins to look only when it is first asked.
    readonly property var devices: fake !== "" ? [] : Networking.devices.values
    readonly property var wifi: {
        for (const d of devices) {
            const used = d.type === DeviceType.Wifi ? d.networks.values.find(n => n.connected) : undefined;
            if (used)
                return used;
        }
        return null;
    }
    readonly property var now: Net.describe(fake !== "" ? made : {
        radio: Networking.wifiEnabled,
        name: wifi ? wifi.name : "",
        strength: wifi ? wifi.signalStrength : 0,
        wired: devices.some(d => d.type === DeviceType.Wired && d.connected),
        internet: ({ [NetworkConnectivity.Full]: "full", [NetworkConnectivity.Limited]: "limited", [NetworkConnectivity.Portal]: "portal", [NetworkConnectivity.None]: "none" })[Networking.connectivity] || "unknown",
        warp: warp
    })
    // What the owner has been told last. A tunnel that breaks and is back in two seconds is worth no word.
    property bool told: false
    property bool everWell: false
    signal news(string title, string body)

    onNowChanged: if (!now.trouble) everWell = true
    Timer {
        // After a login the Wi-Fi needs a moment to come up.
        interval: net.everWell ? 5000 : 20000
        running: net.now.trouble !== net.told
        onTriggered: {
            net.told = net.now.trouble;
            const n = Net.news(net.now);
            net.news(n.title, n.body);
        }
    }

    // NetworkManager looks for the internet only every few minutes; a change of the net or of WARP makes its answer old.
    readonly property string basis: (wifi ? wifi.name : "") + "|" + (warp ? warp.state : "")
    onBasisChanged: if (fake === "" && Networking.canCheckConnectivity) recheck.restart()
    Timer { id: recheck; interval: 1500; onTriggered: Networking.checkConnectivity() }

    Process {
        id: listen
        // One line for each change. Without the program or its service it ends at once and is tried again seldom.
        command: ["warp-cli", "-j", "-l", "status"]
        running: net.fake === ""
        stdout: SplitParser {
            onRead: line => {
                const w = Net.warpState(line);
                if (w)
                    net.warp = w;
            }
        }
        onExited: {
            net.warp = null;
            again.start();
        }
    }
    Timer { id: again; interval: 30000; onTriggered: listen.running = true }
}
