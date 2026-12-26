.pragma library
// What the lock screen shows and when it asks PAM. Pure: no clock, no QML objects.

/** The title screen's picture: the classroom window by day (06:00 to 16:59), the moon otherwise. */
function scene(date) {
    const h = date.getHours();
    return h >= 6 && h < 17 ? "day" : "night";
}

/** The title with its prompt; nothing typed. */
function start() {
    return { phase: "title", text: "", message: "", error: false };
}

/** The state after `event`. While PAM checks, only its answer counts: no second attempt, no letters carried over. */
function step(state, event) {
    if (state.phase === "checking") {
        if (event.type === "ok")
            return start();
        if (event.type === "fail")
            return { phase: "entry", text: "", message: event.pam || "Wrong password. Try again.", error: true };
        return state;
    }
    switch (event.type) {
    case "text":
        if (event.text === state.text)
            return state;
        return { phase: "entry", text: event.text, message: "", error: false };
    case "open":
        return state.phase === "title" ? { phase: "entry", text: "", message: "", error: false } : state;
    case "submit":
        if (state.phase === "title")
            return { phase: "entry", text: "", message: "", error: false };
        if (state.text === "")
            return { phase: "entry", text: "", message: "Enter your password.", error: true };
        return { phase: "checking", text: "", message: "Checking…", error: false };
    case "escape":
    case "idle":
        return start();
    }
    return state;
}
