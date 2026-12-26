// Seite: erst Netz, ohne Netz die letzte bekannte. Dateien mit Prüfsumme im Namen: Zwischenspeicher.
// Die Schnittstelle (/api und /vorschau) wird nie gespeichert.
const LAGER = "lern-o-mat-1";
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== "GET" || url.origin !== location.origin || /^\/(api|vorschau)\//.test(url.pathname)) return;
  if (e.request.mode === "navigate") e.respondWith(seite(e.request));
  else if (/-[0-9a-f]{8,}/.test(url.pathname)) e.respondWith(datei(e.request));
});
async function seite(anfrage) {
  const lager = await caches.open(LAGER);
  try {
    const antwort = await fetch(anfrage);
    if (antwort.ok) {
      const text = await antwort.clone().text();
      await lager.put("/", antwort.clone());
      // Dateien früherer Versionen wegräumen.
      for (const alt of await lager.keys()) {
        const pfad = new URL(alt.url).pathname;
        if (pfad !== "/" && !text.includes(pfad)) await lager.delete(alt);
      }
    }
    return antwort;
  } catch {
    return (await lager.match("/")) || Response.error();
  }
}
async function datei(anfrage) {
  const lager = await caches.open(LAGER);
  const da = await lager.match(anfrage);
  if (da) return da;
  const antwort = await fetch(anfrage);
  if (antwort.ok) await lager.put(anfrage, antwort.clone());
  return antwort;
}
