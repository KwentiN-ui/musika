# Musika – Die Sprache

Stand: 2026-12-21. Entwurf 1 der Sprachdefinition. Geprüft an den Stücken in `stuecke.md`.
Die Oberfläche (`werkbank.md`) ist ein Editor für diese Sprache; nichts hier hängt von ihr ab.

## 1. Grundidee

Ein Stück ist eine Menge benannter Definitionen. Zwei sind besonders: `ausgang` ist das, was klingt,
und `tempo` verbindet Musikzeit mit Sekunden (beide dürfen sich über die Zeit ändern).
Jede Definition ist ein Ausdruck aus Quellen (von Hand gemachte Werte) und Funktionen.
Es gibt keine Befehle und keinen Ablauf: Die Sprache beschreibt, was gilt, nicht was zu tun ist.

Vorbilder, bewusst gemischt:

| Vorbild | Übernommen |
|---|---|
| Strudel / TidalCycles | Muster als reine Funktionen der Zeit, Kurzschreibweise für Muster |
| Funktionale reaktive Programmierung | zwei Zeitformen: Signal und Ereignisse |
| Modularsynthesizer | jeder Eingang nimmt ein Signal; Stimme sieht Steuerwerte und Tor |
| SuperCollider | Funktionen verteilen sich über Listen |
| Faust, Simulink, Analogrechner | Klang als zeitkontinuierliches System, Rückkopplung nur über Gedächtnis |
| Blender Geometry Nodes | eigene Funktionen mit freigelegten Eingängen, Zone "je Element" |
| Rust, F# | starke Typen, Einheiten werden mitgerechnet, genaue Fehlermeldungen |
| Unison | Identität über IDs, Namen sind nur Beschriftung |
| Tabellenkalkulation, Notebooks | alles ist live, jede Definition zeigt ihr Ergebnis |

## 2. Werte und Typen

### Skalare
- **Zahl** mit Dimension. **Ganzzahl**. **Wahrheitswert**. **Text** (nur für Beschriftungen).

| Dimension | Schreibweise | Bemerkung |
|---|---|---|
| ohne | `0.5`, `30 %` | |
| Zeit | `50 ms`, `1.5 s` | physikalisch |
| Musikzeit | `1 T`, `1/8 T` | Takte, exakte Brüche; das Tempo rechnet in Sekunden um |
| Frequenz | `440 Hz`, `2 kHz`, `a4`, `fis3`, `es2` | logarithmische Größe; Notennamen immer mit Oktave (sonst wären `a`, `d`, `e`, `h` keine freien Namen mehr) |
| Intervall | `7 ht`, `2 okt`, `10 cent` | Frequenz + Intervall = Frequenz |
| Pegel | `-6 dB` | Signal * Pegel verstärkt; Pegel + Pegel addiert sich |

Rechnen prüft Dimensionen (`1 / 440 Hz` ist eine Zeit, `Hz + dB` ist ein Fehler).
Wo eine Zeit erwartet wird, darf Musikzeit stehen; umgerechnet wird laufend über `tempo`.
Wahrheitswerte werden nicht stillschweigend zu Zahlen (`wenn(bedingung, dann, sonst)`).
Frequenz und Pegel sind affin: Man addiert Abstände, nicht Punkte.

### Zusammengesetzte
- **Liste<T>**: `[a, b, c]`, gezählt ab 1, mit Fortsetzungsregel (wiederholen, versetzt wiederholen, begrenzen).
- **Bündel**: `{ feld: wert, ... }`, Zugriff mit Punkt, `ändern(...)` liefert eine Abwandlung.
- **Funktion**: `x -> ausdruck` oder benannt `f(x, y: vorgabe) = ausdruck`.

### Zeitformen
Jeder Wert hat eine von zwei Zeitformen; ein fester Wert passt in beide.

| Zeitform | Bedeutung | Beispiele |
|---|---|---|
| **Signal<T>** | zu jedem Zeitpunkt ein Wert | Tonsignal, Reglerfahrt, LFO, aktuelle Tonart |
| **Ereignisse<T>** | einzelne Vorkommnisse mit Beginn, Dauer und Wert | Noten, Schläge, Akkordwechsel |

