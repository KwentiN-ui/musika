# Musika – Bauplan für den Umbau

Stand: 2026-12-21. Grundlage: `konzept.md` (Entwurf 6), `sprache.md`, `stuecke.md`, `werkbank.md`, `fehler.md`.
Diese Datei ist die Spezifikation für die Umsetzung und ersetzt `architektur-stufe1.md` und `spec-listen.md`
als Arbeitsgrundlage. Bei Widerspruch gilt `sprache.md`.

## Ziel

Der Prototyp wird vom festen Funktionssatz mit Kartenoberfläche zu einer **Sprache mit Werkbank** umgebaut.
Maßstab sind die Stücke in `stuecke.md`: Jede Stufe endet damit, dass bestimmte Stücke laufen.
Weiterhin Prototyp: Sprachkern und Klang sorgfältig, Oberfläche grob.

## Leitlinien

1. **Stücke sind die Abnahme.** Jedes Stück liegt als Textdatei unter `stuecke/` und wird in CI geprüft
   (Typen, Ereignisse, später Klangeigenschaften im Offline-Render).
2. **Erst ohne Oberfläche.** Stufen 1 und 2 liefern ein Kommandozeilenwerkzeug. Die App folgt in Stufe 3.
3. **Bibliothek in der Sprache.** Was sich in der Sprache schreiben lässt, steht in `bibliothek/standard.mus`
   und wird beim Start geladen. Fest eingebaut ist nur, was in `sprache.md` mit ° markiert ist, plus Filter
   und Hall, solange `integral`/`verzögerung` fehlen.
4. **IDs, nie Namen** (Regel 8). Der Parser löst Namen beim Einlesen auf; danach gibt es nur IDs.
   Das gilt für Definitionen, lokale Namen, Parameter, Felder und eingebaute Funktionen.
5. **Befunde** weiter in `docs/befunde.md`: alles, was an der Sprache hakt, nicht still umbauen.

## Was bleibt, was geht

| Bleibt | Wird ersetzt |
|---|---|
| `id.rs`, `time.rs`, Muster aus `history.rs` (unveränderliche Stände) | `FuncId`, `Content`, `Source`, `List`, `Kit`, `Sound` als geschlossene Enums |
| `Tiles` und der Abfrage-Algorithmus (Werte verallgemeinern) | Typprüfer in heutiger Form |
| `Plan`, Tausch mit `adopt`, `musika-audio` vollständig | `SynthNode`/`PlayNode` als feste Knoten (ihr DSP wird zu Grundbausteinen) |
| DSP aus `synth.rs` (Oszillator, Filter, Hüllkurve) und die Trommelrezepte aus PR 5 | Kartenkette, Zeilenansicht, Spur-Knöpfe in der App |
| eframe-Rahmen, `egui_kittest`-Aufbau, Kachel-Editor (ruht bis Stufe 5) | |

## Workspace

```
crates/
  musika-core/    IDs, Zeit, Ausdrucksbaum, Typen, Prüfer, Projekt (Definitionen), Befehle, Verlauf
  musika-text/    Lexer, Parser, Namensauflösung, Drucker; Kurzschreibweise für Muster      (neu)
  musika-eval/    reine Auswertung (Muster, reine Signale), Klangübersetzer, Grundbausteine, Stimmen
  musika-audio/   unverändert
  musika-cli/     `musika pruefe`, `musika ereignisse`, `musika render`, `musika spiele`    (neu)
  musika-app/     Werkbank
bibliothek/standard.mus
stuecke/*.mus
```

## Sprachkern (musika-core)

### Ausdrucksbaum
```rust
enum Expr {
    Lit(Lit),                                   // Zahl mit Einheit, Ganzzahl, Wahrheitswert, Text
    Pattern(Tiles),                             // Blätter sind Ausdrücke (meist Zahlen)
    List(Vec<Arc<Node>>),
    Bundle(Vec<(FieldKey, Arc<Node>)>),
    Def(Id<Def>),                               // Verweis auf Definition
    Builtin(BuiltinId),                         // eingebaute Funktion als Wert
    Local(Id<Local>),                           // Parameter oder lokale Definition
    Call { func: Arc<Node>, args: Vec<Arg> },   // Arg { key: Main | Second | Named(ParamKey), value }
    Lambda { params: Vec<Param>, body: Arc<Node> },
    Block { lets: Vec<Let>, result: Arc<Node> },
    Field { of: Arc<Node>, field: FieldKey },
}
struct Node { id: Id<Node>, expr: Expr }
enum FieldKey { Builtin(BuiltinField), User(Id<Field>) }   // Feldnamen stehen in einer Tabelle des Projekts
struct Def  { id: Id<Def>, name: String, body: Arc<Node>, to_output: bool }
struct Project { defs, fields, next_id, tempo: Id<Def>, output: Option<Id<Def>> }
```
Operatoren und die Kette `|` sind `Call`. Namen (`Def.name`, Feld- und Parameternamen) sind Beschriftung.

