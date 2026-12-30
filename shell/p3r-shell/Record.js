.pragma library
// What `p3r-niri-session --record` tells about the recording of the screen. Pure; tested by shell/tests/record.test.mjs.

function length(seconds) {
    const s = Math.max(0, Math.floor(seconds)), two = n => (n < 10 ? "0" : "") + n;
    return s >= 3600 ? Math.floor(s / 3600) + ":" + two(Math.floor(s / 60) % 60) + ":" + two(s % 60) : Math.floor(s / 60) + ":" + two(s % 60);
}

const WHY = {
    missing: "Install the package wf-recorder first.",
    full: "There is less than 1 GB of room left for it.",
    start: "wf-recorder could not record this screen."
};

/** `since` and `stopping` are for the plate in the bar; a title makes it a message, a file can be opened from it. */
function read(line) {
    let m = /^record on (\d+)$/.exec(line);
    if (m)
        return { since: parseInt(m[1], 10), stopping: false };
    if (line === "record stopping")
        return { stopping: true };
    m = /^record failed (\w+)$/.exec(line);
    if (m)
        return { since: 0, stopping: false, title: "The recording did not start", body: WHY[m[1]] || WHY.start, file: "" };
    m = /^record (saved|cut) (\d+) (sound|silent) (\/.+)$/.exec(line);
    if (!m)
        return null;
    return {
        since: 0,
        stopping: false,
        title: m[1] === "saved" ? "The recording is saved" : "The recording ended by itself",
        body: length(parseInt(m[2], 10)) + (m[3] === "silent" ? ", no sound" : "") + ". Click to watch it.",
        file: m[4]
    };
}
