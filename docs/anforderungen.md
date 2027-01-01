# Lern-O-Mat: Anforderungen

Stand: 25.12.2026. Version 1 ist mit dem Auftraggeber abgestimmt, die Erweiterung (Gruppen, Anfragen, Mistral, Recherche) folgt seinem Auftrag vom 24.12.2026, die Lernzettel-Anfragen dem vom 26.12.2026.

## Personen und Zugang

- Ein Admin erstellt als Einziger Lernzettel, am PC oder iPhone 16.
- Mitschüler lernen mit freigegebenen Zetteln. Anmeldung über einen Einladungslink (7 Tage gültig, höchstens 35 Personen, sperrbar) mit Name oder Spitzname und Passwort, ohne E-Mail.
- Ohne Link fragt man selbst Zugang an: Name, E-Mail, Passwort, Schule. Bis der Admin zustimmt, geht nichts. Eine Ablehnung löscht die Angaben. Ob eine E-Mail-Adresse schon bekannt ist, verrät die App nicht: Die Anfrage läuft dann gleich ab, kommt aber ohne Adresse und mit einem Hinweis beim Admin an. Dass eine Anfrage noch offen ist, meldet die Anmeldung nur mit dem Namen, nicht mit der Adresse.
- Der Admin kann Konten sperren. Das wirkt sofort, auch auf laufende Anmeldungen.
- **Zettel freigeben:** Der Admin hält einen Lernzettel länger gedrückt (am PC auch Rechtsklick), überall, wo er in einer Liste steht: im Fach unter „Zettel“, bei der Wahl eines Lernzettels im Fach und in der Suche. Auf der Startseite hält er die Kachel des Fachs; hat es mehrere Lernzettel, wählt er dort erst einen. Auf der Startseite und im Fach steht ein Hinweis darauf. Dann wählt er Personen, Personengruppen oder beides. Vor dem Speichern zeigt eine Übersicht, wer Zugriff bekommt und wer ihn verliert. Freigegeben wird der ganze Zettel mit Quiz und Probearbeiten, danach **ausschließlich** für diese Personen: „Für alle“, Links und einzelne Teile enden für diesen Zettel.
- **Eine Freigabe hält ihre Empfänger fest.** Gruppen werden beim Freigeben in ihre Mitglieder aufgelöst. Wer später in eine Gruppe kommt, sieht Freigegebenes nicht von selbst; wer sie verlässt, behält es, auch wenn die Gruppe gelöscht wird. Ändern lässt sich das nur mit „Freigabe bearbeiten“. Die Rechteprüfung sieht nur auf die Empfängerliste, nie auf die Gruppe. Jede Person steht darin höchstens einmal. Das gilt auch für Freigaben einzelner Teile.
- Zu jeder Freigabe zeigt die App Personen, Herkunft (Gruppe, einzeln, Link), Datum und ob sie bearbeitet wurde, in der Zettelliste den Status. Zurücknehmen beendet jeden Zugriff sofort, löscht aber nicht den Zettel.
- **Wer einen Zettel neu bekommt, fängt bei null an**, auch wenn er ihn früher schon hatte. Beim erneuten Freigeben werden Karten, Quiz, Lernpfad, Lesestand, Lesezeichen, Probearbeiten und Noten dieser Person zu diesem Zettel endgültig gelöscht. Das gilt für jeden Weg: ausgewählte Personen, einzelne Teile, Link und „Für alle“. Wer durchgehend wenigstens einen Teil sieht, behält alles. Gespräche bleiben, ebenso Arbeiten eines Lernpfads über mehrere Zettel. Ob es etwas zu löschen gab, erfährt der Admin nicht.
- **Personengruppen** legt der Admin in der Verwaltung an. Eine Person darf in mehreren sein.
- **Einzelne Teile:** Der Admin kann Lernzettel, Quiz und jede Probearbeit auch einzeln je Gruppe freigeben und einzeln zurücknehmen. Beides gilt sofort. Es gibt nur ein Original, keine Kopien. Eine Übersicht zeigt je Freigabe Material, Gruppe, Personen und Datum.
- Wer nur Teile sieht, bekommt auch über die Schnittstelle, im Chat und in der Datei nur diese. Der Lernpfad braucht Lernzettel und Quiz.
- E-Mails (neue Anfrage, freigeschaltet, Neues zu Lernzettel-Anfragen) verschickt die App nur, wenn ein Postausgang eingerichtet ist.
- Beim Link wählt der Admin, welche Lernzettel er freigibt. Die Auswahl lässt sich später ändern und gilt sofort für alle, die den Link benutzt haben. Wer schon ein Konto hat, schaltet mit dem Link weitere Zettel frei. Ein gesperrter Link nimmt niemanden mehr auf, bestehende Freigaben bleiben.
- Zusätzlich kann der Admin einen Zettel für alle Konten freigeben.
- Passwort vergessen: Der Admin erzeugt einen einmaligen Link.
- Beim Eintippen ist das Passwort verdeckt. Das Auge im Feld macht es lesbar.
- **Anmelden mit Code (Wunsch vom 26.12.2026):** Der Admin kann unter „Profil“ eine Authenticator-App einrichten. Dann braucht er zum Anmelden Passwort und 6 Ziffern, die alle 30 Sekunden wechseln. Einschalten geht nur mit Passwort und einem ersten richtigen Code; andere Geräte werden dabei abgemeldet. Dazu gibt es 8 Ersatzcodes, einmal angezeigt und einmal gültig. Auch ein Link für ein neues Passwort verlangt den Code. Höchstens 6 Versuche in 5 Minuten.

## Lernzettel erstellen

- Eingaben: Bundesland, Schulart, **Klassenstufe**, **Fach**, Themen (getippt oder als Foto einer Themenliste), Umfang, Fotos der Aufschriebe.
- Maßstab ist der Bildungsplan. Selbst lesen kann die App nur den für Baden-Württemberg; für andere Länder sagt sie das und nutzt nur Fachquellen.
- **Themen (Wunsch vom 31.12.2026):** Die App ordnet nicht ganze Seiten nach Stichwort zu, sondern schaut, worum es in jedem Abschnitt geht. Eine Seite kann so zu mehreren Themen gehören, ein Abschnitt gehört zu genau einem. Fachwörter daraus schlägt sie bei Wikipedia nach, um zu sehen, wozu der Stoff gehört.
  - **Vorgegeben** (z. B. Liste der Lehrkraft, getippt oder fotografiert): Nur diese Themen kommen in den Lernzettel, mit ihrem Namen. Die App sagt, welche Stellen auf welcher Seite übrig sind und zu welchen Themen nichts in den Aufschrieben steht.
  - **Nicht vorgegeben:** Die App findet die Themen selbst. Sehr große teilt sie in Kapitel.
  - **Kein Thema doppelt** in einem Lernzettel, auch nicht unter anderem Namen (Fotosynthese und Photosynthese). Jedes Kapitel weiß beim Schreiben, welche es sonst gibt, damit nichts zweimal erklärt wird. Andere Lernzettel zählen nicht: Jeder entsteht neu, egal was es schon gibt.
  - **Alles läuft von allein, nur den abgelesenen Text prüft der Admin.** Nachgefragt wird sonst nur, wenn zu keinem Thema etwas da ist.
