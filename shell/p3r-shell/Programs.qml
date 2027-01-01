import QtQuick
import Quickshell
import "Hud.js" as Hud

// What to call the program of a window. The bar and the Space screen say the same name.
QtObject {
    function nameOf(win) {
        // The menu entries are read in the background; asking for their number names the floors anew when they are there.
        const entry = win && win.app_id && DesktopEntries.applications.values.length > 0 ? DesktopEntries.heuristicLookup(win.app_id) : null;
        return Hud.programName(win, entry ? entry.name : "");
    }
}
