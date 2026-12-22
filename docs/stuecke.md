# Musika – Stücke auf dem Papier

Stand: 2026-12-21. Methode: Bevor irgendetwas gebaut wird, schreiben wir echte Musik in der Sprache
und sehen, wo sie klemmt. Jedes Stück endet mit Funden; die Funde sind in `sprache.md` eingearbeitet.
Die Schreibweise ist die Textform der Sprache (siehe dort). Namen sind seit der Umstellung englisch
(`docs/namen.md`); die lauffähigen Fassungen liegen unter `stuecke/*.mus` und gelten im Zweifel.

## 1. House-Groove mit Sidechain

```
tempo  = 124
key = scale(a3, minor)

kick_m = "1 1 1 1"
hat_m  = "~ 3 ~ 3"
clap_m = "~ 2 ~ 2"

kick    = kick_m | pick(kit) | play
extras = stack(hat_m, clap_m) | pick(kit) | play

bass_m = "1 ~ 1 3 ~ 1 5 ~" - 14
bass   = bass_m | pick(key) | play(bass_voice)

duck = 1 - 0.8 * (kick_m | trigger(decay(180 ms)))
output = [kick, extras, bass * duck] | sum | limit
```

Funde:
- **F1** Sidechain ist eine Zeile. Besser als in einer DAW: Die Absenkung kommt aus dem *Muster* der Kick
  (`trigger`), nicht aus ihrem Tonsignal. Kein Nachlauf, kein Pumpen durch Messfehler.
  Wer den klassischen Weg will: `1 - 0.8 * level(kick)`.
- **F2** Es braucht `trigger(curve)`: Ereignisse starten jeweils eine Kurve. Das ist die Brücke Ereignisse → Signal neben dem Halten.
- **F3** Die Mischung ist kein eigenes Konzept. `output` ist die Definition, die klingt; das Mischpult ist ein Editor für diesen Ausdruck.

Kurzform (`stuecke/17-house-kurz.mus`, ohne Sidechain; Zeilen ohne Namen, kein `output` nötig, `drums` wählt aus `kit`):

```
tempo = 124
"1 1 1 1" | drums
"~ 3 ~ 3, ~ 2 ~ 2" | drums
("1 ~ 1 3 ~ 1 5 ~" - 14) | scale(a3, minor) | bass
```

## 2. Acid-Linie (einstimmig, mit Gleiten und Akzent)

```
line = "1 1 8 1 4 1 ~ 6" - 7
      | with(accent: "0 0 1 0 0 1 0 0", tied: "0 0 0 1 0 0 0 1")
      | tie(field: tied)                  # gebundene Note reicht bis in die nächste

acid_voice(e) =
    f   = e.value | smooth(60 ms)              # Gleiten: nur hörbar, wenn Noten überlappen
    hk  = decay(200 ms, gate: e.gate) * (0.5 + 0.5 * e.accent)
    oscillator(f, saw) | lowpass(300 Hz + 4 oct * hk, q: 0.85) | times(hk)

acid_line = line | pick(key) | play(acid_voice, voices: 1)
```

Funde:
- **F4** Eine Stimme sieht ihr Ereignis als **Bündel von Signalen** plus Tor (`e.gate`), wie Steuerspannung und Gate
  am Modularsynth. Bei `voices: 1` bleibt die Stimme bestehen, die Felder springen von Note zu Note,
  und `smooth` ergibt das Gleiten. Mehrstimmig und einstimmig sind derselbe Mechanismus mit anderer Stimmenzahl.
- **F5** Frequenz ist eine logarithmische Größe: `300 Hz + 4 oct * hk` muss typisiert funktionieren
  (Frequenz + Intervall = Frequenz). Das ersetzt jedes "von–bis" an Reglern.
- **F6** `tie` nutzt, dass Muster vorausschauen können: Die Dauer einer Note darf von der nächsten abhängen.

Kurzform (`stuecke/18-acid-kurz.mus`): Tonleiter in der Kette, `-` als Pause.

```
line = ("1 1 8 1 4 1 - 6" - 7) | scale(a2, minor) | with(accent: "0 0 1 0 0 1 0 0") | play(acid_voice, voices: 1)
output = line | limit
```

## 3. Generatives Ambient mit Phasenverschiebung