- Keine Begrenzung der Fotoanzahl. Die App verkleinert die Fotos, lädt sie einzeln hoch und liest sie nacheinander ab.
- Den Umfang (kurz, mittel, ausführlich) stellt man mit einem Regler ein, durch Ziehen mit Finger oder Maus, Antippen oder Pfeiltasten.
- Ein Schalter fragt: **„Zusätzlich zu meinen Aufschrieben Informationen aus dem Internet nutzen?“** (Wunsch vom 26.12.2026)
  - **Nein:** Nur was im Heft steht. Ohne Fotos oder abgelesene Seiten geht es nicht weiter, Themen ohne passende Aufschriebe fehlen im Zettel und werden gemeldet. Nachgeschlagen wird auch hier, aber nur zum Zuordnen, in den Zettel kommt davon nichts.
  - **Ja:** Die Aufschriebe gehen vor. Dazu sucht die App zu jedem Thema im Bildungsplan und auf festgelegten Fachseiten, die KI wählt aus und schreibt daraus. Wikipedia nimmt sie nur, wenn sich dort nichts findet, und kennzeichnet das. Fotos kann man weglassen, dann sind Themen Pflicht und alles kommt aus dem Internet. Findet sich nichts Passendes, wird das Thema gemeldet statt erfunden.
  - Ins Internet gehen nur Suchbegriffe aus Thema, Fach, Klasse und Werk und einzelne Fachwörter aus den Aufschrieben (höchstens 4 Wörter, keine Namen von Leuten in der App), nie Sätze. Aus Seiten von Mitschülern schlägt sie keine Wörter nach, nur das gefundene Thema. Kapitel aus dem Internet tragen einen Hinweis und ihre Quellen (CC BY-SA verlangt das).
- **Recherche** ist ein eigener Schritt vor dem Schreiben, auf Wunsch auch bei eigenen Aufschrieben:
  - Die gültige Fassung des Bildungsplans für Klasse und Schuljahr liest die App aus der Tabelle des Ministeriums. Steht ein Fach dort nicht, sagt sie „Fassung nicht geprüft“.
  - Der Text aus dem Heft bleibt Grundlage. Widersprüche zu Fachquellen werden nur gezeigt, was laut Bildungsplan fehlt, erscheint als Empfehlung im Wortlaut des Plans.
  - Quellen stehen mit Titel, Herausgeber, Adresse, Datum (wenn angegeben), Abrufdatum und Fassung am Kapitel.
  - Webseiten gelten als fremder Text: nur erlaubte Adressen, keine Anweisungen daraus.
- Der Admin kann Lernzettel, Quizfragen und Probearbeiten ändern. Das gilt sofort für alle. Je Kapitel bleiben die letzten 20 Fassungen. Sind die Stichpunkte zu knapp oder zu lang, schreibt die KI sie auf Knopfdruck je Thema ausführlicher oder kürzer. Mehr Einzelheiten kommen aus dem Heft (dann nur der eigene KI-Rechner), den Internet-Quellen und dem Zettel selbst, nichts wird erfunden. Quiz, Grafiken, Tabellen und Fortschritt bleiben. Gibt der Lernstoff nicht mehr her, bleibt alles, und die App sagt es. Hat jemand eine Probearbeit begonnen, bleiben Zahl und Punkte der Aufgaben fest.
- Den abgelesenen Text prüft der Admin immer, bevor es weitergeht (Wunsch vom 31.12.2026).
- Aufträge laufen im Hintergrund und warten, wenn der KI-Rechner aus ist. Sie lassen sich jederzeit abbrechen: Die KI hört dann sofort auf, fertige Teile bleiben.
- Pro Fach gibt es einen Ordner mit Lernzetteln und abgelesenem Text. Fotos werden nach dem Ablesen gelöscht, auf dem KI-Rechner samt Verlauf nach spätestens 24 Stunden.

### Plausibilitätsprüfung

Lokale Modelle verlesen vor allem Namen und Fachbegriffe, seltener u und v. Nach dem Ablesen wird der Text deshalb geprüft, in der Sprache des Fachs:

1. **Wörterbuch:** Unbekannte Wörter markieren. Ergibt der Tausch ähnlich aussehender Buchstaben (u/v, tl/H, rn/m) ein bekanntes Wort, dieses vorschlagen.
2. **Fachbegriffe:** Liste je Fach und Klassenstufe, damit Fachwörter nicht als Fehler gelten.
3. **Lektüre:** Bei Deutsch und Fremdsprachen gibt der Admin das Werk an. Die App sucht Figuren und Begriffe dazu (nur der Titel geht ins Internet), der Admin ergänzt fehlende Namen, und unbekannte Wörter werden damit abgeglichen.
4. **Formeln:** Mit einer Formelsammlung je Fach und Klassenstufe vergleichen, einschließlich Formelzeichen (v Geschwindigkeit, U Spannung) und Einheiten. Eine unbekannte Formel gilt nicht als falsch: Die App fragt nach, und bestätigte Formeln kommen in die Sammlung.
5. **Zusammenhang:** Das Sprachmodell bewertet nur die markierten Stellen.

Eindeutige Fälle werden berichtigt und sichtbar gekennzeichnet, unklare dem Admin vorgelegt. Nichts wird unbemerkt geändert.

## Lernzettel-Anfragen

- Mitschüler können sich Lernzettel **wünschen**, erstellen und freigeben kann sie nur der Admin. Das prüft der Server bei jedem Aufruf.
- Eine Anfrage hat Titel, Fach und Beschreibung, freiwillig Klasse oder Kurs, Material und eine Nachricht. Material sind Fotos oder PDFs (vom Gerät in Bilder zerlegt), höchstens 20 Seiten auf einmal und 60 am Tag. Word-Dateien nimmt die App nicht.
- Höchstens 5 neue Anfragen am Tag und 10 offene je Person, 6 Nachrichten in der Minute und 60 am Tag.
- Jede Anfrage hat einen eigenen Verlauf zwischen der Person und dem Admin. Es gibt keinen gemeinsamen Chat: Fremde Anfragen, Nachrichten und Bilder sind für andere nicht vorhanden (404).
- Stände: Neu eingereicht, Wird geprüft, Angenommen, In Bearbeitung, Fertiggestellt, Abgelehnt. Ändern kann sie nur der Admin. Jede Änderung steht im Verlauf.
- Der Admin sieht alle Anfragen in der Verwaltung, Neues hervorgehoben, und filtert nach Fach, Person und Stand.
- **Erstellen aus einer Anfrage** öffnet das übliche Formular. Fach, Klasse und Themen sind eingetragen (Titel, je Stichpunkt der Beschreibung ein Thema), die Beschreibung steht daneben. An die KI geht nur, was im Formular steht. Das Material wird auf Wunsch als Seiten übernommen und behandelt wie Heftfotos: nur an den eigenen KI-Rechner.
- **Verknüpfen:** Der Admin verbindet den fertigen Lernzettel mit der Anfrage, auch einen schon vorhandenen. Sie ist dann „Fertiggestellt“. Verknüpfen gibt nichts frei, das bleibt bei der üblichen Freigabe. Titel und Link sieht die Person erst, wenn der Zettel für sie freigegeben ist, und erfährt auch das.
- **Neuigkeiten** zeigt die Glocke oben mit einer Zahl. Mitschüler: Anfrage eingegangen, Antwort, neuer Stand, Lernzettel fertig, freigegeben. Admin: neue Anfragen und Nachrichten. Die App fragt jede halbe Minute nach, im offenen Verlauf alle 6 Sekunden. Ist die App zu, kommt höchstens eine E-Mail, ohne Inhalt und nur mit Postausgang.
- **Erledigte Anfragen löscht die App von selbst** (Wunsch vom 31.12.2026), fertige und abgelehnte, mit Verlauf, Material und Neuigkeit: sobald die Person alles gelesen hat und den verknüpften Lernzettel sehen darf und auch der Admin nichts Ungelesenes mehr hat, spätestens 7 Tage nach dem letzten Eintrag. In der ersten Stunde nach der letzten Änderung passiert nichts. Der Lernzettel bleibt. Offene Anfragen bleiben, bis das Konto gelöscht wird. Material verschwindet spätestens 7 Tage nach dem Abschluss, nie abgeschicktes nach einem Tag.
- In die Vorschau kommen keine Anfragen.

