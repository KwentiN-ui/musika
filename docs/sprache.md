# Musika – Die Sprache

Stand: 2026-12-21. Entwurf 1 der Sprachdefinition. Geprüft an den Stücken in `stuecke.md`.
Die Oberfläche (`werkbank.md`) ist ein Editor für diese Sprache; nichts hier hängt von ihr ab.

## 1. Grundidee

Ein Stück ist eine Menge benannter Definitionen. Zwei sind besonders: `output` ist das, was klingt,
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
| Musikzeit | `1 bar`, `1/8 bar` | Takte, exakte Brüche; das Tempo rechnet in Sekunden um |
| Frequenz | `440 Hz`, `2 kHz`, `a4`, `fs3`, `eb2` | logarithmische Größe; Notennamen immer mit Oktave; eigene Namen verdecken sie (sonst wären `a`, `b`, `d`, `e` keine freien Namen mehr) |
| Intervall | `7 ht`, `2 oct`, `10 cent` | Frequenz + Intervall = Frequenz |
| Pegel | `-6 dB` | ein Abstand wie `oct`: Zahl * Pegel skaliert ihn (`x * 24 dB`), Pegel + Pegel addiert sich; angewendet wird er mit `gain(-6 dB)` |

Rechnen prüft Dimensionen (`1 / 440 Hz` ist eine Zeit, `Hz + dB` ist ein Fehler).
Wo eine Zeit erwartet wird, darf Musikzeit stehen; umgerechnet wird laufend über `tempo`.
Wahrheitswerte werden nicht stillschweigend zu Zahlen (`if(condition, then, fallback)`).
Frequenz und Pegel sind affin: Man addiert Abstände, nicht Punkte.

### Zusammengesetzte
- **Liste<T>**: `[a, b, c]`, gezählt ab 1, mit Fortsetzungsregel (wiederholen, versetzt wiederholen, begrenzen).
- **Bündel**: `{ field: value, ... }`, Zugriff mit Punkt, `change(...)` liefert eine Abwandlung.
- **Funktion**: `x -> ausdruck` oder benannt `f(x, y: default) = ausdruck`.

### Zeitformen
Jeder Wert hat eine von zwei Zeitformen; ein fester Wert passt in beide.

| Zeitform | Bedeutung | Beispiele |
|---|---|---|
| **Signal<T>** | zu jedem Zeitpunkt ein Wert | Tonsignal, Reglerfahrt, LFO, aktuelle Tonart |
| **Ereignisse<T>** | einzelne Vorkommnisse mit Beginn, Dauer und Wert | Noten, Schläge, Akkordwechsel |

Ein Ereignis ist ein Bündel: mindestens `value` und `strength`, dazu beliebige Felder. Beginn und Dauer gehören zum Ereignis.
Das Tonsignal ist ein Signal<Zahl>; Stereo ist eine Liste aus zwei Signalen.

## 3. Die acht Regeln

1. **Fest passt überall.** Wo ein Signal oder Ereignisse erwartet werden, darf ein fester Wert stehen.
2. **Halten.** Wo ein Signal erwartet wird, dürfen Ereignisse stehen: Es gilt der Wert des letzten Ereignisses.
3. **Struktur von links.** Verknüpft man Ereignisse mit etwas anderem (`a + b`, `with(...)`), bestimmt die linke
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
   Der Behälter stellt genau vier Eingänge bereit: `time`, `progress` (0 bis 1), `length`, `instance`
   (in einer Stimme dazu das Ereignis `e`). Ein Ausdruck, der sie liest, wird dort ausgewertet, wo er
   eingesetzt ist, wie ein Feld in Geometry Nodes. Anderen versteckten Zusammenhang gibt es nicht.
6. **Kein Kreis ohne Gedächtnis.** Eine Definition darf auf sich selbst verweisen, wenn der Kreis durch
   `integral` oder `delay` läuft. Sonst ist es ein Fehler.
