# Verbindung zur KI

Es gibt zwei Wege, einzeln oder zusammen: den eigenen KI-Rechner und einen Cloud-Dienst (Cloudflare oder Mistral). Nur mit Cloud-Dienst antwortet der Chat auf jedem Gerät, auch wenn der PC aus ist.

| Eingerichtet | Heftfotos, ausgefüllte Probearbeiten, abgelesene Seiten, Bilder im Chat | Chat und Korrektur | Quizfragen und Probearbeiten schreiben, genaue Bilder suchen | Alles andere (Tipps, Grafiken, Recherche) |
|---|---|---|---|---|
| nur KI-Rechner | KI-Rechner | KI-Rechner | KI-Rechner | KI-Rechner |
| KI-Rechner und Cloudflare | KI-Rechner | Cloudflare | KI-Rechner; ist er aus, wartet es | KI-Rechner; ist er aus, Cloudflare |
| KI-Rechner und Mistral | KI-Rechner | Mistral | KI-Rechner; ist er aus, wartet es | Mistral |
| nur Cloud-Dienst | geht nicht | Cloud-Dienst | geht nicht | Cloud-Dienst |

Mit `MISTRAL_HEFTE=1` gehen auch Heftfotos in die Cloud, bei beiden Diensten. Sind beide Schlüssel da, gilt Cloudflare.

## Cloudflare (kostenlos)

