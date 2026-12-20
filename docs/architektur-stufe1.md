# Musika – Architektur Stufe 1 ("Erster Ton")

Stand: 2026-12-20. Grundlage: `konzept.md` (Entwurf 3), `oberflaeche.md`.
Diese Datei ist die Spezifikation für die Umsetzung. Bei Widerspruch gilt `konzept.md`.

## Ziel der Stufe

Programm starten, Leertaste drücken, eine Melodie aus Kacheln klingt. Kacheln und
Synth-Werte lassen sich bei laufender Wiedergabe ändern, jede Änderung ist rückgängig machbar.

**Enthalten:** Kern mit Typprüfer, eine Spur, Quellen Zahl/Kacheln/Anordnung, Funktionen
`in_key`, `synth`, `gain`, Wiedergabe, Rückgängig, CI mit MSI und AppImage.

**Nicht enthalten:** Namen/Verweise in der GUI, Kurven, Ausdrücke, Bündel und Funktionstypen
für Nutzer, Effekte, Schlagzeug, Speichern, Export. Das Datenmodell darf diese aber nicht verbauen.

## Vorgabe: Prototyp zum Ausprobieren

Stufe 1 ist ein MVP, der zeigen soll, ob das Konzept trägt. Daraus folgt:

- **Kern, Auswertung und Klang sorgfältig**, denn daran wird das Konzept geprüft.
- **GUI grob und schnell.** Standard-Widgets von egui, wo immer es geht. Kein Feinschliff,
  kein eigenes Aussehen, keine Animationen. Eigene Widgets nur Timeline-Zeile und Kachel-Editor,
  funktional statt hübsch. Das Muster `layout / paint / interact` gilt trotzdem.
- **GUI-Tests schlank:** je Widget ein Bedienablauf und ein Bildvergleich, mehr nicht.
- Bleibt das Paketieren (MSI, AppImage) hängen, wird es ans Ende der Stufe geschoben.
  Die Prüf-CI (fmt, clippy, test) steht von Anfang an.
- Fällt beim Bauen auf, dass das Konzept an einer Stelle nicht trägt: nicht still umbauen,
  sondern in `docs/befunde.md` notieren und melden.

## Sprache im Code

Bezeichner englisch, Oberfläche deutsch. Glossar (verbindlich):

| Konzept | Code | | Konzept | Code |
|---|---|---|---|---|
| Verlauf | `Flow` | | Stufe | `Degree` |
| Quelle | `Source` | | Tonhöhe | `Pitch` |
| Funktion | `Func` | | Tonart | `Key` |
| Name | `Binding` | | Akkord | `Chord` |
| Kette | Folge von `Call` | | Ereignis | `Event` |
| Eingang/Feld | `Input` | | fest/stetig/Ereignisse | `Const`/`Continuous`/`Events` |
| Behälter | `Container` | | Bündel | `Bundle` |
| Anordnung | `Arrangement` | | Spur | `Track` |
| Kacheln | `Tiles` | | Takt | `Bar` |

## Workspace

```
crates/
  musika-core/     Datenmodell, Zeit, Typen, Typprüfer, Befehle. Keine I/O, kein Audio, keine GUI.
  musika-eval/     Auswertung: Ereignisabfrage und Klangberechnung. Rein, ohne Gerät. Offline-Render.
  musika-audio/    Tonausgabe (cpal), Echtzeit-Thread, Plan-Tausch, Transport.
  musika-app/      eframe-Anwendung (Binary `musika`), Widgets.
```

Abhängigkeiten nur in dieser Richtung: `app → audio → eval → core`.

Bibliotheken (Stand crates.io 2026-12-20): `eframe`/`egui` 0.38, `egui_kittest` 0.38,
`cpal` 0.18, `rtrb` 0.4, `num-rational` 0.4, `serde` (Ableitungen von Anfang an).
Später `postcard` 1.x für die Projektdatei (nicht `bincode`). Keine DSP-Bibliothek, der Klang wird selbst gerechnet.

## musika-core

### Zeit
- `Time = Ratio<i64>` in Takten. Stufe 1 nimmt 4/4 an. Nie Gleitkomma für Musikzeit.
- `Span { start: Time, end: Time }`, halboffen.

