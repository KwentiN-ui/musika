# Musika – Stufe 7: Klangtiefe

Stand: 2026-12-23. Baubare Spezifikation für den Umsetzungs-Thread. Löst die Stichworte zu Stufe 7 in
`standort.md` ab. Schritte in Baureihenfolge in Abschnitt 8, Testpunkt für Quentin nach S7.
Alle Entscheidungen hier sind vom Konzept-Thread getroffen und kippbar.

## 1. Namen und Zählung (zuerst)

- **`length` heißt überall Zeit**: Feld eines Abschnitts, `flow.length`, Eingang des Behälters.
  Die Listenfunktion wird in **`count`** umbenannt (Anzahl der Elemente).
- **`instance` zählt ab 1.** In einer `sequence` zählt es je Quelldefinition: in `[a_part, a_part, ending: ending]`
  hat `a_part` die Nummern 1 und 2, `ending` die 1. Ein ausdrückliches Etikett ändert daran nichts.
  Ein Element, das kein bloßer Verweis auf eine Definition ist, hat immer 1.
- **Ohne Abschnitt ist der Takt der Behälter**: `length` = 1 bar, `instance` = Taktnummer ab 1, `progress` je Takt.
- **In einer Stimme**: `length` = `e.duration`, `instance` = laufende Nummer des Ereignisses seit Behälterbeginn.

## 2. Musterfunktionen, genaue Bedeutung

Alle sind rein und wahlfrei abfragbar. Würfel sind eine feste Funktion von (`seed`, ursprünglicher Beginn als
Bruch, Nummer in der Schichtung).

| Funktion | Bedeutung |
|---|---|
| `swing(in, amount: 50 %, division: 1/8 bar)` | Zeitverzerrung je Paar aus zwei `division`: Lage im Paar 0 bis 0,5 wird auf 0 bis `amount` gestreckt, 0,5 bis 1 auf `amount` bis 1. Gilt für Beginn und Ende. 50 % gerade, 66,7 % triolisch. Erlaubt 10 % bis 90 % |
| `humanize(in, time: 10 ms, strength: 0.1, seed: 0)` | Beginn je Ereignis um eine Dreiecksverteilung in ±`time` verschoben (Mittel zweier gleichverteilter Würfe), Dauer bleibt. `strength` mal (1 + Dreiecksverteilung in ±`strength`), unten bei 0 begrenzt. `time` ist echte Zeit, umgerechnet mit dem Tempo am Ereignisbeginn; Abfragefenster um `time` erweitern |
| `sometimes(in, p, f, seed: 0)` | Je Ereignis gewürfelt. Ergebnis: `stack(nicht gewählte, f(gewählte))`. `p` darf ein Verlauf sein, gelesen am Ereignisbeginn |
| `grid(in, division: 1/16 bar, amount: 1)` | Beginn zum nächsten Vielfachen von `division` in lokaler Zeit (Mitte rundet auf); `amount` 0 bis 1 anteilig; Dauer bleibt |
| `slice(in, from, to)` | Ereignisse mit Beginn in [from, to), Ende auf `to` gekappt, um `from` nach vorn geschoben. Das Ergebnis ist ein Muster der Länge `to − from`, das sich wiederholt |
| `rotate(list, n)` | Liste um `n` nach links gedreht (negativ: rechts), modulo `count`. `n` fest oder Verlauf (Regel 4). Für Muster gibt es `shift` |
| `reorder` | **entfällt**: `pick(order, of: list)` mit einer Liste als Nummer leistet dasselbe |
| `mean(list)` | Mittel der Elemente; Frequenzen im Logarithmus (geometrisch), dB in dB. Leere Liste: Fehler |
| `range(in, from, to)` | `from + (to − from) * in` für `in` von 0 bis 1, ohne Begrenzung. Mit Frequenzen ergibt das von selbst eine logarithmische Fahrt |
| `lfo(freq, shape: sine)` | neu, Bibliothek: Schwingung von 0 bis 1, zum Füttern von `range` |
| `window(progress)` | Bibliothek: Hann-Fenster über 0 bis 1 (für Körner) |