Ein Ereignis ist ein Bündel: mindestens `wert` und `stärke`, dazu beliebige Felder. Beginn und Dauer gehören zum Ereignis.
Das Tonsignal ist ein Signal<Zahl>; Stereo ist eine Liste aus zwei Signalen.

## 3. Die acht Regeln

1. **Fest passt überall.** Wo ein Signal oder Ereignisse erwartet werden, darf ein fester Wert stehen.
2. **Halten.** Wo ein Signal erwartet wird, dürfen Ereignisse stehen: Es gilt der Wert des letzten Ereignisses.
3. **Struktur von links.** Verknüpft man Ereignisse mit etwas anderem (`a + b`, `mit(...)`), bestimmt die linke
   Seite, wann etwas passiert. Die rechte Seite wird am Beginn jedes Ereignisses abgelesen.
4. **Verteilen.** Bekommt eine Funktion eine Liste, wo sie einen Einzelwert erwartet, läuft sie je Element
   und liefert eine Liste. Mehrere Listen laufen parallel, Einzelwerte gelten für alle.
   **Zeit außen, Liste innen:** Trifft ein zeitlicher Wert auf eine Liste (`muster + [0, 2, 4]`), entsteht
   *ein* zeitlicher Wert, dessen Inhalt eine Liste ist (`Ereignisse<Liste<T>>`: ein Ereignis, drei Töne),
   nie eine Liste getrennter Ereignisfolgen. Eine Liste von Folgen entsteht nur, wenn man sie so hinschreibt
   (`[a, b] | f`). Bei Signalen sind beide Formen gleichwertig, solange die Länge feststeht; der Übersetzer
   wandelt `Signal<Liste<T>>` nach Bedarf in eine Liste von Signalen.
5. **Lokale Zeit.** Namen meinen den Verlauf in Songzeit. In einem Behälter (Kachel, Eintrag einer Folge)
   und in einer Stimme beginnt die Zeit bei null.
6. **Kein Kreis ohne Gedächtnis.** Eine Definition darf auf sich selbst verweisen, wenn der Kreis durch
   `integral` oder `verzögerung` läuft. Sonst ist es ein Fehler.
7. **Bedeutung je Abtastwert.** Jeder Eingang wird gedanklich zu jedem Zeitpunkt ausgewertet.
   Was sich langsam oder gar nicht ändert, rechnet der Übersetzer von sich aus seltener. Es gibt keine Raten in der Sprache.
8. **Identität über IDs.** Gespeichert werden Verweise auf IDs. Namen, auch die der eingebauten Funktionen,
   sind Beschriftung. Umbenennen bricht nichts; die Bibliothek ist dadurch auch übersetzbar.

## 4. Zwei Welten und ihre Brücken

| | Musterwelt | Signalwelt |
|---|---|---|
| Inhalt | Ereignisse und daraus gehaltene Werte | Tonsignale und alles mit Gedächtnis |
| Auswertung | rein: jede Zeitspanne direkt abfragbar, auch die Zukunft | kausal: von vorne nach hinten |
| Erlaubt | Vorschau, Springen, Vorausschauen (`binden`, `abschneiden`) | Filter, Verzögerung, Rückkopplung |
| Zufall | Funktion von Zeit und Startwert | Rauschen mit Startwert |

Brücken:
- `spielen` (Ereignisse → Signal, eine Stimme je Ereignis),
- `auslösen(kurve)` (Ereignisse → Signal, jede Auslösung startet eine Kurve),
- Halten (Regel 2) und Ablesen (Regel 3),
- `erkennen...` (Signal → Ereignisse, mit Verzögerung; für Aufnahmen und Einsummen).

Signale, die nur aus reinen Funktionen bestehen (Kurven, gehaltene Muster, Oszillator mit fester Frequenz),
bleiben direkt abfragbar und lassen sich ohne Simulation zeichnen.

## 5. Muster

