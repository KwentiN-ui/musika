# Musika – Oberfläche (Entwurf 3)

> **Überholt (2026-12-21).** Ersetzt durch `werkbank.md`. Gültig bleibt nur die Beschreibung des Kachel-Editors,
> der dort als Fach-Editor für Muster weiterlebt.

Stand: 2026-12-21. Baut auf `konzept.md` (Entwurf 5) auf. Ersetzt Entwurf 2.

## Grundsatz

Das Projekt ist eine Menge benannter Definitionen. Die Oberfläche zeigt sie in **Arbeitsbereichen**:
Jeder Bereich ist eine Sicht auf dasselbe Projekt und konzentriert sich auf einen Schritt.
Die Trennlinien sind die Typgrenzen der Sprache:

```
Zahlenmuster  →  wählen(Liste)  →  spielen(Klang)  →  Effekte  →  Platz im Song
└── Muster ──┘   └ beide ─────┘    └──── Klang ──────────────┘    └── Song ──┘
```

CAD-Analogie: Muster und Klang sind die Part Studios, der Song ist die Baugruppe.
Einträge im Song sind Instanzen, Abschnitte sind Unterbaugruppen.

## Die drei Arbeitsbereiche

| Bereich | Zeigt Definitionen vom Typ | Hauptfläche | Frage, die er beantwortet |
|---|---|---|---|
| **Muster** | Ereignisse (Zahlenmuster), Listen von Zahlen und Tonhöhen | Kachel-Editor groß, abgerollte Vorschau, Kette der Musterfunktionen | Was wird wann gespielt? |
| **Klang** | Klänge, Kits, Effektketten, Kurven | Bausteinkette groß, Kurveneditor, Oszilloskop und Spektrum | Wie klingt es? |
| **Song** | Spuren, Ablauf, Abschnitte | Timeline, je Spur eine kompakte Kette | Was erklingt wann zusammen? |

Später denkbar: **Mischen** (Pegel, Panorama, Summeneffekte).

### Gemeinsam in allen Bereichen
- **Transport** oben, immer gleich. Die Wiedergabe läuft beim Wechsel weiter:
  Klang verstellen, während der Song in Schleife spielt.
- **Definitionsliste** links, gefiltert auf die Typen des Bereichs. Auswahl öffnet die Definition.
- **Kontext**: Die zuletzt gewählte Spur wandert mit. Sie bestimmt, worüber ein Muster abgehört wird,
  wie es beschriftet ist (Klangnamen oder Tonstufen) und welches Muster einen Klang zum Probehören füttert.
  Der Kontext steht sichtbar im Kopf des Bereichs und ist umschaltbar.
  Das löst den wunden Punkt, dass ein Muster seine Bedeutung nicht kennt.

### Überschneidungen
- Im Song zeigt jede Spur ihre Kette kompakt: `[Muster] [Liste] [Klang] [Effekte]`.
  Jedes Glied ist ein Verweis. Doppelklick springt in den passenden Bereich mit dieser Definition geöffnet.
- Listen erscheinen in zwei Bereichen: Tonarten und Zahlenlisten bei den Mustern, Kits beim Klang.
  Der kleine Listeneditor ist überall derselbe.
- Kleine Änderungen gehen an Ort und Stelle (Zahl in einem Feld, Kachel im Eintrag), ohne Bereichswechsel.

### Alles hat einen Namen
Jede neu angelegte Quelle bekommt automatisch einen Namen (`Muster 1`, `Klang 2`), wie Features im CAD.
Umbenennen, wenn es wichtig wird. Dadurch ist jede Definition in ihrem Bereich auffindbar,
und Wiederverwenden heißt schlicht: denselben Namen noch einmal einsetzen.

## Zwei Strukturelemente

### Kette
Eine Folge von Karten, von links nach rechts gelesen. Einfügen geht nur, was typmäßig passt.
Kein Node-Editor: Verzweigung entsteht durch Namen. Karten eigener Funktionen zeigen nur ihre
Eingänge (Fassade), "Öffnen" zeigt das Innere, eine Pfadleiste führt zurück.

### Eingang
Jede Karte zeigt ihre Eingänge als Felder. Ein Feld enthält genau eines von:

