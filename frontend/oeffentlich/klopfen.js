// Erinnerungen auf diesem Gerät ein- und ausschalten. Das Klopfen selbst kommt in sw.js an.
(() => {
  const iphone = /iPhone|iPad/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  const vom_startbildschirm = matchMedia("(display-mode: standalone)").matches || navigator.standalone === true;
  const abo = async () => (await (await navigator.serviceWorker.getRegistration())?.pushManager.getSubscription()) ?? null;
  const bytes = t => Uint8Array.from(atob(t.replace(/-/g, "+").replace(/_/g, "/")), z => z.charCodeAt(0));
  // „geht“, „verboten“, „fehlt“ oder „startbildschirm“ (iPhone: nur mit der App auf dem Startbildschirm).
  window.lomKlopfenStand = () => iphone && !vom_startbildschirm ? "startbildschirm"
    : !("serviceWorker" in navigator && "PushManager" in window && "Notification" in window) ? "fehlt"
    : Notification.permission === "denied" ? "verboten" : "geht";
  // Die Adresse, unter der dieses Gerät gerade erreichbar ist, sonst leer.
  window.lomKlopfenDa = async () => { try { return (await abo())?.endpoint ?? ""; } catch { return ""; } };
  window.lomKlopfenAn = async schluessel => {
    if (await Notification.requestPermission() !== "granted") throw "Dein Gerät erlaubt keine Mitteilungen vom Lern-O-Mat. Du kannst das in den Einstellungen deines Geräts ändern.";
    const amt = await navigator.serviceWorker.ready;
    await (await amt.pushManager.getSubscription())?.unsubscribe();
    try { return (await amt.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: bytes(schluessel) })).endpoint; }
    catch { throw "Das hat nicht geklappt. Dein Browser hat keine Verbindung zu seinem Mitteilungsdienst."; }
  };
  window.lomKlopfenAus = async () => { try { await (await abo())?.unsubscribe(); } catch { } };
})();