## Lernen

- **Drei Wege, die zusammengehören:** Der Lernpfad baut Wissen auf, das Quiz prüft es, die Probearbeit übt den Ernstfall. Alle drei schreiben in denselben Lernstand.

- Ein Auftrag ergibt **einen** Lernzettel. Seine Themen sind Abschnitte darin; Quiz, Probearbeiten, Freigabe und Datei gelten für den ganzen Zettel.
- Der Lernzettel zeigt zuerst nur das Wichtige: Überblick, Bilder und Grafiken, das Wichtigste, die passenden Darstellungen und Begriffe als Tabelle. „Schritt für Schritt erklärt“ und „Quellen und Hinweise“ öffnen sich erst beim Antippen, erkennbar am „i“. Was offen ist, darf nichts Wichtiges verschweigen: Die Herkunft (Heft, Internet, Wissen der KI) steht immer da.
- **Aufbau wie von Hand:** „Das Wichtigste“ folgt den eigenen Lernzetteln des Auftraggebers: nummerierte Überschriften mit Textmarker, je Fach eine Farbe, knappe Stichpunkte mit fettem Stichwort und einer Ebene Unterpunkte, Fachwörter fett und gleich in Klammern erklärt, Formeln in Rot mit Bruchstrich, „Merke“ und „Achtung“ hervorgehoben. In Sprachen kommen Formen in eine Tabelle; die App übernimmt nur Formen, die im Lernstoff stehen. Gespeichert ist es als einfacher Text (`gemeinsam/src/stichpunkte.rs`), den der Admin beim Bearbeiten sieht. Ältere Lernzettel bleiben eine schlichte Liste.
- Eine Mindmap aus den Begriffen zeichnet die App ohne KI, wenn es genug Begriffe und sonst höchstens eine Darstellung gibt.
- **Muster (Wunsch vom 27.12.2026):** Je Thema stellt die KI den Stoff mit bis zu 3 Mustern aus dem Katalog dar, zum Beispiel Wirkungsgefüge, Kreislauf, vorgerechnete Aufgabe oder Textdeutung. Welche zu welchem Fach gehören und warum, steht in [muster.md](muster.md). Das Thema entscheidet, die Muster sind nur Vorschläge: Passt keines, wird einfach erklärt. Sie stehen nach „Das Wichtigste“ und in der Station beim passenden Konzept.
  - Die KI liefert nur Daten, die App zeichnet. Zahlen, Zitate und Namen vergleicht das Programm mit dem Text, danach prüft die KI jeden Pfeil und jede Aussage einzeln. Unbelegtes fällt weg.
  - Dazu höchstens 2 Diagramme (Säulen, Linien, Schaubild einer Funktion, Kräfte), wenn Zahlen im Text stehen, und 3 Beispiele. Beispiele zur Lektüre dürfen keine Figuren nennen, weil das Modell sonst Szenen erfindet.
  - „Frag dich selbst“ am Ende nimmt Fragen aus dem geprüften Quiz.
- **Genaue Bilder (Wunsch vom 27.12.2026):** Muss man etwas genau sehen, etwa Herz, Auge, Zelle oder Motor, holt die App bis zu 2 fertige Bilder je Thema aus Wikipedia. Sie kommen zu den Mustern dazu.
  - Nur freie Lizenzen (CC BY, CC BY-SA, CC0, gemeinfrei). Urheber, Lizenz und Quelle stehen immer am Bild.
  - Ins Internet gehen nur Suchwörter aus Thema, Fach und Klasse. Jedes Bild sieht sich zuerst der eigene KI-Rechner an, nie ein Cloud-Dienst. Ist er aus, wartet der Auftrag, der Zettel ist trotzdem schon zu lesen.
  - Beschriftungen müssen deutsch sein oder Nummern mit deutscher Erklärung. Bilder ohne Schrift gehen auch.
  - Die App speichert die Bilder selbst. Sehen kann sie nur, wer den Lernzettel lesen oder damit üben darf.
  - Ein eigener Schalter fragt: **„Bilder aus dem Internet zur Veranschaulichung zeigen?“** (Wunsch vom 27.12.2026). Er steht am Anfang auf Ja und hängt nicht am Schalter für Informationen: Auch ein Lernzettel nur aus Aufschrieben kann Bilder haben. Infos bringt das Bild nicht in den Text, die Erklärung daneben muss im Lernzettel belegt sein. Ältere Zettel bekommen Bilder erst, wenn der Admin die Darstellungen neu erstellen lässt.
  - **Anderes Bild (Wunsch vom 27.12.2026):** Gefällt dem Admin ein Bild nicht, sucht die App ein anderes und merkt sich, welches nicht passte. Findet sie keins, bleibt das alte, und das steht dann da.
  - **Eigene Bilder und Zeichnungen (Wunsch vom 27.12.2026):** Der Admin kann ein eigenes Bild nehmen oder auf einem Foto vom Heft ein Rechteck um eine Zeichnung ziehen. Ausgeschnitten wird auf dem Gerät, der Rest des Fotos verlässt es nicht. Keine KI sieht das Bild. „Darstellungen neu erstellen“ lässt eigene Bilder stehen.
  - **Gemalte Bilder nur im Notfall (Wunsch vom 27.12.2026):** Gibt es nichts Fertiges, darf Cloudflare ein Bild malen. Ist Wikipedia nur gerade gestört, zählt das nicht als Notfall. Nur der Admin kann das: Es ist aus, bis er es unter „Verwaltung“ → „KI“ einschaltet, und es geht höchstens 6-mal am Tag aus der kostenlosen Menge. An Cloudflare geht nur, was zu malen ist („human eye“). Der eigene KI-Rechner prüft jedes Bild fünfmal mit verschiedenen Fragen, ein Zweifel genügt zum Wegwerfen. Danach entscheidet der Admin, vorher sieht es niemand sonst. Am Bild steht „Von einer KI gemalt“.