### Datenmodell (unveränderlich)
```rust
struct Project { bindings: Vec<Arc<Binding>>, tracks: Vec<Id<Binding>>, next_id: u64 }
struct Binding { id: Id<Binding>, name: String, expr: Arc<Expr> }
enum Expr {
    Source { id: Id<SourceNode>, source: Source },
    Call   { id: Id<CallNode>, func: FuncId, inputs: Vec<(InputName, Arc<Expr>)> },
    Ref    { id: Id<RefNode>, target: Id<Binding> },
}
enum Source { Number(f64, Unit), Tiles(Tiles), Arrangement(Arrangement) }
```
- Eine Kette `a | f(x: 1)` ist `Call { f, inputs: [("in", a), ("x", 1)] }`. Der Haupteingang heißt `in`.
- Jeder Knoten, jede Kachel, jeder Eintrag hat eine stabile ID, vergeben aus `next_id`.
  IDs überleben Bearbeitung und sind Grundlage für Auswahl, Fehleranzeige, Zustandsübernahme im Klang.

### IDs und Typzustände
```rust
struct Id<T>(u64, PhantomData<fn() -> T>);      // Id<Tile>, Id<Entry>, Id<Binding>, Id<CallNode> ...
enum AnyId { Binding(Id<Binding>), Source(Id<SourceNode>), Call(Id<CallNode>),
             Ref(Id<RefNode>), Tile(Id<Tile>), Entry(Id<Entry>) }
```
- Eine ID trägt die *Art* ihres Ziels im Typ. Befehle verlangen die genaue Art
  (`SetTileValue { tile: Id<Tile> }`, `SetInput { call: Id<CallNode> }`).
- `AnyId` nur dort, wo Verschiedenartiges gemeint ist: Auswahl, Diagnosen.
- Der *Verlaufstyp* eines Knotens steht bewusst nicht in der ID: Er entsteht zur Laufzeit
  und ändert sich beim Bearbeiten, während die ID bleibt. Dafür ist der Typprüfer da.
- Ob eine ID noch existiert, bleibt eine Laufzeitfrage (`Option` beim Nachschlagen).
- Typzustand Projekt: `check(&Project) -> Checked` liefert `CheckedProject` (Projekt plus
  vollständige Typtabelle und Diagnosen). Nur `CheckedProject` lässt sich kompilieren.
- Typzustand Plan: `compile` liefert `Plan<Unprepared>`, `prepare(sample_rate)` macht daraus
  `Plan<Prepared>`, nur dieser hat `process`.
- Globale Bindings `tempo` (Zahl, BPM) und `key` (Tonart) existieren in jedem Projekt.
- Änderungen erzeugen ein neues `Project` mit geteilter Struktur (`Arc`, `Arc::make_mut`).

### Kacheln
```rust
struct Tiles { root: Tile, length: Time }            // natürliche Länge, Vorgabe 1 Takt
struct Tile  { id: Id<Tile>, weight: u32, kind: TileKind }
enum TileKind { Rest, Value { value: Value, strength: f32 },
                Seq(Vec<Tile>), Alt(Vec<Tile>), Stack(Vec<Tile>) }
```
- `Seq` teilt seine Zeit im Verhältnis der Gewichte. `Stack` spielt gleichzeitig.
- `Alt` wählt Kind `n mod Anzahl`, wobei `n` der Durchlauf der Wurzel ist.
- Nach `length` wiederholt sich das Muster.

### Anordnung
```rust
struct Arrangement { entries: Vec<Entry> }
struct Entry { id: Id<Entry>, start: Time, length: Time, content: Arc<Expr> }
```
Inhalt läuft in lokaler Zeit ab `start`. Außerhalb der Einträge: keine Ereignisse.

### Typen
```rust
enum Content  { Number(Unit), Degree, Pitch, Key, Amplitude /* später: Sound, Chord, Bundle, Func */ }
enum TimeForm { Const, Continuous, Events }
struct Type   { content: Content, form: TimeForm }
struct FuncSig { inputs: Vec<InputSpec>, output: Type }
struct InputSpec { name, content: Content, accepts: &[TimeForm], default: Option<Value> }
```
- Funktionsregister mit Signaturen. Stufe 1:
  `in_key(in: Events<Degree>, key: Key, octave: Number) → Events<Pitch>`,
  `synth(in: Events<Pitch>, wave, cutoff: Hz, attack/decay/release: s, sustain: Anteil) → Continuous<Amplitude>`,
  `gain(in: Continuous<Amplitude>, level: dB) → Continuous<Amplitude>`.