Es antwortet Gemma 4 26B (Apache 2.0) über Workers AI. Geprüft am 25.12.2026 in den [Vertragsbedingungen](https://www.cloudflare.com/terms/), den [Regeln für KI-Dienste](https://www.cloudflare.com/service-specific-terms-other-terms/#cloudflare-ai-services-acceptable-use-policy), den [Preisen](https://developers.cloudflare.com/workers-ai/platform/pricing/) und den Angaben zum [Datenschutz](https://developers.cloudflare.com/workers-ai/platform/data-usage/):

- Kosten: 10.000 „Neurons“ am Tag sind frei. Im kostenlosen Tarif („Workers Free“) wird danach gesperrt, nicht abgerechnet. Nie auf „Workers Paid“ umstellen, sonst kostet es.
- Menge: Das reicht je nach Länge des Lernzettels für ungefähr 100 bis 200 Fragen am Tag, zusammen für alle. Die Menge beginnt um 0 Uhr UTC neu (1 oder 2 Uhr nachts).
- Eigene Grenze: Die App hört bei geschätzt 9.000 Neurons von selbst auf, also vor dem Ende der kostenlosen Menge. Danach antwortet nur noch der KI-Rechner. Ist er aus, nimmt der Chat bis zum nächsten Tag keine Fragen an; Korrekturen warten. Nachkaufen kann in der App niemand. Andere Programme mit demselben Konto zählt die App nicht mit.
- Admin: Fragen und Korrekturen des Admins beantwortet der KI-Rechner, solange er an ist. So bleibt die Menge den anderen.
- Lernzettel ohne PC: Ist der KI-Rechner aus, erstellt Cloudflare auch Lernzettel zu Themen aus dem Internet, dazu Grafiken und Tipps. Quizfragen und Probearbeiten schreibt nur der KI-Rechner. Ein Thema braucht etwa 500 Neurons (Probelauf mit Gemma 4 12B und kurzen Quellen), bei langen Quellen geschätzt bis 2.500. Ab 4.000 am Tag, Chat und Korrekturen mitgezählt, ist Schluss damit. Der Rest bleibt für Chat und Korrektur. Lernzettel aus Heftfotos warten immer auf den KI-Rechner.
- Alter: Ein Mindestalter für die Nutzer einer App steht dort nicht. Bei Minderjährigen schließen die Eltern den Vertrag.
- Daten: Cloudflare speichert Fragen und Antworten nicht und trainiert nicht damit. Es ist eine Firma aus den USA und rechnet weltweit, nicht nur in der EU. Der Vertrag zur Auftragsverarbeitung gehört dazu.
- Pflicht: Nutzer müssen wissen, dass eine KI antwortet und wohin die Fragen gehen. Das steht im Chat.

**An Cloudflare gehen dann:** Fragen aus dem Chat, das Schulprofil, der Text des Lernzettels, auch wenn er aus Heftseiten entstanden ist, und die Antworten aus Quiz und Probearbeiten zur Korrektur. Ist der KI-Rechner aus, auch Themen, Fachtexte aus dem Internet und fertige Lernzettel, um daraus Lernzettel, Grafiken und Tipps zu machen. Nie Name oder E-Mail-Adresse.

Einrichten: Konto auf https://dash.cloudflare.com/sign-up anlegen, ohne Zahlungsmittel. Dort unter „Workers AI“ → „Use REST API“ den API-Schlüssel erstellen und die Konto-ID kopieren. Beides auf dem Server eintragen, siehe [deploy/README.md](../deploy/README.md).

Geprüft und verworfen: OVHcloud (EU, auch für Privatpersonen, kostet aber und braucht ein Zahlungsmittel). Ohne Schlüssel geht dort nur eine Frage je Modell und Jahr. Groq hat einen kostenlosen Tarif, ist aber erst ab 18 und nicht für Privatpersonen ([Vertrag](https://console.groq.com/docs/legal/services-agreement)). GitHub Models gibt es seit dem 30.07.2026 nicht mehr.

## Mistral

Der Schlüssel steht nur auf dem Server, siehe [deploy/README.md](../deploy/README.md). Fällt Mistral aus oder ist die Tagesgrenze erreicht, warten Aufträge und Fragen. Ist das Guthaben aufgebraucht, übernimmt der eigene KI-Rechner, und die App versucht Mistral jede Stunde wieder. Kurze Störungen versucht die App dreimal.

**An Mistral gehen dann:** Fragen aus dem Chat, das Schulprofil (Bundesland, Schulart, Klasse, Thema), der Text der Lernzettel, auch wenn er aus Heftseiten entstanden ist, und die Antworten aus Quiz und Probearbeiten. Nie Name oder E-Mail-Adresse.

**Vor dem Einschalten klären:**

- Kosten: Mistral rechnet nach Token ab. Preise ändern sich, vorher auf https://mistral.ai/pricing nachsehen und dort zusätzlich ein Ausgabenlimit setzen. Die Tagesgrenze der App begrenzt nur Token.
- Training: Im kostenlosen Tarif darf Mistral Eingaben zum Training nutzen. In den Einstellungen abschalten.
- Vertrag: Die Schnittstelle ist in der EU nur für Geschäftskunden gedacht, nicht für Privatpersonen ([Regeln](https://legal.mistral.ai/terms/eu-consumers-terms-of-service), Stand 25.12.2026).
- Alter: Mistral verlangt ein Mindestalter und bei Minderjährigen die Zustimmung der Eltern. Wer die App für Mitschüler betreibt, muss sie einholen und mit Mistral einen Vertrag zur Auftragsverarbeitung schließen.

## Claude

Unter „Verwaltung“ → „KI“ legt der Admin fest, wer alle neuen Lernzettel schreibt: lokale KI, Claude Sonnet oder Claude Opus. Voreingestellt ist die lokale KI. Der ai-connector startet dafür Claude Code auf dem eigenen PC, mit dem Claude-Konto, das dort angemeldet ist. Ein API-Schlüssel ist nicht nötig.

- **Voraussetzung:** Der PC ist an und verbunden, Claude Code ist installiert und angemeldet (`claude auth login`). Ist der PC aus oder das Limit des Abos erreicht, wartet der Auftrag. Kein anderer Dienst springt ein.
- **Kosten:** Es zählt zum Limit des Abos, zusammen mit allem, was man sonst mit Claude macht. Sind im Claude-Konto zusätzliche Nutzungsguthaben eingeschaltet, kann es darüber hinaus Geld kosten.
- **An Anthropic gehen dann:** Themen, Fach, Klasse, Schulart, Texte aus dem Internet, der abgelesene Text der eigenen Aufschriebe und der daraus entstehende Lernzettel, auch für die Grafiken. Nie Fotos, Material von Mitschülern, Fragen aus dem Chat, Antworten, Namen oder E-Mail-Adressen. Fotos liest und Seiten ordnet zu nur der eigene KI-Rechner. Er schreibt auch Themen, zu denen Seiten aus einer Anfrage von Mitschülern gehören. Ob Anthropic mit den Texten trainiert, stellt man im Claude-Konto unter „Datenschutz“ ein.
- Die ersten Fragen gehören zum Lernzettel und kommen mit ihm. Weitere Quizfragen, Tipps und Probearbeiten schreibt die übrige KI wie in der Tabelle oben.
- **Tagesgrenze:** höchstens 10 Lernzettel mit Claude in 24 Stunden (`CLAUDE_JE_TAG`). Dazu stoppt die App nach 800 Anfragen in 24 Stunden, falls ein Fehler immer wieder fragt. Danach geht es von selbst weiter.
- **Nur für den Admin:** Ein Abo gilt für die eigene Nutzung. Mitschüler können Claude deshalb nicht auslösen, und Chat und Korrekturen benutzen es nicht ([Regeln](https://code.claude.com/docs/en/legal-and-compliance)). Der ai-connector lässt Claude Code außerdem nur auf dem PC der Person laufen, der auch das App-Token gehört.
- **Sicherheit:** Fremde Internetseiten könnten Anweisungen an die KI enthalten. `verbinden.ps1` und `lokal.sh` legen deshalb `agents.json` an: Claude Code darf weder Dateien lesen noch Befehle ausführen oder ins Internet.
- Claude Code bewahrt Verläufe eine Zeit lang auf dem PC auf, im Ordner des Workers unter `agents`.

Einrichten oder nach einer Änderung: `make ki-verbinden`.

## KI im Browser

Der Knopf „Ohne PC“ im Chat startet am PC oder Laptop eine kleine KI im Browser ([`geraet-ki.js`](../frontend/oeffentlich/geraet-ki.js), Regeln in `gemeinsam/src/geraet.rs`).

- WebLLM 0.2.89 und Qwen3.5-2B stehen unter Apache 2.0. `make geraet-ki` lädt Bibliothek und Rechenprogramm mit Prüfsumme, ausgeliefert werden sie vom eigenen Server. Die Modelldateien (1,1 GB) lädt der Browser einmal von Hugging Face. Dort sieht man die IP-Adresse, aber keine Fragen.
- Nötig sind Chrome oder Edge mit WebGPU und mindestens 8 GB Arbeitsspeicher.
- Test am 25.12.2026 mit 17 Fragen zu zwei erfundenen Lernzetteln: Qwen3.5-2B antwortete brauchbar, alle vier Fangfragen fing die Prüfung ab. Einzelne Antworten sind trotzdem schief.
- Durchgefallen: Qwen3.5-0.8B, Gemma 3 1B, Llama 3.2 1B und Qwen2.5-1.5B erfinden zu viel. Deshalb gibt es am Handy keine KI, sondern nur die passenden Stellen. Vor einem Wechsel des Modells wieder mit Fangfragen testen.

## Eigene Konten der Mitschüler

Unter „Ohne PC“ lässt sich die Frage samt Lernzettel auch kopieren und in Gemini, ChatGPT oder Mistral einfügen. Die Antwort kopiert man dort und fügt sie im Chat ein. Konten direkt zu verbinden, scheidet aus (Stand 25.12.2026):

| Dienst | Warum nicht |
|---|---|
| Gemini API | erst ab 18, auch keine Apps, die Jüngere wahrscheinlich nutzen ([Regeln](https://aistudio.google.com/docs/terms)), bei Google Cloud ebenso ([Regeln](https://cloud.google.com/terms/service-terms)) |
| Mistral mit eigenem Schlüssel | Schnittstelle in der EU nur für Geschäftskunden ([Regeln](https://legal.mistral.ai/terms/eu-consumers-terms-of-service)), im kostenlosen Tarif gesperrt ([Doku](https://docs.mistral.ai/admin/billing-usage/usage-limits)) |
| Mit ChatGPT anmelden | nur mit Abo, für Apps auf einem Server nur auf Anfrage ([Doku](https://developers.openai.com/siwc/token-sharing-open-source)) |
| OpenRouter | erst ab 18 ([Regeln](https://openrouter.ai/terms)) |
| Hugging Face | ab 13, aber ohne kostenloses Guthaben ([Preise](https://huggingface.co/docs/inference-providers/pricing)) |

## Eigener KI-Rechner

Der vServer ist zu klein für ein KI-Modell. Es läuft mit Ollama auf dem Windows-PC, der ai-connector vermittelt:

```
Lern-O-Mat  →  ai-connector-Server  ←  Worker  →  Ollama
(vServer)      (vServer)               (PC)        (PC)
```

1. Der Worker auf dem PC baut die Verbindung zu `https://ki.apps.diefranks.eu` auf und hält sie. Am Router ist nichts zu öffnen.
2. Der Lern-O-Mat fragt den ai-connector über `127.0.0.1:3009`. Der reicht die Frage durch die offene Verbindung an den PC.
3. Die Antwort kommt denselben Weg zurück. Danach löscht der Lern-O-Mat Auftrag und Bilder.

Ist der PC aus, warten Aufträge und Fragen. Heftseiten gehen nur über den eigenen vServer zum eigenen PC, außer `MISTRAL_HEFTE=1` ist gesetzt oder Claude schreibt (siehe oben).

## PC verbinden

Nötig sind Windows und ein laufendes Ollama.

1. Auf dem PC das Skript starten. In WSL, im Ordner des Repos:

   ```sh
   make ki-verbinden
   ```

   Oder in PowerShell, im Ordner mit der Datei:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\verbinden.ps1
   ```

2. Fragt es nach einem Code: im Lern-O-Mat „Verwaltung“ → „KI“ → „PC verbinden“ öffnen und den Code eintippen. Er gilt 10 Minuten und nur einmal. Fragt es nicht, den Code gleich mitgeben: `make ki-verbinden CODE=ABCD-EFGH`.

Ein Passwort oder SSH braucht man dafür nicht. Der Lern-O-Mat prüft den Code und holt den Zugang beim ai-connector auf demselben Server. Verbindet sich ein PC mit demselben Namen neu, gilt sein alter Zugang nicht mehr.

[`ki/verbinden.ps1`](../ki/verbinden.ps1) prüft Ollama und legt bei Bedarf das Modell an, holt ein eigenes Token für den PC, lädt den Worker vom vServer, richtet den Autostart ein und wartet auf die Verbindung. Das Skript braucht nur diese eine Datei und lässt sich beliebig oft ausführen.

| In WSL | In PowerShell | Zweck |
|---|---|---|
| `make ki-verbinden` | `verbinden.ps1` | verbinden oder reparieren |
| `make ki-verbinden ARGS=-Status` | `verbinden.ps1 -Status` | zeigen, was läuft |
| `make ki-verbinden ARGS=-Neu` | `verbinden.ps1 -Neu` | Worker aktualisieren, neues Token |
| `make ki-verbinden ARGS=-Trennen` | `verbinden.ps1 -Trennen` | Autostart, Token und Zugang entfernen |

## Zugänge

| Was | Wo | Wofür |
|---|---|---|
| Passwort | vServer, `/etc/ai-connector/ai-connector.env` | nur für den Notfall, Anmeldung in der Konsole |
| App-Token und Geräte-Token | vServer, `/etc/lern-o-mat/ki.env` | Lern-O-Mat fragt die KI und löscht Bilder |
| Worker-Token | PC, `%LOCALAPPDATA%\lern-o-mat-ki\vserver\worker-lern-o-mat.json` | der PC meldet sich beim vServer |

Keiner davon gehört ins Repo. Geht der PC verloren, im Lern-O-Mat unter „Verwaltung“ → „KI“ auf „Entfernen“ tippen.

### Konsole aus dem Internet nehmen

Einmal nötig, von einer Person mit vollem Zugang zum vServer. Reihenfolge:

1. Die neue Fassung des Lern-O-Mat ist online (`make deploy`).
2. `make ki-server-zu`. Der Befehl prüft zuerst, ob „PC verbinden“ online ist, tauscht dann nur die Route und testet sie. Klappt etwas nicht, gilt wieder die alte. Verbundene PCs müssen sich nicht neu anmelden.
3. Das Passwort erneuern, weil es bisher im Internet nutzbar war:

   ```sh
   ssh vServer 'umask 077; printf "MLXLAB_PASSWORD=%s\n" "$(python3 -c "import secrets; print(secrets.token_urlsafe(24))")" > /etc/ai-connector/ai-connector.env && systemctl restart ai-connector'
   ```

Danach sind von außen nur noch die Verbindung des Workers und das Programm dafür erreichbar, beides mit Worker-Token. In die Konsole kommt man im Notfall nur über den Server: `ssh -L 3009:127.0.0.1:3009 vServer`, dann `http://localhost:3009/console/` öffnen, Name `admin`.

## Wenn es nicht geht

| Anzeige | Abhilfe |
|---|---|
| Im Lern-O-Mat: „Der KI-Rechner ist aus“ | PC und Ollama starten, dann `-Status` |
| „Der KI-Server ist nicht erreichbar“ | `make ki-server-status`, `make ki-server-logs` |
| „Der KI-Server lehnt den Zugang ab“ | Auf dem vServer `/etc/lern-o-mat/ki.env` löschen, dann `make ki-server-deploy` |
| Beim Erstellen mit Claude gehen auf dem PC ständig Fenster auf | Einmal `make ki-verbinden` ausführen, ein Code ist nicht nötig. Danach läuft alles unsichtbar |
| „Der Server kennt diesen PC nicht“ | Skript noch einmal ohne Zusatz ausführen, mit neuem Code |
| „Der Code stimmt nicht oder ist abgelaufen“ | In der App „Neuer Code“. Es gilt immer nur der letzte |

Der Server selbst wird mit `make ki-server-deploy` eingerichtet, siehe [deploy/README.md](../deploy/README.md). `ki/lokal.sh` ist etwas anderes: ein eigener ai-connector auf dem PC zum Entwickeln. Beide dürfen gleichzeitig laufen.