```
key = scale(d3, minor_pentatonic)

dice  = random(seed: 7) * 9 + 1 | round          # Signal, jederzeit auswertbar
dabs  = "1*8" | drop_sometimes(0.6, seed: 3) | with(value: dice)

glass(e) = sine(e.value) * sine(e.value * 2.01) | times(decay(3 s)) | times(e.strength)

left  = dabs | pick(key) | play(glass)
right = dabs | fast(1.01) | pick(key) | play(glass)     # driftet langsam weg

pad = [left, right] | lowpass(600 Hz + 2 oct * sine(0.03 Hz)) | reverb(size: 0.9)
output = pad
```

Funde:
- **F7** `with(value: signal)` tastet ein Signal an den Ereignisanfängen ab. Regel "Struktur von links":
  Links bestimmt, *wann* etwas passiert, rechts liefert nur Werte. Eine eigene Funktion "abtasten" entfällt.
- **F8** Eine Liste aus zwei Signalen ist Stereo. Funktionen verteilen sich über Listen (`lowpass` läuft zweimal).
- **F9** Zufall ist eine reine Funktion der Zeit mit Startwert. Deshalb ist das Stück bei jedem Abspielen gleich
  und an jeder Stelle direkt anspringbar.
- **F10** Ein LFO ist `sine(0.03 Hz)`. Die Einheiten erledigen die Umrechnung (`2 oct * ...`).

## 4. Song mit Abschnitten, Akkorden und Tonartwechsel

```
verse = {
    length:   8 bar,
    chords: "1 6 4 5" | slow(4),
    bass:    "1 ~ 1 1 ~ 1 3 5",
    melody: "5 ~ 6 5 3 ~ 1 ~" | every(4, reverse),
}
hook = verse | change(
    chords: "4 5 6 6" | slow(4),
    melody: "8 8 7 5 6 ~ 5 ~",
)
ending = hook | change(key: scale(e3, minor))

flow = sequence([verse, verse, hook, verse, hook, ending])

key   = flow.key | fallback(scale(d3, minor))
triad = (flow.chords + [0, 2, 4]) | pick(key)     # Liste von drei Frequenzen, wechselt je Akkord

bass    = flow.bass + (flow.chords - 1) - 7 | pick(key) | play(bass_voice)   # 1 = Akkordgrundton
melody = flow.melody  | pick(key) | glass
pad  = triad | play(pad_voice)
arp     = "1 2 3 2" | fast(4) | pick(triad) | pluck

output = [bass, melody, pad * 0.6, arp * 0.5] | sum
```

Funde:
- **F11** Ein Abschnitt ist ein Bündel, `flow` reiht Bündel. `flow.field` ist das Feld über die Songzeit.
- **F12** Die frühere "Vorgabe mit lokalem Überschreiben" löst sich auf: `key = flow.key | fallback(...)`.
  Kein eigener Mechanismus, nur ein Feld, das mitwandert.
- **F13** Ein Akkord ist `stufe + [0, 2, 4]`, also Rechnen mit einer Liste. Ein Arpeggio ist `pick` aus dem
  gerade geltenden Akkord. Der Bass folgt dem Akkord, indem die Akkordstufe addiert wird. Drei frühere Sonderfunktionen entfallen.
- **F14** `pick(of: ...)` muss eine Liste annehmen, die sich über die Zeit ändert. Folgt aus "jeder Eingang nimmt einen Verlauf".
- **F15** Ein Ereignis, dessen Wert eine Liste ist, klingt als Akkord: `play` verteilt sich.
- **F16** Abschnitte brauchen eine Länge; ohne Angabe gilt der längste Durchlauf ihrer Felder.

## 5. Schlagzeug aus Grundbausteinen, mit Abwürgen

```
kick(e)   = sine(45 Hz + 3 oct * decay(35 ms)) | times(decay(300 ms)) | times(e.strength)
snare(e)  = (noise | bandpass(1.8 kHz)) * decay(120 ms) + sine(180 Hz) * decay(80 ms)
hat(e)    = noise | highpass(7 kHz) | times(decay(40 ms))
hat_open(e) = noise | highpass(7 kHz) | times(adsr(e.gate, 1 ms, 400 ms, 0, 30 ms))

kit = [kick, snare, hat, hat_open]

groove = stack("1 ~ ~ 1 ~ ~ 1 ~", "~ ~ 2 ~ ~ ~ 2 ~", "3 3 4 3 3 3 4 [3 3]")
       | choke(value >= 3)        # ein neuer Hut beendet den vorigen
drums = groove | pick(kit) | play
```