- **Mit Darstellungen üben (Wunsch vom 27.12.2026):** Aus Abläufen, Ursachenketten, Wirkungsgefügen, Vergleichen und mehr baut die App ohne KI Aufgaben: ordnen, zuordnen, ergänzen. Sie stehen als „Damit üben“ direkt darunter und kommen im Quiz und im Lernpfad **zu den anderen dazu**, sie ersetzen keine. Falsches landet im Fehlerheft.
- **Bilder beschriften (Wunsch vom 27.12.2026):** Der Admin tippt im Bild auf bis zu 8 Teile und schreibt die Namen dazu. In der Aufgabe stehen dort nur Nummern. Über gedruckte Namen zieht er ein Rechteck, dann sind sie in der Aufgabe verdeckt.
- **Kurz vor der Arbeit (Wunsch vom 27.12.2026):** Eine Seite je Lernzettel mit dem Wichtigsten, dem besten Bild je Thema und den eigenen offenen Fehlern, zum Lesen oder Drucken. Ohne KI.
- Der Admin kann einzelne Grafiken, Bilder, Muster und Beispiele entfernen oder alle neu erstellen lassen. Fertige Lernzettel ändern sich nicht von selbst.
- Je Zettel: Überblick, Erklärschritte, Begriffe, Quizfragen, Probearbeiten mit Musterlösung.
- Zettel sind privat, bis der Admin sie freigibt, und lassen sich als HTML-Datei weitergeben.
- In rechnenden Fächern löst die KI jede Aufgabe ein zweites Mal selbst. Falsche oder unstimmige Aufgaben werden ersetzt, höchstens zweimal, danach fallen sie weg. Sicher ist auch das nicht, deshalb bleibt der Hinweis, dass eine KI den Zettel erstellt hat.
- **Mit der Hand schreiben:** Jede Probearbeit gibt es als PDF (A4, Linien oder Kästchen), zum Beispiel für GoodNotes oder OneNote. Ausgefüllte Seiten lädt man als PDF oder Fotos wieder hoch, höchstens 20 je Arbeit und 60 am Tag. Die KI fragt zuerst nur, welche Felder beschrieben sind, sonst löst sie leere Aufgaben selbst. Der Text landet in den Antwortfeldern. Abgeben muss die Person selbst, nachdem sie ihn geprüft hat.
- Fotos ausgefüllter Seiten sind wie Heftfotos: nur an den eigenen KI-Rechner. Ist er aus, warten sie. Nach dem Ablesen werden sie gelöscht. PDFs zerlegt das Gerät selbst.
- **Lernpfad:** Er besteht aus 1 bis 20 Lerneinheiten, jede mit einem Tag. Jede Einheit ist eine Station. Einheiten ohne neuen Stoff wiederholen. Am Ende stehen „Lernstand prüfen“ und die Probearbeit. Dazu kommt „Heute wiederholen“, wenn Fragen fällig sind.
- **Eine Station ist ein einziger Durchgang** über den ganzen Bildschirm: ein Konzept kurz erklärt, dann gleich dazu üben (bis zu 12 Aufgaben aus Lernzettel und Vorrat), danach bis zu 3 ältere Fragen und bis zu 3 aus dem Kopf, zum Schluss die Fehler noch einmal. Getrennte Stationen zum Lesen, Karteikarten und Quiz gibt es nicht mehr. Der Durchgang ruft nie eine KI auf; „Frag die KI“ öffnet nur den Chat.
- Nach jeder Aufgabe steht sofort da, ob es stimmt, was richtig ist und warum. Vorher gibt es Tipps. Der Server wertet jede Antwort selbst noch einmal aus und merkt sich den Durchgang: Wer unterbricht oder das Gerät wechselt, macht dort weiter. Ändert sich der Lernzettel, beginnt der Durchgang neu. „Heute wiederholen“ gilt nur für den Tag.
- Eine Station ist geschafft, dran, offen oder gesperrt. Sie öffnen sich nacheinander. Geschafft ist ein Durchgang erst, wenn alles dran war und alle Fehler verbessert sind (Wunsch vom 31.12.2026). Wer abbricht oder die Fehler auf später verschiebt, macht dort weiter; bis dahin bleibt die nächste Station gesperrt. Der Server prüft die Sperre und speichert jede geschaffte Station dauerhaft. Eine gesperrte Station sagt, was vorher dran ist. Die Probearbeit ist nie gesperrt, auch bei unfertigem Lernpfad. Sie wartet nur, bis die KI ihre Aufgaben geschrieben hat, und lässt den Rest des Wegs unverändert.
- **Karte einer Station:** Titel, „Nicht begonnen“, „In Bearbeitung“ oder „Abgeschlossen“ mit Balken, worum es geht, Dauer, Zahl der Aufgaben und die Schritte darin. Fertiges hat einen Haken, der nächste Schritt ist markiert.
- Den Plan rechnet die App ohne KI: aus Themen, Prüfungsdatum (auch keins), Zielnote und Lernzeit am Tag schlägt sie die Zahl der Einheiten vor, ändern kann man sie jederzeit. Verpasste Tage verteilt sie neu. **Was geschafft oder angefangen ist, bleibt bei jeder Änderung erhalten**, auch die Aufteilung dieser Einheiten.
- Der Admin kann einen Lernpfad auch ohne Lernzettel beginnen (Regler „Internet“ mit Themen): Der Lernzettel entsteht ohne Nachfragen, danach legt die App den Pfad an.
- **Lernplan erstellen** (für alle, nur für eigene oder freigegebene Lernzettel): Lomi, eine eigene kleine Figur, führt durch fünf Ansichten mit je einer Frage: Begrüßung, Fächer, Prüfung, Themen, Einheiten. „Zurück“, auch die Geste am Handy, führt einen Schritt zurück, ohne Antworten zu verlieren. Der Start wartet höchstens 25 Sekunden, danach steht da, was los ist, und ein zweiter Versuch legt keinen zweiten Pfad an. Der Weg dorthin führt immer über einen Lernzettel: von seinem Fach aus oder beim Lesen. Seine Themen sind dann schon ausgewählt.
- **Lernpfade entstehen nie von selbst.** Wer einen Lernzettel freigegeben bekommt, hat dazu Quiz und Probearbeiten, aber noch keinen Lernpfad. Den plant jede Person selbst mit ihren eigenen Zielen. Grundlage sind immer die Lernzettel, die sie sehen darf; Fotos oder Dateien nimmt die Planung nicht an.
- **Fehlt zu einem Thema der Lernzettel**, fragt die App auf Wunsch beim Admin an (je Fach eine Anfrage). Der Admin lässt ihn stattdessen aus dem Internet erstellen. Der Wunsch bleibt am Pfad gemerkt: Gibt es den Zettel, bietet der Lernpfad an, ihn dazuzunehmen.
- **Aus dem Kopf:** Zusätzlich zu allen anderen Aufgaben, nie an ihrer Stelle, kommen ganz am Ende einer Einheit bis zu drei Fragen ohne Auswahl, höchstens eine je Konzept. Beim Wiederholen ist es eine auf je drei Fragen. Man schreibt Stichworte, vergleicht mit der Lösung und schätzt sich selbst ein. Hat die Aufgabe einen Erwartungshorizont, hakt man die Gedanken einzeln ab. Fragen, die ohne Auswahl keinen Sinn ergeben, kommen so nicht dran, ebenso nicht, was eben erst dran war.
- **Dranbleiben bis zur Arbeit:** Was sitzt, verschwindet nicht, sondern kommt nach 1, 2, 4, 7, 14 und 28 Tagen wieder. In den letzten zwei Tagen vor der Arbeit kommt alles Gelernte noch einmal.
- Zu einem ganzen Lernzettel gibt es je Person höchstens einen Lernpfad; wer ihn neu plant, ändert den vorhandenen und behält das Geschaffte.
- **Erinnerungen (Wunsch vom 27.12.2026):** Jede Person schaltet sie im Profil je Gerät selbst ein und wählt eine Uhrzeit zwischen 6 und 22 Uhr. Höchstens einmal am Tag steht da, was dran ist, zum Beispiel „Heute etwa 10 Minuten Bio. Die Arbeit ist in 3 Tagen.“ Ist nichts zu tun, kommt nichts. Auf dem iPhone muss die App auf dem Home-Bildschirm liegen. Apple, Google und Mozilla leiten nur ein leeres Signal weiter, den Text holt das Gerät vom eigenen Server. Abmelden schaltet sie aus.
- **Nach 90 Tagen ohne Lernen** (Wunsch vom 27.12.2026, vorher 10) löscht die App Lernpfad und Kartenstand eines Zettels, um Speicher zu sparen. Ist ein Termin eingetragen, frühestens danach. Ab 3 Tagen vorher steht ein Hinweis da. Lernzettel, Probearbeiten und Noten bleiben, gelernt wird dann von vorn.
- In jedem Quiz kommen bis zu 3 Fragen aus früheren Einheiten dazu, bevorzugt aus anderen Kapiteln und was am schlechtesten sitzt.
- **Am Ziel** eines Durchgangs stehen XP (10 je Aufgabe auf Anhieb, 5 je Konzept oder verbessertem Fehler), Punkte in Prozent auf Anhieb und die Zeit. Pausen zählen höchstens 3 Minuten je Aufgabe. Eine Serie von Lerntagen gibt es bewusst nicht. Sterne gibt es nach dem ersten Versuch: 3 für alles richtig, 2 ab 80 %, 1 für geschafft. Man kann Stationen wiederholen, der beste Versuch zählt. Der Fortschritt (Einheiten, Prozent, nächstes Ziel) bleibt auf dem Weg immer sichtbar, dazu Medaillen für die erste, die halbe und die ganze Strecke.
- Dafür entstehen Erklärschritte und Fragen in drei Stufen schon mit dem Zettel: 4 bis 8 je Stufe, je nach Menge der Aufschriebe. Bei wenig Stoff erfindet das Modell sonst Inhalte dazu. Jede Frage wird mit den Aufschrieben verglichen, unbelegte fallen weg.
- Ergebnisse, Antworten und Fortschritt sieht nur die jeweilige Person.

