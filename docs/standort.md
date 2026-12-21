# Musika – Standort nach dem Prototyp und nächste Stufen

Stand: 2026-12-21 abends. Anlass: Quentin fragt, ob wir noch in der Konzeptphase sind, und verlangt, dass
die Oberfläche beim Schreiben so weit hilft wie irgend möglich (Formatierung, Einfärbung, Vorschläge, Elemente).
Geprüft: main nach PR 31, Bilder der Werkbank, `befunde.md`, Quentins Funde vom Tag. Maßgeblich für die Umsetzung
ab jetzt; der Bauplan gilt für Stufen 1 bis 5 als erledigt.

## 1. Wo wir stehen

**Die Sprache hat den Test bestanden, der Arbeitsablauf noch nicht.** Ein ganzer Song (Stück 13, 104 Takte)
steht in rund 40 Zeilen, wird geprüft, klingt und rechnet zehnmal schneller als Echtzeit. Das war die offene
Wette des Konzepts. Unbewiesen ist, ob man darin gern *arbeitet*: Bisher hat niemand ein Stück in der Werkbank
von einem leeren Blatt aus gebaut. Die Phase heißt deshalb **Erprobung**: Es wird nicht mehr nach Plan in die
Breite gebaut, sondern das, was beim echten Arbeiten fehlt.

Was trägt: Definitionen mit Typ im Zellenkopf, Sonden, Ablaufansicht, Fach-Editoren, die in den Text schreiben,
Fehlermeldungen an der Stelle, Vorausrechnen statt Echtzeit.

Was der Prototyp gegenüber dem Konzept schuldig bleibt, nach Gewicht:

1. **Umbenennen sprengt die Kette.** Verweise laufen über Namen, und die Werkbank kennt kein Umbenennen.
   Quentin (2026-12-21): Namen im Quelltext sind in Ordnung, wie beim Programmieren üblich, aber Umbenennen
   muss kontextsensitiv sein. Die frühere Regel "nur IDs" gilt damit nur noch innerhalb des Rechners.
2. **Der Editor ist ein nacktes Textfeld.** Keine Einfärbung, keine Formatierung, Vorschläge nur nach `|`.
   Die vier Fach-Editoren hängen am "ersten Literal der Zelle" und ändern Text durch Suchen und Ersetzen.
3. **Versteckter Zusammenhang.** `ramp` läuft über die Länge des umgebenden Abschnitts, ohne dass man es sieht.
4. **Klangtiefe ist der dünnste Teil**, obwohl sie der erklärte Schwerpunkt ist: `delay`, `integral`, `level`,
   `compressor`, `width`, Aufnahmen fehlen; die Stücke 6, 7, 10, 11, 12 und 15 sind noch nicht scharf geprüft.

## 2. Entscheidungen (kippbar)

**E1 Text ist die Wahrheit, der Baum wird daraus abgeleitet.** Quelltext mit Namen, Projektdatei ist `.mus`-Klartext
(beides Quentin, 2026-12-21). Die Werkbank liest nach jeder Änderung neu, wie bisher. Der Baum mit IDs bleibt
das Innere von Prüfer und Rechner. Alles, was der Editor ändert, sind Textänderungen an genau bekannten Stellen.

**E2 Ein Mechanismus für alle Editorhilfe: Knoten unter der Schreibmarke.** Leser und Auflöser liefern zu jedem
Knoten seinen Textbereich, seinen Typ und bei Namen die Definition, an die er gebunden ist. Einfärbung,
Schwebehilfe, Fehlerstelle, Sonde, Fach-Editor und Umbenennen hängen alle an dieser Tabelle. Es gibt keine
Sonderfälle je Zellenform und kein Suchen und Ersetzen im Text mehr.

**E2b Umbenennen folgt der Bindung, nicht der Schreibweise.** F2 auf einem Namen ändert die Definition und
genau die Stellen, die an sie gebunden sind: Definitionen, Funktionseingänge (auch als benannte Argumente an den
Aufrufstellen), lokale Namen im Block. Ein gleichnamiger lokaler Name oder ein Feld bleibt unberührt. Felder
von Bündeln werden über alle Bündel umbenannt, die in denselben Ablauf oder dieselbe Ableitung (`change`)
eingehen, samt `flow.feld` und `only(...)`; vor dem Übernehmen zeigt eine Liste die betroffenen Stellen.

**E3 Zusammenhang ist benannt und sichtbar.** Es gibt genau vier Eingänge, die sich aus dem umgebenden Behälter
ergeben: `time`, `progress` (0 bis 1), `length`, `instance`; in einer Stimme zusätzlich das Ereignis `e`.
Sie verhalten sich wie Felder in Blenders Geometry Nodes (Position, Index): ein Ausdruck, der sie liest, wird
dort ausgewertet, wo er eingesetzt ist. `ramp(a, b)` ist Bibliothek: `a + (b - a) * progress`. Der Editor färbt
diese Eingänge eigens und nennt im Zellenkopf den Behälter ("über: Abschnitt, 8 Takte"). Auf oberster Ebene ist
der Behälter das ganze Stück.

