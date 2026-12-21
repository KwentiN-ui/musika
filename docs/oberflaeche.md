# Musika – Oberfläche (Entwurf 2, eingedampft)

Stand: 2026-12-20. Baut auf `konzept.md` auf (Verlauf, Quelle, Funktion, Name).

## Zwei Strukturelemente

### Kette
Eine Spur ist eine Kette von Karten, von links nach rechts gelesen.

```
[Quelle: Anordnung] → [Transponieren] → [Synth] → [Filter] → [Hall]
```

- Karten lassen sich einfügen, umsortieren, abschalten, löschen.
- Eingefügt werden kann nur, was typmäßig passt.
- Es gibt keinen Node-Editor. Verzweigung entsteht durch Namen, nicht durch Kabel.

### Eingang
Jede Karte zeigt ihre Eingänge als Felder. Ein Feld enthält genau eines von:

```
Grenze [ 800 Hz      ]     Zahl
Grenze [ schwung * 3 ]     Name oder Ausdruck (farblich abgesetzt)
Grenze [ ╱╲_╱        ]     eigene Quelle (Kurve, Kacheln), Mini-Vorschau, Klick öffnet Editor
Grenze [ ▸ Kette     ]     eigene kleine Kette, aufklappbar
```

- Zahl tippen oder ziehen genügt für den Einstieg.
- Das Feld bietet nur an, was zum Typ passt, und zeigt die Einheit.
- Fehler erscheinen sofort am Feld, in Klartext.

## Editoren für Quellen

| Quelle     | Editor                                                       |
|------------|--------------------------------------------------------------|
| Zahl       | das Feld selbst                                              |
| Kurve      | Kurveneditor                                                 |
| Kacheln    | Kachel-Editor (unten)                                        |
| Piano Roll | Zeilen sind Stufen der Tonart                                |
| Sample     | Wellenform mit Ausschnitt                                    |
| Anordnung  | die Timeline-Zeile der Spur: Einträge mit Beginn und Länge   |

## Kachel-Editor

Ein Pattern ist ein Baum, gezeigt als verschachtelte Kacheln auf einer Zeitleiste.

| Idee                   | Darstellung                                       |
|------------------------|---------------------------------------------------|
| Folge                  | Kacheln nebeneinander, teilen sich die Zeit       |
| Unterteilung           | Kachel enthält wieder Kacheln                     |
| Wechsel je Durchlauf   | Kartenstapel in der Kachel                        |
| Gleichzeitig           | Zeilen übereinander                               |
| Gewicht                | Kachelrand ziehen                                 |
| Pause                  | leere Kachel                                      |

- Kachelinhalt je nach Typ: Stufe (Farbe, Balkenhöhe) oder Zahl. Eine Kachel kann auch ein Name sein.
- Tastatur: Ziffern setzen den Wert, eine Taste unterteilt, Pfeile navigieren.
- Darunter die abgerollte Vorschau über mehrere Durchläufe.
- Umformungen (umkehren, tempo ...) sind Karten in der Kette, nicht Teil des Editors.

## Fensteraufbau

```
┌ Transport: ▶ ■ │ Tempo │ Tonart │ Profil ──────────────────┐
├───────────┬───────────────────────────────────────────────┤
│ Namen     │ Tonart / Akkord / Tempo (benannte Verläufe)   │
│ (alle     │ Spur 1  [motiv][motiv][motiv ↔]               │
│ benannten │ Spur 2  [drums        ][drums   ]             │
│ Verläufe) │                                               │
├───────────┴───────────────────────────────────────────────┤
│ Unten: Kette der gewählten Spur, darunter der Editor      │
│ der gewählten Quelle                                      │
└───────────────────────────────────────────────────────────┘
```

- Der untere Bereich zeigt die Kette des gewählten Verlaufs (Spur, Eintrag oder Name).
- Geste "Abwandeln" an einem Eintrag: legt `name_2 = name | ...` an und öffnet dessen Kette.
- Ein Feld mit stetigem Typ lässt sich als Zeile unter der Spur öffnen (Anordnung aus Kurvenstücken).
- Kein eigener Inspektor: Eingänge stehen direkt auf den Karten.
- Namensliste links: ziehen auf Timeline oder Feld verwendet den Namen.
  Auswahl eines Namens hebt alle Verwendungen hervor.
- Kopieren eines Eintrags verwendet denselben Namen (bleibt verknüpft).
  "Eigenständig machen" erzeugt eine neue Quelle.

## Abschnitte

