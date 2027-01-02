const calm = matchMedia("(prefers-reduced-motion: reduce)"), root = document.documentElement;
const two = n => String(n).padStart(2, "0"), find = s => document.querySelector(s);

// The clock
const hour = document.getElementById("hour"), told = document.getElementById("told");
function show() {
  const d = Hours.now();
  told.textContent = `${two(d.getHours())}:${two(d.getMinutes())} ${Hours.label(d)}`;
  hour.setAttribute("aria-valuetext", told.textContent);
  // At midnight the clocks strike first and the colours follow them.
  if (!Stage.hour(d)) root.dataset.part = Hours.part(d.getHours());
  find(".title .day").textContent = new Intl.DateTimeFormat("en-GB", { weekday: "long", day: "numeric", month: "long" }).format(d).replace(",", "");
  find(".title .time").textContent = `${two(d.getHours())}:${two(d.getMinutes())}`;
  if (d.getHours() === 23 && d.getMinutes() === 59 && Stage.works) Stage.preload("midnight");
}
hour.value = Hours.now().getHours();
find(".hours").hidden = false;
hour.addEventListener("input", () => { Hours.asked = +hour.value; cancelTour(); show(); });
for (const sign of ["pointerenter", "pointerdown", "focus"]) hour.addEventListener(sign, () => {
  for (const p of ["day", "night", "dark"]) Stage.still(p).catch(() => {});
  if (Stage.works && !calm.matches) Stage.preload("midnight");
}, { once: true });
setInterval(() => { if (Hours.asked === null) hour.value = new Date().getHours(); show(); }, 30000);
show();

