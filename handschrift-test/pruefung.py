"""Dritter Test: Plausibilitätsprüfung der Abschriften ohne KI, mit Wörterbuch und Formelsammlung.

Aufruf: pruefung.py --selbsttest | pruefung.py <ziel.html>
Druckt nur Kennzahlen, keine Inhalte.
"""
import html
import itertools
import re
import sys
from pathlib import Path

import sympy
from spylls.hunspell import Dictionary

HIER = Path(__file__).resolve().parent
SPRACHE = {"Französisch": ("fr", "de")}  # sonst nur Deutsch
FACHWORTE = {
    "Physik": "Beschleunigung Impuls Impulserhaltung Trägheit Reibungskraft Normalkraft Hangabtriebskraft Zentripetalkraft Federkonstante "
              "Ortsfaktor Lageenergie Spannenergie Induktionsspannung Lorentzkraft Halbwertszeit Nuklid Bewegungsgleichung".split(),
}
WORT = re.compile(r"[^\W\d_]+(?:['’-][^\W\d_]+)*")

# Formelsammlung Physik Mittelstufe bis Klasse 10; D_ steht für Delta.
FORMELN = """v=s/t; v=D_s/D_t; a=v/t; a=D_v/D_t; v=a*t; v=a*t+v_0; v=v_0+a*t; s=v*t; s=a*t**2/2; s=a*t**2/2+v_0*t; s=a*t**2/2+v_0*t+s_0
v=g*t; h=g*t**2/2; s=g*t**2/2; F=m*a; F_G=m*g; F=m*g; F=D*s; F_R=mu*F_N; p=m*v; F=D_p/D_t; F=m*v**2/r; F_Z=m*v**2/r; v=2*pi*r/T
W=F*s; P=W/t; P=E/t; P=D_E/D_t; E_kin=m*v**2/2; E=m*v**2/2; E_pot=m*g*h; E_L=m*g*h; E_B=m*v**2/2; E=m*g*h; E_Sp=D*s**2/2; E=D*s**2/2
U=R*I; R=U/I; P=U*I; E=U*I*t; W=U*I*t; Q=I*t; I=Q/t; U=E/Q; R=R_1+R_2; U=U_1+U_2; f=1/T; rho=m/V; p=F/A; E=m*c**2"""
EINHEIT = {"m/s": "v", "km/h": "v", "V": "U"}
GRIECHISCH = {"ρ": "rho", "μ": "mu", "µ": "mu", "π": "pi", "Δ": "D_", "λ": "lam", "ω": "omega", "α": "alpha", "φ": "phi"}


def tausche(wort: str) -> set[str]:
    """Alle Schreibweisen, die durch Vertauschen von u und v entstehen (ohne das Original)."""
    stellen = [i for i, z in enumerate(wort) if z in "uvUV"]
    if not 0 < len(stellen) <= 7:
        return set()
    gegen = str.maketrans("uvUV", "vuVU")
    aus = set()
    for wahl in itertools.product((False, True), repeat=len(stellen)):
        z = list(wort)
        for i, w in zip(stellen, wahl):
            if w:
                z[i] = z[i].translate(gegen)
        aus.add("".join(z))
    return aus - {wort}


class Woerter:
    def __init__(self):
        self.buch = {s: Dictionary.from_files(str(HIER / "woerterbuch" / s)) for s in ("de", "fr")}
        self.cache = {}

    def kennt(self, wort: str, fach: str) -> bool:
        k = (wort, fach)
        if k not in self.cache:
            w = wort.replace("’", "'")
            formen = {w} | set(re.split(r"['-]", w)[-1:] if "'" in w else [])
            self.cache[k] = wort in FACHWORTE.get(fach, ()) or any(self.buch[s].lookup(f) for s in SPRACHE.get(fach, ("de",)) for f in formen) \
                or ("-" in w and all(not t or any(self.buch[s].lookup(t) for s in SPRACHE.get(fach, ("de",))) for t in w.split("-")))
        return self.cache[k]

    def pruefe(self, wort: str, fach: str):
        """(art, vorschläge); art: ok, eindeutig, mehrdeutig, unbekannt"""
        if len(wort) < 2 or (wort.isupper() and len(wort) < 5) or self.kennt(wort, fach):
            return "ok", []
        v = sorted(w for w in tausche(wort) if self.kennt(w, fach))
        return ("eindeutig" if len(v) == 1 else "mehrdeutig" if v else "unbekannt"), v


