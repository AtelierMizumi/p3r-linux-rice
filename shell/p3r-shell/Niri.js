.pragma library
// Windows and workspaces, kept up to date from niri's event stream alone. Pure; tested by shell/tests/niri.test.mjs.
// A step that changes nothing returns the very same state, and a list that did not change stays the same list.

function empty() {
    return { workspaces: [], windows: [] };
}

/** `list` with `change(x)` laid over each entry; the same list when no entry changes. */
function laid(list, change) {
    let any = false;
    const out = list.map(x => {
        const c = change(x);
        if (!c || Object.keys(c).every(k => x[k] === c[k]))
            return x;
        any = true;
        return Object.assign({}, x, c);
    });
    return any ? out : list;
}

function step(state, ev) {
    let ws = state.workspaces, win = state.windows, e;
    if ((e = ev.WorkspacesChanged)) {
        ws = e.workspaces;
    } else if ((e = ev.WindowsChanged)) {
        win = e.windows;
    } else if ((e = ev.WorkspaceActivated)) {
        const it = ws.find(w => w.id === e.id);
        ws = laid(ws, w => Object.assign(it && w.output === it.output ? { is_active: w.id === e.id } : {}, e.focused ? { is_focused: w.id === e.id } : {}));
    } else if ((e = ev.WorkspaceActiveWindowChanged)) {
        ws = laid(ws, w => w.id === e.workspace_id ? { active_window_id: e.active_window_id } : null);
    } else if ((e = ev.WorkspaceUrgencyChanged)) {
        ws = laid(ws, w => w.id === e.id ? { is_urgent: e.urgent } : null);
    } else if ((e = ev.WindowOpenedOrChanged)) {
        const now = e.window;
        if (now.is_focused)
            win = laid(win, w => ({ is_focused: w.id === now.id }));
        win = win.some(w => w.id === now.id) ? win.map(w => w.id === now.id ? now : w) : win.concat([now]);
    } else if ((e = ev.WindowClosed)) {
        win = win.some(w => w.id === e.id) ? win.filter(w => w.id !== e.id) : win;
    } else if ((e = ev.WindowFocusChanged)) {
        win = laid(win, w => ({ is_focused: w.id === e.id }));
    } else if ((e = ev.WindowUrgencyChanged)) {
        win = laid(win, w => w.id === e.id ? { is_urgent: e.urgent } : null);
    } else if ((e = ev.WindowLayoutsChanged)) {
        // While a window is being resized this comes with every frame; only its place in the row matters here.
        const place = l => l && l.pos_in_scrolling_layout ? l.pos_in_scrolling_layout.join() : "";
        win = laid(win, w => {
            const c = e.changes.find(c => c[0] === w.id);
            return c && place(c[1]) !== place(w.layout) ? { layout: c[1] } : null;
        });
    }
    return ws === state.workspaces && win === state.windows ? state : { workspaces: ws, windows: win };
}
