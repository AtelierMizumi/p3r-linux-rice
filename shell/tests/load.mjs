// Loads a QML `.pragma library` JavaScript file and returns its functions.
import { readFileSync } from "node:fs";
import vm from "node:vm";
export function load(name) {
  const src = readFileSync(new URL(`../p3r-shell/${name}`, import.meta.url), "utf8").replace(/^\s*\.pragma library/m, "");
  const ctx = vm.createContext({ Date, Math });
  vm.runInContext(src, ctx);
  return ctx;
}
