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

## Was wo passt

**Mathematik**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Rechenverfahren | [Vorgerechnet](#loesungsbeispiel), [Zwei Lösungswege nebeneinander](#loesungswege) |
| Mehrere Verfahren, die man verwechselt | [Welches Verfahren passt?](#verfahren-waehlen), [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Neuer Begriff oder neue Formel | [Vom Beispiel zur Formel](#bild-zur-formel) |
| Funktionen und Zuordnungen | [Vier Seiten derselben Sache](#darstellungswechsel) |
| Typischer Fehler | [Irrtum und Wahrheit](#irrtum) |
| Daten und Statistik | [Diagramm lesen](#diagramm-lesen) |

**Physik**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Gesetz oder Formel | [Vom Beispiel zur Formel](#bild-zur-formel), [Vier Seiten derselben Sache](#darstellungswechsel) |
| Rechenaufgabe | [Vorgerechnet](#loesungsbeispiel), [Welches Verfahren passt?](#verfahren-waehlen) |
| Alltagsvorstellung, die nicht stimmt | [Irrtum und Wahrheit](#irrtum) |
| Versuch | [Versuch mit Vermutung](#versuch), [Diagramm lesen](#diagramm-lesen) |
| Gerät oder Bauteil | [Genaues Bild](#bild), [Bau und Aufgabe](#bau-und-funktion) |
| Warum etwas passiert | [Ursachenkette](#ursachenkette), [Zum Verwechseln ähnlich](#gegenueberstellung) |

**Chemie**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Stoffe, Teilchen und Reaktionen | [Sehen, Teilchen, Formel](#drei-ebenen) |
| Versuch | [Versuch mit Vermutung](#versuch) |
| Rechnen und Gleichungen aufstellen | [Vorgerechnet](#loesungsbeispiel), [Welches Verfahren passt?](#verfahren-waehlen) |
| Ähnliche Begriffe | [Zum Verwechseln ähnlich](#gegenueberstellung), [Begriffsnetz](#begriffsnetz) |
| Alltagsvorstellung, die nicht stimmt | [Irrtum und Wahrheit](#irrtum) |

**NwT**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Gerät oder Bauteil | [Genaues Bild](#bild), [Bau und Aufgabe](#bau-und-funktion) |
| Herstellung oder Ablauf | [Schritt für Schritt](#ablauf) |
| Messen und Versuch | [Versuch mit Vermutung](#versuch), [Diagramm lesen](#diagramm-lesen) |
| Rechnen | [Vorgerechnet](#loesungsbeispiel) |
| Technik abwägen | [Zum Verwechseln ähnlich](#gegenueberstellung), [Urteil mit Maßstäben](#urteil) |

**Biologie**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Organe und Zellen | [Genaues Bild](#bild), [Bau und Aufgabe](#bau-und-funktion) |
| Vorgang im Körper oder in der Zelle | [Schritt für Schritt](#ablauf), [Ursachenkette](#ursachenkette) |
| Etwas, das sich wiederholt | [Kreislauf](#kreislauf) |
| Ökosystem und Regelung | [Wirkungsgefüge](#wirkungsgefuege) |
| Ähnliche Vorgänge oder Lebewesen | [Zum Verwechseln ähnlich](#gegenueberstellung), [Begriffsnetz](#begriffsnetz) |
| Versuch | [Versuch mit Vermutung](#versuch), [Diagramm lesen](#diagramm-lesen) |
| Alltagsvorstellung, die nicht stimmt | [Irrtum und Wahrheit](#irrtum) |

**Informatik**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Algorithmus oder Ablauf | [Schritt für Schritt](#ablauf), [Vorgerechnet](#loesungsbeispiel) |
| Mehrere Verfahren | [Welches Verfahren passt?](#verfahren-waehlen), [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Fachbegriffe und Aufbau | [Begriffsnetz](#begriffsnetz), [Bau und Aufgabe](#bau-und-funktion) |
| Typischer Fehler | [Irrtum und Wahrheit](#irrtum) |

**Geographie**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Ein Raum oder Land | [Raum untersuchen](#raumsteckbrief), [Genaues Bild](#bild) |
| Mensch und Umwelt, vieles hängt zusammen | [Wirkungsgefüge](#wirkungsgefuege) |
| Entstehung oder Folge | [Ursachenkette](#ursachenkette), [Schritt für Schritt](#ablauf), [Kreislauf](#kreislauf) |
| Klimadiagramm, Karte, Statistik | [Diagramm lesen](#diagramm-lesen) |
| Räume oder Begriffe vergleichen | [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Streitfrage | [Urteil mit Maßstäben](#urteil) |
| Alltagsvorstellung, die nicht stimmt | [Irrtum und Wahrheit](#irrtum) |

**Geschichte**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Ereignisse einer Zeit | [Zeitstrahl mit Bedeutung](#zeitstrahl) |
| Ursachen und Folgen | [Ursachenkette](#ursachenkette) |
| Text- oder Bildquelle | [Quelle befragen](#quelle) |
| Gruppen und Personen | [Wer steht wie zu wem](#figurennetz) |
| Früher und später, zwei Ordnungen | [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Beurteilen und bewerten | [Urteil mit Maßstäben](#urteil) |

**Gemeinschaftskunde**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Einrichtungen und ihre Aufgaben | [Begriffsnetz](#begriffsnetz) |
| Verfahren, zum Beispiel Gesetzgebung | [Schritt für Schritt](#ablauf) |
| Streitfrage | [Urteil mit Maßstäben](#urteil) |
| Beteiligte in einem Konflikt | [Wer steht wie zu wem](#figurennetz) |
| Statistik | [Diagramm lesen](#diagramm-lesen) |
| Ähnliche Begriffe | [Zum Verwechseln ähnlich](#gegenueberstellung) |

**Wirtschaft**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Markt und Zusammenhänge | [Wirkungsgefüge](#wirkungsgefuege), [Ursachenkette](#ursachenkette) |
| Wirtschaftskreislauf | [Kreislauf](#kreislauf) |
| Rechnen | [Vorgerechnet](#loesungsbeispiel) |
| Streitfrage oder Entscheidung | [Urteil mit Maßstäben](#urteil) |
| Statistik | [Diagramm lesen](#diagramm-lesen) |
| Fachbegriffe | [Begriffsnetz](#begriffsnetz), [Zum Verwechseln ähnlich](#gegenueberstellung) |

**Deutsch**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Figuren einer Lektüre | [Wer steht wie zu wem](#figurennetz) |
| Gedicht oder Textstelle deuten | [Behauptung, Beleg, Deutung](#textdeutung) |
| Handlung | [Schritt für Schritt](#ablauf), [Ursachenkette](#ursachenkette) |
| Aufsatz schreiben | [Bauplan zum Schreiben](#schreibbauplan) |
| Grammatik und Rechtschreibung | [Form, Bedeutung, Gebrauch](#form-und-gebrauch), [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Epochen | [Zeitstrahl mit Bedeutung](#zeitstrahl), [Zum Verwechseln ähnlich](#gegenueberstellung) |

**Englisch, Französisch, Spanisch**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Grammatik | [Form, Bedeutung, Gebrauch](#form-und-gebrauch), [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Zeitformen | [Zeitformen auf der Zeitlinie](#zeitenlinie) |
| Vokabeln | [Wörter in Verbindungen](#wortverbindungen), [Eselsbrücke](#eselsbruecke) |
| Texte schreiben | [Bauplan zum Schreiben](#schreibbauplan) |
| Lektüre | [Wer steht wie zu wem](#figurennetz), [Behauptung, Beleg, Deutung](#textdeutung) |
| Landeskunde | [Raum untersuchen](#raumsteckbrief), [Zeitstrahl mit Bedeutung](#zeitstrahl) |

**Latein**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Satz übersetzen | [Satz entschlüsseln](#satz-entschluesseln) |
| Formen und Grammatik | [Form, Bedeutung, Gebrauch](#form-und-gebrauch), [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Vokabeln | [Wörter in Verbindungen](#wortverbindungen), [Eselsbrücke](#eselsbruecke) |
| Römische Geschichte und Sagen | [Zeitstrahl mit Bedeutung](#zeitstrahl), [Wer steht wie zu wem](#figurennetz) |
| Text deuten | [Behauptung, Beleg, Deutung](#textdeutung) |

**Religion**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Streitfrage | [Urteil mit Maßstäben](#urteil) |
| Religionen oder Lehren vergleichen | [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Grundbegriffe | [Begriffsnetz](#begriffsnetz) |
| Text deuten | [Behauptung, Beleg, Deutung](#textdeutung) |
| Geschichte | [Zeitstrahl mit Bedeutung](#zeitstrahl), [Wer steht wie zu wem](#figurennetz) |

**Ethik**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Streitfrage | [Urteil mit Maßstäben](#urteil) |
| Lehren vergleichen | [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Grundbegriffe | [Begriffsnetz](#begriffsnetz) |
| Text deuten | [Behauptung, Beleg, Deutung](#textdeutung) |

**Musik**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Musikstück | [Sehen oder hören, dann deuten](#werk-betrachten) |
| Musiklehre, zum Beispiel Tonleitern | [Vorgerechnet](#loesungsbeispiel), [Eselsbrücke](#eselsbruecke) |
| Epochen und Komponisten | [Zeitstrahl mit Bedeutung](#zeitstrahl), [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Instrumente | [Genaues Bild](#bild), [Bau und Aufgabe](#bau-und-funktion) |

**Kunst**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Bild oder Bauwerk | [Sehen oder hören, dann deuten](#werk-betrachten) |
| Stile und Epochen | [Zum Verwechseln ähnlich](#gegenueberstellung), [Zeitstrahl mit Bedeutung](#zeitstrahl) |
| Technik | [Schritt für Schritt](#ablauf) |

**Sport**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Bewegung | [Schritt für Schritt](#ablauf) |
| Körper und Training | [Genaues Bild](#bild), [Bau und Aufgabe](#bau-und-funktion), [Ursachenkette](#ursachenkette) |
| Diagramm und Pulskurve | [Diagramm lesen](#diagramm-lesen) |
| Ähnliche Begriffe | [Zum Verwechseln ähnlich](#gegenueberstellung) |

**Jedes andere Fach**

| Inhalt | Muster, das passendste zuerst |
|---|---|
| Begriffe | [Begriffsnetz](#begriffsnetz), [Zum Verwechseln ähnlich](#gegenueberstellung) |
| Vorgänge | [Schritt für Schritt](#ablauf), [Ursachenkette](#ursachenkette), [Kreislauf](#kreislauf) |
| Zeit | [Zeitstrahl mit Bedeutung](#zeitstrahl) |
| Meinungen | [Urteil mit Maßstäben](#urteil) |
| Falsche Vorstellungen | [Irrtum und Wahrheit](#irrtum) |

Überall am Ende: [Frag dich selbst](#abrufkarten). In jedem Fach wählbar: [Einfach erklärt](#erklaerung).

## Die Muster

### <a id="loesungsbeispiel"></a>Vorgerechnet

- **Nimm es, wenn** ein Verfahren mit festen Schritten gelernt wird.
- **Nicht:** Das Verfahren sitzt schon: Dann bremst es, besser gleich selbst rechnen.
- **Regeln:** Nur ein richtiges Beispiel, keine falschen dazu. Je Schritt eine Handlung, Probe und eigene Aufgabe gehören nicht zu den Schritten. Zahlen so wählen, dass im Kopf nachgerechnet werden kann.
- **Danach:** Dieselbe Art noch einmal, erst mit einer Lücke im letzten Schritt, dann ganz allein (Rechnen)
- **Beleg, stark:** g = 0,48 in Mathematik. Nur richtige Beispiele wirkten besser als falsche oder gemischte, zusätzliche Erklärfragen schwächten die Wirkung. ([Barbieri u. a. 2023, Lösungsbeispiele in Mathematik (55 Studien)](https://eric.ed.gov/?id=EJ1364058))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="loesungswege"></a>Zwei Lösungswege nebeneinander

- **Nimm es, wenn** dieselbe Aufgabe auf zwei Wegen lösbar ist und einer oft schneller geht.
- **Nicht:** Noch kein Weg sitzt.
- **Regeln:** Beide Wege lösen genau dieselbe Aufgabe und kommen zum selben Ergebnis. Schritte stehen nebeneinander.
- **Danach:** Neue Aufgaben: nur sagen, welcher Weg kürzer ist (Auswahl)
- **Beleg, mittel:** Klasse 7: Wege nebeneinander zu vergleichen half dem Verstehen mehr, als sie nacheinander zu sehen. ([Rittle-Johnson, Star, Durkin 2017, Lösungswege vergleichen](https://cdn.vanderbilt.edu/t2-my/my-prd/wp-content/uploads/sites/3147/2020/01/RittleJohnson_Star_Durkin_2017_ComparisonChapter.pdf), [Alfieri u. a. 2013, Fälle vergleichen (57 Versuche)](https://eric.ed.gov/?id=EJ1000186))
- **Zeichnen:** geht heute als Grafik „vergleich“, dabei können Felder wegfallen

### <a id="verfahren-waehlen"></a>Welches Verfahren passt?

- **Nimm es, wenn** es mehrere Formeln oder Verfahren gibt und man am Aufgabentext erkennen muss, welche passt.
- **Nicht:** Es nur ein Verfahren gibt.
- **Regeln:** Das Merkmal muss man in der Aufgabe sehen können, bevor man rechnet.
- **Danach:** Aufgaben aller Arten gemischt, nie zwei gleiche hintereinander (Zuordnen, dann Rechnen)
- **Beleg, stark:** Gemischt üben, 54 Klassen, Klasse 7: 61 % statt 38 % richtig nach einem Monat. Im Schnitt vieler Mathe-Studien ist der Effekt kleiner (g = 0,34). ([Rohrer u. a. 2020, gemischt üben (54 Klassen)](https://eric.ed.gov/?id=EJ1237752), [Brunmair, Richter 2019, gemischt üben (59 Studien)](https://pubmed.ncbi.nlm.nih.gov/31556629/))
- **Zeichnen:** geht heute als Grafik „vergleich“, dabei können Felder wegfallen

### <a id="bild-zur-formel"></a>Vom Beispiel zur Formel

- **Nimm es, wenn** eine Formel oder ein abstrakter Begriff neu ist.
- **Nicht:** Die Formel bekannt ist und nur geübt wird.
- **Regeln:** Genau drei Stufen mit denselben Zahlen: etwas zum Anfassen, dann eine einfache Zeichnung oder Tabelle, dann die Formel.
- **Danach:** Neue Lage, die Formel selbst einsetzen (Rechnen)
- **Beleg, mittel:** Übersichtsarbeit empfiehlt, konkret zu beginnen und schrittweise abstrakter zu werden. Eine spätere Arbeit bezweifelt, dass das überall gilt. ([Fyfe u. a. 2014, vom Konkreten zum Abstrakten (Übersicht)](https://eric.ed.gov/?id=EJ1036777))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="darstellungswechsel"></a>Vier Seiten derselben Sache

- **Nimm es, wenn** ein Zusammenhang als Text, Tabelle, Term und Graph vorkommt.
- **Nicht:** Der Stoff keine Zahlen enthält.
- **Regeln:** Überall dieselben Zahlen. Der wichtigste Teil sind die Verbindungen: wo man dieselbe Zahl in jeder Darstellung findet.
- **Danach:** Zu einem Graphen den Term finden und umgekehrt (Zuordnen)
- **Beleg, mittel:** Text und Bild dicht beisammen gehört zu den wirksamsten Regeln der Gestaltung. Zum Wechsel bei Funktionen selbst habe ich keine Zusammenfassung gefunden. ([Noetel u. a. 2022, Gestaltung von Lernmaterial (29 Übersichten)](https://eric.ed.gov/?id=EJ1338120))
- **Zeichnen:** geht heute als Grafik „funktion“, dabei können Felder wegfallen

### <a id="gegenueberstellung"></a>Zum Verwechseln ähnlich

- **Nimm es, wenn** zwei Dinge leicht verwechselt werden oder sich in festen Merkmalen unterscheiden.
- **Nicht:** Die beiden nichts gemeinsam haben, oder es ganz neue Vokabeln sind.
- **Regeln:** Gleiche Merkmale für beide, entscheidendes zuerst. Zuerst das Gemeinsame, zuletzt der Merksatz.
- **Danach:** Merkmale gemischt zuordnen (Zuordnen)
- **Beleg, stark:** Fälle vergleichen: d = 0,50. Am besten wirkt es, nach Gemeinsamem zu suchen und den Merksatz erst danach zu geben. Bei Wörtern half Mischen nicht, sondern schadete (g = -0,39). ([Alfieri u. a. 2013, Fälle vergleichen (57 Versuche)](https://eric.ed.gov/?id=EJ1000186), [Brunmair, Richter 2019, gemischt üben (59 Studien)](https://pubmed.ncbi.nlm.nih.gov/31556629/))
- **Zeichnen:** geht heute als Grafik „vergleich“, dabei können Felder wegfallen

### <a id="ursachenkette"></a>Ursachenkette

- **Nimm es, wenn** eins zum anderen führt und die Kette ein Ende hat: Ursache, Wirkung, Folge.
- **Nicht:** Es nur zeitlich nacheinander passiert, oder das Ende wieder auf den Anfang zurückwirkt.
- **Regeln:** Jedes Glied folgt wirklich aus dem davor. Das weil steht am Pfeil.
- **Danach:** Glieder ordnen, dann fragen: Was fällt weg, wenn ein Glied fehlt? (Reihenfolge)
- **Beleg, mittel:** Wer eine gezeichnete Ursachenkette zum Text hatte, verstand die Zusammenhänge besser und löste mehr neue Fragen als beim Wiederlesen. ([McCrudden u. a. 2007, Ursachenketten zum Text](https://eric.ed.gov/?id=EJ768339), [McCrudden u. a. 2009, Ursachenketten zum Text](https://eric.ed.gov/?id=EJ821419))
- **Zeichnen:** geht heute als Grafik „ablauf“, dabei können Felder wegfallen

### <a id="wirkungsgefuege"></a>Wirkungsgefüge

- **Nimm es, wenn** mehrere Größen sich gegenseitig beeinflussen oder eine Folge auf ihre Ursache zurückwirkt.
- **Nicht:** Es nur eine gerade Kette ist.
- **Regeln:** Größen sind Dinge, die mehr oder weniger werden können. dann ist nur mehr oder weniger und ergibt den Satz: Je mehr (von), desto (dann) (zu). Lies ihn dir vor, er muss stimmen. Beispiel: Je mehr Regen, desto weniger Staub.
- **Danach:** Was passiert, wenn eine Größe steigt? (Aus dem Kopf)
- **Beleg, mittel:** Begriffsnetze allgemein: g = 0,43 beim Anschauen, 0,72 beim Selbermachen. Für Wirkungsgefüge im Erdkundeunterricht fand ich keine Messung. ([Schroeder u. a. 2018, Begriffsnetze (142 Vergleiche)](https://eric.ed.gov/?id=EJ1179084))
- **Zeichnen:** geht heute als Grafik „beziehungen“, dabei können Felder wegfallen

### <a id="begriffsnetz"></a>Begriffsnetz

- **Nimm es, wenn** mehrere Fachbegriffe, Ämter oder Einrichtungen zusammengehören und man wissen muss, wie.
- **Nicht:** Es weniger als vier Begriffe sind oder eine klare Reihenfolge gibt.
- **Regeln:** Auf jedem Pfeil steht ein Verb. Pfeil und Begriffe ergeben zusammen einen richtigen Satz.
- **Danach:** Pfeile fehlen: selbst beschriften (Lücken). Selbermachen wirkt stärker als Anschauen.
- **Beleg, stark:** 142 Vergleiche, in allen Fächern: g = 0,43 beim Anschauen, 0,72 beim Selbermachen. ([Schroeder u. a. 2018, Begriffsnetze (142 Vergleiche)](https://eric.ed.gov/?id=EJ1179084))
- **Zeichnen:** geht heute als Grafik „beziehungen“, dabei können Felder wegfallen

### <a id="ablauf"></a>Schritt für Schritt

- **Nimm es, wenn** etwas in fester Reihenfolge abläuft.
- **Nicht:** Die Reihenfolge egal ist oder es um das Schreiben eines Textes geht.
- **Regeln:** Je Schritt ein Ort oder eine Handlung und was dabei geschieht. Nur Schritte aus dem Stoff.
- **Danach:** Schritte ordnen (Reihenfolge)
- **Beleg, mittel:** Bilder zum Text helfen dem Verstehen (g = 0,39), Ablaufbilder so gut wie andere. Kleine Abschnitte helfen ebenfalls. ([Guo u. a. 2020, Bilder zum Text (39 Studien)](https://eric.ed.gov/?id=EJ1248499), [Noetel u. a. 2022, Gestaltung von Lernmaterial (29 Übersichten)](https://eric.ed.gov/?id=EJ1338120))
- **Zeichnen:** geht heute als Grafik „ablauf“, dabei können Felder wegfallen

### <a id="kreislauf"></a>Kreislauf

- **Nimm es, wenn** nach dem letzten Schritt wirklich wieder der erste kommt.
- **Nicht:** Es einen Anfang und ein Ende gibt.
- **Regeln:** Der letzte Schritt führt sachlich zum ersten. Der Antrieb steht in der Mitte.
- **Danach:** Abbildung beschriften
- **Beleg, mittel:** Wie beim Ablauf: Bilder zum Text g = 0,39. ([Guo u. a. 2020, Bilder zum Text (39 Studien)](https://eric.ed.gov/?id=EJ1248499))
- **Zeichnen:** geht heute als Grafik „kreislauf“, dabei können Felder wegfallen

### <a id="zeitstrahl"></a>Zeitstrahl mit Bedeutung

- **Nimm es, wenn** mehrere Ereignisse mit Jahreszahl zusammengehören.
- **Nicht:** Es weniger als drei Zeitpunkte sind oder keine Jahreszahlen im Stoff stehen.
- **Regeln:** Nur Jahreszahlen aus dem Stoff. Zu jedem Ereignis steht, was sich dadurch änderte. Ein Wendepunkt ist markiert.
- **Danach:** Ereignisse ordnen, dann begründen, welches am meisten änderte
- **Beleg, schwach:** Im Geschichtsunterricht üblich, eine gute Messung fand ich nicht. Zahlen allein reichen nicht, deshalb das Feld Bedeutung.
- **Zeichnen:** geht heute als Grafik „zeitstrahl“, dabei können Felder wegfallen

### <a id="irrtum"></a>Irrtum und Wahrheit

- **Nimm es, wenn** viele etwas Falsches glauben, das dem Stoff widerspricht.
- **Nicht:** Kein verbreiteter Irrtum bekannt ist. Nie einen erfinden.
- **Regeln:** Erst den Irrtum nennen und klar als falsch kennzeichnen, dann sofort das Richtige mit Grund.
- **Danach:** Richtig oder falsch, mit Begründung
- **Beleg, stark:** Texte, die den Irrtum nennen und widerlegen, wirken besser als andere Texte: g = 0,41, sehr gleichmäßig in vielen Bereichen. ([Schroeder, Kucera 2022, Irrtümer widerlegen (44 Vergleiche)](https://eric.ed.gov/?id=EJ1334754))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="drei-ebenen"></a>Sehen, Teilchen, Formel

- **Nimm es, wenn** ein Stoff oder eine Reaktion erklärt wird.
- **Nicht:** Es nur um Sicherheit oder Geschichte der Chemie geht.
- **Regeln:** Erst was man sieht, dann was die Teilchen tun, zuletzt die Formel. Die Verbindung sagt, welches Zeichen für welches Teilchen steht.
- **Danach:** Beobachtung, Teilchenbild und Formel zuordnen (Zuordnen)
- **Beleg, mittel:** Kleine Studie, 42 Schüler: Mit mehreren Darstellungen verstanden mehr das Teilchenmodell richtig. Der Wechsel zwischen den Ebenen fällt allen schwer. ([Adadan u. a. 2009, Teilchenmodell (42 Schüler)](https://eric.ed.gov/?id=EJ866502), [Royal Society of Chemistry, Wechsel zwischen den Ebenen](https://edu.rsc.org/education-research/students-struggle-with-multiple-representations/4011073.article))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="versuch"></a>Versuch mit Vermutung

- **Nimm es, wenn** ein Versuch oder Experiment beschrieben ist.
- **Nicht:** Im Stoff keine Beobachtung steht.
- **Regeln:** Beobachtung und Erklärung streng trennen. Die Vermutung kommt vor der Beobachtung, damit man selbst nachdenkt.
- **Danach:** Beobachtung oder Erklärung? Sätze einsortieren (Zuordnen)
- **Beleg, mittel:** Forschendes Lernen wirkt, wenn es angeleitet ist (d = 0,50). Zum Vermuten vorab gibt es kleinere Studien. ([Lazonder, Harmsen 2016, angeleitetes Forschen (72 Studien)](https://eric.ed.gov/?id=EJ1108443))
- **Zeichnen:** geht heute als Grafik „ablauf“, dabei können Felder wegfallen

### <a id="bild"></a>Genaues Bild

- **Nimm es, wenn** man wissen muss, wie etwas wirklich aussieht und wo die Teile liegen, zum Beispiel ein Organ, eine Zelle, ein Gerät oder eine Landschaft.
- **Nicht:** Es nur um einen Ablauf oder einen Gedanken geht.
- **Regeln:** Das Bild gibt es schon, du zeichnest nichts. Schreibe zu den Teilen darauf, welche Aufgabe sie haben. Steht zu einem Teil nichts im Lernstoff, lass ihn weg. Schreibe am Ende, wie sie zusammenarbeiten.
- **Danach:** Bild ohne Beschriftung: Teile selbst benennen und die Aufgabe dazu sagen (Abbildung beschriften)
- **Beleg, mittel:** Genaue Bilder helfen eher, wenn es um Form und Lage geht, einfache Bilder eher beim Übertragen auf Neues. Die Ergebnisse sind gemischt. Darum: Bau am genauen Bild, Vorgang als einfaches Schema. ([Skulmowski, Rey u. a. 2021, Genaue oder vereinfachte Bilder (Übersicht)](https://link.springer.com/article/10.1007/s10648-021-09638-1), [Menendez u. a., Schlichte und detailreiche Schaubilder in Biologie](https://par.nsf.gov/servlets/purl/10356363), [Guo u. a. 2020, Bilder zum Text (39 Studien)](https://eric.ed.gov/?id=EJ1248499))
- **Zeichnen:** ein fertiges, geprüftes Bild mit freier Lizenz, die KI zeichnet nicht

### <a id="erklaerung"></a>Einfach erklärt

- **Nimm es, wenn** ein Gedanke oder Grund sich in wenigen Sätzen besser erklären lässt als mit einem Bild oder Schema.
- **Nicht:** Es feste Teile, Schritte oder Vergleiche gibt, die man besser sieht.
- **Regeln:** Erkläre wie jemand, der es gut verstanden hat. Zuerst der wichtigste Satz, dann Fragen, die man sich wirklich stellt, vor allem warum. Antworte in ganzen, kurzen Sätzen.
- **Danach:** In eigenen Worten erklären, ohne hinzusehen (Aus dem Kopf)
- **Beleg, mittel:** Sich etwas selbst zu erklären hilft (g = 0,55). Den Text in Fragen und Antworten zu gliedern bereitet darauf vor, das selbst ist nicht einzeln gemessen. ([Bisra u. a. 2018, Selbsterklären (64 Arbeiten)](https://eric.ed.gov/?id=EJ1186664))
- **Zeichnen:** nichts, nur Text

### <a id="bau-und-funktion"></a>Bau und Aufgabe

- **Nimm es, wenn** Teile eines Körpers, einer Zelle oder eines Geräts eine Aufgabe haben.
- **Nicht:** Nur Namen ohne Aufgaben im Stoff stehen.
- **Regeln:** Zu jedem Teil: wie es gebaut ist und warum das für die Aufgabe gut ist.
- **Danach:** Abbildung beschriften, dann: Was wäre, wenn die Wand dicker wäre?
- **Beleg, mittel:** Beschriftung direkt am Bild und Hervorheben gehören zu den wirksamsten Gestaltungsregeln (Hervorheben d = 0,38). ([Noetel u. a. 2022, Gestaltung von Lernmaterial (29 Übersichten)](https://eric.ed.gov/?id=EJ1338120), [Alpizar u. a. 2020, Hervorheben (29 Studien)](https://eric.ed.gov/?id=EJ1269127))
- **Zeichnen:** geht heute als Grafik „vergleich“, dabei können Felder wegfallen

### <a id="quelle"></a>Quelle befragen

- **Nimm es, wenn** eine Text- oder Bildquelle im Lernstoff steht.
- **Nicht:** Keine Quelle im Stoff steht. Nie eine erfinden.
- **Regeln:** Erst Herkunft, dann Inhalt. Was man nicht weiß, steht als nicht bekannt da.
- **Danach:** Zweite Quelle danebenlegen: Wo widersprechen sie sich? (Aus dem Kopf)
- **Beleg, mittel:** 236 Schüler, fünf Schulen: Wer so mit Quellen arbeitete, war besser in Wissen, Lesen und Quellenkritik. ([Reisman 2012, Lesen wie Historiker (236 Schüler)](https://doi.org/10.1080/07370008.2011.634081))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="urteil"></a>Urteil mit Maßstäben

- **Nimm es, wenn** eine Streitfrage vorkommt, bei der es gute Gründe auf mehreren Seiten gibt.
- **Nicht:** Im Stoff keine Streitfrage mit Gründen für beide Seiten steht. Die Frage durch Tatsachen entschieden ist.
- **Regeln:** Mindestens ein Grund je Seite, gleich lang. Zu jedem Grund der Maßstab. Kein eigenes Urteil der KI.
- **Danach:** Eigenes Urteil mit einem Maßstab schreiben (Aus dem Kopf)
- **Beleg, mittel:** Kritisches Denken lässt sich lehren (g = 0,30), am besten mit echten Fragen und Gespräch. Die Maßstäbe verlangt der Bildungsplan. ([Abrami u. a. 2015, kritisches Denken](https://eric.ed.gov/?id=EJ1061695), [Lehrerfortbildung Baden-Württemberg, politisches Urteilen](https://www.lehrerfortbildung-bw.de/u_gewi/gk/gym/bp2016/fb5/2_komp/3_urteil/1_politik/politisches_urteilen.pdf))
- **Zeichnen:** geht heute als Grafik „vergleich“, dabei können Felder wegfallen

### <a id="diagramm-lesen"></a>Diagramm lesen

- **Nimm es, wenn** Zahlen, eine Kurve, ein Klimadiagramm oder eine Statistik vorkommen.
- **Nicht:** Keine Zahlen im Stoff stehen.
- **Regeln:** Erst ablesen, dann beschreiben, dann erklären. Am Ende, was man nicht ablesen kann. Nur Zahlen aus dem Stoff.
- **Danach:** Trainer Diagramme, dann ein neues selbst beschreiben
- **Beleg, mittel:** Anfänger schauen vor allem auf Titel und Achsen, Geübte auf die Daten. Anleitung beim Lesen half in mehreren kleineren Studien. ([Atkins, McNeal 2018, Klimadiagramme lesen](https://eric.ed.gov/?id=EJ1205751))
- **Zeichnen:** geht heute als Grafik „saeulen“, dabei können Felder wegfallen

### <a id="form-und-gebrauch"></a>Form, Bedeutung, Gebrauch

- **Nimm es, wenn** eine Grammatikregel oder Rechtschreibregel gelernt wird.
- **Nicht:** Es nur um einzelne Wörter geht.
- **Regeln:** Die Regel offen sagen, nicht erraten lassen. Formen nur, wenn sie im Stoff stehen. Der Vergleich mit dem Deutschen nur, wo er vor einem Fehler schützt.
- **Danach:** Form einsetzen, danach zwei Zeiten gemischt (Lücken)
- **Beleg, stark:** 41 Studien: Regeln offen zu erklären wirkt besser als erraten lassen, bei einfachen und schweren Regeln, auch beim freien Sprechen. ([Spada, Tomita 2010, Grammatik offen erklären (41 Studien)](https://eric.ed.gov/?id=EJ883419))
- **Zeichnen:** geht heute als Grafik „vergleich“, dabei können Felder wegfallen

### <a id="zeitenlinie"></a>Zeitformen auf der Zeitlinie

- **Nimm es, wenn** Zeitformen einer Fremdsprache auseinandergehalten werden müssen.
- **Nicht:** Es nur um die Bildung der Form geht.
- **Regeln:** Lage ist punkt (ein Moment), spanne (dauert) oder bis_jetzt (reicht in die Gegenwart).
- **Danach:** Satz der passenden Stelle zuordnen (Zuordnen)
- **Beleg, schwach:** Offenes Erklären ist gut belegt, die Zeitlinie als Bild habe ich nicht einzeln gemessen gefunden. ([Spada, Tomita 2010, Grammatik offen erklären (41 Studien)](https://eric.ed.gov/?id=EJ883419))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="wortverbindungen"></a>Wörter in Verbindungen

- **Nimm es, wenn** Vokabeln oder feste Wendungen gelernt werden.
- **Nicht:** Es um eine Regel geht.
- **Regeln:** Je Wort eine typische Verbindung und ein kurzer Satz. Ähnlich klingende neue Wörter nicht zusammen in eine Gruppe.
- **Danach:** Trainer Vokabeln: erst erkennen, dann schreiben, mit wachsenden Abständen
- **Beleg, stark:** Verteilt lernen: mittlerer bis großer Effekt in 48 Versuchen, große Abstände halten länger. Einmal üben reicht nicht: Nach einiger Zeit waren nur noch 25 bis 39 % da. ([Kim, Webb 2022, verteiltes Lernen in Fremdsprachen (48 Versuche)](https://ir.lib.uwo.ca/etd/8600/), [Webb u. a. 2020, Vokabeln üben (22 Studien)](https://eric.ed.gov/?id=EJ1277328))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="satz-entschluesseln"></a>Satz entschlüsseln

- **Nimm es, wenn** ein lateinischer Satz übersetzt wird.
- **Nicht:** Kein ganzer Satz im Stoff steht.
- **Regeln:** Reihenfolge: Prädikat, Subjekt, Objekte, Rest. Zu jedem Wort die Form. Objekt ist, wonach das Verb fragt (Wem? Wen oder was?), Angabe ist, wann, wo oder wie. Nur Sätze aus dem Stoff.
- **Danach:** Neuer Satz: erst Rollen zuordnen, dann übersetzen
- **Beleg, schwach:** Übliches Verfahren im Unterricht. Welche Übersetzungsmethode besser ist, hat kaum jemand gemessen. ([LMU München, Fachdidaktik Latein, Übersetzungsmethoden](https://www.fachdidaktik.klassphil.uni-muenchen.de/download/__bersetzungsmethoden.pdf))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="textdeutung"></a>Behauptung, Beleg, Deutung

- **Nimm es, wenn** ein Gedicht, eine Textstelle oder ein Zitat gedeutet wird.
- **Nicht:** Kein Textbeleg im Stoff steht. Nie ein Zitat erfinden.
- **Regeln:** Zitate nur wörtlich aus dem Stoff. Nicht nur das Stilmittel nennen, sondern was es bewirkt.
- **Danach:** Neue Stelle: Wirkung und Deutung selbst schreiben (Trainer Schreiben)
- **Beleg, schwach:** Schreiben mit fester Vorgehensweise wirkt stark (0,82), reine Mustertexte wenig (0,25). Für das Deuten selbst fand ich keine Messung. ([Graham, Perin 2007, Schreiben lehren (123 Arbeiten)](https://eric.ed.gov/?id=EJ772018))
- **Zeichnen:** geht heute als Grafik „vergleich“, dabei können Felder wegfallen

### <a id="figurennetz"></a>Wer steht wie zu wem

- **Nimm es, wenn** mehrere Personen, Figuren oder Gruppen etwas miteinander zu tun haben.
- **Nicht:** Weniger als drei vorkommen.
- **Regeln:** Nur Namen und Beziehungen aus dem Stoff. Auf dem Pfeil steht ein Verb. Jeder Pfeil verbindet genau zwei einzelne Namen.
- **Danach:** Pfeile fehlen: selbst beschriften
- **Beleg, mittel:** Netze mit beschrifteten Pfeilen wirken auch außerhalb der Naturwissenschaften. Figuren wurden nicht einzeln gemessen. ([Schroeder u. a. 2018, Begriffsnetze (142 Vergleiche)](https://eric.ed.gov/?id=EJ1179084))
- **Zeichnen:** geht heute als Grafik „beziehungen“, dabei können Felder wegfallen

### <a id="schreibbauplan"></a>Bauplan zum Schreiben

- **Nimm es, wenn** der Stoff sagt, wie man eine Textart schreibt, zum Beispiel Inhaltsangabe oder Erörterung.
- **Nicht:** Es nur um den Inhalt eines Textes geht.
- **Regeln:** Je Baustein ein Zweck und ein Satzanfang. Ziele so, dass man sie selbst abhaken kann. Keinen fertigen Aufsatz schreiben.
- **Danach:** Trainer Schreiben: einen Baustein selbst schreiben
- **Beleg, stark:** Klasse 4 bis 12: feste Vorgehensweise 0,82, klare Ziele 0,70, Mustertexte allein nur 0,25. ([Graham, Perin 2007, Schreiben lehren (123 Arbeiten)](https://eric.ed.gov/?id=EJ772018))
- **Zeichnen:** geht heute als Grafik „ablauf“, dabei können Felder wegfallen

### <a id="raumsteckbrief"></a>Raum untersuchen

- **Nimm es, wenn** eine Landschaft, ein Land oder eine Stadt vorgestellt wird.
- **Nicht:** Es um einen allgemeinen Vorgang ohne Ort geht.
- **Regeln:** Nicht nur aufzählen: Der Zusammenhang sagt, was die Natur mit der Nutzung zu tun hat.
- **Danach:** Neuer Raum: Zusammenhang selbst formulieren (Aus dem Kopf)
- **Beleg, schwach:** Üblich im Unterricht, nicht einzeln gemessen. Der Satz mit weil und deshalb stützt sich auf Studien zum Selbsterklären (g = 0,55). ([Bisra u. a. 2018, Selbsterklären (64 Arbeiten)](https://eric.ed.gov/?id=EJ1186664))
- **Zeichnen:** geht heute als Grafik „mindmap“, dabei können Felder wegfallen

### <a id="werk-betrachten"></a>Sehen oder hören, dann deuten

- **Nimm es, wenn** ein Bild, Bauwerk oder Musikstück beschrieben wird.
- **Nicht:** Es um Technik oder Lebensdaten geht.
- **Regeln:** Streng trennen: erst was jeder sehen oder hören kann, dann die Mittel, dann die Wirkung, zuletzt die Deutung.
- **Danach:** Beschreibung oder Deutung? Sätze einsortieren (Zuordnen)
- **Beleg, schwach:** Übliche Reihenfolge im Kunst- und Musikunterricht. Eine Messung habe ich nicht gesucht.
- **Zeichnen:** geht heute als Grafik „ablauf“, dabei können Felder wegfallen

### <a id="eselsbruecke"></a>Eselsbrücke

- **Nimm es, wenn** man etwas auswendig können muss, das keinen Grund hat, zum Beispiel eine Reihenfolge.
- **Nicht:** Man es verstehen kann. Eine Erklärung ist immer besser.
- **Regeln:** Nur bekannte oder ganz einfache Merksprüche. Danach sofort ohne Hilfe abfragen.
- **Danach:** Ohne Spruch abfragen, nach einem Tag noch einmal
- **Beleg, schwach:** Hilft am Anfang, verblasst ohne Wiederholen schnell. In der großen Übersicht als wenig nützlich eingestuft. ([Dunlosky u. a. 2013, zehn Lernmethoden im Vergleich](https://www.psychologicalscience.org/publications/journals/pspi/learning-techniques.html), [Eselsbrücken und Abfragen bei Vokabeln, 2019](https://link.springer.com/article/10.3758/s13421-019-00936-2))
- **Zeichnen:** braucht in der App eine neue Darstellung

### <a id="abrufkarten"></a>Frag dich selbst

- **Nimm es, wenn** etwas behalten werden soll, also am Ende jeder Einheit.
- **Nicht:** Der Stoff noch nicht erklärt wurde.
- **Regeln:** Eine Frage, ein Gedanke. Mindestens eine Frage beginnt mit Warum. Die Frage verrät die Antwort nicht.
- **Danach:** Wiederholen nach 1, 2, 4, 7, 14 und 28 Tagen
- **Beleg, stark:** Sich abfragen: g = 0,50 im echten Unterricht, 222 Studien mit 48 478 Lernenden. Mit verteiltem Üben die am besten belegte Lernmethode. ([Yang u. a. 2021, Abfragen im Unterricht (222 Studien)](https://pubmed.ncbi.nlm.nih.gov/33683913/), [Dunlosky u. a. 2013, zehn Lernmethoden im Vergleich](https://www.psychologicalscience.org/publications/journals/pspi/learning-techniques.html))
- **Zeichnen:** braucht in der App eine neue Darstellung
