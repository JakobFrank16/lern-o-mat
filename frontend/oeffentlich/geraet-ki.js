// Kleine KI auf dem Gerät selbst (WebLLM und Qwen3.5, beide Apache 2.0). Fragen verlassen den Browser dabei nicht.
// Bibliothek und Rechenprogramme liefert der eigene Server, nur die Modelldateien kommen von Hugging Face, fest auf eine Fassung gelegt.
(() => {
  // Kleinere Modelle, die auf ein Handy passen, erfinden zu viel (getestet am 25.12.2026, siehe docs/ki-verbindung.md).
  const modell = { name: "Qwen3.5-2B-q4f16_1-MLC", fassung: "dd74e9c8a20c4546df85c844103bff87b6dcacad", programm: "qwen3.5-2b-031aa891.wasm", groesse: "1,1 GB" };
  const DA = "geraet-ki-da", VERSUCH = "geraet-ki-versuch";
  // Handys schließen die Seite, wenn sie zu viel Speicher braucht. iPads geben sich als Mac aus.
  const handy = navigator.userAgentData?.mobile || /iPhone|iPad|Android/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  const zu_klein = handy || (navigator.deviceMemory ?? 8) < 8;
  let maschine = null, laeuft = false;
  // Stürzt die Seite ab, bleibt der Eintrag stehen. Beim normalen Verlassen nicht.
  const versuch = an => an ? localStorage.setItem(VERSUCH, "1") : localStorage.removeItem(VERSUCH);
  addEventListener("pagehide", () => { if (laeuft) versuch(false); });

  window.lomKiGroesse = () => modell.groesse;
  window.lomKiStand = () => zu_klein ? "klein" : !navigator.gpu ? "fehlt" : maschine ? "bereit" : localStorage.getItem(VERSUCH) && !laeuft ? "abgestuerzt" : localStorage.getItem(DA) === modell.name ? "bereit" : "neu";
  /// Beantwortet ein Gespräch. `melde(art, text)` bekommt „laden“ mit Prozent und „text“ mit der Antwort bis dahin.
  window.lomKiFrage = async (gespraech, melde) => {
    if (laeuft) throw "Die KI auf deinem Gerät beantwortet gerade noch eine Frage.";
    laeuft = true;
    try {
      const karte = await navigator.gpu?.requestAdapter();
      if (!karte?.features.has("shader-f16")) throw "Dein Gerät oder Browser kann diese KI nicht ausführen.";
      versuch(true);
      if (!maschine) {
        melde("laden", "0");
        navigator.storage?.persist?.().catch(() => {});
        const { CreateMLCEngine } = await import("/geraet-ki/web-llm-0.2.89.js");
        maschine = await CreateMLCEngine(modell.name, {
          initProgressCallback: p => melde("laden", String(Math.round(p.progress * 100))),
          appConfig: { model_list: [{
            model: `https://huggingface.co/mlc-ai/${modell.name}/resolve/${modell.fassung}/`, model_id: modell.name,
            model_lib: `${location.origin}/geraet-ki/${modell.programm}`,
            overrides: { context_window_size: 2048, max_history_size: 1, conv_config: { stop_token_ids: [248046, 248044] } },
          }] },
        });
        localStorage.setItem(DA, modell.name);
      }
      melde("text", "");
      let text = "";
      for await (const teil of await maschine.chat.completions.create({ messages: JSON.parse(gespraech), temperature: 0, max_tokens: 300, stream: true, extra_body: { enable_thinking: false } })) {
        text += teil.choices[0]?.delta?.content ?? "";
        melde("text", sauber(text));
      }
      return sauber(text);
    } catch (f) {
      maschine = null;
      console.error(f);
      throw typeof f === "string" ? f : "Die KI auf deinem Gerät hat nicht geklappt. Prüfe dein Internet und den freien Speicher.";
    } finally { laeuft = false; versuch(false); }
  };
  // Das Modell setzt manchmal einen leeren Denkblock davor.
  const sauber = t => t.replace(/<think>[\s\S]*?(<\/think>|$)/g, "").trim();
})();