```
Grenze [ 800 Hz      ]     Zahl
Grenze [ schwung * 3 ]     Name oder Ausdruck (farblich abgesetzt)
Grenze [ /\_/        ]     eigene Quelle (Kurve, Kacheln), Mini-Vorschau, Klick öffnet Editor
Grenze [ > Kette     ]     eigene kleine Kette, aufklappbar
```

- Das Feld bietet nur an, was zum Typ passt, und zeigt die Einheit.
- Einheitenloser Verlauf in einem Feld mit Einheit: das Feld zeigt "von–bis".
- Ein stetiges Feld lässt sich im Song als Zeile unter der Spur öffnen (Reglerfahrt als Anordnung).
- Fehler erscheinen sofort am Feld, in Klartext.

## Arbeitsbereich Muster

- **Kachel-Editor**, zwei Ansichten desselben Musters:
  - *Baum*: Folge nebeneinander, Unterteilung verschachtelt, Wechsel je Durchlauf als Kartenstapel,
    Gleichzeitiges übereinander, Gewicht durch Ziehen am Rand, leere Kachel als Pause.
  - *Zeilen*: Lauflicht, jede Zeile eine Zahl, Klick schaltet an und aus, Schrittzahl je Zeile frei.
- Kachel: Zahl, optional ein Name. Zweite Eigenschaft ist die Stärke (vertikal ziehen).
- Beschriftung aus dem Kontext: Klangname beim Kit, Stufe mit Oktavversatz (`3 +1`) bei der Tonart, sonst die Zahl.
- Tastatur: Ziffern setzen den Wert, Tasten für Unterteilen, Anfügen, Oktave, Pfeile wandern. Klick spielt an.
- Darunter die abgerollte Vorschau über mehrere Durchläufe.
- Daneben die Kette der Musterfunktionen (umkehren, dehnen, rechnen, ersetzen).
- Abgeleitete Muster: geerbte Kacheln blass, überschriebene kräftig. "Zurücksetzen" entfernt die Ausnahme.

## Arbeitsbereich Klang

- Die Bausteinkette eines Klangs oder einer Effektkette, groß, mit allen Eingängen.
- Kurveneditor für Hüllkurven und andere Kurven.
- Oszilloskop und Spektrum des Ergebnisses.
- Probehören: Klick spielt einen Ton; wahlweise läuft das Muster aus dem Kontext.
- Kit: Tabelle der Klänge, jeder Klang öffnet sich als eigene Kette.

## Arbeitsbereich Song

```
Transport: Start Stopp | Tempo | Tonart | Kit | Schleife
Ablauf   [Intro][Strophe][Refrain][Strophe][Refrain']
Bass     [Muster 1][Muster 1][Muster 3 ]      [Muster][Tonart][Synth][Filter]
Trommel  [Groove      ][Groove      ]         [Muster][Kit][Spielen]
```

- Einträge sind Verweise auf Muster. Kopieren bleibt verknüpft, "Abwandeln" legt eine Ableitung an.
- Schleifenbereich auf Taktgrenzen, Klick aufs Lineal springt.
- Abschnitte: oberste Zeile ist der Ablauf. Doppelklick öffnet einen Abschnitt (die Timeline zeigt nur ihn).
  Beim Bearbeiten leuchten alle Verwendungen auf. "Abschnitt aus Auswahl bilden" baut um.
- Neue Spur aus Vorlage (Melodie, Bass, Schlagzeug, leer).

## Regeln für alle Bereiche

- Start: Startprojekt mit einer Spur, Leertaste spielt.
- Löschen von Benutztem: Nachfrage, Verwendungen werden rot als "fehlt" markiert.
- Fehler stehen am Element und in einer Problemliste; Klick springt hin, auch über Bereichsgrenzen.
- Rückgängig gilt projektweit, unabhängig vom Bereich.

## Umsetzung in egui

- Arbeitsbereiche als Reiter oben; jeder Bereich hat ein festes Layout. Kein Docking nötig.
- Zustand: aktiver Bereich, geöffnete Definition je Bereich, Kontextspur.
- Eigene Widgets (Timeline, Kachel-Editor, Kurve, Oszilloskop) nach dem Muster `layout / paint / interact`.
- Nur ASCII und Latin-1 in Beschriftungen (fehlende Glyphen lösen in egui 0.38 eine Panik aus).