### Quiz

- Vorher wählt man ein oder mehrere Lernzettel, auf Wunsch einzelne Themen, 5 bis 20 Fragen und die Schwierigkeit: Einfach, Mittel, Schwer oder „Passt sich an“ (nach richtigen Antworten schwerer, nach falschen leichter).
- Aufgabenarten: eine oder mehrere richtige Antworten, richtig oder falsch, Zuordnen, Abbildung beschriften, Lückentext, Reihenfolge, Rechnen, Erklären. Die KI schreibt sie auf Vorrat und nur aus dem Lernzettel, passend zum Fach. Abbildungen kommen aus den Grafiken des Zettels.
- Jedes Quiz mischt neu: zuerst, was nicht sitzt und was lange nicht dran war. Wird der Vorrat knapp, schreibt die KI neue Fragen.
- Ziehen geht mit Maus und Finger. Auf dem Handy zieht man am Griff, damit das Scrollen frei bleibt. Alles geht auch durch Antippen.
- Nach jeder Antwort steht da, was stimmt und warum. Geschlossene Aufgaben wertet der Server aus, auch mit Teilpunkten. Freie Antworten liest die KI nach ihrem Inhalt; man kann solange weitermachen oder sich selbst einschätzen.
- Am Ende stehen Punkte, Prozent, richtig und falsch, Auswertung nach Themen und Aufgabenarten, Lücken und Vorschläge. „Nur die falschen noch einmal“ übt gezielt.

### Probearbeiten

- **Vorlage sind die Beispiel-Klassenarbeiten des Auftraggebers.** Aufgaben haben eine Überschrift, oft Material (Text, Fall, Versuch, Daten) und Teilaufgaben a), b), c) mit eigenen Punkten. Rund die Hälfte sind freie Aufgaben mit Arbeitsaufträgen wie „Nenne“, „Erkläre“, „Beurteile“. Je erwartetem Gedanken gibt es einen Punkt (Erwartungshorizont).
- Mit dem Lernzettel entstehen zwei Arbeiten für alle. Jede Person stellt sich außerdem eigene zusammen: 1 bis 6 Lernzettel eines Fachs, Schwierigkeit, 45, 60 oder 90 Minuten. Gibt der Stoff nicht genug her, wird die Arbeit kürzer, und die Zeit passt sich an. Eigene Arbeiten sieht nur sie, auch der Admin nicht. Im Lernpfad mit mehreren Zetteln entsteht die Arbeit ohne KI aus deren Arbeiten.
- **Prüfungsmodus:** erst ein Deckblatt, dann alle Aufgaben auf ruhigen weißen Karten. Oben stehen Restzeit und Aufgabennummern (offen, angefangen, bearbeitet, gemerkt), unten Fortschritt und Abgabe. Jede Änderung wird gespeichert, ohne Netz später. Ist die Zeit um, gibt man ab oder schreibt ohne Zeit zu Ende; verloren geht nichts. Wer will, schreibt ganz ohne Zeit.
- Lösungen gibt es erst nach der Abgabe, dann je Aufgabe Punkte, Teilpunkte, Musterlösung, Erwartungshorizont, was gut war und was fehlt. Gleichwertige Formulierungen zählen. Die Person kann Punkte ändern; selbst eingetragene überschreibt die KI nicht.
- **Notenschlüssel** wählt jede Person im Profil: Deutschland 1 bis 6, Oberstufe 15 bis 0 Punkte, Österreich, Schweiz oder ein eigener mit eigenen Namen und Prozenten.

### Lernstand

- Je Thema und Aufgabenart zählt, wie gut die letzten Antworten waren, neuere mehr. Ein Thema ist neu, „noch üben“, „fast da“ oder „sitzt“.
- Schwache Themen empfiehlt die App zum Wiederholen: im Fortschritt, nach Quiz und Probearbeit und oben im Lernpfad, jeweils mit „Nachlesen“ und passendem Quiz. Das nächste Quiz fragt sie zuerst ab.

### Heute, Fehlerheft und die echte Arbeit

- **Heute** zeigt alle Arbeiten mit Datum und einen Tagesplan über alle Fächer, die nächste Arbeit zuerst: Schritte aus den Lernpfaden, Fehlerheft, fällige Vokabeln, jeweils mit Minuten. Der Termin eines Lernpfads steht von selbst da und ändert sich mit ihm. Andere Arbeiten trägt man ein.
- **Fehlerheft:** Alles, was im Quiz, im Lernpfad oder in einer Probearbeit nicht gestimmt hat, geordnet nach Lernzettel. „Jetzt üben“ macht daraus ein Quiz mit höchstens 10 Aufgaben. Stimmt eine Aufgabe an zwei verschiedenen Tagen, ist sie wieder weg. Freie Antworten zählen ab drei Vierteln der Punkte.
- **Nach der Arbeit** fragt „Arbeiten“ drei Wochen lang nach Note und was drankam. Beides steht im Fortschritt neben der letzten Probearbeit und bleibt, auch wenn der Lernpfad gelöscht ist.
- Termine, Noten, Fehlerheft, Listen und Texte sieht nur die Person selbst, auch der Admin nicht.

### Aufgaben melden

- Unter jeder beantworteten Aufgabe steht „Aufgabe stimmt nicht?“ mit fünf Gründen und einem freien Feld, höchstens 30 am Tag. Während einer Probearbeit geht es nicht, erst nach der Abgabe.
- Der Admin sieht unter Verwaltung → Meldungen die Aufgabe, die Gründe und wie oft sie gemeldet ist, nicht wer gemeldet oder was die Person geantwortet hat. Er verbessert, löscht oder erledigt sie.

### Trainer