Funde:
- **F17** Ein Kit ist eine Liste von Funktionen. `pick` liefert dann Ereignisse, deren Wert ein Klang ist,
  und `play` ohne Stimme nimmt den Klang aus dem Ereignis.
- **F18** Abwürgen der offenen Hi-Hat ist kein Sonderfall der Klangerzeugung, sondern Musterbearbeitung:
  `choke` kürzt Dauern bis zum nächsten Ereignis der Gruppe, der Klang reagiert auf sein Tor.
- **F19** Wann endet eine Stimme? Regel: nach Ende des Tors, sobald ihr Ausgang eine Weile still ist.
- **F20** Eine Kick ist ein Oszillator mit fallender Frequenz. Schlagzeug braucht keine eigenen Bausteine.

## 6. Glocke (FM) und gezupfte Saite (Rückkopplung)

```
bell(e) =
    mod = sine(e.value * 3.5) * 800 Hz * decay(2 s)
    sine(e.value + mod) | times(decay(4 s))

string(e) =
    excitation = noise * decay(4 ms)
    y = excitation + delay(y | lowpass(5 kHz) | times(0.995), 1 / e.value)
    y
```

Funde:
- **F21** FM ist kein Feature, sondern ein Signal im Frequenzeingang. Voraussetzung: Eingänge werden je Abtastwert ausgewertet.
- **F22** Die Saite verweist auf sich selbst. Das ist erlaubt, weil der Kreis durch eine Verzögerung läuft.
  Regel wie bei Simulink: kein Kreis ohne Gedächtnis.
- **F23** `1 / e.value` ist eine Zeit (1/Hz = s). Die Einheitenrechnung prüft solche Formeln mit.

## 7. Trommel als Feder-Masse-System

```
skin(e) =
    f = 55 Hz + 2 oct * decay(30 ms)             # Spannung lässt nach
    w = 2 * pi * f
    v = integral(-w*w * x - (6 / s) * v, start: w)     # Anstoß als Anfangsgeschwindigkeit
    x = integral(v)
    x
```

Funde:
- **F24** Mit `integral` als Grundbaustein lassen sich Klänge als Differentialgleichungen schreiben.
  Das ist die strenge Form von "Beschreibung statt Abtastung": Das Modell ist zeitkontinuierlich,
  die Abtastrate gehört dem Löser. Live rechnet ein einfacher Löser, der Export ein feiner.
- **F25** Die Einheiten prüfen die Gleichung: `w*w * x` hat 1/s², das Integral macht daraus 1/s.
- **F26** Eingebaute Filter können in derselben Sprache geschrieben und geöffnet werden. Nur wenige Bausteine
  müssen wirklich fest eingebaut sein.

## 8. Variationen und Live-Eingriff

```
motif = "1 3 5 <4 6>"
answer = motif | reverse | plus(2)
call_response = sequence([motif, answer])
fill = call_response | every(4, m -> m | fast(2) | with(strength: ramp(0.4, 1)))

intensity = knob(0.5)                          # erscheint als Knopf auf dem Pult
bass = fill - 7 | pick(key) | play(acid_voice, voices: 1)
     | distort(drive: intensity * 24 dB)
```

Funde:
- **F27** Funktionen höherer Ordnung (`every(4, ...)`) brauchen Funktionswerte in Kurzform.
- **F28** `knob(...)` ist eine Quelle, die sich von außen bewegen lässt. Alle Regler zusammen ergeben
  ohne weiteres Zutun eine Bedienfläche (wie die Eingänge einer Node Group im Modifier-Panel).

## 9. Aufbau und Drop

```
buildup = {
    length:    8 bar,
    drum_parts: groove | where(value != 1),                       # ohne Kick
    roll:   "2*4 2*8 2*16 2*32" | slow(8) | with(strength: ramp(0.3, 1)),
    speed:    ramp(0, 1),                                  # läuft über die Länge des Abschnitts
}
drop   = { length: 16 bar, drum_parts: groove, speed: 1 }
flow = sequence([buildup, drop])

speed  = flow.speed | fallback(1)
bass   = bass_m | pick(key) | play(bass_voice) | lowpass(200 Hz + 5 oct * speed)
hiss = noise | bandpass(500 Hz + 4 oct * speed) | times(if(speed < 1, speed, 0))
```

