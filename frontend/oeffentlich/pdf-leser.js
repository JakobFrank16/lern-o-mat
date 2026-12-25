// Macht aus den Seiten eines PDFs Bilder, auf dem Gerät selbst (pdf.js, Apache 2.0). Lädt die Bibliothek erst beim ersten PDF.
window.lomPdfSeiten = async (datei, kante, hoechstens) => {
  const pdf = await import("/pdf-leser/pdf-6.5.438.min.mjs");
  pdf.GlobalWorkerOptions.workerSrc = "/pdf-leser/pdf.worker-6.5.438.min.mjs";
  const laden = pdf.getDocument({ data: await datei.arrayBuffer() });
  try {
    const d = await laden.promise;
    const bilder = [];
    for (let n = 1; n <= Math.min(d.numPages, hoechstens); n++) {
      const seite = await d.getPage(n);
      const g = seite.getViewport({ scale: 1 });
      const viewport = seite.getViewport({ scale: Math.min(kante / Math.max(g.width, g.height), 4) });
      const canvas = document.createElement("canvas");
      canvas.width = Math.floor(viewport.width);
      canvas.height = Math.floor(viewport.height);
      await seite.render({ canvas, canvasContext: canvas.getContext("2d"), viewport, background: "#fff" }).promise;
      bilder.push(await new Promise((ja, nein) => canvas.toBlob(b => (b ? ja(b) : nein(new Error("Zu wenig Speicher"))), "image/jpeg", 0.85)));
      // Safari begrenzt den Speicher für Zeichenflächen.
      canvas.width = 0;
      seite.cleanup();
    }
    return bilder;
  } finally { laden.destroy(); }
};
