"""Prüft die Kette Server -> Worker -> Ollama mit Heftseiten. Druckt nur Kennzahlen."""
import difflib, json, re, sys, time, urllib.error, urllib.request
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "handschrift-test"))
import lesen
Z = Path.home() / ".local/state/lern-o-mat/ki"
MODELL = "ollama/lern-o-mat-vl:8b"
def ruf(m, pfad, daten=None):
    a = urllib.request.Request("http://localhost:18484" + pfad, method=m, data=json.dumps(daten).encode() if daten else None,
        headers={"Authorization": "Bearer " + (Z / "app-token").read_text().strip(), "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(a, timeout=100) as r: return r.status, r.read()
    except urllib.error.HTTPError as f: return f.code, f.read()
def ablesen(bild):
    s, r = ruf("POST", "/v1/chat/completions", {"model": MODELL, "max_tokens": 3000, "messages": [{"role": "user", "content": [
        {"type": "text", "text": lesen.AUFTRAG}, {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + bild}}]}]})
    return s, json.loads(r)
if __name__ == "__main__":
    fotos = sorted(lesen.FOTOS.glob("*.jpeg"))
    for n in (2, 5, 9, 11):
        start = time.monotonic(); s, d = ablesen(lesen.als_jpeg(fotos[n - 1]))
        if s != 200: print(n, s, d); continue
        neu = d["choices"][0]["message"]["content"]
        alt = re.search(r"^## qwen3-vl\S+ \(\d+ s\)\n(.*?)(?=^## \S+:\S+ \(\d+ s\)$|\Z)", (lesen.ERGEBNISSE / f"{fotos[n-1].name}.md").read_text(), re.M | re.S)[1]
        print(f"Seite {n}: {time.monotonic()-start:.0f} s, {len(neu)} Zeichen, wie direkt: {difflib.SequenceMatcher(None, alt.split(), neu.split(), autojunk=False).ratio():.0%}, Ende: {d['choices'][0]['finish_reason']}, id {str(d['id'])[:14]}…")
    s, r = ruf("GET", "/api/jobs"); jobs = json.loads(r) if s == 200 else []
    print("Auftragsliste:", s, len(jobs), "Felder:", sorted(jobs[0])[:14] if jobs else r[:200])
