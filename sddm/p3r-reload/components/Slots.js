.pragma library
// Which sessions the Load screen shows. Pure: LoadScreen.qml keeps the selection and the top row.

var VISIBLE = 5; // whole slots; a sixth is cut off at the lower edge

/** The top row that keeps `selected` in view, as close to the present `top` as possible. */
function first(selected, top, count) {
    const near = Math.min(Math.max(top, selected - VISIBLE + 1), selected);
    return Math.max(0, Math.min(near, count - VISIBLE));
}

/** The selection after `by` steps; it stops at the ends. */
function move(selected, by, count) {
    return Math.max(0, Math.min(selected + by, count - 1));
}

/** The session chosen at the start: the last one used, or the first if that one is no longer installed. */
function initial(last, count) {
    return last >= 0 && last < count ? last : 0;
}

/** The scroll bar's thumb, as fractions of the bar. */
function thumb(top, count) {
    return count <= VISIBLE ? { y: 0, h: 1 } : { y: top / count, h: VISIBLE / count };
}
