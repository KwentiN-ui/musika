# Musika – Spec Stufe 2: Listen und Schlagzeug

> **Teilweise ausgesetzt (2026-12-21).** Gültig sind die Abschnitte core und eval (Zuschnitt 1 und 2).
> Alles zur App (Zuschnitt 3 und 4) ruht, bis über die Werkbank entschieden ist. Siehe `konzept.md`.

Stand: 2026-12-21. Grundlage: `konzept.md` (Entwurf 5). Baut auf dem Code von Stufe 1 auf.
Die Prototyp-Vorgabe aus `architektur-stufe1.md` gilt weiter (Kern sorgfältig, GUI grob).

## Ziel

Ein Muster ist nur noch eine Zahlenfolge. Dasselbe Muster spielt über `pick` aus der Tonart eine Melodie
und über `pick` aus einem Kit ein Schlagzeug. Der Prototyp soll zeigen, ob diese Allgemeinheit trägt.

## musika-core

```rust
enum Value   { Number(f64), Index(i32), Pitch(f64), Sound(Sound) }      // Degree → Index; neu: Sound
enum Content { Number(Unit), Index, Pitch, Amplitude, Sound, List(Box<Content>) }   // Degree, Key entfallen
enum Source  { Number(f64, Unit), Tiles(Tiles), Arrangement(Arrangement), List(List) }
enum List {
    Scale(Key),              // List<Pitch>, Fortsetzung: versetzt wiederholen (+12 Halbtöne je Umlauf)
    Kit(Kit),                // List<Sound>, Fortsetzung: wiederholen
    Values(Vec<Value>),      // gleichartige Werte, Fortsetzung: wiederholen
}
struct Kit   { sounds: Vec<Sound> }
struct Sound { kind: SoundKind, level_db: f32, tune_semitones: f32, decay: f32 }
enum SoundKind { Kick, Snare, Hat, HatOpen, Clap, Tom, Rim }
enum FuncId  { Pick, Synth, Play, Gain }                                 // InKey → Pick; neu: Play
```

- Nummern zählen ab 1. `List::get(n) -> Value` kapselt die Fortsetzungsregel (auch für n ≤ 0).
- `pick(in: Events<Index>, from: List<T>, shift: Index) → Events<T>`.
  `shift` verschiebt um ganze Umläufe (bei der Tonart: Oktaven). Ersetzt `in_key` samt `octave`.
  `List::Scale`: Nummer 1 ist der Grundton in Oktave 4 (C4 = 60). Die Tonart selbst hat keine Basisoktave.
- `play(in: Events<Sound>, level: dB) → Continuous<Amplitude>`.
- `synth` unverändert (`Events<Pitch>`).
- Globale Bindings: `key` (jetzt `List::Scale`) und neu `kit` (`List::Kit`, mitgeliefertes Standardkit).
  `pick.from` verweist in den Vorlagen per `Ref` darauf.
- Typprüfer: Elementtyp der Liste bestimmt den Ausgang von `pick`. `Values` mit gemischten Arten ist ein Fehler.
  `Events<Sound>` in `synth` und `Events<Pitch>` in `play` sind Fehler in Klartext.
- Befehle: bestehende Kachel-Befehle arbeiten auf `Index`. Neu: `AddTrack { template: Melody | Drums }`,
  `SetListItem`, `SetSoundParam`, `SetPickSource` (Eingang `from` auf ein anderes Binding richten).
- Vorlagen: Melodie `Arrangement → pick(from: key) → synth → gain`,
  Schlagzeug `Arrangement → pick(from: kit) → play → gain`.
- Ein Eintrag einer Anordnung darf per `Ref` auf ein benanntes Muster zeigen (Modell kann das schon).
  Befehl `ShareEntryPattern`: Muster eines Eintrags als Binding herauslösen und in einer anderen Spur verwenden.

## musika-eval

- `query`: `pick` bildet jedes Ereignis über `List::get` ab. Tonhöhen wie bisher als Halbtonzahl.
- `PlayNode: AudioNode`: wie `SynthNode`, aber jede Stimme rechnet den Klang ihres Ereignisses.
  Fester Stimmenvorrat, keine Speicheranforderung in `process`. Dauer wird ignoriert, `strength` skaliert den Pegel.
