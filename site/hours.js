// The desktop's own hours and date, as in shell/p3r-shell/Hud.js. Runs before the first paint, so the page opens at the visitor's hour.
const Hours = {
  part: h => h === 0 ? "dark" : h >= 6 && h < 17 ? "day" : "night",
  word(d) {
    if (d.getHours() === 0) return "DARK HOUR";
    if (["1/1", "4/30", "5/1", "9/2"].includes(`${d.getMonth() + 1}/${d.getDate()}`)) return "HOLIDAY";
    return d.getDay() % 6 ? "WEEKDAY" : "WEEKEND";
  },
  label(d) {
    const h = d.getHours();
    if (h === 0) return "Dark Hour";
    if (h >= 22 || h < 5) return "Late Night";
    if (h >= 17) return "Evening";
    if (h < 8) return "Early Morning";
    if (Hours.word(d) !== "WEEKDAY") return "Daytime";
    return h < 11 ? "Morning" : h < 13 ? "Lunch Time" : "Afternoon";
  },
  // 0 new, 0.5 full, towards 1 waning
  moon(d) { const s = 29.530588853, days = (d - Date.UTC(2000, 0, 6, 18, 14)) / 864e5; return ((days % s + s) % s) / s; },
  asked: null,
  // The visitor's own date, at the hour the page shows.
  now() {
    const d = new Date();
    if (Hours.asked !== null && Hours.asked !== d.getHours()) d.setHours(Hours.asked, 0, 0, 0);
    return d;
  },
  // The tall recording is for phones and upright tablets.
  shape: () => innerWidth / innerHeight < 1.1 ? "tall" : "wide"
};
{
  const asked = new URLSearchParams(location.search).get("hour");
  if (/^([01]?\d|2[0-3])$/.test(asked || "")) Hours.asked = +asked;
  const root = document.documentElement;
  root.dataset.part = Hours.part(Hours.now().getHours());
  root.dataset.shown = "desk";
  root.classList.add("js");
}