Funde:
- **F29** Ein Signal als Feld eines Abschnitts ist eine Reglerfahrt, die mit dem Abschnitt wandert.
  `ramp` bezieht sich auf die Länge ihres Behälters (Regel 5). Automation ist kein eigenes Konzept.
- **F30** Wahrheitswerte werden nicht stillschweigend zu Zahlen; `if(condition, then, fallback)` ist ausdrücklich.

## 10. Polymeter, Schwung, Tempofahrt

```
five_against_four = stack("1*5", "2*4") | pick(kit) | play
threes = "1 2 3" | step(1/8 bar)                      # Durchlauf dauert 3/8 Takt, verschiebt sich gegen den Takt
hats   = "3*8" | swing(60 %) | humanize(time: 8 ms, strength: 0.15, seed: 2)

tempo  = 120 + 8 * (flow.speed | fallback(0))                # zieht im Aufbau an
echo_bass = bass | echo(spacing: 3/16 bar, feedback: 0.4)     # Echozeit folgt dem Tempo
```

Funde:
- **F31** `tempo` ist die zweite besondere Definition neben `output`. Es darf ein Signal sein.
  Muster leben in Musikzeit und merken davon nichts.
- **F32** Wo eine Zeit erwartet wird, darf Musikzeit stehen; umgerechnet wird laufend über `tempo`.
- **F33** Für Polymeter braucht es `step` (Länge eines Schritts statt Länge des Durchlaufs).

## 11. Klangtiefe: Wavetable, Schwebung, Stereobreite

```
shapes = [sine, triangle, saw, square(0.3)]

wide(e) =
    position  = 1 + 3 * e.progress                               # wandert während der Note durch die Formen
    detune = [-12, -5, 0, 5, 12] * 1 cent                    # fünf leicht verstimmte Oszillatoren
    oscillator(e.value + detune, pick(position, of: shapes))
      | pan([-1, -0.5, 0, 0.5, 1]) | sum
      | lowpass(e.value + 3 oct * adsr(e.gate, 10 ms, 300 ms, 0.3, 500 ms))
      | times(adsr(e.gate, 5 ms, 100 ms, 0.8, 400 ms))
```

Funde:
- **F34** `pick` nimmt auch ein Signal als Nummer. Mit gebrochener Nummer und einer Liste von Formen ist das ein Wavetable.
- **F35** Verstimmte Schwebung ist Rechnen mit einer Liste; fünf Oszillatoren entstehen durch Verteilen.
- **F36** `sum` addiert die Elemente der äußeren Liste; sind sie selbst Listen (Stereo), bleibt die innere erhalten.
- **F37** Der Filter folgt der Tonhöhe, weil seine Grenze `e.value + ...` ist. Kein eigener Schalter dafür.

## 12. Aufnahmen: Zerschneiden und Körner

```
loop = recording("trommelschleife.wav")
stücke   = chop(loop, 8)                            # Liste von acht Klängen
chopped = "1 1 4 3 5 5 8 [7 7]" | pick(stücke) | play

breath   = recording("breath.wav")
grains = "1*48" | with(decay: random(seed: 5) * 2 s)
       | play(e -> play_sample(breath, decay: e.decay, tempo: 0.5) * window(e.progress))
```

Funde:
- **F38** Eine zerschnittene Aufnahme ist eine Liste von Klängen. Umstellen eines Schlagzeug-Loops ist wieder `pick`.
- **F39** Körnersynthese braucht nichts Eigenes: viele kurze Ereignisse, jedes spielt einen Ausschnitt.
- **F40** Die Aufnahme bleibt undurchsichtig, aber alles um sie herum ist Sprache. Das ist der richtige Platz für "STEP-Geometrie".

## 13. Ein ganzer Song (104 Takte, 3:21 bei Tempo 124)

Die Frage: Hält der Ansatz über drei Minuten, oder zerfällt er wie Strudel in kurze Schleifen?
Form: Intro 8, Strophe 16, Refrain 16, Strophe 16, Refrain 16, Brücke 8, Refrain 16, Outro 8.