- Klänge sind berechnet, keine Dateien:
  - Kick: Sinus mit exponentiell fallender Frequenz (etwa 150 → 50 Hz), kurzer Klick.
  - Snare: Rauschen durch Bandpass plus kurzer Sinus um 180 Hz.
  - Hat / HatOpen: hochpassgefiltertes Rauschen, kurzer bzw. langer Ausklang.
  - Clap: drei kurze Rauschstöße. Tom: Kick mit anderen Parametern (höher, ohne Klick), kein eigener Code. Rim: sehr kurzer Klick.
  `tune_semitones` verschiebt die Frequenzen, `decay` streckt den Ausklang.
- Rauschen aus festem Startwert je Stimme (Offline-Render deterministisch).
- Intern so bauen, dass ein Klang später eine Kette aus Grundbausteinen werden kann (Stufe 4).
- **Vorhören** (Befund 5): Befehl über den Ring `Audition { track, index, strength }` spielt ein
  Einzelereignis durch die Kette der Spur.

## musika-app

- Kachel-Editor bekommt zwei Ansichten desselben Musters, umschaltbar, unabhängig vom Typ:
  - **Baum** (wie bisher).
  - **Zeilen**: Wurzel `Stack`, jedes Kind eine `Seq` mit festem Wert. Klick schaltet `Rest` ↔ Wert der Zeile,
    vertikales Ziehen ändert die Stärke, Schrittzahl je Zeile änderbar, "+ Zeile".
- Zeilen und Kacheln werden beschriftet aus der Liste, in die das Muster über `pick` mündet
  (Kit: Name des Klangs; Tonart: Stufe mit Oktavversatz wie `3 +1`). Maßgeblich ist die Kette der
  gerade gewählten Spur, auch wenn dasselbe Muster in mehreren Spuren verwendet wird. Ohne Ziel: die Zahl.
- Karte `pick`: Auswahl der Liste (Binding). Liste bearbeiten je nach Art:
  Tonart (Grundton, Skala), Kit (Tabelle Klang | Pegel | Stimmung | Ausklang), Werte (Zahlenzeile).
- Knöpfe "Melodiespur" und "Schlagzeugspur". Geste, um ein Muster in einer zweiten Spur zu verwenden.

## Abnahme

1. Neue Schlagzeugspur, Groove in der Zeilenansicht klicken, es klingt.
2. Dasselbe benannte Muster läuft gleichzeitig durch Tonart + Synth und durch Kit + Play.
   Eine Änderung am Muster ändert beide.
3. Eine `Values`-Liste `[3 1 2]` zwischen Muster und Kit vertauscht die Klänge.
4. Vertauschte Ketten (Schlagzeug in Synth) zeigen einen Typfehler und schweigen.

## Tests

- core: `List::get` (Fortsetzung, n ≤ 0), Typprüfer-Fälle, Befehle, Undo.
- eval: `pick` mit allen drei Listenarten; je Klang Eigenschaften im Offline-Render
  (Kick: Energie unter 150 Hz überwiegt; Hat: über 5 kHz; Ausklang endet; deterministisch; 44,1 und 96 kHz vergleichbar).
- app: ein Bedienablauf (Zeile klicken, Liste wechseln), ein Bildvergleich der Zeilenansicht.

## Nicht enthalten

Rechnen mit Mustern (`motiv + 2`), Listen von Mustern, Akkorde, Aufnahmen, Klänge öffnen,
Vorgaben lokal überschreiben. Kommt in den Stufen 3 bis 5.

## Befunde

Was am Konzept hakt, in `docs/befunde.md` notieren. Besonders gesucht: Wo stört es, dass Muster
ihre Bedeutung nicht kennen (Beschriftung, Editor, Fehlermeldungen)?

## Zuschnitt (abgestimmt mit dem Umsetzungs-Thread)

1. core: `Degree` → `Index`, Umbau `Content`/`Source`, `List`, `pick`, Typprüfer, Befehle, Startprojekt. GUI nur kompilierfähig.
2. eval: `Sound`, Kit, `play` mit Eigenschaftstests.
3. app: Zeilenansicht, Beschriftung, Listeneditoren, Spur-Knöpfe.
4. Vorhören und `ShareEntryPattern`. Gehört zur Stufe, weil Abnahmepunkt 2 davon abhängt.
