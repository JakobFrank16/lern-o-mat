if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js");
const wurzel = document.documentElement;
// Echte Lichtbrechung im Hintergrund kann bisher nur Chromium; Safari und Firefox bekommen gezeichnete Lichtkanten.
if (navigator.userAgentData?.brands?.some(b => b.brand === "Chromium")) {
  const NS = "http://www.w3.org/2000/svg", linsen = new Map(), wartet = new Map();
  const halter = document.createElementNS(NS, "svg");
  halter.setAttribute("class", "filter"); halter.setAttribute("aria-hidden", "true");
  document.body.append(halter);
  // Wie weit ein Strahl versetzt wird, der im Abstand t (0 Rand, 1 Ende der Wölbung) auf das Glas trifft: Brechungsgesetz, Glas mit 1,5.
  const versatz = Array.from({ length: 129 }, (_, i) => {
    const t = Math.max(i / 128, 0.012), u = 1 - t, hoehe = (1 - u ** 4) ** 0.25, steigung = u ** 3 / hoehe ** 3;
    const ein = Math.atan(steigung), aus = Math.asin(Math.sin(ein) / 1.5);
    return Math.tan(ein - aus) * (0.35 + hoehe);
  });
  const groesster = Math.max(...versatz);
  // Rot und Grün sagen je Bildpunkt, wohin das Licht geht. 128 heißt: geradeaus.
  const karte = (w, h, r, b) => {
    const c = document.createElement("canvas"); c.width = w; c.height = h;
    const x = c.getContext("2d"), d = x.createImageData(w, h);
    for (let j = 0, n = 0; j < h; j++) for (let i = 0; i < w; i++, n += 4) {
      const px = i + 0.5 - w / 2, py = j + 0.5 - h / 2, qx = Math.abs(px) - w / 2 + r, qy = Math.abs(py) - h / 2 + r;
      const ecke = qx > 0 && qy > 0, l = Math.hypot(qx, qy), innen = r - (ecke ? l : Math.max(qx, qy));
      const nx = ecke ? qx / l : +(qx >= qy), ny = ecke ? qy / l : +(qy > qx);
      const v = innen >= b ? 0 : versatz[Math.round(Math.max(innen, 0) / b * 128)] / groesster;
      d.data[n] = 128 - Math.sign(px) * nx * v * 127; d.data[n + 1] = 128 - Math.sign(py) * ny * v * 127; d.data[n + 2] = 128; d.data[n + 3] = 255;
    }
    x.putImageData(d, 0, 0);
    return c.toDataURL();
  };
  const teil = (f, name, a) => { const e = document.createElementNS(NS, name); for (const n in a) e.setAttribute(n, a[n]); f.append(e); return e; };
  const schleife = (g) => {
    const w = g.offsetWidth, h = g.offsetHeight, r = Math.min(parseFloat(getComputedStyle(g).borderTopLeftRadius) || 0, w / 2, h / 2);
    if (w < 16 || h < 16 || !g.isConnected) return;
    const klein = g.classList.contains("tropfen"), id = `${klein ? "tropfen" : "linse"}-${w}-${h}-${Math.round(r)}`;
    if (!linsen.has(id)) {
      const b = klein ? Math.min(h * 0.3, 11) : Math.min(Math.min(w, h) * 0.46, 30), f = teil(halter, "filter", { id, filterUnits: "userSpaceOnUse", x: 0, y: 0, width: w, height: h, "color-interpolation-filters": "sRGB" });
      teil(f, "feImage", { href: karte(w, h, r, b), x: 0, y: 0, width: w, height: h, preserveAspectRatio: "none", result: "k" });
      // Der Tropfen liegt über Durchsichtigem, da darf die Farbtrennung nichts deckend machen.
      if (klein) teil(f, "feDisplacementMap", { in: "SourceGraphic", in2: "k", scale: b * 1.5, xChannelSelector: "R", yChannelSelector: "G" });
      // Jede Farbe bricht etwas anders. Daher kommt der feine Farbsaum am Rand.
      else {
      [["r", 1, "1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"], ["g", 0.95, "0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 1 0"], ["b", 0.9, "0 0 0 0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 1 0"]].forEach(([n, s, m]) => {
        teil(f, "feDisplacementMap", { in: "SourceGraphic", in2: "k", scale: b * 2.6 * s, xChannelSelector: "R", yChannelSelector: "G", result: n + "0" });
        teil(f, "feColorMatrix", { in: n + "0", values: m, result: n });
      });
      teil(f, "feBlend", { in: "r", in2: "g", mode: "screen", result: "rg" });
      teil(f, "feBlend", { in: "rg", in2: "b", mode: "screen" });
      }
      linsen.set(id, f);
    }
    g.style.setProperty("--linse", `url(#${id})`);
    if (linsen.size > 24) for (const [k, f] of linsen) if (k !== id && !document.querySelector(`[style*="#${k}"]`)) { f.remove(); linsen.delete(k); }
  };
  // Solange eine Fläche wächst, bleibt sie ohne Linse; die kommt, wenn sie steht.
  const groesse = new ResizeObserver(l => { for (const { target: g } of l) { clearTimeout(wartet.get(g)); g.style.removeProperty("--linse"); wartet.set(g, setTimeout(() => { wartet.delete(g); schleife(g); }, 90)); } });
  const bekannt = new WeakSet();
  const suche = () => { for (const g of document.querySelectorAll(".glas:not(.blatt), .tropfen")) if (!bekannt.has(g)) { bekannt.add(g); groesse.observe(g); } };
  new MutationObserver(suche).observe(document.body, { childList: true, subtree: true });
  suche();
  wurzel.classList.add("linse");
}