- `check(&Project) -> CheckedProject` mit `Vec<Diagnostic { target: AnyId, message }>`. Prüft Typen, fehlende Ziele, Zyklen.
  Regeln: `Const` passt überall; `Events → Continuous` durch Halten; sonst Fehler.
- Ein Projekt mit Diagnosen bleibt gültig und bearbeitbar. Fehlerhafte Spuren schweigen.

### Befehle und Rückgängig
- Jede Änderung ist ein `Command` (z. B. `SetTileValue`, `SplitTile`, `SetInput`, `MoveEntry`).
- `apply(&Project, &Command) -> Result<Project, CommandError>` ist eine reine Funktion.
- `History { states: Vec<Arc<Project>>, cursor }` liefert Undo/Redo. Die GUI ändert nie direkt.

## musika-eval

### Ereignisse (träge Abfrage)
`query(project, expr, span) -> Vec<Event { span: Span, value: Value, strength: f32, source: Id<Tile> }>`
- Reine Funktion mit exakter Zeit. Implementiert für `Tiles`, `Arrangement`, `Ref`, `in_key`.
- `in_key`: Stufe + Tonart + Oktave → Tonhöhe als Halbtonzahl (`f64`, MIDI-Zählung).

### Klang (blockweise)
```rust
trait AudioNode: Send {
    fn node_id(&self) -> Id<CallNode>;
    fn process(&mut self, ctx: &BlockCtx, out: &mut [[f32; 2]]);
    fn adopt(&mut self, old: &mut dyn AudioNode);   // Zustand vom Vorgänger gleicher ID übernehmen
}
struct BlockCtx { sample_pos: u64, sample_rate: f64, tempo_bpm: f64 }
```
- `compile(&CheckedProject) -> Plan<Unprepared>`: baut je fehlerfreier Spur einen Baum aus `AudioNode`, summiert die Spuren.
- Stereo von Anfang an. Alle Werte in physikalischen Einheiten; die Abtastrate kommt nur über `Plan::prepare`.
- Stetige Eingänge kommen als `Param::Const(f32)` oder als Puffer mit einem Wert je Abtastwert.
- `synth`: fragt je Block die Ereignisse seiner Spanne ab und startet Stimmen abtastgenau.
  Fester Stimmenvorrat (32), keine Speicheranforderung im `process`.
  Stimme: bandbegrenzter Oszillator (PolyBLEP), ADSR, Tiefpass (zustandsvariabel, modulationsfest).
  Intern bereits "eine Auswertung je Ereignis", damit `spielen` in Stufe 3 daraus hervorgehen kann.
- `render_offline(&Project, span, sample_rate) -> Vec<[f32; 2]>` nutzt denselben Plan. Basis für Tests und späteren Export.

## musika-audio

- Ein Ausgabestrom über `cpal`. Der Callback ruft nur `plan.process`.
- Im Echtzeit-Thread: keine Speicheranforderung, keine Sperren, keine Systemaufrufe.
- **Plan-Tausch:** GUI-Thread baut den neuen `Plan` und schickt ihn über einen `rtrb`-Ring.
  Der Audio-Thread tauscht an der Blockgrenze, ruft `adopt` je Knoten gleicher ID
  und schickt den alten Plan über einen zweiten Ring zum Freigeben zurück.
- **Transport:** Befehle (Start, Stopp, Sprung, Schleife) über denselben Ring; Abspielposition als Atomic zur GUI.
- Tempo ist in Stufe 1 fest, steckt aber hinter einer Schnittstelle Takte ↔ Sekunden.

## musika-app

- `AppState { history, selection, playhead, engine }`. Pro Bild: Zustand lesen, Widgets liefern `Vec<Command>`,
  Befehle anwenden, bei Änderung prüfen, kompilieren, Plan schicken.
