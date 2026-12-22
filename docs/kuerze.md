# Musika – Kürze: einfache Stücke so knapp wie in Strudel

Stand: 2026-12-22. Anlass: Quentin findet die Schreibweise von Strudel "um einiges eleganter". Messlatte ist
seine Melodie. Maßgeblich für die Umsetzung; Schritte in Abschnitt 4.

## 1. Messlatte

Strudel:
```
setcpm(50)
$: n("<-2 - 1 - 2 - <7 6> - 5> * 6").scale("C4:pentatonic").room(0.5).sound('piano').room(1.3)
$: n("<0 - 8 ->* 6".add("<-1 0 3 0 3>/2")).scale("C2:pentatonic").room(0.5).sound('piano').room(2)
```
Musika heute: 9 Zeilen (eigene Klangdefinition, `pick(scale(...))`, `play(...)`, Namen, `output`, `+ 1`).

Musika nach dieser Spec:
```
tempo = 200
"<-1 - 2 - 3 - <8 7> - 6>*6" | scale(c4, major_pentatonic) | piano | reverb(0.6)
"<1 - 9 ->*6" + "<-1 0 3 0 3>/2" | scale(c2, major_pentatonic) | piano | reverb(0.8)
```
Gleich lang wie Strudel, und jede Abkürzung ist gewöhnliche Sprache: Man kann `piano` öffnen und umbauen,
die Zeile benennen und anderswo verwenden, und die lange Schreibweise bleibt gültig.

## 2. Woher die Länge kam, und was wir ändern

| Länge heute | Änderung | Art |
|---|---|---|
| `output = [melody, bass] \| sum \| limit` und ein Name je Zeile | **K1 Zellen ohne Namen klingen.** Eine Zelle, die nur aus einem Ausdruck besteht, hat keinen Namen. Ist ihr Wert ein Signal, geht sie in den Ausgang. | Sprache |
| eigene Klangdefinition `piano(e) = ...` und `play(piano)` | **K2 Instrumente sind fertig da** und stehen direkt in der Kette. | nur Bibliothek |
| `pick(scale(c4, minor))` | **K3 `scale` in der Kette** wählt selbst. | Sprache, klein |
| `~` statt `-` | **K4 `-` ist auch eine Pause.** | Muster |

### K1 Ausgang von selbst

- Gibt es keine Definition `output`, ist der Ausgang die Summe aller namenlosen Signal-Zellen, begrenzt mit `limit`.
- Gibt es `output`, gilt nur sie. Namenlose Zellen sind dann stumm und tragen im Kopf den Hinweis "not in output".
- Benannte Zellen sind Material und klingen nie von selbst. Wer eine Zeile stumm schalten will, gibt ihr einen
  Namen oder nutzt den Schalter im Zellenkopf (schreibt `#` vor die Zeile).
- Namenlose Zellen mit anderem Wert (Muster, Zahl) sind erlaubt und zeigen nur ihre Sonde: Skizzen.
- In der Datei ist eine namenlose Zelle eine Zeile ohne `name =` auf oberster Ebene.

### K2 Instrumente

Ein Instrument ist eine gewöhnliche Funktion von Ereignissen nach Signal, kein neuer Begriff:
```
piano(in, bright: 0.5) = in | play(e -> ...)
```
Damit gilt `muster | piano` und `muster | piano(bright: 0.8)`. `play(stimme)` bleibt für eigene Stimmen.
Die Bibliothek bekommt einen Grundstock mit einheitlichen Eingängen (`in`, höchstens zwei Klangregler,
alle mit Vorgabe), jeweils als lesbarer Musika-Text:
`piano`, `epiano`, `organ`, `pluck`, `bell`, `pad`, `strings`, `lead`, `bass`, `acid`, `glass`, `drums` (spielt `kit`).
Die bisherigen Stimmen `saw_bass(e)`, `pluck(e)`, ... werden auf diese Form umgestellt (die Stimme selbst
bleibt als `pluck_voice` erreichbar, wo Stücke sie mit `voices: 1` brauchen).
Ehrlich: Das `piano` ist ein Synthesizer-Klang (gedämpfte Saite, zwei verstimmte Teiltöne, Anschlaggeräusch),
kein Flügel. Ein gesampeltes Klavier kommt erst mit den Aufnahmen (Stufe 7), als ersetzbares Bibliotheksstück.

