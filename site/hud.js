// The date at the end of the bar, as shell/p3r-shell/HudBar.qml draws it on a desktop without the game's pictures: the same
// numbers, in a space 396 x 64. And the line of the menu's small card. Both are laid over the recording by stage.js.
const Hud = (() => {
  const BLUE = { strip: "#081138", main: "#0a35ff", lit: "#5472ff", mid: "#0d1f9a", hi: "#6af8fd", body: "#050a26", shadow: "#020617" };
  const GREEN = { strip: "#04190f", main: "#0fa336", lit: "#14d446", mid: "#063a1b", hi: "#a4ffac", body: "#02100a", shadow: "#010a05" };
  const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"], two = n => String(n).padStart(2, "0");
  const sheet = (w, h, k) => { const c = document.createElement("canvas"); c.width = w * k; c.height = h * k; const g = c.getContext("2d"); g.scale(k, k); return [c, g]; };
  const [date, g] = sheet(396, 64, 2), [card, c] = sheet(292, 36, 2);
  const slab = (x, y, w, h, slant, colour) => { g.fillStyle = colour; g.beginPath(); g.moveTo(x + slant, y); g.lineTo(x + w, y); g.lineTo(x + w - slant, y + h); g.lineTo(x, y + h); g.fill(); };
  const disc = (x, y, r, colour) => { g.fillStyle = colour; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); };

  function draw(d) {
    const p = d.getHours() === 0 ? GREEN : BLUE;
    g.fillStyle = p.strip; g.fillRect(0, 0, 396, 64);
    slab(0, 0, 436, 64, 24, p.mid);
    g.globalAlpha = 0.18; for (let i = 0; i < 7; i++) slab(18 + i * 60, 0, 46, 64, 24, p.main); g.globalAlpha = 1;
    // The word stands in water: dim above the line, lit below it.
    const word = Hours.word(d), write = colour => {
      g.save(); g.translate(26, 5); g.font = "800 100px BarlowUp"; g.scale(360 / g.measureText(word).width, 56 / 70);
      g.fillStyle = colour; g.fillText(word, 0, 70); g.restore();
    };
    g.globalAlpha = 0.55; write(p.main); g.globalAlpha = 1;
    g.save(); g.beginPath(); g.moveTo(26, 64);
    for (let x = 0; x <= 360; x += 4) g.lineTo(26 + x, 5 + 56 * (0.56 + 0.07 * Math.sin(x / 31) + 0.04 * Math.sin(x / 13 + 1)));
    g.lineTo(386, 64); g.clip(); write(p.lit); g.restore();

    g.textAlign = "right"; g.font = "800 44px BarlowUp";
    const day = `${d.getMonth() + 1}/${d.getDate()}`;
    g.fillStyle = p.shadow; g.fillText(day, 280.5, 39.5); g.fillStyle = "#fff"; g.fillText(day, 278, 37);
    g.fillStyle = d.getDay() === 0 ? "#e8123f" : d.getDay() === 6 ? "#1b86d8" : p.shadow;
    g.beginPath(); g.moveTo(282, 5); g.lineTo(328, 5); g.lineTo(305, 39); g.fill();
    g.textAlign = "center"; g.font = "800 20px BarlowUp"; g.fillStyle = "#fff"; g.fillText(DAYS[d.getDay()], 305, 22);
    g.textAlign = "right"; g.font = "600 16px Vietnam"; g.lineWidth = 3; g.lineJoin = "round"; g.strokeStyle = p.body; g.fillStyle = p.hi;
    const time = `${two(d.getHours())}:${two(d.getMinutes())}  ${Hours.label(d)}`;
    g.strokeText(time, 326, 57); g.fillText(time, 326, 57); g.textAlign = "left";

    const phase = Hours.moon(d), k = Math.cos(phase * 2 * Math.PI);
    disc(363, 35, 24, p.shadow); disc(360, 32, 24, "#e9c52c"); disc(360, 32, 21.5, "#141428");
    g.save(); g.translate(360, 32); g.scale(phase < 0.5 ? 21.5 : -21.5, 21.5); g.fillStyle = "#ffd23a"; g.beginPath();
    for (let i = 0; i <= 48; i++) { const a = -Math.PI / 2 + Math.PI * i / 48; g.lineTo(Math.cos(a), Math.sin(a)); }
    for (let i = 48; i >= 0; i--) { const a = -Math.PI / 2 + Math.PI * i / 48; g.lineTo(Math.cos(a) * k, Math.sin(a)); }
    g.fill(); g.restore();

    c.fillStyle = "#fff"; c.fillRect(0, 0, 292, 36); c.fillStyle = "#000"; c.font = "600 29px Vietnam";
    c.fillText(`${DAYS[d.getDay()].toUpperCase()} ${two(d.getMonth() + 1)}/${two(d.getDate())}  ${two(d.getHours())}:${two(d.getMinutes())}`, 2, 28, 288);
  }
  return { date, card, draw };
})();