```
tempo  = 124
key = flow.key | fallback(scale(a3, minor))

# --- Material ---------------------------------------------------------------
riff   = "1 ~ 1 3 ~ 1 5 ~"                                   # ein Takt, wiederholt sich
hooks  = "8 8 7 5 | 6 ~ 5 ~ | 8 8 7 5 | 3 ~ ~ ~"             # vier Takte, ausgeschrieben
vocals = notes(...)                                          # 16 Takte, im Notenblatt gezeichnet, keine Schleife
root_note  = stack("1 ~ ~ ~ 1 ~ ~ ~", "~ ~ 2 ~ ~ ~ 2 ~", "3*8")
roll = "2*4 2*8 2*16 2*16" | with(strength: ramp(0.3, 1))

# --- Abschnitte -------------------------------------------------------------
verse = { length: 16 bar, chords: "1 6 4 5" | slow(4), drum_parts: root_note, bass: riff, melody: vocals }
hook = verse | change(chords: "4 5 6 6" | slow(4), melody: hooks, pad: true)
intro   = verse | only(chords, bass) | change(length: 8 bar, opening: ramp(0, 1))
bridge  = { length: 8 bar, chords: "6 6 4 4" | slow(4), pad: true, opening: ramp(1, 0.2) }
outro   = hook | only(chords, pad, melody) | change(length: 8 bar, lautstärke: ramp(1, 0))

# --- Form -------------------------------------------------------------------
s2 = verse | change(
        bass:    riff | every(4, reverse),
        melody: vocals | replace(from: 12 bar, replacement: "5 6 8 ~ | 9 ~ ~ ~ | 8 ~ 7 ~ | 5 ~ ~ ~"))   # anderer Schluss
r2 = hook | change(drum_parts: stack(root_note, "~ 4 ~ 4"))
r3 = hook | change(key: scale(b3, minor))                                                  # Rückung

flow = [intro, s1: verse, r1: hook, s2, r2, bridge, r3, outro]
       | each(a -> a | at_end(1 bar, drum_parts: roll))      # Wirbel vor jedem Wechsel
       | sequence

# --- Einmaliges -------------------------------------------------------------
interjections = arrangement([
    at(flow.r1.start, "5"),                              # Becken auf den ersten Refrain
    at(flow.r3.start - 1 bar, "~"),                        # ein Takt Luft vor dem letzten Refrain
])
tension = curve(...)                                        # über den ganzen Song gezeichnet, an Abschnittsgrenzen verankert

# --- Stimmen ----------------------------------------------------------------
chords  = flow.chords
opening  = flow.opening | fallback(1)
drum_parts = flow.drum_parts | overlay(interjections) | pick(kit) | play
bass     = flow.bass + (chords - 1) - 14 | pick(key) | play(acid_voice, voices: 1)
         | lowpass(150 Hz + 5 oct * opening * tension)
melody  = flow.melody | pick(key) | glass
pad   = (chords + [0, 2, 4]) | where(flow.pad) | pick(key) | strings

duck   = 1 - 0.7 * (flow.drum_parts | where(value == 1) | trigger(decay(160 ms)))
output  = [drum_parts, bass * duck, melody, pad * duck * 0.6]
         | sum | times(flow.lautstärke | fallback(1)) | limit
```

Das sind rund vierzig Zeilen für einen vollständigen Song mit Form, Abwandlungen, Übergängen, Einmaligem und Verläufen.

Funde, zuerst was trägt:
- **F41** Die Form steht an *einer* Stelle (`flow`) und ist lesbar wie eine Setlist. Länge und Reihenfolge zu ändern ist eine Zeile.
- **F42** Wiederholung ist nie Kopie. Die zweite Strophe ist die erste mit zwei Änderungen; was gleich bleiben soll, bleibt gekoppelt.
- **F43** Übergänge sind eine Funktion über die Liste der Abschnitte (`each(... at_end ...)` auf der Liste, vor `sequence`; `each` behält die Namen der Elemente). Ein neuer Abschnitt bekommt seinen Wirbel von selbst.
- **F44** Einmaliges wird an Abschnitte gehängt (`flow.r1.start`), nicht an Taktnummern. Verschiebt sich die Form, wandert es mit.
- **F45** Verläufe über den ganzen Song (`tension`) und Verläufe je Abschnitt (`opening`) lassen sich mischen.
- **F46** Muster sind jederzeit direkt abfragbar. Springen an Takt 67 kostet nichts; nur Klang mit Gedächtnis braucht einen Takt Vorlauf.

