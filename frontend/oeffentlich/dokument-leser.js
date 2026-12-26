// Holt den Text aus PDF, Word, PowerPoint, OpenDocument und Textdateien, auf dem Gerät selbst. Nichts davon wird verschickt.
// Liefert null, wenn die Datei keinen Text hergibt, zum Beispiel ein Foto oder ein eingescanntes PDF.
{
const GROESSTE = 25e6;
const PDF = "/pdf-leser/pdf-6.5.438.min.mjs", ARBEITER = "/pdf-leser/pdf.worker-6.5.438.min.mjs";

const ausPdf = async datei => {
  const pdf = await import(PDF);
  pdf.GlobalWorkerOptions.workerSrc = ARBEITER;
  const laden = pdf.getDocument({ data: await datei.arrayBuffer() });
  try {
    const d = await laden.promise;
    let text = "";
    for (let n = 1; n <= Math.min(d.numPages, 60); n++) {
      const inhalt = await (await d.getPage(n)).getTextContent();
      for (const t of inhalt.items) text += (t.str ?? "") + (t.hasEOL ? "\n" : " ");
      text += "\n";
    }
    return text;
  } finally { laden.destroy(); }
};

// Word und Co. sind ZIP-Dateien mit XML darin.
const ausZip = async (datei, gesucht, absatz) => {
  const b = await datei.arrayBuffer(), v = new DataView(b);
  let ende = b.byteLength - 22;
  while (ende >= 0 && v.getUint32(ende, true) !== 0x06054b50) ende--;
  if (ende < 0) return null;
  const teile = [];
  let platz = GROESSTE;
  for (let i = 0, p = v.getUint32(ende + 16, true); i < v.getUint16(ende + 10, true); i++) {
    if (v.getUint32(p, true) !== 0x02014b50) break;
    const art = v.getUint16(p + 10, true), laenge = v.getUint32(p + 20, true), n = v.getUint16(p + 28, true);
    const name = new TextDecoder().decode(new Uint8Array(b, p + 46, n));
    const kopf = v.getUint32(p + 42, true);
    if (gesucht.test(name)) {
      const start = kopf + 30 + v.getUint16(kopf + 26, true) + v.getUint16(kopf + 28, true);
      let daten = new Blob([new Uint8Array(b, start, laenge)]).stream();
      if (art === 8) daten = daten.pipeThrough(new DecompressionStream("deflate-raw"));
      // Nicht mehr auspacken als erwartet: Ein winziges ZIP kann riesig werden.
      const leser = daten.getReader(), stuecke = [];
      for (;;) {
        const { done, value } = await leser.read();
        if (done) break;
        platz -= value.length;
        if (platz < 0) { leser.cancel(); return null; }
        stuecke.push(value);
      }
      const xml = new DOMParser().parseFromString(await new Blob(stuecke).text(), "application/xml");
      const zeilen = [...xml.getElementsByTagName("*")].filter(e => absatz.test(e.nodeName)).map(e => e.textContent.trim());
      teile.push([name, zeilen.join("\n")]);
    }
    p += 46 + n + v.getUint16(p + 30, true) + v.getUint16(p + 32, true);
  }
  teile.sort((x, y) => x[0].localeCompare(y[0], "de", { numeric: true }));
  return teile.map(t => t[1]).join("\n");
};

window.lomText = async datei => {
  const name = datei.name.toLowerCase();
  if (datei.size > GROESSTE) return null;
  let text = null;
  if (/\.(txt|md|csv)$/.test(name) || datei.type.startsWith("text/")) text = await datei.text();
  else if (name.endsWith(".pdf") || datei.type === "application/pdf") text = await ausPdf(datei);
  else if (name.endsWith(".docx")) text = await ausZip(datei, /^word\/document\.xml$/, /^w:p$/);
  else if (name.endsWith(".pptx")) text = await ausZip(datei, /^ppt\/slides\/slide\d+\.xml$/, /^a:p$/);
  else if (name.endsWith(".odt")) text = await ausZip(datei, /^content\.xml$/, /^text:(p|h)$/);
  return text && text.trim().length >= 40 ? text.slice(0, 300000) : null;
};
}