### Kurzschreibweise (eine Quelle; grafisch der Kachel-Editor)
`"1 3 [5 5] <4 6> ~ 1@3 1*2 1(3,8) 1?"`

| Zeichen | Bedeutung |
|---|---|
| Leerzeichen | Folge, teilt sich einen Durchlauf |
| `[ ]` | Unterteilung |
| `< >` | Wechsel je Durchlauf |
| `,` in Klammern | gleichzeitig |
| `~` | Pause |
| `@n` | Gewicht |
| `*n`, `/n` | schneller, langsamer |
| `(k,n)` | euklidische Verteilung |
| `?` | fällt zufällig aus |
| `\|` | Taktstrich: jeder Teil dauert einen Takt, das Muster wird entsprechend lang |

Die Werte sind Zahlen (oder Namen). Ein Muster weiß nicht, wofür es verwendet wird.

### Lineare Quellen und lange Form
Nicht alles ist eine Schleife. Neben dem zyklischen Muster gibt es:
- `noten(...)`: frei gesetzte Ereignisse über eine feste Länge (Fach-Editor: Notenblatt). Für Durchkomponiertes.
- `folge([a, b, ...])`: reiht Werte hintereinander. Elemente können benannt sein (`s1: strophe`); dann sind
  `ablauf.s1.beginn`, `.ende`, `.länge` verfügbar.
- `anordnung([bei(zeitpunkt, wert), ...])`: frei platzierte Einwürfe in Songzeit, verankert an Abschnitten.
- Auf Bündeln: `ändern`, `nur(felder)`, `ohne(felder)`, `am_ende(dauer, feld: wert)`, `am_anfang(...)`.
- Auf Listen: `jeder(f)` wendet eine Funktion auf jedes Element an (z. B. Übergänge für alle Abschnitte).
- `ersetzen(ab, bis, durch)` tauscht einen Zeitbereich. `überlagern(b)` legt Ereignisse dazu.
- In jedem Behälter steht `exemplar` bereit: die laufende Nummer der Verwendung.
- **Marken** sind benannte Zeitpunkte (`{ höhepunkt: 96 T }`). `kurve([marke: wert, ...])` hängt ihre Punkte daran,
  `zwischen(von, bis)` lässt Ereignisse nur in einem Bereich durch.
- Eingänge von Musterfunktionen nehmen Verläufe. Ein Muster darf sich so über den Song entwickeln und bleibt rein.
- Ein Behälter darf einen `auftakt` haben: Ereignisse bis zu dieser Dauer vor seinem Beginn. Abgeschnitten wird nur am Ende.
- Musterfunktionen mit Vorgeschichte (`lage_halten`, `laufsumme`, `zufallsweg`) rechnen ab dem Beginn ihres Behälters.

### Bedeutung geben
`wählen(nummer, aus: Liste<T>)` macht aus Zahlen Werte. Die Nummer darf ein Muster oder ein Signal sein,
die Liste darf sich über die Zeit ändern.
Gebrochene Nummern mischen benachbarte Elemente, sofern T mischbar ist (Zahlen, Kurven).

Tonart: `skala(grundton, art)` ist eine Liste von Frequenzen mit Oktav-Fortsetzung. Der Grundton ist eine
Frequenz mit Oktave (`skala(a3, moll)`); Nummer 1 ist genau dieser Ton.
`tonhöhe(tonart)` ist `wählen(tonart)` plus Vorzeichen (`3#`, `7b` setzen ein Feld `versatz`).
Akkorde außerhalb der Tonart: Grundton wählen, dann eine Liste von Intervallen addieren (`[0, 4, 7, 10] * 1 ht`).
Akkord: `stufe + [0, 2, 4]`. Kit: Liste von Klängen. Umsortieren: Liste von Zahlen.

### Rechnen
Operatoren und Vergleiche wirken auf den Wert; Regel 3 bestimmt die Struktur.
In Ausdrücken über Ereignisse sind deren Felder direkt sichtbar (`wo(stärke > 0.5)`).

## 6. Klang