Wo es weh tut, und was daraus folgt:
- **F47** Durchkomponiertes (16 Takte Gesang) ist in der Kurzschreibweise nicht zumutbar. Es braucht eine *lineare* Quelle
  `notes(...)` mit dem Notenblatt (Piano Roll) als Fach-Editor, und Taktstriche `|` in der Kurzschreibweise.
  Ohne das zerfiele der Song tatsächlich in Schleifen.
- **F48** "Was spielt bei 1:47?" beantwortet der Quelltext nicht. Es braucht eine **Gesamtansicht**: alle Felder des
  Ablaufs als Zeilen über der Zeit, wie das Arrangement einer DAW. Sie ist eine Sonde auf `flow`, also ohne
  eigene Daten, und weil Muster rein sind, billig zu zeichnen.
- **F49** Die wichtigste Bedienfrage der langen Form: Wer in der Gesamtansicht in Takt 37 eine Note ändert, meint fast immer
  *nur diese Stelle*. Regel: Direkte Änderungen wirken **nur hier** und legen von selbst eine Ausnahme am
  Abschnitts-Exemplar an (`s2 = verse | change(... replace ...)`). "An der Quelle ändern" ist die bewusste zweite Wahl.
  So entfernt sich ein Song Stück für Stück von der Schleife, ohne dass man dafür Code schreibt.
- **F50** Viele Ausnahmen werden unübersichtlich. Jedes Exemplar zeigt die Zahl seiner Ausnahmen; "auslegen" wandelt es
  auf Wunsch in lineare Noten um (bewusster Bruch der Kopplung).
- **F51** Zufall in einem Abschnitt wiederholt sich bei jeder Verwendung gleich, weil die Zeit im Behälter bei null beginnt.
  Meist erwünscht; für Abwechslung steht in jedem Behälter `instance` (laufende Nummer) als Wert bereit.

Antwort auf die Frage: Ja, es hält, aber nur mit drei Dingen, die über ein Notebook hinausgehen:
lineare Quellen, die Gesamtansicht und die Regel "nur hier". Sie sind jetzt Teil von Sprache und Werkbank.

## 14. Langes Stück ohne Abschnitte (160 Takte, allmähliche Entwicklung)

Gegenprobe zu Stück 13: keine Strophen, keine Refrains. Die Form entsteht aus langsamen Verläufen und
aus Schichten, die kommen und gehen.

```
tempo = 128
marks = { entry: 16 bar, peak: 96 bar, wind_down: 128 bar, end: 160 bar }

density = curve([at(0 bar, 0), at(marks.entry, 0.3), at(marks.peak, 1), at(marks.wind_down, 0.5), at(marks.end, 0)])

kick  = "1*4" | between(marks.entry, marks.wind_down)
hats  = "3*16" | drop_sometimes(1 - density, seed: 4) | with(strength: 0.4 + 0.6 * random(seed: 9))
click = euclid(k: 3 + 8 * density | round, n: 16) | mal_wert(4)
drum_parts = stack(kick, hats, click) | pick(kit) | play

fives  = "1 4 3 6 5" | step(1/16 bar)                 # verschiebt sich gegen den Takt
sevens = "8 6 9 6 11 6 9" | step(1/16 bar)
line   = crossfade(fives, sevens, amount: density, seed: 2)
tone     = line | pick(scale(f3, dorisch)) | pluck
        | lowpass(300 Hz + 5 oct * density) | echo(spacing: 3/16 bar, feedback: 0.3 + 0.4 * density)

output = [drum_parts, tone] | sum | limit
```

Funde:
- **F52** Form ohne Abschnitte funktioniert über **Marken** (benannte Zeitpunkte) und **Kurven**, die an Marken hängen.
  Verschiebt man den Höhepunkt, folgt alles. Das ist dieselbe Parametrik wie bei Abschnitten, nur stufenlos.
