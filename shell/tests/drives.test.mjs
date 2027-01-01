// Run: node --test shell/tests/
import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const D = load("Drives.js"), plain = v => JSON.parse(JSON.stringify(v));
const stick = { ACTION: "add", DEVPATH: "/devices/pci0000:00/usb2/2-1/block/sdd/sdd1", DEVNAME: "/dev/sdd1", ID_FS_USAGE: "filesystem", ID_FS_LABEL_ENC: "HOLIDAY\\x20PICS", ID_FS_UUID: "AAAA-1111", ID_BUS: "usb" };
const FSTAB = "# /mnt/x\nUUID=1E63713303DB0394 /mnt/Baracuda ntfs-3g defaults 0 0\n";
const block = o => ["UDEV  [12.3] " + o.ACTION, ...Object.entries(o).map(([k, v]) => k + "=" + v)].join("\n");
const feed = (blocks, fstab = FSTAB) => [].concat(blocks).map(b => D.read(b, fstab)).filter(n => n).map(plain);

test("a stick that is plugged in has a name, and is gone when it is pulled out", () => {
  assert.deepEqual(feed(["monitor will print the received events for:", block(stick), block({ ...stick, ACTION: "remove" })]),
    [{ here: true, dev: "/dev/sdd1", name: "HOLIDAY PICS" }, { here: false, dev: "/dev/sdd1", name: "HOLIDAY PICS" }]);
  assert.equal(feed(block({ ...stick, ID_FS_LABEL_ENC: "", ID_MODEL: "Ultra_Fit" }))[0].name, "Ultra Fit");
  assert.equal(feed(block({ ...stick, ID_FS_LABEL_ENC: "" }))[0].name, "USB drive");
});

test("what the system mounts itself, inner disks and drives without files are no news", () => {
  // A disk in a dock says "ata"; it is told apart by where it hangs, and the owner's own stands in fstab.
  assert.equal(feed(block({ ...stick, ID_BUS: "ata" })).length, 1);
  assert.equal(feed(block({ ...stick, ID_BUS: "ata", ID_FS_UUID: "1E63713303DB0394" })).length, 0);
  assert.equal(feed(block({ ...stick, DEVPATH: "/devices/pci0000:00/ata1/block/sda/sda1" })).length, 0);
  assert.equal(feed(block({ ...stick, ID_FS_USAGE: "" })).length, 0);
  assert.equal(feed(block({ ...stick, UDISKS_IGNORE: "1" })).length, 0);
  assert.equal(feed(block({ ...stick, ACTION: "change" })).length, 0);
  assert.equal(feed(block({ ...stick, DEVPATH: "/devices/pci0000:00/mmc0/mmcblk0/mmcblk0p1", DEVNAME: "/dev/mmcblk0p1" })).length, 1);
});