- Rahmen mit festen egui-Bereichen (oben Transport, Mitte Timeline, unten Kette und Editor). Kein Docking in Stufe 1.
- **Eigene Widgets** (Timeline, Kachel-Editor, Vorschau) nach festem Muster:
  1. `layout(model, rect) -> Geometry` als reine Funktion (Rechtecke und Trefferflächen),
  2. `paint(painter, &Geometry)`,
  3. `interact(response, &Geometry) -> Vec<Command>`.
  Kein egui-Layout innerhalb dieser Widgets. `layout` ist ohne Fenster testbar.
- Stufe 1 zeigt: Transport (Start/Stopp, Tempo, Tonart), eine Spurzeile mit Einträgen, Kartenkette
  `[Anordnung] → [Tonart] → [Synth] → [Lautstärke]` mit Zahlenfeldern, Kachel-Editor mit abgerollter Vorschau.
- Kachel-Editor: Ziffern setzen die Stufe, Taste unterteilt, Taste fügt an, Entf löscht, Pfeile wandern,
  Klick spielt an. Strg+Z / Strg+Y.
- Startprojekt: eine Spur, ein Eintrag über 4 Takte mit Kacheln `1 3 5 3`.

## Tests

| Ebene | Art |
|---|---|
| core | Unit-Tests für `apply`, Typprüfer, Undo. Exakte Vergleiche. |
| eval/Ereignisse | Tabellen-Tests mit Bruchzeiten (Unterteilung, Gewichte, Wechsel, Wiederholung, lokale Zeit). |
| eval/Klang | Offline-Render, geprüft auf Eigenschaften: Grundfrequenz, Stille außerhalb von Noten, Länge, kein Übersteuern, gleiche Tonhöhe bei 44,1 und 96 kHz. Keine bitgenauen Vergleiche. |
| app | `layout`-Funktionen als Unit-Tests. `egui_kittest`: Bedienabläufe und Bildvergleich (Start, Kachel ändern, Undo). |
| audio | Plan-Tausch ohne Gerät gegen einen Attrappen-Callback. |

Jeder GUI-PR enthält Screenshots aus den Bildvergleichs-Tests.

## CI (GitHub Actions)

- **Prüfen** bei jedem Push: `fmt --check`, `clippy -D warnings`, `test` auf Ubuntu und Windows.
  Ubuntu braucht `libasound2-dev`. Bildvergleiche nur auf Ubuntu mit Software-Renderer.
- **Paket** bei Tag: MSI (Windows) und AppImage (Linux) als Artefakte.
  Kandidat `cargo-packager` (ein Werkzeug für beide), Ausweichlösung `cargo-wix` plus `linuxdeploy`.
  Beim Aufsetzen verifizieren.

## Arbeitspakete

| # | Paket | Fertig, wenn |
|---|---|---|
| 1 | Workspace, leeres Fenster, CI Prüfen + Paket | MSI und AppImage entstehen und starten |
| 2 | core: Zeit, Modell, Befehle, Undo, Typen, Typprüfer | Unit-Tests grün, Startprojekt ohne Diagnosen |
| 3 | eval: Ereignisabfrage | Tabellen-Tests grün |
| 4 | eval: Klangknoten, Synth, Offline-Render | Eigenschaftstests grün |
| 5 | audio: Ausgabe, Plan-Tausch, Transport | Startprojekt klingt, Tausch ohne Knacken bei gehaltener Note |
| 6 | app: Rahmen, Transport, Spurzeile, Kartenkette, Zahlenfelder, Undo | kittest-Abläufe grün |
| 7 | app: Kachel-Editor mit Vorschau | Bearbeiten bei laufender Wiedergabe hörbar, Bildvergleiche grün |

Reihenfolge 1 → 2 → 3 → 4 → 5; Paket 6 kann nach 2 parallel beginnen, 7 nach 6.
Pakete 2, 4, 5 und 7 bekommen einen Review-Durchlauf, 1, 3 und 6 nur bei Auffälligkeiten.

## Bewusst offen gelassen

- Genaue Tastenbelegung im Kachel-Editor (beim Bauen ausprobieren).
- Software-Renderer für Bildvergleiche in CI (beim Aufsetzen klären).
- Tempo als Verlauf, Taktarten außer 4/4.