7. **Bedeutung je Abtastwert.** Jeder Eingang wird gedanklich zu jedem Zeitpunkt ausgewertet.
   Was sich langsam oder gar nicht ändert, rechnet der Übersetzer von sich aus seltener. Es gibt keine Raten in der Sprache.
8. **Identität über IDs.** Gespeichert werden Verweise auf IDs. Namen, auch die der eingebauten Funktionen,
   sind Beschriftung. Umbenennen bricht nichts; die Bibliothek ist dadurch auch übersetzbar.

## 4. Zwei Welten und ihre Brücken

| | Musterwelt | Signalwelt |
|---|---|---|
| Inhalt | Ereignisse und daraus gehaltene Werte | Tonsignale und alles mit Gedächtnis |
| Auswertung | rein: jede Zeitspanne direkt abfragbar, auch die Zukunft | kausal: von vorne nach hinten |
| Erlaubt | Vorschau, Springen, Vorausschauen (`tie`, `choke`) | Filter, Verzögerung, Rückkopplung |
| Zufall | Funktion von Zeit und Startwert | Rauschen mit Startwert |

Brücken:
- `play` (Ereignisse → Signal, eine Stimme je Ereignis),
- `trigger(curve)` (Ereignisse → Signal, jede Auslösung startet eine Kurve),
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
- `notes(...)`: frei gesetzte Ereignisse über eine feste Länge (Fach-Editor: Notenblatt). Für Durchkomponiertes.
- `sequence([a, b, ...])`: reiht Werte hintereinander. Elemente können benannt sein (`s1: verse`); dann sind
  `flow.s1.start`, `.end`, `.length` verfügbar.
- `arrangement([at(zeitpunkt, value), ...])`: frei platzierte Einwürfe in Songzeit, verankert an Abschnitten.
- Auf Bündeln: `change`, `only(fields)`, `without(fields)`, `at_end(duration, field: value)`, `at_start(...)`.
- Auf Listen: `each(f)` wendet eine Funktion auf jedes Element an und behält die Namen der Elemente
  (z. B. Übergänge für alle Abschnitte: `[intro, s1: verse, ...] | each(a -> a | at_end(...)) | sequence`).
  Ein Element, das nur auf eine Definition verweist, trägt deren Namen (intern deren ID), also `flow.intro`.
  Der Ablauf selbst ist keine Liste mehr; `each` steht deshalb vor `sequence`.
- `replace(from, to, over)` tauscht einen Zeitbereich. `overlay(b)` legt Ereignisse dazu.
- In jedem Behälter steht `instance` bereit: die laufende Nummer der Verwendung, ab 1 (genau in `klang.md`).
- **Marken** sind benannte Zeitpunkte (`{ peak: 96 bar }`). `curve([at(zeit, wert), ...])` hängt ihre Punkte daran
  (ein Punkt ist dasselbe Bündel wie ein Einwurf in `arrangement`; stückweise linear, außen gehalten),
  `between(from, to)` lässt Ereignisse nur in einem Bereich durch.
- Eingänge von Musterfunktionen nehmen Verläufe. Ein Muster darf sich so über den Song entwickeln und bleibt rein.
- Ein Behälter darf einen `pickup` haben: Ereignisse bis zu dieser Dauer vor seinem Beginn. Abgeschnitten wird nur am Ende.
- Musterfunktionen mit Vorgeschichte (`voice_lead`, `laufsumme`, `zufallsweg`) rechnen ab dem Beginn ihres Behälters.

### Bedeutung geben
`pick(index, of: Liste<T>)` macht aus Zahlen Werte. Die Nummer darf ein Muster oder ein Signal sein,
die Liste darf sich über die Zeit ändern.
Gebrochene Nummern mischen benachbarte Elemente, sofern T mischbar ist (Zahlen, Kurven).