**Vorzeichen.** Im Musterliteral eine Zahl direkt gefolgt von `#` oder `b`, auch mehrfach (`3#`, `7b`, `4##`).
Der Wert bleibt die ganze Zahl; dazu kommt das Feld `offset` als ganze Zahl in Halbtönen. Rechnen am Wert behält
das Feld. `pitch(in, key)` = `pick(value, of: key) + offset * 1 ht` (fehlendes `offset` gilt als 0).
`m | scale(root, kind)` in der Kette rechnet genauso. `pick` selbst bleibt ohne Vorzeichen.

**Akkordlage.** `lage_halten` heißt **`voice_lead(in, around?)`**. Eingang: Ereignisse mit Liste von Frequenzen,
Ausgang ebenso. Der erste Akkord bleibt, wie er ist (mit `around`: jeder Ton oktavweise in ±6 Halbtöne um
`around`). Danach wird jeder Ton oktavweise in ±6 Halbtöne um die Mitte (`mean`) des vorigen Ergebnisakkords
gelegt, bei Gleichstand nach unten, dann aufsteigend sortiert. Gerechnet ab Behälterbeginn (Zwischenspeicher
je Behälter).

## 3. Effekte: Eingänge, Einheiten, Vorgaben

Gemeinsam: `in` ist der Haupteingang. Jeder Eingang darf ein Verlauf sein. `mix` läuft von 0 (trocken) bis 1
(nur Effekt), linear überblendet. Stereo: ein Monosignal bleibt mono, außer der Effekt macht ausdrücklich Stereo.
Verzerrer rechnen im Profil Export mit vierfacher Überabtastung.
"B" = eingebaut, "L" = in `standard.mus` aus eingebauten Teilen geschrieben (lesbar, umbaubar). Ist ein L-Effekt
zu langsam, darf er eingebaut werden; der Bibliothekstext bleibt als Vergleich im Klangtest.

| Funktion | Eingänge mit Vorgaben | Bedeutung | |
|---|---|---|---|
| `level(in, attack: 5 ms, decay: 100 ms)` | | Hüllkurvenfolger auf dem Betrag (bei Stereo der größere Kanal), Ausgang als Zahl (1 = Vollpegel) | B |
| `compressor(in, threshold: -18 dB, ratio: 4, attack: 5 ms, release: 100 ms, knee: 6 dB, makeup: 0 dB, side: in)` | | Pegel von `side` steuert die Absenkung von `in`; Sidechain heißt: `side:` mit einem anderen Signal belegen | L |
| `width(in, amount: 1)` | 0 = mono, 1 = unverändert, 2 = breit | Mitte/Seite, Seite mal `amount` | L |
| `allpass(in, cutoff, q: 0.7)` | Frequenz | zweiter Ordnung, dreht nur die Phase | B |
| `comb(in, freq, feedback: 0.5, mix: 1)` | `feedback` −0.99 bis 0.99 | `delay` um `1 / freq` mit Rückkopplung | L |
| `equalizer(in, cutoff, gain: 0 dB, q: 1)` | | ein Glockenband; mehrere Bänder hintereinander schreiben | B |
| `lowshelf(in, cutoff, gain)`, `highshelf(in, cutoff, gain)` | | Kuhschwanz | B |
| `saturate(in, shape: tanh, drive: 0 dB)` | `shape`: Funktion oder Kurve von −1..1 nach −1..1 | Kennlinie je Abtastwert nach Vorverstärkung | B |
| `distort(in, drive: 12 dB)` | | `saturate` mit harter Kennlinie und Pegelausgleich (`−drive / 2`) | L |
| `fold(in, drive: 6 dB)` | | faltet an ±1 zurück (Dreieckskennlinie) | L |
| `crush(in, count: 16)` | Zahl der Stufen zwischen −1 und 1 | Wert auf Stufen gerundet | B |
| `resample(in, freq: 8 kHz)` | | hält den Wert im Takt von `freq` (ohne Filter, mit Absicht rau) | B |
| `chorus(in, rate: 0.8 Hz, depth: 4 ms, delay: 15 ms, voices: 3, mix: 0.5)` | | je Stimme ein `delay` mit schwingender Zeit, Phasen gleich verteilt, im Stereobild verteilt; Ausgang stereo | L |
| `phaser(in, rate: 0.4 Hz, center: 800 Hz, depth: 2 oct, stages: 4, feedback: 0.5, mix: 0.5)` | | Kette aus `allpass`, Frequenz schwingt um `center`, mit Rückkopplung | L |

