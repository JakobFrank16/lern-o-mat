"""Musterkatalog (ki/muster.json) prüfen und docs/muster.md daraus schreiben.
  python3 ki/muster.py        Katalog prüfen
  python3 ki/muster.py doku   docs/muster.md neu schreiben
Auswählen, ausfüllen und prüfen: backend/src/muster.rs. Mit der lokalen KI ausprobieren: siehe `muster_ausprobieren` dort.
"""
import json, sys
from pathlib import Path

KATALOG = json.loads((Path(__file__).parent / "muster.json").read_text())
MUSTER = {m["id"]: m for m in KATALOG["muster"]}


def inhalte(fach):
    l = KATALOG["faecher"].get(fach, KATALOG["faecher"]["*"])
    return KATALOG["faecher"][l] if isinstance(l, str) else l


def pruefe_katalog():
    """Felder und Beispiele prüft der Test `katalog_ist_in_ordnung` in Rust."""
    aus, q = [], KATALOG["quellen"]
    benutzt = set(KATALOG["immer"] + KATALOG["in_jedem_fach"])
    if len(MUSTER) != len(KATALOG["muster"]): aus.append("Kennung doppelt")
    for fach in KATALOG["faecher"]:
        benutzt |= {i for e in inhalte(fach) for i in e["muster"]}
        aus += [f"{fach}: unbekanntes Muster {i}" for e in inhalte(fach) for i in e["muster"] if i not in MUSTER]
    aus += [f"{i} gehört zu keinem Fach" for i in MUSTER if i not in benutzt]
    for i, m in MUSTER.items():
        if m["beleg"]["stufe"] not in KATALOG["belegstufen"]: aus.append(f"{i}: Belegstufe")
        if m["beleg"]["stufe"] != "schwach" and not m["beleg"]["quellen"]: aus.append(f"{i}: Beleg ohne Quelle")
        aus += [f"{i}: Quelle {x} fehlt" for x in m["beleg"]["quellen"] if x not in q]
    return aus


def doku():
    q = lambda l: ", ".join(f"[{KATALOG['quellen'][x][0]}]({KATALOG['quellen'][x][1]})" for x in l)
    name = lambda i: f"[{MUSTER[i]['name']}](#{i})"
    z = [(Path(__file__).parent / "muster-kopf.md").read_text().rstrip(), "", "## Was wo passt", ""]
    for fach, l in KATALOG["faecher"].items():
        if isinstance(l, str): continue
        gleich = [f for f, x in KATALOG["faecher"].items() if x == fach]
        z += [f"**{'Jedes andere Fach' if fach == '*' else ', '.join([fach] + gleich)}**", "", "| Inhalt | Muster, das passendste zuerst |", "|---|---|"]
        z += [f"| {e['inhalt']} | {', '.join(map(name, e['muster']))} |" for e in l] + [""]
    z += ["Überall am Ende: " + ", ".join(map(name, KATALOG["immer"])) + ". In jedem Fach wählbar: " + ", ".join(map(name, KATALOG["in_jedem_fach"])) + ".", "", "## Die Muster", ""]
    for i, m in MUSTER.items():
        z += [f'### <a id="{i}"></a>{m["name"]}', "", f"- **Nimm es, wenn** {m['nimm_wenn']}.", f"- **Nicht:** {m['nicht_wenn']}", f"- **Regeln:** {m['regeln']}", f"- **Danach:** {m['danach']}",
              f"- **Beleg, {m['beleg']['stufe']}:** {m['beleg']['text']}" + (f" ({q(m['beleg']['quellen'])})" if m["beleg"]["quellen"] else ""), ""]
    (Path(__file__).parent.parent / "docs/muster.md").write_text("\n".join(z).rstrip() + "\n")


if __name__ == "__main__":
    f = pruefe_katalog()
    print("\n".join(f) or f"Katalog in Ordnung: {len(MUSTER)} Muster, {len(KATALOG['faecher']) - 1} Fächer")
    if f: sys.exit(1)
    if sys.argv[1:2] == ["doku"]: doku()
