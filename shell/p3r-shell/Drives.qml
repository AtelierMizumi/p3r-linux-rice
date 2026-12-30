import QtQuick
import Quickshell
import Quickshell.Io
import "Drives.js" as Drives

// Says when a USB drive or a memory card is plugged in. A click on the message opens it, a click on the next one lets it
// be pulled out safely.
Scope {
    id: drives

    required property string sessionBin
    signal tell(string dev, string title, string body, var act)
    signal gone(string dev)

    FileView { id: fstab; path: "/etc/fstab"; blockLoading: true; printErrors: false }

    Process {
        id: listen
        command: ["udevadm", "monitor", "--udev", "--subsystem-match=block", "--property"]
        running: true
        stdout: SplitParser {
            splitMarker: "\n\n" // one block for each change; empty lines are not handed on
            onRead: block => {
                const n = Drives.read(block, fstab.text());
                if (n && n.here)
                    drives.offer(n.dev, n.name);
                else if (n && drives.letGo !== n.dev)
                    drives.gone(n.dev);
            }
        }
        onExited: again.start()
    }
    Timer { id: again; interval: 30000; onTriggered: listen.running = true }

    // Switching a drive off takes it away as pulling it out does; the word that it is safe has to stay.
    property string letGo: ""
    function offer(dev, name) {
        letGo = "";
        tell(dev, name + " is plugged in", "Click to open it.", () => run("open", dev, name));
    }
    function holding(dev, name) {
        tell(dev, name + " is open", "Click here before you pull it out.", () => run("eject", dev, name));
    }
    function run(what, dev, name) {
        letGo = what === "eject" ? dev : "";
        job.createObject(drives, { what: what, dev: dev, name: name });
    }

    Component {
        id: job
        Process {
            id: j
            property string what
            property string dev
            property string name
            command: [drives.sessionBin, "--drive", what, dev]
            running: true
            onExited: code => {
                if (what === "open" && code === 0)
                    drives.holding(dev, name);
                else if (what === "open")
                    drives.tell(dev, name + " did not open", "Click to try again.", () => drives.run("open", dev, name));
                else if (code === 0)
                    drives.tell(dev, name + " is safe to pull out", "Everything is written.", () => {});
                else if (code === 3)
                    drives.tell(dev, name + ": one part is still open", "Another part of the same drive is in use. Do not pull it out yet.", () => {});
                else
                    drives.tell(dev, name + " is still in use", "Close what uses it, then click here again.", () => drives.run("eject", dev, name));
                j.destroy();
            }
        }
    }
}