**E4 Abschnitte teilen keinen Gültigkeitsbereich.** Ein Abschnitt ist ein Wert. Gemeinsames steht in einer
Definition oder wird abgeleitet (`change`). Felder sehen ihre Geschwister nicht; wer Zwischenwerte braucht,
schreibt einen Block mit lokalen Namen vor das Bündel. `flow.feld` ist die einzige Stelle, an der Abschnitte
zusammenfließen.

**E5 Ein Stück hat die Länge seines Ablaufs.** Gibt es einen Ablauf, ist die Taktleiste der Song; eine Schleife
ist eine Auswahl darauf (Klick auf einen Abschnitt, Ziehen auf der Leiste). Ohne Ablauf läuft ein Fenster von
8 Takten in der Schleife. Das Feld "bars" entfällt.

## 3. Stufe 6: Editorhilfe am Knoten

Reihenfolge ist Pflicht, jeder Schritt ein PR. GUI-Tests mit Bildern wie bisher.

| Schritt | Inhalt | Abnahme |
|---|---|---|
| **6a Bereichstabelle und Umbenennen** | Leser und Auflöser liefern je Knoten Textbereich, Typ und Bindung (E2). Umbenennen nach E2b mit Vorschau. Fach-Editoren und "Alt+Auf/Ab" ändern den Text über den Bereich ihres Knotens. Zellen bleiben Text, Datei bleibt `.mus` | Umbenennen von `verse` in Stück 13 ändert alle gebundenen Stellen und nichts am Klang; ein lokaler Name `a` in `fill` lässt andere `a` unberührt; Feld `drum_parts` umbenennen trifft alle Abschnitte und `flow.drum_parts` |
| **6b Formatierung** | Der Drucker behält Kommentare. Beim Übernehmen wird eine fehlerfrei lesbare Zelle neu gedruckt (Lesen, Drucken, Lesen ergibt denselben Baum): einheitliche Abstände; Ketten über der Zeilenbreite brechen vor jedem `\|`; Listen von Bündeln ein Element je Zeile; `notes(...)` klappt zu einer Zeile zusammen, solange das Notenblatt offen ist | Stück 13 gedruckt ist lesbar ohne Handarbeit |
| **6c Einfärbung nach Bedeutung** | Farbe eines Namens = Zeitform seines Typs (fest, Ereignisse, Signal, Funktion, Bündel), dieselben Farben wie Sonden und Spuren der Ablaufansicht. Einheiten gedämpft, Zusammenhangs-Eingänge (E3) eigene Farbe, Kommentare grau, Fehler unterstrichen am Knoten | Bild von Stück 1 und 13 |
| **6d Knoten unter der Marke** | Leiste unter der Zelle zeigt den Pfad der umgebenden Knoten (anklickbar). Die Sonde zeigt den gewählten Teilausdruck (jeder Schritt einer Kette ist abhörbar und sichtbar). Der Fach-Editor gehört zum gewählten Knoten: Zahl (Regler, Ziehen auf der Zahl, Bereich aus der Einheit), Muster (Kacheln), `notes`, `curve`, Wahrheitswert (Schalter), Notenname (Klaviatur), Auswahl aus Liste (`minor`, `saw`). Editoren ersetzen den Textbereich ihres Knotens | Regler auf `150 Hz` mitten in der Bass-Zelle von Stück 13; Kacheln auf dem zweiten Muster einer Zelle |
| **6e Vorschläge überall** | Nach `\|` (vorhanden), nach `.` Felder aus dem Typ, in Klammern die Signatur mit hervorgehobenem Eingang, Einheit und Vorgabe; benannte Eingänge; nach einer Zahl die Einheiten, die der Eingang annimmt; Rangfolge nach Typpassung. Jeder Eintrag zeigt Typ und einen Satz Erklärung (Eingebaute: Tabelle im Kern; eigene: Kommentar über der Definition). Schweben über einem Knoten: Typ und Wert an der Abspielmarke | Bild je Fall |
| **6f Reparaturen und Umbau** | Meldungen, die einen Ausweg nennen, bieten ihn als Taste an (`with(accent: 0)` einfügen, Einheit ergänzen). "Als Definition herausziehen" für den gewählten Knoten, "Einsetzen" als Umkehrung. Leere Zelle schlägt vor, was fehlt (`output`, `tempo`) | Fehlerfälle 1 bis 5 aus `fehler.md` mit einem Tastendruck behoben |
| **6g Sprache und Transport** | E3 (`progress`, `length`, `instance` als Eingänge, `ramp` in die Bibliothek), E5 (Taktleiste = Song, Schleife als Auswahl) | Stücke 4, 9, 13 unverändert im Klang |

**Testpunkt nach 6d:** Quentin baut ein eigenes Stück von 16 Takten vom leeren Blatt. Was ihn dabei aufhält,
bestimmt die Reihenfolge des Rests.

## 4. Stufe 7: Klangtiefe

Nach dem Testpunkt. `delay`, `integral` (Regel 6), `level`, `compressor`, `width`, `voices: 1` mit Gleiten,
Wellenform- und Spektrum-Sonde. Abnahme: Stücke 6, 7, 10, 11, 15 klingen. Aufnahmen (Stück 12) danach.

## 5. Zurückgestellt

Graph-Ansicht, Tastaturgrammatik, Pult, Regel "nur hier", Puffer je Definition, Echtzeit-Rechner, Paketierung.
"Nur hier" kommt nach Stufe 7 wieder auf den Tisch.