- **Vokabeln** (Englisch, Französisch, Spanisch, Latein): eigene Listen als Text, je Zeile „fremd = deutsch“, auch aus den Begriffen eines Lernzettels. Erst erkennen, dann selbst schreiben, mit wachsenden Abständen. Ein Tippfehler gilt als „Fast“ und kommt noch einmal. Vorlesen und „Hören und schreiben“ gibt es nur mit Stimmen auf dem Gerät, damit kein Text nach außen geht.
- **Rechnen** (Mathematik, Physik, Chemie, NwT): gut 40 Themen mit immer neuen Zahlen. Erst vorgerechnet, dann mit Lücken, dann allein; zwei richtige in Folge führen weiter, nach drei allein gerechneten sitzt es. Zahlen und Lösungen rechnet die App, nie eine KI.
- **Diagramme** (Säulen, Linie, Klima): Schritt für Schritt vom Thema bis zu dem, was sich nicht ablesen lässt. Zahlen und Orte sind erfunden und so gekennzeichnet, die Lösungen rechnet die App.
- **Schreiben:** neun Bausteine (Analyse, Erörterung, Quelle, Diagramm, Karte) mit festen Merkmalen und Satzanfängen. Die KI sucht je Merkmal nur die Stelle im eigenen Text. Die App zeigt sie erst, wenn sie wirklich so dasteht. Die KI bewertet nicht, benotet nicht und schreibt nichts vor; die Ratschläge stehen fest in der App. Höchstens 20 Rückmeldungen am Tag. Ohne KI bleibt die Liste zum Selbstprüfen. Für den Datenschutz zählt das als Korrektur.
- **Übungsmaterial schreibt keine KI.** Im Versuch erfand das lokale Modell Quellen mit echt klingender Herkunft und Zahlen, die wie echte Statistik aussahen. Ganze Aufsätze zu beurteilen gelang ihm auch nicht: Rund ein Viertel der Urteile war grob falsch. Stellen suchen gelang in 69 von 75 Fällen.

## Chat

- Alle mit Konto können der KI Fragen stellen, frei, zu einem sichtbaren Lernzettel oder zur eigenen Probearbeit. Vor der Abgabe kennt die KI die Musterlösung nicht.
- Die KI kennt Bundesland, Schulart, Klasse und Thema aus dem Profil, nie Name oder E-Mail. Die Chatseite sagt, welcher Dienst antwortet: Das steht mit den anderen Hinweisen hinter dem „i“ neben der Überschrift. Bilder lassen sich aufnehmen, auswählen oder einfügen (höchstens 4 je Nachricht).
- **Antworten sind sachlich und genau** (Wunsch vom 01.01.2027): Der erste Satz beantwortet die Frage, dann kommt nur, was dazugehört. Kein Lob, keine Smileys, keine Rückfragen, mit „du“, höchstens etwa 120 Wörter, außer es wird gerechnet oder jemand will es ausführlich. Bei Rechnungen steht das Ergebnis am Ende: Zuerst genannt, war es im Test falsch. Fehler in der Frage stellt die KI richtig. Fragt jemand selbst nach etwas aus dem Quiz, bekommt er die Antwort, auf „gib mir einen Tipp“ nur einen Denkanstoß. Bei einer nicht abgegebenen Probearbeit gibt es immer nur Denkanstöße. Das steht hinter jeder Nachricht, weil das Modell sonst die Lösung verriet. Klingt eine Nachricht danach, dass es jemandem schlecht geht, antwortet die KI verständnisvoll und nennt die Nummer gegen Kummer.
- **Während die Antwort entsteht, denkt Lomi nach** (Wunsch vom 31.12.2026): Hand am Kinn, neben ihm eine Gedankenblase. Beim ersten Wort der Antwort verschwindet er, aber frühestens nach 1,5 Sekunden, sonst blitzt er bei schnellen Antworten nur auf (Wunsch vom 01.01.2027). Ist der KI-Rechner aus, bleibt er, und in der Gedankenblase steht, warum es dauert. Wer am Gerät weniger Bewegung eingestellt hat, sieht ihn still.
- Gespräche sieht nur die Person selbst, auch der Admin nicht. Bilder werden nach 24 Stunden gelöscht.
- Hinter den drei Punkten in der Liste: Anpinnen, Umbenennen und Löschen. Angepinnte stehen oben, ein Name hat höchstens 60 Zeichen. Gelöscht wird erst nach einem zweiten Tippen, weil es sich nicht zurückholen lässt.
- Mitschüler: höchstens 6 Fragen in der Minute und 40 in 24 Stunden, auch wenn sie Gespräche löschen. Dazu höchstens 20 bewertete Probearbeiten in 24 Stunden. Ist der KI-Rechner aus, wartet die Frage.
- **Ohne PC:** Ein Knopf im Chat hilft auch, wenn der KI-Rechner aus ist, und verbraucht nichts von ihm. Er braucht ein Gespräch zu einem Lernzettel, den die Person lesen darf.
  - **Am PC oder Laptop** antwortet eine kleine KI im Browser (WebLLM mit Qwen3.5-2B), ohne Konto. Sie lädt beim ersten Mal 1,1 GB, die Frage verlässt dafür das Gerät nicht. Gespeichert wird die Antwort wie alle anderen im Gespräch, gekennzeichnet als „vom Gerät“.
  - Sie bekommt nur die passenden Stellen. Passt nichts, wird sie nicht gefragt. Antworten mit Zahlen oder vielen Hauptwörtern, die nicht im Lernzettel stehen, verwirft die App. Unter jeder Antwort stehen die Stellen im Wortlaut, wenn sich welche finden.
  - **Am Handy** und in Browsern ohne WebGPU zeigt die App nur diese Stellen. Modelle, die auf ein Handy passen, erfinden zu viel.
  - Eingeklappt darunter: Frage samt Lernzettel kopieren, Gemini, ChatGPT oder Mistral mit eigenem Konto öffnen und die Antwort einfügen (höchstens 20.000 Zeichen, 200 am Tag, ohne Anrechnung auf die 40 Fragen). Mit geht nur, was die Person selbst lesen darf, nie Quizfragen, Probearbeiten oder abgelesene Seiten.
  - Wartete die Frage noch auf den KI-Rechner, ist sie damit beantwortet. Warum keine Konten verbunden werden: [ki-verbindung.md](ki-verbindung.md).
- Der Chat geht vor: Lange Aufträge brechen ihre laufende KI-Anfrage ab, pausieren bis 20 Sekunden nach der letzten Antwort und machen dann weiter. Die Antwort erscheint schon, während sie entsteht.
- Auf Wunsch zeichnet der Chat eine Grafik (dieselben Arten wie im Lernzettel). Das Modell liefert nur Daten, das Programm zeichnet. Zahlen müssen im Gespräch oder Zettel stehen. Klappt es nicht, sagt der Chat das.

## Oberfläche

