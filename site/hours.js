// The desktop's own hours, as in shell/p3r-shell/Hud.js. Runs before the first paint, so the page opens at the visitor's hour.
const Hours = {
  part: h => h === 0 ? "dark" : h >= 6 && h < 17 ? "day" : "night",
  label: h => h === 0 ? "Dark Hour" : h >= 22 || h < 5 ? "Late Night" : h >= 17 ? "Evening" : h < 8 ? "Early Morning" : h < 11 ? "Morning" : h < 13 ? "Lunch Time" : "Afternoon",
  now() {
    const asked = new URLSearchParams(location.search).get("hour");
    return /^([01]?\d|2[0-3])$/.test(asked || "") ? +asked : new Date().getHours();
  }
};
document.documentElement.dataset.part = Hours.part(Hours.now());
document.documentElement.classList.add("js");