- **F53** Auch Eingänge von Musterfunktionen nehmen Verläufe (`euclid(k: ...)`, `drop_sometimes(1 - density)`).
  Das Muster bleibt rein, es hängt nur zusätzlich von der Songzeit ab. Damit entwickelt sich ein Muster,
  statt sich zu wiederholen: das eigentliche Gegenmittel zur Schleife.
- **F54** `crossfade(a, b, amount)` wählt je Ereignis zufällig aus zwei Mustern. Allmählicher Übergang zwischen Mustern.
- **F55** "Nur hier" gilt auch ohne Abschnitte: Die Ausnahme wird als `replace(from, to, ...)` an die Stimme gehängt.

## 15. Ballade: fremde Akkorde, Auftakt, Triolen, freies Tempo

```
tempo  = 72 * (1 - 0.35 * (flow.ending.progress | fallback(0)))      # wird im Schluss langsamer
key = scale(c3, major)

min7 = [0, 3, 7, 10] * 1 ht
dom7  = [0, 4, 7, 10] * 1 ht
maj7  = [0, 4, 7, 11] * 1 ht

a_part = {
    length:   4 bar,
    crush:  "2 5 1 6",
    arten:   "1 2 3 2" | pick([min7, dom7, maj7]),               # A7 statt Am7: Ton außerhalb der Tonart
    melody: "~ ~ ~ [5 6 7] | 8 ~ [7 6 5] 6 | 5 ~ ~ 3# | 5 ~ ~ ~" | schwung(62 %),
    pickup: 1/4 bar,
}
ending = a_part | change(length: 6 bar)
flow  = sequence([a_part, a_part, ending: ending])

root = flow.crush | pick(key)
chord   = root + flow.arten                                  # Liste von vier Frequenzen
piano  = chord | lage_halten | play(weiches_klavier)          # nächstliegende Umkehrung
vocals   = flow.melody | pitch(key)
         | with(strength: 0.5 + 0.4 * flow.progress) | glass
```

Funde:
- **F56** Akkorde außerhalb der Tonart: Grundton aus der Tonart wählen, dann eine Liste von **Intervallen** addieren.
  Die Akkordart ist selbst ein Muster. Hier zahlt sich aus, dass Intervalle ein eigener Typ sind.
- **F57** Vorzeichen: `3#` in der Kurzschreibweise setzt ein Feld `offset`. Die Bibliotheksfunktion
  `pitch(key)` ist `pick(key)` plus Versatz. `pick` selbst bleibt allgemein.
- **F58** Der Auftakt liegt vor dem Beginn seines Abschnitts. Behälter müssen das zulassen: Feld `pickup`
  erlaubt Ereignisse bis zu dieser Dauer vor dem Beginn. Abgeschnitten wird nur am Ende.
- **F59** `lage_halten` braucht den vorigen Akkord. Musterfunktionen mit **Vorgeschichte** (auch Laufsumme,
  Zufallsweg, Markow-Kette) rechnen ab dem Beginn ihres Behälters und werden zwischengespeichert.
  So bleiben sie anspringbar, ohne vom Songanfang rechnen zu müssen.
- **F60** Langsamer werden ist ein Verlauf auf `tempo`. Freies Tempo ist möglich, aber mühsam zu zeichnen.
  Dafür später: Tempo aus einer eingespielten Klopfspur ableiten.
- **F61** Triolen und Schwung sind Unterteilung bzw. eine Musterfunktion. Nichts Neues nötig.

## Was die Stücke über die Sprache sagen

1. Alle fünfzehn Stücke ließen sich mit Zahlen, Listen, Bündeln, Funktionen und zwei Zeitformen schreiben.
2. Mehrere frühere Sonderfunktionen sind verschwunden: Arpeggio, Akkord, Transponieren, Sidechain, LFO,
   FM, Abwürgen, Vorgaben-Kaskade, Kit, Tonart, Automation, Wavetable, Körnersynthese, Sample-Zerschneiden.
3. Neu und tragend sind: Stimme als Bündel von Signalen mit Tor, Verteilen über Listen, Struktur von links,
   Rückkopplung über Gedächtnis, Frequenz als logarithmische Größe.
4. Nirgends kam eine Frage auf, die nur eine bestimmte Oberfläche beantworten könnte. Die Sprache trägt ohne GUI.