### Rechnen mit Pegeln (entschieden 2026-12-23)

`dB` verhält sich zum Pegel wie `oct` zur Frequenz: Es ist ein Abstand im Logarithmus, kein Faktor.
- `Zahl * Pegel` und `Pegel * Zahl` ergeben einen **skalierten Pegel**: `0.5 * 24 dB` ist `12 dB`. Die Zahl darf
  ein Verlauf sein. Damit gilt `distort(drive: intensity * 24 dB)` aus Stück 8, genau wie `3 oct * opening`.
- `Pegel + Pegel`, `Pegel - Pegel`, `Pegel / Zahl` bleiben Pegel. `Pegel / Pegel` ist eine Zahl. `Pegel * Pegel` ist ein Fehler.
- **Verstärken heißt `gain`**: `x | gain(-6 dB)`. `Signal * Pegel` als Verstärkung entfällt, weil ein Signal von
  einer Zahl nicht zu unterscheiden ist (Regel 1) und die Schreibweise sonst zweierlei hieße.
- Umrechnen: `gain(1, p)` ist der Faktor zu einem Pegel, `to_db(x)` der Pegel zu einem Faktor.
- Wo ein Eingang eine Zahl als Faktor erwartet (`times`, `feedback:`), ist ein Pegel ein Fehler mit der Reparatur
  "`gain(...)` verwenden".

## 4. Gedächtnis: `delay` und `integral`

**`delay(in, time)`** liefert `in` von vor `time`. `time` ist Zeit oder Musikzeit (dann mit dem Tempo umgerechnet)
und darf ein Verlauf sein. Zwischen Abtastwerten wird interpoliert (Live linear, Export kubisch nach Lagrange).
Vor dem Beginn des Behälters war Stille.

**`integral(in, start: 0)`** ist das Zeitintegral: Zustand `s`, `s(0) = start`, `ds/dt = in`. Einheit des
Ergebnisses: Einheit von `in` mal Sekunde; dabei gilt Hz als 1/s. `start` wird einmal bei Behälterbeginn gelesen.

Zeit null ist der Beginn des Behälters (Regel 5): in einer Stimme der Notenbeginn, sonst der Songbeginn.

## 5. Rückkopplung: der Verbund

**Was erlaubt ist.** Definitionen dürfen sich im Kreis aufeinander beziehen (in einem Block oder auf oberster
Ebene), wenn jeder Kreis durch `delay` oder `integral` läuft. Sonst Fehler 6 aus `fehler.md`. Ein Kreis darf
nicht durch `play` laufen (eigene Meldung: "feedback cannot pass through `play`").

**Verbund.** Alle Definitionen eines Kreises (starke Zusammenhangskomponente des Abhängigkeitsgraphen) bilden
einen Verbund und werden gemeinsam Abtastwert für Abtastwert gerechnet. Alles außerhalb rechnet wie bisher.

**Rechenreihenfolge je Schritt** der Schrittweite `h`:
1. Die Ausgänge aller `delay` und `integral` des Verbunds stehen aus dem Zustand fest
   (`delay`: gelesen aus seinem Ringpuffer bei `t − time`; `integral`: sein Zustand).
2. Alle übrigen Knoten in topologischer Reihenfolge; dabei zählen die Kanten *in* `delay` und `integral` nicht.
3. Fortschreiben: jedes `delay` schreibt seinen Eingangswert in den Puffer. Dann die `integral` **in
   Schreibreihenfolge**: `s += h * in`, wobei `in` mit den schon fortgeschriebenen Zuständen der vorigen
   `integral` neu ausgewertet wird (nur die reinen Rechenknoten; Knoten mit eigenem Zustand wie Filter behalten
   den Wert aus 2). Für das Paar `v`, `x` ist das der halbimplizite Euler: `v` neu aus altem `x`, dann `x` aus
   neuem `v`. Er hält die Energie eines Schwingers, der einfache Euler nicht.