// Über die Tab-Leiste streichen: Der Tropfen folgt dem Finger und öffnet, worauf er liegen bleibt.
let zieht = null;
addEventListener("pointerdown", e => { const t = e.target.closest?.(".tabs"); if (t && e.button === 0) zieht = { t, x: e.clientX, an: false }; });
addEventListener("pointermove", e => {
  if (!zieht) return;
  if (!zieht.an && Math.abs(e.clientX - zieht.x) < 8) return;
  zieht.an = true;
  const r = zieht.t.getBoundingClientRect(), b = (r.width - 8) / zieht.t.querySelectorAll("a").length;
  zieht.t.classList.add("zieht");
  zieht.t.style.setProperty("--zug", Math.max(0, Math.min(r.width - 8 - b, e.clientX - r.left - 4 - b / 2)) + "px");
  zieht.nr = Math.max(0, Math.min(zieht.t.querySelectorAll("a").length - 1, Math.floor((e.clientX - r.left - 4) / b)));
}, { passive: true });
for (const n of ["pointerup", "pointercancel"]) addEventListener(n, () => {
  const z = zieht; zieht = null;
  if (!z?.an) return;
  z.t.classList.remove("zieht");
  // Der Klick, der auf das Loslassen folgt, darf nicht noch einen Tab öffnen.
  const halt = e => { e.preventDefault(); e.stopPropagation(); };
  addEventListener("click", halt, { capture: true, once: true }); setTimeout(() => removeEventListener("click", halt, { capture: true }), 50);
  if (n === "pointerup") location.hash = z.t.querySelectorAll("a")[z.nr].hash;
});

// Licht vom Finger: Jede Glasfläche erfährt, wo er ist, auch die daneben.
let bild = 0;
function leuchte(e) {
  cancelAnimationFrame(bild);
  bild = requestAnimationFrame(() => { for (const g of document.querySelectorAll(".glas")) { const r = g.getBoundingClientRect(); g.style.setProperty("--lx", e.clientX - r.left + "px"); g.style.setProperty("--ly", e.clientY - r.top + "px"); } });
}
addEventListener("pointerdown", e => { leuchte(e); wurzel.classList.add("licht"); }, { passive: true });
addEventListener("pointermove", e => { if (wurzel.classList.contains("licht")) leuchte(e); }, { passive: true });
for (const n of ["pointerup", "pointercancel"]) addEventListener(n, () => wurzel.classList.remove("licht"), { passive: true });

// Vorlesen nur mit Stimmen auf dem Gerät: Andere schicken den Text an den Hersteller.
const stimme = () => speechSynthesis.getVoices().find(s => s.localService && s.lang.toLowerCase().startsWith("de"));
if ("speechSynthesis" in window) speechSynthesis.getVoices();
const stimme_fuer = sprache => "speechSynthesis" in window && speechSynthesis.getVoices().find(s => s.localService && s.lang.toLowerCase().startsWith(sprache));
window.lomStimme = sprache => !!stimme_fuer(sprache);
window.lomSag = (text, sprache) => {
  const s = stimme_fuer(sprache);
  if (!s) return;
  // Zickt die Sprachausgabe, bleibt es still, aber die Seite läuft weiter.
  try {
    speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance(text); u.voice = s; u.lang = s.lang; u.rate = 0.9; speechSynthesis.speak(u);
  } catch { }
};
window.lomLies = () => {
  const s = "speechSynthesis" in window && stimme(), q = document.querySelector("article.lesetext, .erklaerung");
  if (!s || !q) return false;
  const k = q.cloneNode(true);
  k.querySelectorAll("figure, button, svg").forEach(x => x.remove());
  speechSynthesis.cancel();
  // Absatzweise, weil lange Texte sonst mittendrin abbrechen.
  const teile = [...k.querySelectorAll("h1, h2, h3, p, li")].filter(x => !x.querySelector("p, li")).map(x => x.textContent.trim());
  const text = teile.join(" ").length > k.textContent.trim().length * 0.8 ? teile : k.textContent.split(/(?<=[.!?])\s+/);
  for (const t of text.filter(Boolean)) { const u = new SpeechSynthesisUtterance(t); u.voice = s; u.lang = s.lang; speechSynthesis.speak(u); }
  return true;
};
window.lomStill = () => { if ("speechSynthesis" in window) speechSynthesis.cancel(); };
window.lomSpricht = () => "speechSynthesis" in window && (speechSynthesis.speaking || speechSynthesis.pending);