- Stil „Liquid Glass“ nach den Richtlinien von Apple. Glas haben nur schwebende Bedienelemente (Tab-Leiste, Werkzeuge, Einstellungen, Suche), nie Karten oder Lesetext. Glas liegt nie in Glas. Vorbild sind Apples Bilder in den Human Interface Guidelines (Materials): haarfeine Lichtkante, Biegung erst ganz außen. Griffe von Reglern und Tab-Leiste werden nur beim Ziehen zur Linse. Über die Tab-Leiste kann man streichen. Hinter den Karten liegt weiche, ruhende Farbe, sonst wäre das Glas nicht zu sehen. Lesetext steht auf einer deckenden Fläche.
- **An jedem Lernzettel steht klein, wann er entstanden ist** (Wunsch vom 31.12.2026): Datum und Uhrzeit, in allen Listen, in denen man ihn öffnet oder auswählt, und oben im geöffneten Zettel. Spätere Änderungen am Inhalt ändern das nicht.
- **Aufbau nach Fächern.** Einen anderen gibt es nicht mehr, die frühere Ansicht mit fünf Tabs ist gelöscht (Wunsch vom 28.12.2026). Alte Adressen führen an die passende Stelle. Tabs: Fächer, Arbeiten, Chat. Oben rechts Neuigkeiten und der Kreis mit dem Anfangsbuchstaben für Profil, Fortschritt und Einstellungen.
  - **Fächer** ist die Startseite: Suche über alle Lernzettel, eine Karte „Weiter“ mit dem nächsten Schritt und je Fach eine Kachel mit Prozent. Die nächste Arbeit steht vorn, danach was heute dran ist. Ein Fach entsteht aus Lernzetteln, Arbeiten oder Vokabellisten.
  - **Prozent eines Fachs:** der Fortschritt seiner laufenden Lernpfade, lange zählen mehr. Ohne Lernpfad: wie gut die Themen sitzen, ungeübte zählen als 0. Wer noch nichts geübt hat, sieht „neu“ statt 0 %.
  - **Ein Fach** hat die Reiter Lernpfad, Zettel, Extra und in Sprachen Vokabeln. **Hat ein Fach mehrere Lernzettel, wählt man zuerst einen** (Wunsch vom 31.12.2026): Vorher öffnet sich weder Lernpfad noch etwas anderes, nur die Vokabeln stehen in Sprachen schon darunter. Danach gehören Lernpfad, Zettel, Themen und Quiz zu diesem Lernzettel, „Anderer Lernzettel“ führt zurück zur Wahl. Fehler, Vokabeln und die Liste der Probearbeiten gelten weiter für das ganze Fach. „Weiterlernen“ auf der Startseite führt ohne Wahl in seinen Lernpfad. Gibt es zum Gewählten mehrere Lernpfade, wählt man oben. Geschaffte Einheiten sind bis auf die letzte eingeklappt. Extra sammelt Fehler, Quiz, passende Trainer und die Probearbeiten des Fachs.
  - **Beim Lesen eines Lernzettels** führt eine Leiste unten in den Lernpfad (oder plant ihn), zum Chat und zur Schriftgröße.
  - **Am PC** stehen die Fächer links statt der Tabs. Ab 80rem Breite liegt alles zu einem Fach nebeneinander, beim Lesen steht der Lernpfad daneben. Eine Einheit bekommt immer den ganzen Bildschirm.
  - **Arbeiten:** was noch kommt, Probearbeiten, geschriebene mit Note. Wer eine Arbeit einträgt und dafür einen Lernpfad mit demselben Tag plant, sieht sie nur einmal.
- Lernzettel lassen sich Seite für Seite lesen: Fortschrittsbalken, Lesezeichen, Vorlesen, Schriftgröße. Lesezeichen und Lesestand bleiben auf dem Gerät, getrennt nach Konto.
- Vorgelesen wird nur mit Stimmen auf dem Gerät. Andere Stimmen schicken den Text an ihren Hersteller.
- Karteikarten zum Umdrehen gibt es nicht mehr. Den Karteikasten führt die App im Hintergrund: Richtig rückt eine Frage ein Fach weiter (nur einmal am Tag), falsch legt sie zurück auf Anfang. So weiß die App, was wann wieder fällig ist.
- Der Durchgang orientiert sich an Lern-Apps wie Knowunity (ein Gedanke je Bild, Figur mit Sprechblase, große Knöpfe, dicker Balken), hat aber eigene Figur, eigene Farben und eigene Texte.
- Der Lernpfad und seine Planung haben dieselben Farben wie der Rest der App, hell oder dunkel je nach Einstellung, auch die Hauptfarbe aus der Gestaltung. Bunt sind nur die Fächer und die Lerneinheiten: Jede Einheit hat im Plan und auf dem Weg dieselbe Farbe, gedämpft und als zarte Fläche statt in voller Farbe. „Weniger Bewegung“ schaltet auch hier alles ab, ohne dass etwas fehlt.
- Fortschritt zeigt nur Eigenes: den Stand je Fach in Prozent, was als Nächstes hilft, die Entwicklung über Quiz und Probearbeiten, Themen je Lernzettel, Aufgabenarten und Lernpfade.
- Langes Drücken auf einen Zettel: Er gibt erst nach, hebt sich dann ab, und das Menü springt an dieser Stelle auf: freigeben oder löschen, nur für den Admin. Gelöscht wird erst nach einem zweiten Tippen; davor steht da, wie viele Personen den Zettel samt Ergebnissen verlieren. Wer dabei scrollt, löst nichts aus.
- Tippen spüren: Knöpfe, Tabs, Zettel, Schalter und Regler geben ein kurzes Ticken, das lange Drücken ein stärkeres. Android vibriert. Auf dem iPhone geht das im Web nur über einen unsichtbaren Schalter unter dem Finger (ab iOS 17.4), deshalb dort immer gleich stark und beim langen Drücken ohne Gewähr. Der Schalter hält dort das Scrollen fest. Darum ticken in der Lernpfad-Planung auf dem iPhone nur die Knöpfe in den festen Leisten, nicht die Kacheln und Listen. Am PC passiert nichts. Alles muss auch ohne Ticken gehen.
- Einstellungen je Gerät: hell oder dunkel, Durchsichtigkeit, Größe des Lesetexts, extra große Knöpfe, Tippen spüren. Weniger Bewegung, weniger Durchsichtigkeit und mehr Kontrast kommen vom Gerät.
- Echte Lichtbrechung am Glasrand können nur Chrome und Edge. Andere Browser zeigen Unschärfe und Lichtkanten.
- Die Symbole sind selbst gezeichnet, weil Apples SF Symbols im Web nicht erlaubt sind.

### Vorschau und Gestaltung

- Der Admin kann im Admin-Bereich ein freigeschaltetes Konto wählen und die App so sehen, wie sie mit dessen Freigaben aussieht, als Handy, Tablet oder PC. Zur Wahl steht auch ein neues Konto ohne Freigaben. Es ist die echte Oberfläche, keine nachgebaute.
- **Das ist keine Anmeldung als diese Person.** Der Server legt eine eigene Datenbank im Speicher an, mit einer künstlichen Testperson. Hinein kommen nur Material, Gruppen, Links ohne Geheimnis und Freigaben. Name, E-Mail, Passwort, Sitzungen, Profil, Gespräche, Antworten, Ergebnisse und eigene Lernpfade werden nicht einmal gelesen. Chat und Fortschritt zeigen künstliche Beispiele.
- In der Vorschau gelten dieselben Rechteprüfungen wie für Mitschüler. Was man dort tut, bleibt in der Kopie und verschwindet mit ihr. Keine KI wird gefragt, keine E-Mail verschickt; Antworten und Korrekturen sind feste Beispiele.
- Öffnen kann sie nur der Admin. Es gibt immer nur eine, sie endet beim Verlassen, spätestens nach etwa 2 Stunden ohne Benutzung. Oben steht immer „Admin-Vorschau – Nutzeransicht“ mit „Zurück zum Admin-Bereich“.
- In der Vorschau ändert der Admin das Aussehen für **alle** Mitschüler: Hauptfarbe, Hintergrund, Abstände, Ecken, Größe von Schrift und Knöpfen, Begrüßung, Reihenfolge der Blöcke im Lernzettel, wichtige Beschriftungen. Änderungen sind erst ein Entwurf und gelten nach „Für alle übernehmen“, sobald jemand die App neu öffnet.
- Die Gestaltung ändert nie Rechte, Inhalte, Konten oder die eigenen Einstellungen der Personen. Das Menü ist fest, und es gibt nur Farben mit genug Kontrast. Beim Admin bleibt das übliche Aussehen.