def normal(text: str) -> str:
    """LaTeX und Sonderzeichen in einfache Schreibweise."""
    t = re.sub(r"\\[()\[\]]|\$", " ", text)
    t = re.sub(r"\\(?:text|mathrm|mathbf|vec|overline)\s*\{([^{}]*)\}", r"\1", t)
    for _ in range(3):
        t = re.sub(r"\\[dt]?frac\s*\{([^{}]*)\}\s*\{([^{}]*)\}", r"((\1)/(\2))", t)
    t = re.sub(r"\\Delta\s*", "D_", t)
    t = re.sub(r"\\(rho|mu|pi|omega|alpha|lambda)\b", r"\1", t)
    t = re.sub(r"\\(?:cdot|times)", "*", t)
    t = re.sub(r"_\{([^{}]*)\}", r"_\1", t)
    t = re.sub(r"\^\{([^{}]*)\}", r"**\1", t).replace("^", "**")
    for a, b in {**GRIECHISCH, "²": "**2", "³": "**3", "·": "*", "×": "*", "•": "*", "−": "-", "½": "(1/2)", "₀": "_0", "₁": "_1", "₂": "_2"}.items():
        t = t.replace(a, b)
    return re.sub(r"D_\s+", "D_", t)


NAME = r"[A-Za-z]{1,5}(?:_[A-Za-z0-9]{1,4})?"
SEITE = rf"[(\s]*(?:{NAME}|\d+(?:[.,]\d+)?)[)\s]*(?:\*\*\s*\d+[)\s]*)?"
GLEICHUNG = re.compile(rf"(?<![\w])({NAME})\s*=\s*({SEITE}(?:[*/+\-]?{SEITE}){{0,7}})")


def ausdruck(t: str):
    t = re.sub(r"(\d),(\d)", r"\1.\2", t.strip())
    # Direkt oder mit Leerzeichen nebeneinander stehende Faktoren malnehmen.
    t = re.sub(r"(?<=[\w)])\s+(?=[\w(])", "*", t)
    t = re.sub(r"(\d)(?=[A-Za-z(])", r"\1*", t)
    if not re.fullmatch(r"[\w\s*/+().\-]+", t):
        raise ValueError(t)
    namen = {n: sympy.Symbol(n) for n in re.findall(r"[A-Za-z]\w*", t)}
    return sympy.sympify(t, locals=namen)


def gleich(a, b) -> bool:
    """Gleichwertig, auch umgestellt: beide Seiten zusammen unterscheiden sich nur um einen Faktor."""
    za, zb = (sympy.numer(sympy.together(x[0] - x[1])) for x in (a, b))
    if za.free_symbols != zb.free_symbols:
        return False
    return sympy.expand(za - zb) == 0 or sympy.expand(za + zb) == 0 or sympy.simplify(za / zb).is_number


BEKANNT = [tuple(ausdruck(x) for x in f.split("=")) for f in re.split(r"[;\n]", FORMELN) if f.strip()]