### Typen
```rust
enum Ty { Num(Dim), Int, Bool, Text, List(Box<Ty>), Bundle(Row), Func(..), Sig(Box<Ty>), Events(Row) }
enum Dim { None, Time, MusicTime, Freq, Interval, Level }
```
- Stufe 1 rechnet Dimensionen über eine feste Tabelle (z. B. `Freq + Interval → Freq`, `Freq + Freq → Freq`,
  `Freq * None → Freq`, `1 / Freq → Time`, `Sig * Level`, `Level + Level → Level`). Die allgemeine
  Einheitenrechnung mit Exponenten kommt mit `integral`.
- Der Prüfer setzt die Regeln 1 bis 4 um und macht sie im Ergebnis **ausdrücklich**: Anheben, Halten,
  Ablesen am Ereignisbeginn, Verteilen und Musikzeit → Zeit werden als eigene Knoten eingefügt (geprüfte Zwischenform).
- **Funktionen werden an der Aufrufstelle geprüft.** Eine Lambda oder eigene Funktion wird mit den Typen geprüft,
  die der Aufruf liefert (`spielen` gibt der Stimme die Felder des Musters plus `tor`, `dauer`, `verlauf`).
  Keine allgemeine Typableitung nötig. Die Meldung nennt die innere Stelle *und* den Aufruf (`fehler.md`, Fälle 2 und 3).
- Typzustände bleiben: nur ein geprüftes Projekt lässt sich übersetzen.

### Befehle
`SetDefText { def, text }` (einlesen, auflösen, ersetzen), `AddDef`, `RemoveDef`, `RenameDef`, `RenameField`,
`SetToOutput`, `SetLiteral { node, value }` (für Zahlen drehen und Fach-Editoren). Alles über `apply`, Verlauf wie bisher.

## Text (musika-text)

- Grammatik nach `sprache.md`, Abschnitt 7. Blöcke durch Einrückung. `->` für Funktionswerte.
  Einheiten als Nachsatz (`ms s T Hz kHz ht okt cent dB %`), Notennamen (`a4`, `fis3`).
- Kurzschreibweise für Muster nach Abschnitt 5 in Anführungszeichen. Stufe 1: Folge, `[ ]`, `< >`, `~`, `@`, `*`, `/`, `,`, `|`.
- Eingebaute Funktionen haben eine Beschriftungstabelle (deutsch); der Parser löst darüber auf.
- Der Drucker gibt jede Definition kanonisch aus. Prüfstein: einlesen → drucken → einlesen ergibt denselben Baum.
- Fehler mit Zeile, Spalte, Vorschlag bei unbekannten Namen.

## Auswertung (musika-eval)

- **Rein**: `query(expr, span) -> Vec<Event>` und `sample(expr, zeit) -> Value` für alles ohne Gedächtnis.
  `Value` ist ein Laufzeitwert (Zahl, Ganzzahl, Wahr, Liste, Bündel, Funktion).
- **Klang**: Übersetzung der geprüften Zwischenform in einen Baum aus Blockknoten (wie heute `Plan`).
  Reine Signale an Eingängen werden je Block ausgewertet und über den Block interpoliert; Tonsignale laufen je Abtastwert.
  Listenlängen stehen zur Übersetzungszeit fest; Verteilen erzeugt entsprechend viele Knoten.
- **Stimmen**: `spielen` übersetzt die Stimme einmal zu einem Programm und hält einen Vorrat von Instanzen.
  Jede Instanz bekommt die Felder ihres Ereignisses und ein Tor. `stimmen: 1` hält eine Instanz dauerhaft.
  Ende einer Stimme: Tor aus und Ausgang eine Weile still.
- Zustandsübernahme beim Tausch über den Pfad der Knoten-IDs, wie heute.

## Stufen

