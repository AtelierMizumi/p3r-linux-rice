.pragma library
// Whether an unlock plays the day change. Pure: the caller reads and writes the mark, the date last shown.

/** The local day of `date`, as the mark stores it: YYYY-MM-DD. */
function key(date) {
    const two = n => String(n).padStart(2, "0");
    return date.getFullYear() + "-" + two(date.getMonth() + 1) + "-" + two(date.getDate());
}

/**
 * `play`: show the scene now. `mark`: store today as shown.
 * A day skipped over work is marked too, so the scene never surprises later. The Dark Hour still belongs to the night:
 * nothing is marked and the morning's unlock shows the new day.
 */
function decide(s) {
    const today = key(s.now);
    const shown = s.shown.trim();
    const visible = s.workspaces.filter(w => w.is_active).map(w => w.id);
    if (shown === today || s.darkHour || visible.length === 0)
        return { play: false, mark: false };
    // Without a readable mark, or with one from the future, there is no day to change from. Such dates sort as text.
    const earlier = /^\d{4}-\d{2}-\d{2}$/.test(shown) && shown < today;
    const busy = s.windows.some(w => visible.includes(w.workspace_id));
    return { play: earlier && !busy, mark: true };
}
