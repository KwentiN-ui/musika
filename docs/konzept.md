# Musika – Konzept (Entwurf 6, Übersicht)

Stand: 2026-12-21. Ersetzt Entwurf 5. Diese Datei ist die Landkarte; die Einzelheiten stehen in:

| Datei | Inhalt | Status |
|---|---|---|
| `sprache.md` | Die Sprache: Typen, Regeln, Schreibweise, Funktionskatalog | maßgeblich |
| `stuecke.md` | Fünfzehn Stücke auf dem Papier, darunter drei lange, mit Funden | maßgeblich, wird fortgeschrieben |
| `werkbank.md` | Arbeitsumgebung: Zellen, Sonden, Tastaturgrammatik | maßgeblich |
| `fehler.md` | Fehler, Hinweise, Laufzeitmeldungen an typischen Irrtümern | maßgeblich |
| `durchspiel.md` | Frühere Anwendungsfälle (Runden 1 bis 8) | Hintergrund |
| `oberflaeche.md` | Arbeitsbereiche und Kartenkette (Entwurf 3) | überholt, nur der Kachel-Editor bleibt gültig |
| `standort.md` | Prüfung des Prototyps gegen das Leitbild, Stufen 6 (Editorhilfe am Knoten) und 7 (Klangtiefe) | maßgeblich für die Umsetzung ab jetzt |
| `fach-editoren.md` | Design für Musterblatt, Notenblatt, Kurve, Zahl (direktes Ziehen) | maßgeblich für die Umsetzung |
| `kuerze.md` | Kurzschreibweise: namenlose Zellen klingen, fertige Instrumente, `scale` in der Kette | maßgeblich für die Umsetzung |
| `klang.md` | Stufe 7 Klangtiefe: Effekte, `delay`/`integral`, Rückkopplung, Musterfunktionen genau | maßgeblich für die Umsetzung |
| `bauplan.md` | Spezifikation für den Umbau in fünf Stufen | umgesetzt, Stufen 1 bis 5 |
| `architektur-stufe1.md`, `spec-listen.md` | Umsetzung bisher | abgelöst durch `bauplan.md`, als Hintergrund |
| `befunde.md` | Rückmeldungen aus der Umsetzung | läuft weiter |

## Leitbild

Musika ist eine **Programmiersprache für Musik** mit einer Werkbank drumherum, kein Nachbau einer DAW.
Anspruch: die Freiheit von Blender Geometry Nodes, die Strenge von Rust, die Parametrik von Onshape,
die Bedienung im Geist von Vim. Schwerpunkt Klangerzeugung und Effekte mit maximaler Kontrolle.
Das Werkzeug darf Einarbeitung verlangen.

## Die Sprache in einem Absatz

Ein Stück ist eine Menge benannter Definitionen; `output` ist, was klingt. Es gibt Zahlen mit Einheiten,
Listen, Bündel und Funktionen, und zwei Zeitformen: Signale und Ereignisse. Muster sind bloße Zahlenfolgen
mit Zeitbezug und bekommen ihre Bedeutung durch `pick` aus einer Liste (Tonart, Akkord, Kit).
`play` macht aus Ereignissen Klang, eine Stimme je Ereignis; die Stimme sieht ihr Ereignis als
Steuersignale mit Tor. Jeder Eingang nimmt ein Signal. Klang wird zeitkontinuierlich beschrieben,
Rückkopplung ist erlaubt, wenn sie durch ein Gedächtnis läuft. Identität hängt an IDs, nie an Namen.

## Grundentscheidungen

1. Sprache zuerst, Oberfläche zuletzt. Die Oberfläche wird aus den Signaturen erzeugt, nicht je Funktion entworfen.
2. Wenige fest eingebaute Bausteine; die Bibliothek ist möglichst in der Sprache selbst geschrieben und öffnbar.
3. Acht Regeln statt vieler Sonderfälle (`sprache.md`, Abschnitt 3).
4. Musterwelt ist rein und vorausschauend, Signalwelt ist kausal. Vier Brücken verbinden sie.
5. Beschreibung statt Abtastung, jetzt streng: zeitkontinuierliches Modell, die Abtastrate gehört dem Löser.
6. Speicherung strukturiert mit IDs (binär, keine Rückwärtskompatibilität bis 1.0). Text ist eine Ansicht zum
   Lesen, Schreiben, Teilen und Testen.
7. Aufnahmen sind undurchsichtige Importe.
8. Rust, egui, Windows + Linux, CI für MSI und AppImage.
9. Lange Form ist Pflicht: lineare Quellen, Ablaufleiste, Gesamtansicht und die Regel "nur hier" (`werkbank.md`, Abschnitt 7).

## Was sich gegenüber Entwurf 5 ändert

- Neu: Textform als vollwertige Ansicht; Stimme als Bündel von Signalen mit Tor; Verteilen über Listen;
  Struktur von links; Rückkopplung über `integral` und `delay`; Frequenz und Pegel als affine Größen;
  `output` als Definition statt eines Mischpult-Konzepts.
- Entfällt: Arbeitsbereiche als feste Bildschirme, Kartenkette als einzige Darstellung, die Kaskade für Vorgaben,
  eigene Funktionen für Arpeggio, Akkord, Sidechain, LFO, Abwürgen.
- Bleibt: vier Begriffe (Verlauf, Quelle, Funktion, Name), Listen und `pick`, Bündel und Abschnitte,
  Kachel-Editor als Fach-Editor für Muster, unveränderliches Projekt mit Rückgängig, Typprüfer mit sichtbaren Fehlern.

## Was der bisherige Code davon schon ist

Der Kern aus Stufe 1 und der laufende Umbau (Listen, `pick`, `play`) sind ein Ausschnitt dieser Sprache:
Ausdrucksbaum mit IDs, reine Musterabfrage, Typprüfer, Klangplan mit nahtlosem Tausch.
Es fehlen: Einheitenrechnung, eigene Funktionen, Verteilen, Stimme als Funktion, `integral`/`delay`, Textform.

## Vorgeschlagener nächster Schritt

Kein weiterer Ausbau der Oberfläche. Stattdessen der kleinste Stand, mit dem man die Sprache benutzen kann:
**Textzellen mit Sonden und Ton** (`werkbank.md`, Schritt 1), über einem Sprachkern, der die Stücke 1 bis 5
aus `stuecke.md` abspielen kann. Daran lernen wir den Arbeitsablauf, bevor wir ihn gestalten.

## Annahmen, die Quentin kippen kann

1. **Text ist der erste Zugang.** Früher galt Text nur als Notlösung. Für eine Sprache ist er der schnellste Weg,
   sie zu benutzen und den Arbeitsablauf kennenzulernen. Kacheln, Kurven und Graph kommen als Ansichten dazu.
2. **Der Graph ist eine von drei Ansichten**, vor allem für Klangfunktionen, keine eigene Datenwelt.
3. **Zeitkontinuierliche Beschreibung gehört zum Entwurf**, wird aber erst gebaut, wenn die einfachen Stücke laufen.
4. **Deutsche Schlüsselwörter**, später umschaltbar.
5. **Die Software darf Einarbeitung verlangen.** Einsteigerfreundlichkeit entsteht durch Sichtbarkeit
   (Sonden, Typvorschläge, gute Fehlermeldungen) statt durch vereinfachte Bildschirme.
