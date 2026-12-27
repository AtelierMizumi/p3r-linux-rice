.pragma library
// Which notification is spoken, waits, or is only counted. Pure; tested by shell/tests/notes.test.mjs.
// State: { current, queue, log, unread }; every function returns a new state.

const QUEUE_MAX = 3; // more than this is a flood: the oldest waiting ones are only counted
const URGENT_MAX = 10;
const LOG_MAX = 60;

function empty() {
    return { current: null, queue: [], log: [], unread: 0 };
}

/** Text only: tags removed, the five basic entities decoded, one line. */
function plain(text) {
    return String(text === undefined || text === null ? "" : text)
        .replace(/<br\s*\/?>/gi, " ")
        .replace(/<\/?[a-z][^<>]*>/gi, "")
        .replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, "\"").replace(/&(apos|#39);/g, "'")
        .replace(/&amp;/g, "&")
        .replace(/\s+/g, " ")
        .trim();
}

function put(list, note) {
    return list.map(n => n.id === note.id ? note : n);
}

/** Shortens a list to max, giving up ordinary messages before urgent ones, oldest first. */
function trim(list, max, newestFirst, keep) {
    while (list.length > max) {
        const order = list.map((_, i) => newestFirst ? list.length - 1 - i : i);
        const free = order.filter(i => !keep || list[i].id !== keep.id);
        const at = free.find(i => !list[i].urgent);
        list.splice(at === undefined ? free[0] : at, 1);
    }
    return list;
}

/** Puts a message in line to be spoken: urgent ones before the others. */
function speak(s, note) {
    if (!s.current) {
        s.current = note;
        return s;
    }
    if (note.urgent) {
        const at = s.queue.findIndex(n => !n.urgent);
        s.queue.splice(at === -1 ? s.queue.length : at, 0, note);
    } else {
        s.queue.push(note);
    }
    // Ordinary ones wait three at most; urgent ones all wait their turn, up to a limit no honest sender reaches.
    const urgent = s.queue.filter(n => n.urgent).length;
    trim(s.queue, Math.max(QUEUE_MAX, Math.min(urgent, URGENT_MAX)), false, null);
    return s;
}

/** The sender replaced a message it had sent. */
function update(state, note) {
    const at = state.log.findIndex(n => n.id === note.id);
    const old = state.log[at];
    const s = {
        current: state.current && state.current.id === note.id ? note : state.current,
        queue: put(state.queue, note),
        log: put(state.log, note),
        unread: state.unread
    };
    const waits = s.current === note || s.queue.indexOf(note) !== -1;
    if (note.urgent && !old.urgent && !waits)
        return speak(s, note);
    // New words in something already read are news again: counted, not spoken, so a progress bar cannot nag.
    if (!waits && at >= s.unread && (old.title !== note.title || old.body !== note.body)) {
        s.log = [note].concat(s.log.filter(n => n.id !== note.id));
        s.unread++;
    }
    return s;
}

function accept(state, note, quiet) {
    if (state.log.some(n => n.id === note.id))
        return update(state, note);
    const s = {
        current: state.current,
        queue: state.queue.slice(),
        log: [note].concat(state.log),
        unread: state.unread + 1
    };
    if (!quiet || note.urgent)
        speak(s, note);
    trim(s.log, LOG_MAX, true, s.current);
    return s;
}

/** The call-out was shown long enough: it folds into the count and the next one speaks. */
function fold(state) {
    return { current: state.queue[0] || null, queue: state.queue.slice(1), log: state.log, unread: state.unread };
}

/** The sender or the owner closed it. */
function remove(state, id) {
    const at = state.log.findIndex(n => n.id === id);
    const s = {
        current: state.current,
        queue: state.queue.filter(n => n.id !== id),
        log: state.log.filter(n => n.id !== id),
        unread: at !== -1 && at < state.unread ? state.unread - 1 : state.unread
    };
    return s.current && s.current.id === id ? fold(s) : s;
}

/** The log was opened: nothing is unread, nothing needs to speak any more. */
function read(state) {
    return { current: null, queue: [], log: state.log, unread: 0 };
}

function countLabel(n) {
    return n > 99 ? "99+" : String(n);
}

/** A picture the sender named, as a URL that cannot reach the network; "" when it is anything else. */
function localPicture(source) {
    const s = String(source || "");
    if (/^image:\/\//.test(s) || /^file:\/\/\/(?!\/)/.test(s))
        return s;
    if (/^\/(?!\/)/.test(s))
        return "file://" + s.split("/").map(encodeURIComponent).join("/");
    return "";
}

/** Whether the picture that came with a message shows a person or a thing, and not the sign of the program that sent it. */
function isPhoto(image) {
    const at = localPicture(image);
    return at !== "" && !/\/(icons|pixmaps)\/|\.svgz?$/i.test(at) && !/^image:\/\/icon\//.test(at);
}