| Stufe | Inhalt | Fertig, wenn |
|---|---|---|
| **1 Sprachgerüst** | core und text neu; reine Auswertung; Muster-Funktionen: Rechnen, Vergleiche, `wählen`, `mit`, `stapeln`, `folge` (einfach), `schnell`, `langsam`, `versetzen`, `umkehren`, `wo`, `jede`, `abschneiden`, `manchmal_weg` und `?`, `zufall`, `rampe`, `runden`, `skala`, `sonst`, `wenn`, `regler` (als fester Wert); CLI `pruefe` und `ereignisse` | Die Musterteile der Stücke 1, 3, 5, 8 liefern die erwarteten Ereignisse; Fehlerfälle 1, 2, 6, 7, 9, 10, 12 aus `fehler.md` als Tests |
| **2 Klang** | Klangübersetzer; `oszillator` mit Formen, `rauschen`, `abfall`, `adsr`, `auslösen`, `glätten`, `pegel`, `tiefpass`/`hochpass`/`bandpass`, `mal`, `summe`, `pan`, `begrenzen`, einfaches `echo` und `hall`; `spielen` mit Funktionswert und `stimmen`; `ausgang`, `tempo`; `standard.mus` mit Kit und zwei Klängen; CLI `render` und `spiele` | Stücke 1, 2, 3, 5 und die Glocke aus 6 klingen; Eigenschaftstests im Offline-Render |
| **3 Werkbank 1** | App neu: Blatt mit Textzellen, Typ im Kopf, Meldungen an der Stelle, Sonden (Vorschau für Muster, Wellenform für Signale), "zum Ausgang", Solo, Transport mit Schleife, Übernehmen beim Verlassen der Zelle, Zahl unter dem Cursor drehen | Stück 1 lässt sich in der App von Null schreiben und bei laufender Wiedergabe ändern |
| **3b Editorhilfe** | Kontextsensitives Autofill im Zelleneditor (Vorschläge nach `|` nach Typ des linken Teils, Namen im Gültigkeitsbereich mit Typ, Eingänge und Felder mit Einheit, Notennamen, Feldnamen nach `.`) und Linting beim Tippen (Lesefehler, Typfehler, ungenutzte und doppelte Namen; Grundlage ist der typisierte Prüfer, der ohnehin pro Zelle läuft); Unterstreichung an der Stelle, Hover zeigt Typ und Meldung | Vorschläge sind nach Typ gefiltert (nach einem Signal erscheinen nur Funktionen, die ein Signal nehmen); Tests per GUI-Harness |
| **4 Lange Form** | Bündel-Funktionen (`ändern`, `nur`, `ohne`, `am_ende`), `folge` mit benannten Elementen, `ablauf.feld`, `anordnung`/`bei`, `ersetzen`, `überlagern`, Marken, `kurve`, `rampe`, `zwischen`, `noten(...)` in Textform; Ablaufleiste und Gesamtansicht (nur lesend) | Stücke 4, 9, 13, 14 klingen; Springen und Schleife über Abschnitte |
| **5 Fach-Editoren** | Interaktive Widgets (Kacheln, Regler, Kurven schreiben in den Text zurück, Text bleibt die Wahrheit), Kachel-Editor auf dem Musterliteral, Notenblatt, Kurve; Regel "nur hier" | eigene Spec vorab |
| **4d Ganzer Song hörbar** | Wiedergabe ganzer Songs nach `werkbank.md` Abschnitt 6: zuerst messen und Rechner beschleunigen (Stimmenvorrat, Koeffizienten nur bei Änderung, Steuersignale blockweise im Profil Live), dann stückweises Vorausrechnen ab der Abspielmarke mit Vorlauf, Puffer je Definition, Anzeige in der Taktleiste | Stück 13 rechnet mindestens doppelt so schnell wie Echtzeit (ein Kern, Release); Abspielen ab beliebigem Takt ohne Stocken |
| später | `verzögerung`, `integral`, Aufnahmen, Graph-Ansicht, Tastaturgrammatik, Pult | |

Jede Stufe in mehreren Pull Requests. Review für Prüfer, Klangübersetzer und Stimmen; Kleines ohne.
Nach Stufe 2 und nach Stufe 3 probiert Quentin aus, bevor es weitergeht.

## Abgestimmt mit dem Umsetzungs-Thread (2026-12-21)

- Zuschnitt Stufe 1 in fünf PRs: Gerüst, Muster-Kurzschreibweise, Prüfer (Review), Auswertung 1, Auswertung 2 mit Stücken und CI.
- Argumente werden als aufgelöste Parameter-IDs gespeichert; Haupt-, Zweit- und benannte Eingänge sind reine Schreibweise.
- `Dim` als Exponentenstruktur plus logarithmische Arten statt fester Tabelle. Erlaubt bleibt, was `sprache.md` erlaubt.
- Anpassungen des Prüfers (Halten, Ablesen, Verteilen) als zusätzliche `Expr`-Varianten statt eines zweiten Baumtyps.
- Offene Feldmengen nur bei eingebauten Funktionen; eigene Funktionen werden an der Aufrufstelle geprüft.
- Notennamen immer mit Oktave. `skala(a3, moll)`.
- Akkorde: `Ereignisse<Liste<T>>` (Regel 4, "Zeit außen, Liste innen").
- Stücke enthalten Klang: `pruefe` arbeitet je Definition; eine Kopfzeile `#! stufe1: <Definitionen>` nennt, was in CI scharf ist.
- Drucker bei doppelten Namen: `#2` anhängen.

## Bewusst offen gelassen

- Genaue Aufteilung der Module innerhalb der Crates.
- Aussehen der Sonden und der Zellen (grob genügt).
- Darstellung von `noten(...)` im Text (Vorschlag: Liste aus Beginn, Dauer, Wert).
