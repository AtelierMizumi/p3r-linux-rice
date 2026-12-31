const calm = matchMedia("(prefers-reduced-motion: reduce)");

// The clock of the first screen
const hour = document.getElementById("hour"), told = document.getElementById("told"), bar = document.getElementById("bar"), still = document.getElementById("still");
const two = h => String(h).padStart(2, "0");
function show(h) {
  const part = Hours.part(h);
  document.documentElement.dataset.part = part;
  bar.src = `media/hud/${two(h)}.webp`;
  still.src = part === "day" ? "media/day.webp" : "media/night.webp";
  told.textContent = `${two(h)}:00 ${Hours.label(h)}`;
  hour.setAttribute("aria-valuetext", told.textContent);
  if (Water) Water.hour(part);
}
hour.value = Hours.now();
hour.closest("[hidden]").hidden = false;
hour.addEventListener("input", () => show(+hour.value));
hour.addEventListener("pointerdown", () => { for (let h = 0; h < 24; h++) new Image().src = `media/hud/${two(h)}.webp`; }, { once: true });
show(+hour.value);

// Films load when they come near and play only while they are seen
const near = new IntersectionObserver(entries => {
  for (const { target: v, isIntersecting } of entries) {
    if (!isIntersecting) { v.pause(); continue; }
    if (calm.matches) v.controls = true; else v.play().catch(() => { v.controls = true; });
  }
}, { threshold: 0.25 });
for (const v of document.querySelectorAll("video")) near.observe(v);

// The list of the menu
const tabs = [...document.querySelectorAll('[role="tab"]')];
function choose(tab, focus) {
  for (const t of tabs) {
    const on = t === tab;
    t.setAttribute("aria-selected", on); t.tabIndex = on ? 0 : -1;
    document.getElementById(t.getAttribute("aria-controls")).hidden = !on;
  }
  if (focus) tab.focus();
}
document.querySelector('[role="tablist"]').hidden = false;
tabs.forEach((tab, i) => {
  tab.addEventListener("click", () => choose(tab));
  tab.addEventListener("keydown", e => {
    const to = { ArrowDown: i + 1, ArrowRight: i + 1, ArrowUp: i - 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault(); choose(tabs[(to + tabs.length) % tabs.length], true);
  });
});
choose(tabs[0]);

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