def pruefe_formel(links: str, rechts: str):
    """(art, vorschlag); art: ok, uv, einheit, unbekannt, unlesbar"""
    m = re.fullmatch(r"\s*\d+(?:[.,]\d+)?\s*\*?\s*\(*\s*(m\s*\)*\s*/\s*\(*\s*s|km\s*\)*\s*/\s*\(*\s*h|V)\s*\)*\s*", rechts)
    if m:
        soll = EINHEIT[re.sub(r"[\s()]", "", m[1])]
        if links[0] == soll:
            return "ok", ""
        return ("einheit", f"{soll}{links[1:]} = {rechts.strip()}") if links[0] in "uvUV" else ("unbekannt", "")
    try:
        original = ausdruck(links), ausdruck(rechts)
    except Exception:
        return "unlesbar", ""
    if not original[1].free_symbols:
        return "ok", ""
    if any(gleich(original, b) for b in BEKANNT):
        return "ok", ""
    # Nur Größen, deren Name mit u/v beginnt; jede für sich oder zusammen, auch Groß- und Kleinschreibung.
    ganz = f"{links}={rechts}"
    uv = sorted({n for n in re.findall(r"[A-Za-z]\w*", ganz) if re.fullmatch(r"(?:D_)?[uvUV](?:_\w+)?", n)})[:3]
    treffer = []
    for wahl in itertools.product("uvUV", repeat=len(uv)):
        neu = ganz
        for n, w in zip(uv, wahl):
            neu = re.sub(rf"\b{re.escape(n)}\b", re.sub(r"[uvUV]", "§" + w, n, count=1), neu)
        neu = neu.replace("§", "")
        try:
            paar = tuple(ausdruck(x) for x in neu.split("="))
        except Exception:
            continue
        if neu != ganz and any(gleich(paar, b) for b in BEKANNT):
            treffer.append(neu)
    return ("uv", " oder ".join(treffer)) if treffer else ("unbekannt", "")


def formeln(text: str):
    return [(m[0].strip(), *pruefe_formel(m[1], m[2])) for zeile in normal(text).splitlines() for m in GLEICHUNG.finditer(zeile)]


def selbsttest() -> None:
    w, fehler = Woerter(), 0
    faelle = [("uiel", "Deutsch", "eindeutig", ["viel"]), ("viel", "Deutsch", "ok", []), ("Uerständnis", "Deutsch", "eindeutig", ["Verständnis"]),
              ("nvr", "Deutsch", "eindeutig", ["nur"]), ("Geschwindigkeit", "Physik", "ok", []), ("Uersvch", "Physik", "eindeutig", ["Versuch"]),
              ("Hangabtriebskraft", "Physik", "ok", []), ("uous", "Französisch", "eindeutig", ["vous"]), ("trouver", "Französisch", "ok", []),
              ("l'école", "Französisch", "ok", []), ("Xqzpt", "Deutsch", "unbekannt", [])]
    for wort, fach, art, vor in faelle:
        ist = w.pruefe(wort, fach)
        if ist != (art, vor):
            fehler += 1; print("FALSCH", wort, ist)
    for text, art in [("v = s / t", "ok"), ("u = s / t", "uv"), (r"$u = \frac{s}{t}$", "uv"), (r"v = \frac{\Delta s}{\Delta t}", "ok"), ("s = u · t", "uv"),
                      ("s = ½ a t²", "ok"), ("E_kin = 1/2 m u²", "uv"), ("V = R · I", "uv"), ("U = R * I", "ok"), ("u = 5 m/s", "einheit"), ("v = 5 m/s", "ok"),
                      ("t = s / v", "ok"), ("F = m * a", "ok"), ("F = m + a", "unbekannt"), ("v = a t + v_0", "ok"), ("u = a * t + u_0", "uv")]:
        ist = formeln(text)
        if [x[1] for x in ist] != [art]:
            fehler += 1; print("FALSCH", text, "->", ist, "erwartet", art)
    print("Selbsttest:", "alles richtig" if not fehler else f"{fehler} falsch")


