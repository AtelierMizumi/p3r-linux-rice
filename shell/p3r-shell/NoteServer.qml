import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Notifications
import "Notes.js" as Notes

// The session's notification server. Text is plain and pictures are local; history lives in memory only.
Item {
    id: notes

    property bool quietByHand: false
    property bool darkHourNow: false
    readonly property bool quiet: quietByHand || darkHourNow
    property bool logOpen: false
    property int fresh: 0 // how many of the newest were unread when the log was opened
    property int beat: 140

    property var state: Notes.empty()
    readonly property var current: state.current
    readonly property int unread: state.unread
    readonly property var log: state.log
    property var live: ({})

    signal chimed()

    function apply(next) {
        const before = state.current ? state.current.id : -1;
        state = next;
        if (state.current && state.current.id !== before)
            chimed();
    }

    function fold() {
        apply(Notes.fold(state));
    }

    function toggleLog() {
        if (!logOpen)
            fresh = state.unread;
        logOpen = !logOpen;
        if (logOpen)
            apply(Notes.read(state));
    }

    // Messages of the shell itself have ids below zero; one of a kind stands for all of it.
    property var own: ({})
    readonly property var kinds: ["Network", "Battery"] // a drive is a kind of its own, by device
    function idOf(kind) {
        if (kinds.indexOf(kind) === -1)
            kinds.push(kind);
        return -1 - kinds.indexOf(kind);
    }
    function tell(app, title, body, act, urgent, kind) {
        const id = idOf(kind || app);
        own[id] = act;
        apply(Notes.accept(Notes.remove(state, id), { id: id, app: app, title: title, body: body, icon: "", photo: false, urgent: !!urgent, time: new Date() }, quiet || logOpen));
    }

    /// Runs the message's own default action (opens the chat, the file ...) and closes it.
    function choose(id) {
        const n = live[id];
        const act = n ? n.actions.find(a => a.identifier === "default") : null;
        if (act)
            act.invoke();
        else if (own[id])
            own[id]();
        close(id);
        logOpen = logOpen && !act && log.length > 0;
    }

    function close(id) {
        const n = live[id];
        if (n)
            n.dismiss();
        gone(id);
    }

    function closeAll() {
        for (const n of log.slice())
            close(n.id);
        logOpen = false;
    }

    function gone(id) {
        delete live[id];
        delete own[id];
        apply(Notes.remove(state, id));
    }

    function take(n) {
        apply(Notes.accept(state, {
            id: n.id,
            app: Notes.plain(n.appName) || "Notification",
            title: Notes.plain(n.summary),
            body: Notes.plain(n.body),
            icon: Notes.localPicture(n.image) || Quickshell.iconPath(n.appIcon || n.desktopEntry || "", true),
            photo: Notes.isPhoto(n.image),
            urgent: n.urgency === NotificationUrgency.Critical,
            time: new Date()
        }, quiet || logOpen));
    }

    NotificationServer {
        keepOnReload: false
        actionsSupported: true
        bodySupported: true
        bodyMarkupSupported: false
        bodyHyperlinksSupported: false
        bodyImagesSupported: false
        imageSupported: true
        persistenceSupported: true
        onNotification: n => {
            const id = n.id;
            n.tracked = true;
            notes.live[id] = n;
            n.closed.connect(() => {
                if (notes.live[id] === n)
                    notes.gone(id);
            });
            // A sender may replace its message: the object stays, its words change one by one, so they are read once
            // all of them have arrived.
            let due = false;
            const changed = () => {
                if (due)
                    return;
                due = true;
                Qt.callLater(() => {
                    due = false;
                    if (notes.live[id] === n)
                        notes.take(n);
                });
            };
            for (const signal of [n.summaryChanged, n.bodyChanged, n.urgencyChanged, n.imageChanged, n.appIconChanged])
                signal.connect(changed);
            notes.take(n);
            // What fell off the end of the log is closed for its sender too.
            for (const key in notes.live)
                if (!notes.state.log.some(x => String(x.id) === key))
                    notes.live[key].dismiss();
        }
    }
}