Tonart: `scale(root, kind)` ist eine Liste von Frequenzen mit Oktav-Fortsetzung. Der Grundton ist eine
Frequenz mit Oktave (`scale(a3, minor)`); Nummer 1 ist genau dieser Ton.
`pitch(key)` ist `pick(key)` plus Vorzeichen (`3#`, `7b` setzen ein Feld `offset`).
Akkorde außerhalb der Tonart: Grundton wählen, dann eine Liste von Intervallen addieren (`[0, 4, 7, 10] * 1 ht`).
Akkord: `stufe + [0, 2, 4]`. Kit: Liste von Klängen. Umsortieren: Liste von Zahlen.

### Rechnen
Operatoren und Vergleiche wirken auf den Wert; Regel 3 bestimmt die Struktur.
In Ausdrücken über Ereignisse sind deren Felder direkt sichtbar (`where(strength > 0.5)`).

## 6. Klang

### Stimme
`play(ereignisse, voice, voices: 16)`

- Die Stimme ist eine Funktion `e -> Signal`. `e` ist das Ereignis als **Bündel von Signalen**:
  seine Felder, dazu `e.gate` (1, solange die Note dauert), `e.duration`, `e.progress` (0 bis 1 über die Note).
- Je Ereignis wird eine Stimme belegt; die Zeit läuft in ihr ab null (Regel 5).
- `voices: 1` ergibt einen einstimmigen Klang: Die Stimme bleibt bestehen, die Felder springen von Note zu Note.
- Ohne `voice` wird der Wert des Ereignisses als Stimme verwendet (Schlagzeug aus einem Kit).
- Ist der Wert eine Liste, klingt jedes Element (Akkord).
- Eine Stimme endet nach Ablauf ihres Tors, sobald ihr Ausgang still geworden ist.

### Zeitkontinuierliche Beschreibung
Ein Klang ist ein System in physikalischen Einheiten. Die Abtastrate kommt in der Sprache nicht vor.
`integral(x, start)` und `delay(x, time)` sind die beiden Bausteine mit Gedächtnis; aus ihnen
lassen sich Filter, Resonatoren, Echos und physikalische Modelle schreiben (Regel 6).
Der Löser gehört zum Render-Profil: *Live* rechnet einfach, *Export* fein und mit Überabtastung.

## 7. Schreibweise

```
name = ausdruck                         # Definition; Reihenfolge ist egal
f(x, time: 50 ms) = ausdruck            # Funktion mit Vorgabe
f(e) =                                  # Block: lokale Definitionen, letzte Zeile ist das Ergebnis
    a = ...
    a * 2
x | f(y) | g                            # Kette: x wird erster Eingang von f, das Ergebnis geht in g
"1 3 5" | pick(key) | play(piano)       # Zeile ohne Namen: nur der Ausdruck (Abschnitt 7a)
m -> m | fast(2)                     # Funktion als Wert
```

`|` bindet am schwächsten. Kommentare mit `#`. Typen werden abgeleitet und nie verlangt.
Eingänge stehen mit Namen, außer dem Haupteingang und höchstens einem weiteren je Funktion. Die Textform ist eine Darstellung:
Beim Einlesen werden Namen zu IDs aufgelöst, beim Anzeigen wieder eingesetzt.

### 7a. Zeilen ohne Namen

Eine Definition darf ihren Namen weglassen: eine Zeile in der ersten Spalte, die weder `name =` noch
`name(parameter) =` beginnt, ist ein Ausdruck und damit eine **Definition ohne Namen** (Entscheidung Quentin 2026-12-22).

- Der Leser nummeriert sie in Dateireihenfolge `_1`, `_2`, ... Diese Namen sind für den Leser, nicht zum Schreiben:
  im Text steht nie `_1 =`, der Drucker gibt nur den Ausdruck aus. Namen der Form `_` und Ziffern sind
  **reserviert**: `_1 = 5` und ein Verweis auf `_1` sind Lesefehler (nur der von selbst gebildete Ausgang darf sie nennen).
  Ein Ausdruck, der eine Funktion ist (`m -> ...`), braucht einen Namen. Verweisen kann man auf eine solche Zeile nicht,
  wer sie anderswo braucht, schreibt `name = ` davor.