def main(ziel: Path, werk: str) -> None:
    from lektuere import aus_formen, aus_liste, begriffe
    from zettel import FAECHER, LESER
    e, w, aus = html.escape, Woerter(), []
    namen = begriffe(werk, lambda x: w.kennt(x, "Deutsch"))
    print(f"{len(namen)} Namen und Begriffe zu: {werk}")
    print("Darunter:", {n: n in namen for n in ("Sezuan", "Shen Te", "Shui Ta", "Mi Tzü", "Wasserverkäufer")})
    print("Deine Beispiele:", {b: aus_liste(b, namen) or aus_formen(b, lambda x: w.kennt(x, "Deutsch")) for b in ("Mi Tzi", "tlingabe", "Wasserverhälter", "Sezvan", "Sezuam", "Suzuan", "Shen Te", "Tisch")})
    dateien = sorted((HIER / "ergebnisse").glob("*.md"))
    for nr, md in enumerate(dateien, 1):
        fach = next(f for f, n in FAECHER.items() if nr in n)
        text = re.search(rf"^## {re.escape(LESER)} \(\d+ s\)\n(.*?)(?=^## \S+:\S+ \(\d+ s\)$|\Z)", md.read_text(encoding="utf-8"), re.M | re.S)[1].strip()
        zahl = {"ok": 0, "lektuere": 0, "form": 0, "eindeutig": 0, "mehrdeutig": 0, "unbekannt": 0}
        ohne = re.sub(r"\$[^$\n]*\$|\\[A-Za-z]+", lambda m: "\0" * len(m[0]), text)  # LaTeX nicht als Wörter prüfen
        teile, pos = [], 0
        treffer = list(WORT.finditer(ohne))
        paar_bis = 0
        for i, m in enumerate(treffer):
            if m.start() < paar_bis:
                continue
            ende, wort = m.end(), m[0]
            art, vor = w.pruefe(wort, fach)
            if fach == "Deutsch":
                n = treffer[i + 1] if i + 1 < len(treffer) else None
                paar = f"{m[0]} {n[0]}" if n and ohne[m.end():n.start()] == " " else ""
                if paar and any(paar in (x, x + "s") for x in namen):
                    art, vor, ende, wort = "ok", [], n.end(), paar
                elif paar and "ok" not in (art, w.pruefe(n[0], fach)[0]) and (x := aus_liste(paar, namen)):
                    art, vor, ende, wort = "lektuere", [x], n.end(), paar
                elif art != "ok" and any(wort in (x, x + "s") or wort in x.split() for x in namen):
                    art, vor = "ok", []
                elif art == "unbekannt" and (x := aus_liste(wort, namen)):
                    art, vor = "lektuere", [x]
            if art == "unbekannt" and (x := aus_formen(wort, lambda y: w.kennt(y, fach))):
                art, vor = "form", [x]
            paar_bis = ende
            zahl[art] += 1
            if art != "ok":
                teile += [e(text[pos:m.start()]), f'<span class="{art}">{e(wort)}{" → " + e(" / ".join(vor)) if vor else ""}</span>']
                pos = ende
        teile.append(e(text[pos:]))
        fs = formeln(text) if fach == "Physik" else []
        fz = {a: sum(x[1] == a for x in fs) for a in ("ok", "uv", "einheit", "unbekannt", "unlesbar")} if fs else {}
        print(f"Seite {nr:2} {fach:12} Wörter {zahl}" + (f"  Formeln {fz}" if fz else ""), flush=True)
        liste = "".join(f'<li><span class="{"eindeutig" if a in ("uv", "einheit") else "" if a == "ok" else "unbekannt"}">{e(f)}{" → " + e(v) if v else ""}</span> ({a})</li>' for f, a, v in fs)
        aus.append(f"<section><h2>Seite {nr} ({fach})</h2><pre>{''.join(teile)}</pre>{'<h3>Formeln</h3><ul>' + liste + '</ul>' if fs else ''}</section>")
    ziel.write_text("""<!doctype html><html lang="de"><meta charset="utf-8"><title>Prüfung</title><style>body{font:16px/1.6 system-ui,sans-serif;max-width:900px;margin:20px auto;background:#f2f2f7;color:#1d1d1f}
section{background:#fff;border-radius:16px;padding:16px;margin-bottom:20px}pre{white-space:pre-wrap;font:inherit}.eindeutig,.form{background:#bdf0c8}.lektuere{background:#bcd9ff}.mehrdeutig{background:#ffe08a}.unbekannt{background:#ffc9c4}</style>
<h1>Prüfung mit Wörterbuch und Formeln</h1><p><span class="eindeutig">grün: Vorschlag aus dem Wörterbuch</span> · <span class="lektuere">blau: Vorschlag aus der Lektüre</span> · <span class="mehrdeutig">gelb: mehrere Möglichkeiten</span> · <span class="unbekannt">rot: unbekannt, bitte ansehen</span></p>""" + "".join(aus), encoding="utf-8")


if __name__ == "__main__":
    selbsttest() if sys.argv[1:] == ["--selbsttest"] else main(Path(sys.argv[1]), sys.argv[2])