**Schrittweite.** Ein Verbund nur mit `delay` rechnet mit der Abtastrate. Ein Verbund mit `integral` rechnet
überabgetastet: Live vierfach, Export sechzehnfach. Eingänge von außen werden linear zwischen den Abtastwerten
geführt; Filter im Verbund rechnen ihre Koeffizienten für die erhöhte Rate. Der Ausgang wird vor dem
Herunterteilen tiefpassgefiltert (Live: Mittel über die Teilschritte, Export: FIR-Halbbandstufen).

**`delay` kürzer als ein Schritt.** In einem Kreis ist `time` mindestens `h`. Kleinere Werte werden auf `h`
gesetzt, mit Laufzeitmeldung einmal je Definition ("delay in a feedback loop cannot be shorter than one step;
pitches above … are flattened"). Außerhalb eines Kreises darf `time` bis 0 gehen. Der Kreis bekommt keine
zusätzliche Verzögerung: Die Umlaufzeit ist genau `time` plus die Laufzeit der Filter im Kreis. Dass die Saite aus
Stück 6 dadurch eine Spur tiefer klingt als `e.value`, ist richtig beschriebene Physik und wird nicht ausgeglichen.

**Anfangswerte.** `integral`: `start`. `delay`: Stille. Wiedergabe ab der Mitte eines Songs nutzt den vorhandenen
Vorlauf; Systeme mit langem Gedächtnis stimmen dann nur ungefähr. Export rechnet immer von vorn.

**Instabilität.** Zustände im Verbund haben beliebige Einheiten und Größen (in Stück 7 ist `v` rund 1400 Hz),
eine feste Grenze für Zustände wäre falsch. Der Wächter schaut deshalb auf das, was den Verbund verlässt:
1. Ein Wert im Verbund ist unendlich oder keine Zahl.
2. Ein Signal **ohne Einheit**, das außerhalb des Verbunds verwendet wird, ist im Betrag größer als 8
   (18 dB über Vollpegel). Das ist der Schutz vor dem Knall; geprüft wird je Abtastwert vor dem Herunterteilen,
   der auslösende Wert verlässt den Verbund nicht mehr.
3. Notbremse für alles Übrige (Zustände, Ausgänge mit Einheit): Betrag größer als 1e9.

In jedem Fall wird der Verbund (nur diese Stimme) auf Stille zurückgesetzt, mit einer Ausblende von 5 ms ab dem
letzten gültigen Wert, und es gibt einmal die Laufzeitmeldung "feedback in `name` grew without bound at bar …;
keep the loop gain below 1 or add damping". Kein stilles Begrenzen davor: Wer begrenzen will, schreibt `limit`
in den Kreis. Wer absichtlich mehr als 8 braucht, teilt im Verbund und verstärkt dahinter.

**Typen im Verbund.** Ein Durchlauf, kein Lösen von Gleichungen: Ein noch unbekannter Rückbezug gilt als Signal
einer Zahl ohne Einheit; hat ein `integral` ein `start:` mit Einheit, gilt diese. Danach wird jede Gleichung
geprüft. Ein Widerspruch ist ein Fehler mit dem Hinweis, die Einheit über `start:` festzulegen.
Stück 7 geht damit auf: `v` in Hz (aus `start: w`), `x` ohne Einheit. Der Ausschlag beginnt bei 1 und wächst bis etwa 1,8, weil die Spannung nachlässt
(bei sinkender Frequenz bleibt Energie durch Frequenz erhalten, der Ausschlag wächst mit der Wurzel des
Frequenzverhältnisses, hier höchstens 2, abzüglich Dämpfung). Das ist richtige Physik; das Stück bleibt so.

**Stimmen.** Ein Verbund in einer Stimme lebt je Stimme. Die Stimme endet wie bisher, wenn das Tor zu ist und der
Ausgang still wurde (unter −90 dB über 50 ms).

## 6. Oszillator, Formen, eine Stimme

- `oscillator(freq, shape)`: `shape` ist eine eingebaute Form oder eine Funktion bzw. Kurve von der Phase 0..1
  nach −1..1. Ist `freq` eine Liste, entsteht eine Liste von Signalen (Regel 4), ebenso bei `pan` mit Liste.
- `pick(pos, of: shapes)` mit gebrochener Nummer über mischbaren Elementen (Zahlen, Signale, Formen) blendet
  linear zwischen den beiden Nachbarn. Über nicht mischbaren (Klänge, Texte) bleibt es der Fehler aus `fehler.md`.
- `voices: 1`: Die Stimme bleibt, Felder springen. Gleiten ist `e.value | smooth(60 ms)` in der Stimme;
  `smooth` auf einer Frequenz glättet im Logarithmus.

## 7. Sehen, was man baut

Eine Signal-Zelle bekommt neben der Übersicht zwei umschaltbare Sonden: **scope** (Wellenform um die
Abspielmarke, 20 ms, auf den Nulldurchgang gerastet) und **spectrum** (Betrag über Frequenz, beide Achsen
logarithmisch, 20 Hz bis 20 kHz, Fenster 4096 Abtastwerte). Beide gelten auch für den Teilausdruck unter der
Marke. Dazu gehört das offene "Teilausdruck abhören" aus 6d.

## 8. Schritte

Jeder Schritt ein PR mit Klangtest. Reihenfolge ist Pflicht.

| Schritt | Inhalt | Abnahme |
|---|---|---|
| **S1** | Abschnitt 1: `count`, `length` und `instance` als Behälter-Eingänge; Stücke und Docs nachziehen | Test: `instance` in `[a, a, b]` gibt 1, 2, 1 |
| **S2** | Abschnitt 2: Musterfunktionen, Vorzeichen, `pitch`, `voice_lead`, `lfo`, `window`; `reorder` streichen | Stück 10 scharf; je Funktion ein Ereignistest mit festen Zahlen |
| **S3** | Abschnitt 3 ohne die Effekte, die `delay` brauchen: `level`, `compressor`, `width`, `allpass`, `equalizer`, Kuhschwänze, `saturate`, `distort`, `fold`, `crush`, `resample` | Je Effekt ein Test (Pegel oder Spektrum); Sidechain aus Stück 1 einmal mit `compressor(side: kick)` |
| **S4** | `delay` ohne Kreis (gebrochene und schwingende Zeit); `chorus` | Sinus durch `delay` kommt mit richtiger Phase an |
| **S5** | Verbund mit `delay` (Abschnitt 5 ohne `integral`), Wächter, Meldungen; `comb`, `phaser` | Stück 6 scharf: Saite klingt mit Grundton nahe `e.value` und klingt ab; Rückkopplung 1.1 löst die Meldung aus, nicht einen Absturz |
| **S6** | `integral`, Überabtastung, Typen im Verbund | Stück 7 scharf: Ausschlag beginnt bei 1, Spitze zwischen 1,5 und 2, Tonhöhe fällt wie `f`; ungedämpfter Schwinger hält seine Amplitude über 10 s auf 1 % |
| **S7** | Abschnitt 7: scope, spectrum, Teilausdruck abhören | Bildtests |
| **Testpunkt** | Quentin: Stücke 6 und 7 laden, Dämpfung und Spannung mit dem Regler ändern, scope und spectrum ansehen; dann einen eigenen Klang aus einem Instrument der Bibliothek ableiten | |
| **V1 bis V4** | Abschnitt 10 (Verlässlichkeit), vor allem anderen | siehe dort |
| **S8** | Abschnitt 6: Formen, Listen im Oszillator, Blenden mit `pick`, Gleiten | Stück 11 scharf |
| **S9** | Tempo als Verlauf über die Songzeit (Musikzeit ist das Integral des Tempos), `pickup` | Stück 15 scharf |

## 9. Später, nicht in Stufe 7

- **Stufe 8 Aufnahmen**, direkt nach S8 und vor S9 (vorgezogen, siehe Abschnitt 10): `recording`,
  `play_sample(recording, speed: 1, decay?, tempo?)` mit `speed` als Verlauf (langsamer heißt tiefer), `chop`,
  gesampeltes Klavier als Bibliotheksstück; Stück 12. Dazu Export: `musika render --mono`, `--bits 16|24|32f`.
- **Danach**: `detect_pitch`, `detect_onsets`, `spectrum(recording)` (Zerlegen von Aufnahmen), Mikrofon und MIDI.

## 10. Verlässlichkeit (Lehren aus dem Failsafe-Versuch, 2026-12-26)

Ein anderer Thread hat mit Musika Geräusche für ein Spiel gebaut (Auswertung:
`/mnt/project-files/failsafe-sounds/auswertung-musika.md`). Die Synthese überzeugte nicht, am besten klang eine
verlangsamte, gefilterte echte Aufnahme. Teuer waren nicht fehlende Bausteine, sondern Stellen, an denen
`check` grün war und der Klang falsch. Daraus drei Grundsätze und vier Schritte.

**Grundsätze**
1. **Grün heißt: klingt wie geschrieben.** Was der Prüfer annimmt, muss der Rechner rechnen können.
2. **Nichts geschieht stillschweigend.** Begrenzt der Rechner einen Wert des Nutzers, meldet er es einmal je
   Definition als Laufzeitmeldung (wie schon bei `delay` im Kreis).
3. **Gleicher Text, gleiche Welle.** Zufall ist überall eine feste Funktion eines Startwerts.

| Schritt | Inhalt | Abnahme |
|---|---|---|
| **V1 Eigene Namen schlagen Notennamen** | Eingänge, lokale Namen und Definitionen verdecken Notennamen (`f0`, `a1`, `c3`, `e2`, `b3` ...), wie eigene Definitionen die Bibliothek schlagen. Dazu ein Hinweis an der Definition: "`f0` is also the note F0 (21.8 Hz); here it means your input". Die Einfärbung zeigt den Unterschied ohnehin | `tone(f0) = sine(f0)` mit 100 Hz klingt bei 100 Hz |
| **V2 Prüfer und Rechner stimmen überein** | Intervall + Intervall bleibt Intervall in jeder Zeitform (fest, Ereignisse, Signal), ebenso Pegel und Zeit. Der Kreuztest (`kreuz.rs`) deckt alle Rechenarten über alle Einheiten mal alle Zeitformen ab: Was der Prüfer annimmt, muss sich rechnen lassen und die geprüfte Einheit liefern | `curve(...) * 1 ht + sine(0.2 Hz) * 1 ht` rechnet |
| **V3 Keine stillen Grenzen** | Filterfrequenzen gelten von 0,01 Hz bis knapp unter die halbe Abtastrate; außerhalb wird begrenzt und gemeldet. Alle übrigen Begrenzungen im Rechner (Güte, Rückkopplung, Stimmenzahl) einmal durchsehen und ebenso melden. `smooth(in, time, start?)`: ohne `start` beginnt es wie bisher beim ersten Eingangswert (richtig für Steuerwerte), mit `start: 0` bei null | `lowpass(1 Hz)` und `lowpass(10 Hz)` unterscheiden sich |
| **V4 Zufall mit Startwert** | `noise(color, seed?)`: ohne `seed` hat jede Stelle im Text ihren eigenen, festen Strom (aus der Stelle und der Nummer der Stimme), `noise - noise` ist also nicht null, aber jeder Lauf gleich; gleicher `seed` gibt denselben Strom. Neu: `wander(rate: 1 Hz, seed?)`, langsamer Zufall von -1 bis 1 (Zufallswerte im Abstand `1 / rate`, kubisch verbunden) | Zwei Läufe derselben Datei sind bitgleich; `wander` bleibt in -1 bis 1 |

**Zur Klangfrage.** Vermutung, nicht belegt: Echtes Material hat viele Unregelmäßigkeiten, die miteinander
zusammenhängen (ein Ruck ändert Stärke, Farbe und Abstand zugleich). In Musika ist das ein Name, der an mehreren
Stellen eingeht (`r = wander(3 Hz)`), kein neuer Begriff. Für realistische Geräusche ist die Aufnahme der kürzere
Weg; deshalb rückt Stufe 8 vor S9. Ein eigener Reibungs-Baustein wird erst danach geprüft.