### Stimme
`spielen(ereignisse, stimme, stimmen: 16)`

- Die Stimme ist eine Funktion `e -> Signal`. `e` ist das Ereignis als **Bündel von Signalen**:
  seine Felder, dazu `e.tor` (1, solange die Note dauert), `e.dauer`, `e.verlauf` (0 bis 1 über die Note).
- Je Ereignis wird eine Stimme belegt; die Zeit läuft in ihr ab null (Regel 5).
- `stimmen: 1` ergibt einen einstimmigen Klang: Die Stimme bleibt bestehen, die Felder springen von Note zu Note.
- Ohne `stimme` wird der Wert des Ereignisses als Stimme verwendet (Schlagzeug aus einem Kit).
- Ist der Wert eine Liste, klingt jedes Element (Akkord).
- Eine Stimme endet nach Ablauf ihres Tors, sobald ihr Ausgang still geworden ist.

### Zeitkontinuierliche Beschreibung
Ein Klang ist ein System in physikalischen Einheiten. Die Abtastrate kommt in der Sprache nicht vor.
`integral(x, start)` und `verzögerung(x, zeit)` sind die beiden Bausteine mit Gedächtnis; aus ihnen
lassen sich Filter, Resonatoren, Echos und physikalische Modelle schreiben (Regel 6).
Der Löser gehört zum Render-Profil: *Live* rechnet einfach, *Export* fein und mit Überabtastung.

## 7. Schreibweise

```
name = ausdruck                         # Definition; Reihenfolge ist egal
f(x, zeit: 50 ms) = ausdruck            # Funktion mit Vorgabe
f(e) =                                  # Block: lokale Definitionen, letzte Zeile ist das Ergebnis
    a = ...
    a * 2
x | f(y) | g                            # Kette: x wird erster Eingang von f, das Ergebnis geht in g
m -> m | schnell(2)                     # Funktion als Wert
```

`|` bindet am schwächsten. Kommentare mit `#`. Typen werden abgeleitet und nie verlangt.
Eingänge stehen mit Namen, außer dem Haupteingang und höchstens einem weiteren je Funktion. Die Textform ist eine Darstellung:
Beim Einlesen werden Namen zu IDs aufgelöst, beim Anzeigen wieder eingesetzt.

## 8. Funktionskatalog (erste Fassung)

Mit ° markiert: fest eingebaut. Alles andere soll in der Sprache selbst geschrieben und damit öffnbar sein.

**Quellen**: Zahl°, Liste°, Bündel°, Muster° (Kurzschreibweise / Kacheln), `kurve(punkte)`°, `folge(liste)`° (Anordnung),
`aufnahme(datei)`°, `regler(vorgabe)`°, `noten(...)`° (Notenblatt), `anordnung(...)`°.

**Muster, zeitlich**: `schnell`°, `langsam`, `versetzen`°, `umkehren`°, `ausschnitt`°, `stapeln`°, `folge`°,
`jede(n, f)`, `manchmal(p, f)`, `manchmal_weg(p)`, `wo(bedingung)`°, `euklid(k, n)`, `schwung(anteil)`, `schrittweite(dauer)`,
`vermenschlichen(zeit, stärke)`, `überblenden(a, b, anteil)`, `zwischen(von, bis)`, `echo(n, abstand, f)`, `raster(teilung)`, `binden(feld)`°, `abschneiden(gruppe)`°.

**Muster, Werte**: `+ - * /`° (in Ketten auch `plus`, `minus`, `mal`, `durch`), Vergleiche°, `wählen(aus)`°, `mit(feld: ...)`°, `runden`, `bereich(von, bis)`,
`zufall(saat)`°, `rampe(von, bis)`, `sonst(vorgabe)`, `wenn(bedingung, dann, sonst)`°.

**Listen und Bündel**: `summe`, `mittel`, `drehen(n)`, `umsortieren`, `länge`, `ändern(feld: ...)`°, `skala(grundton, art)`.

