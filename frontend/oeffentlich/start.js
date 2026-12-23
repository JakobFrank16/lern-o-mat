if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js");
const wurzel = document.documentElement;
// Echte Lichtbrechung im Hintergrund kann bisher nur Chromium; Safari und Firefox bekommen gezeichnete Lichtkanten.
if (navigator.userAgentData?.brands?.some(b => b.brand === "Chromium")) {
  const NS = "http://www.w3.org/2000/svg", linsen = new Map(), wartet = new Map();
  const halter = document.createElementNS(NS, "svg");
  halter.setAttribute("class", "filter"); halter.setAttribute("aria-hidden", "true");
  document.body.append(halter);
  // Rot verschiebt waagrecht, Blau senkrecht. Die graue Mitte lässt alles stehen, nur der Rand bricht das Licht.
  const karte = (w, h, r) => `<svg xmlns="${NS}" width="${w}" height="${h}"><defs><linearGradient id="x"><stop stop-color="#f00"/><stop offset="1" stop-color="#000"/></linearGradient><linearGradient id="y" x2="0" y2="1"><stop stop-color="#00f"/><stop offset="1" stop-color="#000"/></linearGradient><filter id="w"><feGaussianBlur stdDeviation="6"/></filter></defs><rect width="${w}" height="${h}" fill="#000"/><rect width="${w}" height="${h}" fill="url(#x)"/><rect width="${w}" height="${h}" fill="url(#y)" style="mix-blend-mode:screen"/><rect x="11" y="11" width="${w - 22}" height="${h - 22}" rx="${Math.max(r - 11, 0)}" fill="#800080" filter="url(#w)"/></svg>`;
  const schleife = (g) => {
    const w = g.offsetWidth, h = g.offsetHeight, r = Math.min(parseFloat(getComputedStyle(g).borderTopLeftRadius) || 0, w / 2, h / 2);
    if (w < 24 || h < 24 || !g.isConnected) return;
    const id = `linse-${w}-${h}-${Math.round(r)}`;
    if (!linsen.has(id)) {
      const f = document.createElementNS(NS, "filter"), b = document.createElementNS(NS, "feImage"), v = document.createElementNS(NS, "feDisplacementMap");
      for (const [e, a] of [[f, { id, filterUnits: "userSpaceOnUse", x: 0, y: 0, width: w, height: h, "color-interpolation-filters": "sRGB" }],
        [b, { href: "data:image/svg+xml," + encodeURIComponent(karte(w, h, r)), x: 0, y: 0, width: w, height: h, result: "k" }],
        [v, { in: "SourceGraphic", in2: "k", scale: 90, xChannelSelector: "R", yChannelSelector: "B" }]]) for (const n in a) e.setAttribute(n, a[n]);
      f.append(b, v); halter.append(f); linsen.set(id, f);
    }
    g.style.setProperty("--linse", `url(#${id})`);
    for (const [k, f] of linsen) if (linsen.size > 24 && k !== id && !document.querySelector(`.glas[style*="${k})"], .glas[style*='${k}"']`)) { f.remove(); linsen.delete(k); }
  };
  // Solange eine Fläche wächst, bleibt sie ohne Linse; die kommt, wenn sie steht.
  const groesse = new ResizeObserver(l => { for (const { target: g } of l) { clearTimeout(wartet.get(g)); g.style.removeProperty("--linse"); wartet.set(g, setTimeout(() => { wartet.delete(g); schleife(g); }, 90)); } });
  const bekannt = new WeakSet();
  const suche = () => { for (const g of document.querySelectorAll(".glas:not(.blatt, .klar)")) if (!bekannt.has(g)) { bekannt.add(g); groesse.observe(g); } };
  new MutationObserver(suche).observe(document.body, { childList: true, subtree: true });
  suche();
  wurzel.classList.add("linse");
}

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
