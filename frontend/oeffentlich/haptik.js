// Spürbares Tippen. Android vibriert über die Vibration API. iPhones können das im Web nicht, dort tickt nur ein Schalter (`<input type=checkbox switch>`),
// und seit iOS 26.5 nur noch, wenn der Finger ihn wirklich trifft. Deshalb liegt dort ein unsichtbarer über jedem Knopf und gibt das Tippen weiter.
// Vorgehen nach haptick (MIT, github.com/jcruzfff/haptick).
{
const wurzel = document.documentElement, finger = matchMedia("(any-pointer: coarse)").matches;
const vibriert = finger && typeof navigator.vibrate === "function", schalter = finger && !vibriert && "switch" in HTMLInputElement.prototype;
const WAHL = "button:not(.stelle, .verweis), a.knopf:not([target], [download]), a.zeile, a.zettel, a.rund, .tabs a, summary, label.wahl, .regler";
const AUS = ":disabled, [aria-disabled=true]";
const an = () => wurzel.dataset.haptik !== "nein";
if (vibriert || schalter) wurzel.classList.add("fuehlbar");
window.lomTick = () => {};

if (vibriert) {
  let zuletzt = 0;
  // Ein Beschriftungsfeld meldet sein Tippen zweimal.
  const tick = ms => { const t = performance.now(); if (an() && t - zuletzt > 60) { zuletzt = t; navigator.vibrate(ms); } };
  window.lomTick = () => tick(14);
  addEventListener("click", e => { const h = e.isTrusted && e.target.closest?.(WAHL); if (h && !h.matches(AUS)) tick(8); }, { capture: true, passive: true });
}

if (schalter) {
  // Safari gibt eine Berührung, die auf einem Schalter beginnt, nicht zum Scrollen frei. In der Planung füllen die Kacheln den ganzen Bildschirm:
  // Dort bekommen nur die festen Leisten oben und unten einen, sonst ließe sich nur in den Lücken scrollen.
  const scrollt = h => h.closest(".assistent") && !h.closest(".assistent-kopf, .assistent-fuss");
  const lege = h => {
    if (scrollt(h) || h.lastElementChild?.classList.contains("tick") || h.querySelector(":scope > .tick")) return;
    const s = document.createElement("input");
    s.type = "checkbox"; s.className = "tick"; s.tabIndex = -1;
    s.setAttribute("switch", ""); s.setAttribute("aria-hidden", "true");
    if (getComputedStyle(h).position === "static") h.style.position = "relative";
    h.append(s);
  };
  const suche = k => { if (k.nodeType !== 1 || k.classList.contains("tick")) return; if (k.matches(WAHL)) lege(k); k.querySelectorAll(WAHL).forEach(lege); };
  new MutationObserver(l => { for (const m of l) m.addedNodes.forEach(suche); }).observe(document.body, { childList: true, subtree: true });
  suche(document.body);

  // Die Berührung, die gerade läuft. Safari vergleicht den Finger bei jeder Bewegung mit der Stelle, an der der Schalter jetzt liegt:
  // Springt er auf die andere Seite, kippt er bei der nächsten Bewegung und tickt. Auf der richtigen Seite geparkt, bleibt er still.
  let b = null, gewischt = false;
  const lege_hin = links => { b.s.style.transform = `translateX(${links ? -9999 : 9999}px)`; };
  const frei = () => { if (b?.offen && performance.now() - b.seit > 260 && b.schritte >= 2) { b.offen = false; b.schritte = 0; lege_hin(!b.an); b.an = !b.an; } };
  window.lomTick = () => { if (b && an()) { b.offen = true; frei(); } };
  const ende = () => { if (b) b.s.style.transform = ""; b = null; };
  addEventListener("pointerdown", e => {
    ende(); gewischt = false;
    if (e.target.classList?.contains("tick")) b = { s: e.target, id: e.pointerId, x: e.clientX, y: e.clientY, an: e.target.checked, seit: performance.now(), schritte: 9, offen: false };
  }, { capture: true, passive: true });
  addEventListener("pointermove", e => {
    if (!b || e.pointerId !== b.id) return;
    b.schritte++;
    // Wer scrollt oder zieht, tippt nicht: Dann darf der Schalter nicht von selbst kippen und nichts auslösen.
    if (!gewischt && Math.hypot(e.clientX - b.x, e.clientY - b.y) > 10) { gewischt = true; lege_hin(b.an); }
    frei();
  }, { capture: true, passive: true });
  addEventListener("pointerup", e => { if (e.pointerId === b?.id) ende(); }, { capture: true, passive: true });
  addEventListener("pointercancel", e => { if (e.pointerId === b?.id) { gewischt = true; ende(); } }, { capture: true, passive: true });
  // Der Klick gilt dem Knopf darunter. Als eigener Klick, denn nach einem Klick auf einen Schalter öffnet Safari keinen Link und schickt kein Formular ab.
  addEventListener("click", e => {
    if (!e.target.classList?.contains("tick")) return;
    e.stopImmediatePropagation();
    const h = e.target.parentElement;
    if (gewischt || !h || h.matches(AUS)) { e.preventDefault(); return; }
    if (!h.matches(".regler")) h.click();
  }, { capture: true });
  for (const n of ["input", "change"]) addEventListener(n, e => { if (e.target.classList?.contains("tick")) e.stopImmediatePropagation(); }, { capture: true });
}
}
