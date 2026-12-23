"""Baut aus fotos/ und ergebnisse/ eine lokale Vergleichsseite und druckt nur Kennzahlen, keine Inhalte."""
import difflib
import html
import re
import statistics
import sys
from itertools import combinations
from pathlib import Path

from lesen import ERGEBNISSE, FOTOS, als_jpeg

ziel = Path(sys.argv[1])
seiten, zeiten, laengen, unles, probleme, paare = [], {}, {}, {}, [], {}
for nr, md in enumerate(sorted(ERGEBNISSE.glob("*.md")), 1):
    foto = FOTOS / md.name.removesuffix(".md")
    teile = re.split(r"^## (\S+:\S+) \((\d+) s\)\n", md.read_text(encoding="utf-8"), flags=re.M)[1:]
    texte = {}
    for modell, dauer, text in zip(teile[::3], teile[1::3], teile[2::3]):
        text = text.strip()
        texte[modell] = text
        zeiten.setdefault(modell, []).append(int(dauer))
        laengen.setdefault(modell, []).append(len(text))
        unles[modell] = unles.get(modell, 0) + text.lower().count("[unleserlich")
        if re.search(r"\*\*\[(abgebrochen|Fehler|leere)", text):
            probleme.append((nr, modell))
    for a, b in combinations(texte, 2):
        w = [re.findall(r"\w+", texte[m].lower()) for m in (a, b)]
        paare.setdefault((a, b), []).append(difflib.SequenceMatcher(None, *w, autojunk=False).ratio())
    spalten = "".join(f"<div><h3>{html.escape(m)}</h3><pre>{html.escape(t)}</pre></div>" for m, t in texte.items())
    seiten.append(f'<section><h2>Seite {nr}</h2><div class="r"><img src="data:image/jpeg;base64,{als_jpeg(foto)}" alt="Heftseite {nr}">{spalten}</div></section>')

ziel.write_text("""<!doctype html><html lang="de"><meta charset="utf-8"><title>Handschrift-Test</title><style>
body{font:15px/1.45 system-ui,sans-serif;margin:20px;background:#f2f2f7;color:#1d1d1f}
section{background:#fff;border-radius:16px;padding:16px;margin-bottom:24px}
.r{display:grid;grid-template-columns:1.3fr 1fr 1fr 1fr;gap:16px;align-items:start}
img{width:100%;border-radius:8px}h3{margin:0 0 8px}pre{white-space:pre-wrap;overflow-wrap:anywhere;font:inherit;margin:0}
</style><h1>Handschrift-Test</h1>""" + "".join(seiten), encoding="utf-8")

print("Seiten:", len(seiten))
for m in zeiten:
    print(f"{m:22} Median {statistics.median(zeiten[m]):.0f} s, max {max(zeiten[m])} s, Zeichen {laengen[m]}, [unleserlich] {unles[m]}x")
for (a, b), r in paare.items():
    print(f"{a} / {b}: Wortübereinstimmung im Mittel {statistics.mean(r):.0%}, je Seite {[f'{x:.0%}' for x in r]}")
print("Probleme:", probleme or "keine")