- Oberste Zeile der Timeline: der Ablauf mit Abschnittsblöcken `[Intro][Strophe][Refrain][Strophe][Refrain′]`.
- Spurzeilen zeigen darunter blass, was der Abschnitt beiträgt; freie Einträge liegen kräftig darüber.
- Doppelklick auf einen Block öffnet den Abschnitt: Die Timeline zeigt nur ihn, Zeilen sind seine Felder,
  Wiedergabe läuft in Schleife. Pfadleiste `Song › Refrain` führt zurück.
- Beim Bearbeiten leuchten alle Verwendungen im Ablauf auf. "Abwandeln" ändert nur hier.
- "Abschnitt aus Auswahl bilden": Zeitbereich über Spuren markieren, wird zum benannten Abschnitt.
- Ohne Abschnitte ist die Ablaufzeile ausgeblendet.

## Ergänzungen aus dem Durchspiel (Runden 3 bis 5)

- **Start**: Startprojekt mit einer Spur und einem Eintrag mit vier Kacheln. Leertaste spielt.
- **Unterer Bereich**: immer die Kette der aktuellen Spur. Die erste Karte (Quelle) klappt die
  Kette des gewählten Eintrags in sich auf. Darunter der Editor der gewählten Karte.
- **Fassade**: Karten eigener Funktionen (z. B. Synth) zeigen nur ihre benannten Eingänge.
  "Öffnen" zeigt das Innere, Pfadleiste führt zurück. Klangvorlagen als Auswahl an der Karte.
- **Feld mit von–bis**: Bekommt ein Feld mit Einheit einen einheitenlosen Verlauf, zeigt es zwei Grenzwerte.
- **Feld als Zeile**: Auch `tonart` und `tempo` im Transport sind Felder und lassen sich als Zeile öffnen.
- **Kachel-Editor**: Klick spielt die Kachel an. Zweite Eigenschaft je Kachel ist die Stärke.
  Zeilen mit festem Wert (Schlagzeug) schalten Kacheln nur an und aus, wie ein Lauflicht.
  Inhalt kann Stufe (mit ♯/♭), Akkord, Klang, Zahl oder Name sein.
- **Neue Spur**: Auswahl der Vorlage (Melodie, Bass, Fläche, Schlagzeug, leer).
- **Löschen von Benutztem**: Nachfrage, Verwendungen werden rot als "fehlt" markiert.
- **Fehlender Akkord**: Klartext am Feld mit Knopf "Akkordzeile anlegen".
- **Einsummen**: Aufnahmeknopf an der Spur, danach Karten `Aufnahme → Tonhöhe erkennen → Einrasten`
  mit Vorschau; "Übernehmen" macht daraus eine Piano Roll.

## Zwei Ansichten des Kachel-Editors

Ein Muster ist eine Zahlenfolge. Der Editor zeigt es in zwei Ansichten, unabhängig vom Verwendungszweck:

- **Baum**: verschachtelte Kacheln (Folge, Unterteilung, Kartenstapel).
- **Zeilen**: ein Lauflicht. Jede Zeile steht für eine Zahl, Klick schaltet die Kachel an oder aus.

```
1 kick   [x][ ][ ][ ][x][ ][ ][ ]
2 snare  [ ][ ][x][ ][ ][ ][x][ ]
3 hat    [x][x][x][x][x][x][xx][x]     xx = unterteilte Kachel (Wirbel)
+ Zeile
```

- Beschriftung kommt aus der Liste, in die das Muster mündet: Klangnamen beim Kit,
  Stufe mit Oktavversatz bei der Tonart. Ohne eindeutiges Ziel steht die Zahl da.
- Dasselbe Muster kann also als Schlagzeug-Lauflicht und als Melodie-Raster erscheinen.
- Vertikales Ziehen ändert die Stärke. Schrittzahl je Zeile einstellbar (3 gegen 4).
- Karte **Wählen** in der Kette: zeigt die Liste, aufklappbar zum Bearbeiten
  (Tonart: Grundton und Skala; Kit: Tabelle Klang | Pegel | Stimmung | Ausklang; Werte: Zahlenzeile).

## Oktaven im Kachel-Editor

- Eine Kachel zeigt die Stufe innerhalb der Skala und daneben klein den Oktavversatz (`+1`, `-1`).
- Tasten: Ziffer setzt die Stufe, eigene Tasten schieben die Oktave hoch und runter.

## Umsetzung in egui (Bibliotheken noch nicht geprüft)

- Timeline und alle Editoren: selbst gezeichnet per Painter.
- Fensterrahmen: wenige feste, ziehbare Bereiche; Docking nur falls nötig.
- Karten und Felder: einfache Zeilen, kein komplexes Layout.