**Erzeuger**: `phase(frequenz)`°, `oszillator(frequenz, form)` (Form = Kurve oder eingebaute Form: `sinus`, `säge`,
`rechteck(breite)`, `dreieck`), Kurzformen `sinus(f)`, `säge(f)`, `rauschen(farbe)`°.

**Formen und Steuern**: `integral`°, `verzögerung`°, `abfall(zeit, tor)`, `adsr(tor, an, ab, halten, aus)`,
`hüllkurve(tor, kurve)`, `auslösen(kurve)`°, `glätten(zeit)`, `pegel(signal, an, ab)`, `mal(x)`.

**Filter**: `tiefpass`, `hochpass`, `bandpass`, `kerbe`, `allpass`, `kamm`, `equalizer` (alle mit `grenze`, `güte`).

**Verformen**: `sättigen(form)`, `verzerren(antrieb)`, `falten`, `begrenzen`, `stufen(anzahl)`, `abtastrate(frequenz)`.

**Raum und Dynamik**: `hall`, `echo`, `chor`, `phaser`, `pan(lage)`, `breite`, `kompressor`.

**Aufnahmen**: `abspielen(aufnahme, ab, tempo)`°, `scheiben(aufnahme, n)`, `fenster(verlauf)`.

**Brücken**: `spielen`°, `tonhöhe_erkennen`°, `einsätze_erkennen`°, `spektrum(aufnahme)`°.

## 9. Fehler

Fehler sind Teil der Sprache, im Stil des Rust-Compilers: genaue Stelle, erwarteter und gefundener Typ, Vorschlag.
Der vollständige Katalog mit Hinweisen und Laufzeitmeldungen steht in `fehler.md`.

```
Fehler: tiefpass erwartet für `grenze` eine Frequenz, gefunden: Zeit (50 ms)
  bass = ... | tiefpass(grenze: 50 ms)
                               ^^^^^ meintest du `1 / 50 ms` (= 20 Hz)?
```

Eine fehlerhafte Definition schweigt, alles andere klingt weiter.

## 10. Bewusste Grenzen

- Aufnahmen sind undurchsichtig (wie importierte STEP-Geometrie): abspielen, schneiden, filtern ja; öffnen nein.
- Kein Time-Stretching. Kein VST. Keine Rückkopplung ohne Gedächtnis.
- Keine Schleifen und keine Zuweisungen: Wiederholung entsteht durch Muster und Listen.

## 11. Getroffene Annahmen (änderbar)

1. **Schlüsselwörter deutsch.** Wegen Regel 8 später umschaltbar, ohne dass Projekte brechen.
2. **Löser für `integral`:** Eingebaute Filter sind von Hand genau gebaut. Eigene Gleichungen rechnet ein
   einfaches Verfahren mit Überabtastung (Live vierfach, Export sechzehnfach). Das reicht für Resonatoren und
   Trommelmodelle im hörbaren Bereich; steife Systeme sind eine bekannte Grenze.
3. **Geschwindigkeit:** Zuerst ein blockweiser Interpreter. Wenn die in der Sprache geschriebene Bibliothek
   zu langsam wird, Übersetzung in Maschinencode (in Rust naheliegend mit Cranelift). Kein Thema für den Anfang.
4. **Verteilen in Stimmen:** Die Liste bleibt erhalten, bis `summe` oder der Ausgang sie zusammenführt.
   Der Ausgang nimmt eine Zahl (Mono) oder eine Zweierliste (Stereo); alles andere ist ein Typfehler mit Vorschlag.
5. **Felder in Ereignis-Ausdrücken** sind direkt sichtbar und haben Vorrang vor gleichnamigen Definitionen;
   die Werkbank färbt sie anders ein.
6. **Taktart:** `1 T` ist ein Takt der globalen Definition `taktart` (Vorgabe 4/4).

## 12. Offen

- Bibliotheken über Projektgrenzen: kopieren (einfach, entkoppelt) oder verknüpfen (parametrisch, aber Versionsfragen)?
- Eingänge von außen: MIDI als Ereignisquelle, Mikrofon als Signalquelle.
- Mehr als Stereo.
