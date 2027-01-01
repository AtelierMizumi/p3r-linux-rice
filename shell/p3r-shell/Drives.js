.pragma library
// Reads `udevadm monitor --udev --property`: a block of KEY=value lines and an empty line for each change.
// Pure; tested by shell/tests/drives.test.mjs.

/** udev writes a space as \x20 and a letter with an accent as its bytes. */
function plain(text) {
    try {
        return decodeURIComponent((text || "").replace(/%/g, "%25").replace(/\\x([0-9a-f]{2})/gi, "%$1"));
    } catch (e) {
        return text;
    }
}

function news(d, fstab) {
    const outside = /\/usb\d/.test(d.DEVPATH || "") || /^\/dev\/mmcblk/.test(d.DEVNAME || "");
    if (!outside || d.ID_FS_USAGE !== "filesystem" || d.UDISKS_IGNORE === "1" || d.ACTION !== "add" && d.ACTION !== "remove")
        return null;
    // What stands in fstab is mounted by the system.
    if (d.ID_FS_UUID && fstab.split("\n").some(l => !/^\s*#/.test(l) && l.indexOf(d.ID_FS_UUID) !== -1))
        return null;
    return { here: d.ACTION === "add", dev: d.DEVNAME, name: plain(d.ID_FS_LABEL_ENC).trim() || (d.ID_MODEL || "").replace(/_/g, " ").trim() || "USB drive" };
}

/** What one block says, or null. */
function read(block, fstab) {
    const d = {};
    for (const line of block.split("\n")) {
        const at = line.indexOf("=");
        if (at > 0)
            d[line.slice(0, at)] = line.slice(at + 1);
    }
    return news(d, fstab);
}
