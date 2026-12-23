"""Namen und Begriffe zu einem Werk aus Wikipedia holen und unbekannte Wörter damit abgleichen."""
import json
import re
import urllib.parse
import urllib.request
from collections import Counter

# Buchstabengruppen, die in Handschrift gleich aussehen: gelesen -> gemeint
VERWECHSLUNG = [("tl", "H"), ("fl", "H"), ("rn", "m"), ("m", "rn"), ("cl", "d"), ("ii", "ü"), ("li", "h"), ("ri", "n"), ("i", "ü"), ("ä", "a"), ("a", "ä"), ("u", "ü"), ("o", "ö")]


def begriffe(titel: str, kennt) -> list[str]:
    url = "https://de.wikipedia.org/w/api.php?" + urllib.parse.urlencode(
        {"action": "query", "prop": "extracts", "explaintext": 1, "redirects": 1, "format": "json", "titles": titel})
    anfrage = urllib.request.Request(url, headers={"User-Agent": "lernzettel-test/0.1"})
    with urllib.request.urlopen(anfrage, timeout=20) as a:
        text = next(iter(json.load(a)["query"]["pages"].values())).get("extract", "")
    gross = r"[A-ZÄÖÜ][a-zäöüß]+"
    # Namen: mehrfach vorkommende Großschreibungen, die kein Wörterbuchwort sind, und Paare mit so einem Teil.
    einzeln = Counter(re.findall(rf"\b{gross}\b", text))
    paare = Counter(re.findall(rf"(?=\b({gross} {gross})\b)", text))
    fremd = {w for w in einzeln if not kennt(w)}
    namen = {p for p, n in paare.items() if set(p.split()) <= fremd or (n >= 2 and fremd & set(p.split()))}
    namen |= {w for w, n in einzeln.items() if n >= 2 and (w in fremd or len(w) >= 9)}
    namen |= {w for w in re.findall(rf"\b{gross}\b", titel) if len(w) >= 5}  # Wörter aus dem Titel gehören immer dazu
    return sorted(namen)


def abstand(a: str, b: str) -> int:
    zeile = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        neu = [i]
        for j, y in enumerate(b, 1):
            neu.append(min(zeile[j] + 1, neu[-1] + 1, zeile[j - 1] + (x != y)))
        zeile = neu
    return zeile[-1]


def aus_liste(wort: str, liste: list[str]) -> str | None:
    """Der eine Eintrag, der nah genug liegt; None, wenn keiner oder mehrere gleich nah sind."""
    if any(wort in (n, n + "s") for n in liste):
        return None
    grenze = max(1, len(wort) // 5)
    nah = sorted((abstand(wort.lower(), n.lower()), n) for n in liste if n.count(" ") == wort.count(" ") and abs(len(n) - len(wort)) <= grenze)
    if len(wort) < 5 or not nah or nah[0][0] > grenze or (len(nah) > 1 and nah[1][0] == nah[0][0]):
        return None
    return nah[0][1]


def aus_formen(wort: str, kennt) -> str | None:
    """Bekanntes Wort, das durch genau eine typische Verwechslung entsteht."""
    treffer = {wort[:m.start()] + gut + wort[m.end():] for schlecht, gut in VERWECHSLUNG for m in re.finditer(schlecht, wort)}
    treffer = {t for t in treffer if t[1:] == t[1:].lower() and kennt(t)}
    return treffer.pop() if len(treffer) == 1 else None