- Zeilen mit Folge-Zeilen (`| ...`, eingerückt) gehören dazu wie bei benannten Definitionen. Ein Block (`=` mit
  eingerückten Zeilen) braucht einen Namen.
- **Ausgang von selbst** (`kuerze.md` K1): Gibt es keine Definition `output`, ist der Ausgang die Summe aller
  namenlosen Zeilen, die Klang ergeben, begrenzt mit `limit`. Gibt es `output`, gilt nur sie; namenlose Zeilen sind dann
  stumm, die Werkbank markiert sie mit "not in output". Benannte Zellen klingen nie von selbst.
- **Stummschalter** im Zellenkopf: schreibt `#- ` vor jede Zeile der Zelle (bleibt ein Kommentar), `Unmute` nimmt es
  zurück. Nach dem Speichern und Laden hängt die stummgeschaltete Zeile als Kommentar an der Zelle davor.
- Namenlose Zeilen mit anderem Wert (Muster, Zahl, Kurve) zeigen nur ihre Sonde.
- Umsetzung: `musika_text::parse_with_auto_output` hängt `output = [_1, _3] | sum | limit` ans Textende an; welche
  Zeilen Klang sind, sagt der Rechner (`musika_eval::sound_flags`).

### 7b. Kürzere Muster und Tonleitern (`kuerze.md` K3, K4)

- Ein allein stehendes `-` im Muster ist eine Pause wie `~`; `-2` bleibt eine negative Zahl. Der Drucker behält
  das geschriebene Zeichen (`Tiles::Rest(true)` heißt "als `-` geschrieben").
- `m | scale(c4, minor)` ist `m | pick(scale(c4, minor))`: `scale` mit drei Eingängen in einer Kette wählt aus der
  Tonleiter. Der Drucker schreibt die kurze Form. `scale(c4, minor)` allein bleibt eine Liste von Frequenzen.
- `step(d)`: jeder Schritt der obersten Ebene des Musterliterals dauert `d`, Pausen zählen mit, `<a b>` wechselt je
  Durchlauf (Durchlauf = Schrittzahl mal `d`, gerechnet als `slow`). Die Schrittzahl kennt nur ein Musterliteral
  (und was es Ereignis für Ereignis umformt, wie `with`, `pick`, `+`: die Schrittzahl kommt von links, und `step`
  streckt den ganzen Ausdruck); sonst Fehler "the number of steps is unknown here". Wer nur die linke Seite strecken
  will, klammert: `("1 - 2" | step(..)) + "<0 3>"`. Ein `<a b>` im Muster wechselt je Durchlauf des ganzen Musters.

### 7c. Instrumente (`kuerze.md` K5)

Ein Instrument ist eine Bibliotheksfunktion von Ereignissen nach Signal (`bibliothek/standard.mus`): `piano`, `epiano`,
`organ`, `pluck`, `bell`, `pad`, `strings`, `lead`, `bass`, `acid`, `glass`, `drums`. Aufruf als letztes Kettenglied:
`"1 3 5" | scale(c4, minor) | piano`, mit Klangreglern `| piano(bright: 0.8)`. Jedes Instrument steht auch als offene
Stimme `x_voice` da (`play(x_voice, voices: 1)`). Eigene Definitionen mit gleichem Namen haben Vorrang. Felder, die ein
Muster nicht liefert (`accent`, `progress`), ersetzt `fallback` in den Stimmen durch einen Vorgabewert.
`strings` ist vorläufig einstimmig-mono (Verstimmung ohne Stereobreite, bis `width` in Stufe 7 kommt).

## 8. Funktionskatalog (erste Fassung)

Mit ° markiert: fest eingebaut. Alles andere soll in der Sprache selbst geschrieben und damit öffnbar sein.