// Driving the desktop. Arrows belong to the page until the visitor has taken the menu, and go back with Esc.
const rows = find(".rows"), items = [...rows.children], keys = find(".keys"), does = find(".does"), lines = [...document.querySelectorAll(".all li")];
const CENTRE = [221, 282, 340, 408, 480, 538, 598, 662, 742].map((y, i) => [[990, 950, 950, 980, 960, 930, 985, 950, 955][i], y]);
let held = false, tour = 0;
const deep = () => Stage.drained > 0.5; // past the sea
const shownMenu = () => !deep() && (Stage.state === "menu" || Stage.state === "page" || Stage.flood > 0.6);
function cancelTour() { clearTimeout(tour); tour = -1; }
function hold(v) { held = v; Stage.hold(v); root.classList.toggle("held", v); }
const visit = (y, smooth = true) => scrollTo({ top: y, behavior: smooth && !calm.matches ? "smooth" : "auto" });
// The page goes on to the install card by itself only for a visitor who stayed.
let stood = -1;
function unlock() { stood = scrollY; Stage.unlock(); }
function act(what) {
  cancelTour();
  if (Stage.world === "lock" && what !== "close") { unlock(); return; } // any button
  if (Stage.world === "tower") {
    if (what === "menu") visit(innerHeight);
    else if (what === "enter") visit(find("#lock").offsetTop);
    else if (what === "close") hold(false);
    else { hold(true); Stage.climb(what === "up" ? 1 : -1); }
    return;
  }
  if (deep()) { if (what === "menu") visit(innerHeight); else hold(false); return; }
  const step = what === "up" ? -1 : 1;
  if (what === "menu") { hold(true); if (Stage.state === "page") Stage.shut(); else if (Stage.flood < 0.6) Stage.open(); }
  else if (what === "close") { if (Stage.state !== "page") hold(false); Stage.shut(); }
  else if (!shownMenu()) { hold(true); Stage.open(); }
  else if (what === "enter") { hold(true); Stage.enter(); }
  else { hold(true); Stage.choose(Stage.row + step, step); }
}
function press(what) {
  const b = keys.querySelector(`[data-do="${what}"]`);
  b.classList.add("down"); setTimeout(() => b.classList.remove("down"), 160);
  act(what);
}
root.classList.toggle("flat", !Stage.works);
if (Stage.works) {
  keys.hidden = rows.hidden = false;
  // A hand on the keys is the first sign that the rows will be wanted.
  for (const sign of ["pointerenter", "focusin"]) keys.addEventListener(sign, () => Stage.preload("rows"), { once: true });
  keys.addEventListener("click", e => { const b = e.target.closest("button"); if (b) act(b.dataset.do); });
  // A click moves the cursor there and opens the page, as in the game.
  let going = 0;
  items.forEach((b, i) => b.addEventListener("click", () => {
    cancelTour(); hold(true); clearTimeout(going);
    if (i === Stage.row) { Stage.enter(); return; }
    Stage.choose(i, 0); going = setTimeout(() => { if (Stage.row === i && Stage.state !== "page") Stage.enter(); }, 260);
  }));
  find(".any").hidden = false;
  find(".any").addEventListener("click", () => unlock());
  addEventListener("keydown", e => {
    if (e.ctrlKey || e.metaKey || e.altKey || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
    const own = e.target.closest("a, button"); // Enter and Space belong to what has the focus
    if (Stage.world === "lock" && !own && !e.repeat && (e.key === "Enter" || e.key.length === 1 && e.key !== " ")) { unlock(); return; }
    if (!e.repeat && e.key.toLowerCase() === "m") { press(Stage.state === "menu" && held && Stage.flood < 0.6 ? "close" : "menu"); return; }
    if (e.key === "Escape") { press("close"); return; }
    if (e.key === "Enter" && !e.repeat && !own && (shownMenu() || Stage.world === "tower")) { press("enter"); return; }
    if (!held || !(shownMenu() || Stage.world === "tower")) return;
    const what = { ArrowUp: "up", ArrowDown: "down", w: "up", s: "down" }[e.key] || Stage.card && { ArrowLeft: "up", ArrowRight: "down" }[e.key];
    if (what) { e.preventDefault(); press(what); }
  });
}
let soon = 0, world = Stage.world;
function follow(what) {
  root.classList.toggle("menu", shownMenu());
  // Each world gives the arrows back to the page when the visitor moves on.
  if (Stage.world && Stage.world !== world) { if (held && (deep() || world === "tower")) hold(false); world = Stage.world; }
  items.forEach((b, i) => {
    const [x, y, k] = Stage.place(...CENTRE[i]);
    b.style.cssText = `left:${x - 210 * k}px;top:${y - 32 * k}px;width:${420 * k}px;height:${64 * k}px`;
    b.setAttribute("aria-pressed", i === Stage.row);
  });
  const line = lines[Stage.row].innerHTML;
  if (does.innerHTML !== line) does.innerHTML = find(".tells").innerHTML = line;
  const [x, y, k] = Stage.lockPlace(110, 252), low = Stage.lockPlace(108, 1012);
  find(".title").style.cssText = `--x:${x}px;--y:${y}px;--k:${k}px;--low:${low[1]}px`;
  root.classList.toggle("open", Stage.unlocking);
  if (what === "opened" && Stage.world === "lock" && Math.abs(scrollY - stood) < 4) find("#install").scrollIntoView({ behavior: calm.matches ? "auto" : "smooth" });
  // The page behind the cursor loads once the cursor rests.
  clearTimeout(soon);
  if (held && Stage.state === "menu") soon = setTimeout(() => { if (Stage.state === "menu" && !Stage.touring) Stage.preload("page"); }, 250);
}
Stage.listen(follow);
addEventListener("scroll", () => root.classList.toggle("menu", shownMenu()), { passive: true });
follow();

// The desktop opens its menu once by itself, so nobody has to read how.
Stage.start().then(() => {
  if (calm.matches || !Stage.works || scrollY > 40) return;
  Stage.preload("open");
  tour = setTimeout(() => {
    const b = keys.querySelector(".wake"); b.classList.add("down"); setTimeout(() => b.classList.remove("down"), 260);
    Stage.open(true);
  }, 450);
}, () => {});

// Commands
for (const button of document.querySelectorAll("[data-copy]")) {
  const say = button.nextElementSibling; let timer;
  button.hidden = false;
  button.setAttribute("aria-label", `Copy: ${document.getElementById(button.dataset.copy).textContent.split("\n")[0]}`);
  button.addEventListener("click", async () => {
    clearTimeout(timer);
    try { await navigator.clipboard.writeText(document.getElementById(button.dataset.copy).textContent); say.textContent = "Copied"; }
    catch { say.textContent = "Copying failed"; }
    timer = setTimeout(() => { say.textContent = ""; }, 2000);
  });
}
