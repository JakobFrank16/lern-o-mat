# Muster: Wie Wissen dargestellt und vermittelt wird

Diese Datei entsteht aus `ki/muster.json` und `ki/muster-kopf.md` mit `python3 ki/muster.py doku`. Bitte dort ändern.

## Kurz gesagt

- **Das Thema entscheidet, die Muster sind nur Vorschläge.** Manchmal ist ein genaues Bild oder eine gute Erklärung besser als jedes Schema. Ein Vorgang in Biologie und ein Gesetzgebungsverfahren brauchen dasselbe Bild, ein Gedicht und ein Versuch nicht.
- **Über viele Fächer hinweg wirkt:** sich selbst abfragen und das Üben über Tage verteilen. Kein Muster ersetzt das.
- **In Mathematik und beim Rechnen** hilft Anfängern ein richtiges, vorgerechnetes Beispiel. Danach hilft es, die Aufgabenarten zu mischen.
- **Bei Wörtern** schnitt Mischen schlechter ab als Üben in Gruppen. Für Vokabeln zählt Wiederholen mit Abstand.
- **Bei Grammatik** wirkt es besser, die Regel offen zu sagen, als sie erraten zu lassen.
- **In Naturwissenschaften** lohnt es sich, den typischen Irrtum zu nennen und gleich zu widerlegen.
- **Beim Schreiben** wirken feste Schritte und klare Ziele stark, Mustertexte allein kaum.
- **Genaue Bilder** helfen, wenn man wissen muss, wie etwas aussieht und wo die Teile liegen, etwa beim Herzen. **Einfache Schemas** helfen eher, einen Vorgang zu verstehen. Oft braucht man beides: das Bild für den Bau, das Schema für den Ablauf.
- **Wenig bringt**, nur noch einmal zu lesen, zu markieren oder zusammenzufassen. ([Dunlosky u. a. 2013](https://www.psychologicalscience.org/publications/journals/pspi/learning-techniques.html))

## Wie sicher das ist

- **stark:** viele Studien zusammengefasst, auch mit Schülern. **mittel:** einzelne gute Studien oder viele zu etwas sehr Ähnlichem. **schwach:** in der Schule üblich, aber kaum gemessen.
- g und d sagen, wie groß der Unterschied zur Vergleichsgruppe war: 0,2 ist klein, 0,5 mittel, 0,8 groß. Zwei Muster lassen sich damit nicht direkt vergleichen, weil jede Studie gegen etwas anderes gemessen hat.
- Gelesen sind meist die Zusammenfassungen der Studien, nicht die ganzen Arbeiten. Reisman 2012, Kim und Webb 2022, Rittle-Johnson 2017, Skulmowski 2021, Menendez und die Seiten zu Chemie, Latein und Gemeinschaftskunde kenne ich nur aus Auszügen der Suche.
- Am dünnsten belegt sind Deutsch (Textdeutung), Latein, Kunst, Musik und der Zeitstrahl in Geschichte.

## So benutzt es ein lokales Modell

1. **Wählen:** Das Modell bekommt nur die höchstens zehn Muster seines Fachs, dazu „Einfach erklärt“, und nennt ein oder zwei. Gibt es Bilder zum Thema, wird getrennt gefragt, ob eines hilft. In derselben Liste gewinnt sonst fast immer das Schema. Ein Bild kommt dazu, es ersetzt nichts.
2. **Ausfüllen:** Je Muster ein eigener Auftrag mit Regeln und einem fertigen Beispiel aus einem anderen Thema. Eine leere Vorlage geht schief: Das kleine Modell lässt dann Felder leer oder schreibt die Hinweise ab.
3. **Prüfen im Programm:** Felder, Anzahl, Zahlen, Zitate und Namen müssen zum Lernstoff passen. Sonst ein zweiter Versuch, der den Fehler nennt.
4. **Gegenprobe:** Pfeile werden als Sätze einzeln am Lernstoff geprüft. „Je mehr Pflanzen, desto mehr Bodenabtrag“ sieht im Netz richtig aus und fällt nur so auf. Ob sich ein Kreis verstärkt oder bremst, rechnet das Programm aus den Pfeilen aus.

## Was der Test zeigt

Geprüft mit `lern-o-mat-vl:8b` und 30 selbst geschriebenen Texten aus 15 Fächern: 28 Mal ein passendes Muster gewählt, 27 Mal ohne gemeldeten Fehler ausgefüllt.

- **Beim Lesen fielen trotzdem fünf Fehler auf, die das Programm nicht bemerkt hatte.** Beispiele: ein Kreis, der sich angeblich verstärkt, aber bremst, und eine falsch erklärte Zahl in einer Reaktionsgleichung. Den Kreis rechnet jetzt das Programm aus, den Rest kann es nicht erkennen.
- Fachliche Fehler bleiben also möglich. Wer mit einem Zettel lernt, sollte ihn weiter mit dem Heft vergleichen.
- Als „Einfach erklärt“ dazukam, passte die Wahl bei 27 von 30 Texten. Von drei angebotenen Bildern wurden Herz und Motor richtig ausgesucht und ein Fuchsfoto ohne Nutzen abgelehnt. Ein Ethik-Text über das Gewissen wurde fälschlich als Streitfrage gesehen.
- Für einen Teil der Texte wurden die Beschreibungen nachgebessert, die Zahl fällt bei neuen Texten eher niedriger aus. Andere Modelle sind nicht getestet.

Die Aufträge und Prüfungen dazu stehen in `ki/muster.py`. Gezeichnet wird nie von der KI: Sie liefert nur die Daten. Genaue Bilder kommen fertig aus dem Internet, mit freier Lizenz und mit Urheber.