**Quellen**: Zahl°, Liste°, Bündel°, Muster° (Kurzschreibweise / Kacheln), `curve(points)`°, `sequence(list)`° (Anordnung),
`recording(file)`°, `knob(default)`°, `notes(...)`° (Notenblatt), `arrangement(...)`°.

**Muster, zeitlich**: `fast`°, `slow`, `shift`°, `reverse`°, `slice`°, `stack`°, `sequence`°,
`every(n, f)`, `sometimes(p, f)`, `drop_sometimes(p)`, `where(condition)`°, `euclid(k, n)`, `swing(amount)`, `step(duration)`,
`humanize(time, strength)`, `crossfade(a, b, amount)`, `between(from, to)`, `echo(n, spacing, f)`, `grid(division)`, `tie(field)`°, `choke(group)`°.

**Muster, Werte**: `+ - * /`° (in Ketten auch `plus`, `minus`, `times`, `over`), Vergleiche°, `pick(of)`°, `with(field: ...)`°, `round`, `range(from, to)`,
`random(seed)`°, `ramp(from, to)` (Bibliothek: `from + (to - from) * progress`), `fallback(default)`, `if(condition, then, fallback)`°.

**Listen und Bündel**: `sum`, `mean`, `rotate(n)`, `count`, `change(field: ...)`°, `scale(root, kind)`.

**Erzeuger**: `phase(freq)`°, `oscillator(freq, shape)` (Form = Kurve oder eingebaute Form: `sine`, `saw`,
`square(width)`, `triangle`), Kurzformen `sine(f)`, `saw(f)`, `noise(color)`°.

**Formen und Steuern**: `integral`°, `delay`°, `decay(time, gate)`, `adsr(gate, attack, decay, sustain, of)`,
`envelope(gate, curve)`, `trigger(curve)`°, `smooth(time)`, `level(signal, attack, decay)`, `times(x)`.

**Filter**: `lowpass`, `highpass`, `bandpass`, `notch`, `allpass`, `comb`, `equalizer` (alle mit `cutoff`, `q`).

**Verformen**: `saturate(shape)`, `distort(drive)`, `fold`, `limit`, `crush(count)`, `resample(freq)`.

**Raum und Dynamik**: `reverb`, `echo`, `chorus`, `phaser`, `pan(position)`, `width`, `compressor`.

**Aufnahmen**: `play_sample(recording, decay, tempo)`°, `chop(recording, n)`, `window(progress)`.

**Brücken**: `play`°, `detect_pitch`°, `detect_onsets`°, `spectrum(recording)`°.

## 9. Fehler

Fehler sind Teil der Sprache, im Stil des Rust-Compilers: genaue Stelle, erwarteter und gefundener Typ, Vorschlag.
Der vollständige Katalog mit Hinweisen und Laufzeitmeldungen steht in `fehler.md`.

```
Fehler: lowpass erwartet für `cutoff` eine Frequenz, gefunden: Zeit (50 ms)
  bass = ... | lowpass(cutoff: 50 ms)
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
4. **Verteilen in Stimmen:** Die Liste bleibt erhalten, bis `sum` oder der Ausgang sie zusammenführt.
   Der Ausgang nimmt eine Zahl (Mono) oder eine Zweierliste (Stereo); alles andere ist ein Typfehler mit Vorschlag.
5. **Felder in Ereignis-Ausdrücken** sind direkt sichtbar und haben Vorrang vor gleichnamigen Definitionen;
   die Werkbank färbt sie anders ein.
6. **Taktart:** `1 bar` ist ein Takt der globalen Definition `taktart` (Vorgabe 4/4).

## 12. Offen

- Bibliotheken über Projektgrenzen: kopieren (einfach, entkoppelt) oder verknüpfen (parametrisch, aber Versionsfragen)?
- Eingänge von außen: MIDI als Ereignisquelle, Mikrofon als Signalquelle.
- Mehr als Stereo.