Zahlen ohne Tonleiter in ein Instrument: Fehler mit Reparatur "`scale(c4, minor)` davor einfügen".

### K3 Tonleiter in der Kette

`scale(root, kind)` bleibt eine Liste von Frequenzen. Steht links in der Kette etwas Zählbares, wählt `scale`
daraus: `m | scale(c4, minor)` ist `m | pick(scale(c4, minor))`. Unterschieden wird am Typ des ersten
Arguments (Frequenz oder Nummern). Eine Tonart einmal benennen und mehrfach nutzen geht wie bisher:
`key = scale(c4, minor)` und `m | pick(key)`.
Die acht vorhandenen Tonleitern reichen (Quentin, 2026-12-22). Keine neuen.

### K4 Muster

- Ein allein stehendes `-` ist eine Pause wie `~`. `-2` ohne Leerzeichen bleibt eine negative Zahl.
  Der Formatierer lässt stehen, was geschrieben wurde.
- **`step` wird berichtigt.** Heute friert es den ersten Durchlauf ein und lässt Pausen weg. Neu: `step(d)`
  dehnt das Muster so, dass jeder Schritt der obersten Ebene `d` dauert; Pausen zählen als Schritte, `<a b>`
  wechselt je Durchlauf. `"1 - 2 <7 6>" | step(1/6 bar)` ist dasselbe wie `"<1 - 2 <7 6>>*6"`, nur lesbarer.
  Die Schrittzahl kommt vom Musterliteral bzw. nach Regel 3 von links; ist sie unbekannt, Fehler.

## 3. Was bleibt, und warum

- **Zählung ab 1.** Stufe 1 ist der Grundton, wie Musiker zählen und wie Listen zählen. Strudel zählt ab 0;
  beim Übertragen addiert man 1 auf die Stufen, Versätze (`+ "<-1 0 3>"`) bleiben gleich. Das ist dieselbe
  Trennung wie Frequenz und Intervall: Stufe plus Versatz gibt Stufe. Kippbar, kostet aber alle 15 Stücke.
- **Namen statt Text** für Instrument und Tonleiter (`piano`, nicht `'piano'`): prüfbar, umbenennbar, mit Vorschlägen.
- **`|` statt Punkt-Ketten**: gleich lang, und links darf jeder Ausdruck stehen.
- **Tempo in Schlägen pro Minute.** `setcpm(50)` entspricht `tempo = 200` im Vierertakt.

## 4. Schritte

| Schritt | Inhalt | Abnahme |
|---|---|---|
| **K-a** | K1: namenlose Zellen in Leser, Drucker, Prüfer; Ausgang von selbst; Kopfhinweis und Stummschalter in der Werkbank | Die drei Zeilen aus Abschnitt 1 klingen ohne `output`; mit `output` sind sie stumm und so markiert |
| **K-b** | K3 und K4: `scale` in der Kette, `-` als Pause, `step` berichtigt (Stück 14 anpassen, falls es sich auf das alte Verhalten stützt) | Musterprüfungen; `step` mit Pause und `<>` gegen die `<...>*n`-Form |
| **K-c** | K2: Instrumente in `standard.mus`, bisherige Stimmen umgestellt, Stücke 1 bis 15 nachgezogen (kürzer, gleicher Klang); Reparatur für fehlende Tonleiter | Klangtests unverändert; jedes Instrument klingt in einem Test |
| **K-d** | Messlatte als `stuecke/16-strudel-melodie.mus` in der Form aus Abschnitt 1, scharf geprüft; Stück 1 und 2 in Kurzform als zweites Beispiel in `stuecke.md` | 3 Zeilen, klingt |