## Technik

- Backend: Rust mit Axum und SQLite. Frontend: Rust mit Leptos (WebAssembly), Aussehen siehe „Oberfläche“.
- Ein Binary mit eingebetteter PWA, Makefile, systemd und Traefik auf dem vServer, nach dem Muster von `../doppelkopf`, mit eigenem Login statt Spielothek-Anmeldung.
- Zwei KI-Anbieter hinter einer Schnittstelle (`anbieter.rs`): eigener KI-Rechner und, nur mit Schlüssel, ein Cloud-Dienst (Cloudflare oder Mistral). Mit Cloud-Dienst antwortet der Chat auf jedem Gerät, auch am Handy und wenn der PC aus ist. Cloudflare ist kostenlos und bekommt Chat und Korrekturen; ist die Tagesmenge leer, übernimmt der eigene KI-Rechner. Das gilt auch für die Fragen des Admins (Wunsch vom 01.01.2027), nur seine Korrekturen macht zuerst sein eigener. Mehr bekommt Cloudflare nicht (Wunsch vom 28.12.2026), damit die Menge für den Chat reicht; Ausnahme sind die Notfall-Bilder. Lernzettel, Grafiken und Tipps warten, wenn der KI-Rechner aus ist. Quizfragen und Probearbeiten schreibt immer nur der eigene KI-Rechner, nie ein Cloud-Dienst. Fragen des Admins gehen zuerst an den eigenen KI-Rechner. Es darf nie Geld kosten: Kurz vor dem Ende der kostenlosen Menge fragt die App Cloudflare nicht mehr. Ist auch der KI-Rechner aus, nimmt der Chat bis zum nächsten Tag keine Fragen an. Wer was bekommt: [ki-verbindung.md](ki-verbindung.md). Heftseiten gehen nur mit `MISTRAL_HEFTE=1` in die Cloud. Protokolliert werden Mengen, nie Inhalte oder Personen.
- **Claude zum Erstellen (Wunsch vom 26.12.2026):** Unter „Verwaltung“ → „KI“ legt der Admin fest, wer alle neuen Lernzettel schreibt: lokale KI, Claude Sonnet oder Claude Opus. Beim Erstellen steht nur noch, wer schreibt. Claude läuft als Claude Code über den ai-connector auf dem PC des Admins, mit dessen Abo und ohne API-Schlüssel. Es recherchiert, schreibt und zeichnet dann die Grafiken; den abgelesenen Text der eigenen Aufschriebe darf es dafür benutzen. Fotos, Material von Mitschülern aus Anfragen, weitere Quizfragen, Probearbeiten und Chat gehen nie dorthin; Themen mit Seiten von Mitschülern schreibt die lokale KI, und nur der Admin kann es auslösen. Ist der PC aus oder das Limit erreicht, wartet der Auftrag. Fehlt etwas, sagt die App, was. Höchstens 10 Lernzettel mit Claude in 24 Stunden.
- **PC verbinden (Wunsch vom 26.12.2026):** Ein PC verbindet sich ohne Passwort und ohne SSH. Der Admin holt unter „Verwaltung“ → „KI“ einen Code, das Skript auf dem PC fragt danach. Er gilt 10 Minuten und einmal. Dort sieht der Admin auch alle verbundenen PCs und kann sie entfernen. Die Anmeldung des ai-connector steht nicht im Internet.
- Lokale KI über `../ai-connector`: Server auf dem vServer (freien Speicher vorher messen), Worker und Ollama auf dem PC des Admins. `claude-code/*` nur für neue Lernzettel, wenn der Admin Claude eingestellt hat.
- Grenzen von `ai-connector`: höchstens 8 Bilder je Anfrage und 5 MB je Bild, `response_format` wird ignoriert (JSON selbst prüfen und neu anfordern), Bilder nicht in privaten Jobs.
- Der Worker läuft als Windows-Programm, weil WSL Ollama auf 127.0.0.1 nicht erreicht. Lokal starten: `ki/lokal.sh start`.
- Modell im Connector: `ollama/lern-o-mat-vl:8b`, das ist `qwen3-vl:8b-instruct` mit 16384 Token Kontext (über die OpenAI-Schnittstelle nicht einstellbar).
- **Sicherung (Wunsch vom 27.12.2026):** Einmal am Tag holt der Windows-PC des Admins eine verschlüsselte Kopie der ganzen Datenbank (`sicherung/sicherung.ps1`). Verbunden wird er wie der KI-Rechner mit einem Code. Der Code zum Öffnen steht nur einmal da und gehört auf Papier: Wer ihn und die Datei hat, kann alles lesen, auch Fortschritte. Der PC hebt die neuesten 30 auf. Nach 3 Tagen ohne Sicherung warnt die Verwaltung.
- Löschen auf dem KI-Rechner: `DELETE /api/jobs/{id}` entfernt Auftrag und Bilder. App-Tokens dürfen das nicht (401), nötig ist ein Geräte-Token. Die App löscht nach jedem fertigen Auftrag, ein Aufräumlauf erfasst Reste.

## Handschrift-Test

- **Festgelegt: `qwen3-vl:8b-instruct` für alles** (Ablesen, Zuordnen, Schreiben), per Einstellung wechselbar. Liest am besten, etwa 6 Sekunden je Seite.
- `qwen3.5:9b` liest ähnlich gut, schreibt Formeln aber ungünstig.
- Fragen je Stufe einzeln anfordern, doppelte aussortieren, ungültiges JSON neu anfordern.
- Themen zuordnen (gemessen am 31.12.2026 mit ausgedachten Seiten, `ki/themen-proben.json`): Ganze Seiten nach Punkten zu bewerten traf nur 6 von 16. Jetzt teilt das Modell jede Seite in Abschnitte und ordnet dann alle auf einmal zu, mit den ersten Sätzen aus dem Lexikon daneben: 35 von 38 Abschnitten richtig, 1 bis 3 Sekunden je Seite und einmal 5 bis 20 Sekunden. Falsch wird es vor allem, wenn ein fremdes Thema dieselben Fachwörter nutzt (Replikation und Enzyme). Erneut messen: `cargo test -p lern-o-mat themen_ausprobieren -- --ignored --nocapture`.
- Themen finden: Nach dem Namen des übergeordneten Lexikonartikels fragen. Kennt das Lexikon den Namen nicht, noch einmal mit den Kategorien der Fachwörter. Verschiedenes kam nie zusammen, Verwandtes bleibt manchmal getrennt (pH-Wert und Säure-Base-Reaktion). Die Kapitel des Bildungsplans als Vorschlag machten es schlechter, sie sind zu grob.
- Steht ein vorgegebenes Thema in der Überschrift eines Abschnitts, wird er zugeordnet, auch wenn das Modell kein Thema nennt.
- `erklaerschritte` kommt manchmal als Text statt als Liste: in Absätze teilen.
- `gemma4:12b` erfindet Wörter und scheidet aus.

## Nicht vorgesehen

- Übernahme der Zettel aus dem Entwurf.
