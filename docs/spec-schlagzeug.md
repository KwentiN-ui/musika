# Musika – Spec Schlagzeug

Stand: 2026-12-21. Grundlage: `konzept.md` (Abschnitt Schlagzeug), `oberflaeche.md` (Schlagzeug-Editor).
Baut auf dem Code von Stufe 1 auf. Prototyp-Vorgabe aus `architektur-stufe1.md` gilt weiter (GUI grob).

## Ziel

Eine Schlagzeugspur anlegen, im Zeilen-Editor einen Groove klicken, Kit wechseln, einen Klang verstellen.

## musika-core

```rust
enum Role { Kick, Snare, Hat, HatOpen, Clap, TomHigh, TomLow, Rim }   // fester Satz für den Anfang
enum Value   { Number(f64), Degree(i32), Pitch(f64), Hit(Role) }      // neu: Hit
enum Content { Number(Unit), Degree, Pitch, Key, Amplitude, Hit, Kit } // neu: Hit, Kit
enum Source  { ..., Kit(Kit) }
struct Kit { base: KitId, overrides: Vec<(Role, SoundParams)> }        // KitId: mitgelieferte Kits
struct SoundParams { level_db: f32, tune_semitones: f32, decay: f32 /* Faktor, 1.0 = Vorgabe */ }
enum FuncId { ..., Drums }
```

- `drums(in: Events<Hit>, kit: Kit, level: dB) → Continuous<Amplitude>`.
- Globales Binding `kit` in jedem Projekt, analog zu `key`. `drums.kit` verweist als Vorgabe darauf.
- `Tiles` bekommt keinen eigenen Typ: Der Inhaltstyp eines Musters ergibt sich aus seinen Werten.
  Gemischte Muster (Stufen und Schläge) sind ein Typfehler mit Diagnose an der Kachel.
- Neue Befehle: `SetTileHit { tile, role, strength }`, `SetKit`, `SetSoundParam { role, .. }`,
  `AddDrumTrack` (Vorlage `Arrangement → drums → gain`, Muster mit Zeilen Kick/Snare/Hat, 8 Schritte, leer).
- Typprüfer: `Events<Hit>` in `in_key` oder `synth` und `Events<Pitch>` in `drums` sind Fehler in Klartext.

## musika-eval

- `query` reicht `Value::Hit` unverändert durch.
- `DrumsNode: AudioNode`: fragt je Block Ereignisse ab wie `SynthNode`, startet je Ereignis eine Stimme
  des Klangs der Rolle. Fester Stimmenvorrat, keine Speicheranforderung in `process`.
  Die Dauer des Ereignisses wird ignoriert. `strength` skaliert den Pegel.
- Klänge werden berechnet, keine Samples. Mindestens:
  - Kick: Sinus, Tonhöhe fällt exponentiell (etwa 150 → 50 Hz), kurzer Klick am Anfang.
  - Snare: Rauschen durch Bandpass plus kurzer Sinus um 180 Hz.
  - Hat / HatOpen: hochpassgefiltertes Rauschen, kurzer bzw. langer Ausklang.
  - Clap: drei kurze Rauschstöße plus Ausklang. Tom: wie Kick, höher und ohne Klick. Rim: sehr kurzer Sinus-Klick.
- Rauschen aus einem festen Startwert je Stimme (reproduzierbar, Offline-Render deterministisch).
- Zwei mitgelieferte Kits, die sich nur in Parametern unterscheiden (z. B. "weich", "hart").
- Alles in physikalischen Einheiten, Abtastrate nur aus `prepare`.
- **Vorhören** (Befund 5): `Plan` bekommt einen Weg, ein Einzelereignis sofort zu spielen
  (Befehl über den Ring: `Audition { track, value, strength }`), für Schläge und Stufen.

## musika-app

- Kachel-Editor erhält die Ansicht "Zeilen", wenn das Muster Schläge enthält:
  Wurzel ist `Stack`, jedes Kind eine `Seq` mit fester Rolle. Klick schaltet `Rest` ↔ `Value(Hit)`.
  Vertikales Ziehen ändert die Stärke. Unterteilen wie gehabt. Schrittzahl je Zeile änderbar. "+ Zeile".
- Karte `drums`: Auswahl des Kits; aufklappbar zu Tabelle Rolle | Pegel | Stimmung | Ausklang.
- Knopf "Schlagzeugspur" neben dem vorhandenen Weg, Spuren anzulegen (falls es noch keinen gibt: beide Knöpfe).

## Tests

- core: Typprüfer-Fälle (richtig, vertauscht, gemischt), Befehle, Undo.
- eval: Offline-Render je Klang auf Eigenschaften (Kick: Energie unter 150 Hz überwiegt; Hat: über 5 kHz;
  Stille vor dem Schlag; Ausklang endet; gleiches Ergebnis bei gleichem Startwert; 44,1 und 96 kHz vergleichbar).
- app: ein Bedienablauf (Zeile klicken, Kit wechseln) und ein Bildvergleich des Zeilen-Editors.

## Nicht enthalten

Samples, gestimmte Schläge, Abwürgen, Einzelausgänge je Rolle, lokales Überschreiben von `kit`
je Eintrag (kommt mit der allgemeinen Regel für Vorgaben, siehe `konzept.md`).

## Befunde

Was beim Bauen am Konzept hakt, wieder in `docs/befunde.md` notieren.
