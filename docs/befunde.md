# Befunde aus der Umsetzung von Stufe 1

Stand: 2026-12-20. Notiert beim Bauen des MVP (Kern, Auswertung, Klang, Ton, GUI).
Keine stillen Umbauten am Konzept; hier steht, wo es hakte oder offen blieb.

## Konzept

1. **`Alt` zählt am Wurzel-Durchlauf.** Zwei `Alt` im selben Muster wechseln im Gleichschritt
   (beide nehmen Kind `n mod Anzahl`). Für unabhängigen Wechsel bräuchte jeder `Alt` einen eigenen
   Zähler oder Versatz. Für den MVP reicht es; die Spec sagt es so.
2. **Eintragsgrenze schneidet Noten ab.** Ein Eintrag kürzer als das Muster beschneidet Ereignisse
   hart am Ende (Spanne wird gekappt). Ein Muster, das über die Grenze klingen soll, gibt es nicht.
   Fühlt sich in der GUI richtig an (Eintrag = Behälter), sollte aber im Konzept stehen.
3. **Einheiten sind in Stufe 1 strikt.** Ein Zahleneingang akzeptiert nur seine Einheit; die Regel
   "einheitenlos → Einheit über von–bis" ist nicht umgesetzt. Beim Erzeugen von Karten muss die GUI
   die richtige Einheit setzen (`Project::call` tut das aus der Signatur). Trägt, aber die Regel wird
   erst mit Kurven/Ausdrücken (Stufe 2) relevant.
4. **Tonart als globaler Name funktioniert**, `in_key` bekommt sie als `Ref`. In der Kette zeigt die Karte
   nur "global" (nicht änderbar). Das Konzept sagt "jedes Feld nimmt Zahl, Name oder Ausdruck"; die
   Feld-Auswahl (Wert / Name / Kette) fehlt noch in der GUI und ist der nächste echte Test für die Oberfläche.
5. **"Klick spielt die Kachel an" fehlt.** Der Synth hängt an der Ereignisabfrage des Plans; es gibt keinen
   Weg "spiele diesen einen Ton jetzt" ohne Plan. Das passt zu `spielen(ereignisse, stimme)` (Stufe 3),
   dort sollte ein Vorhör-Pfad (Einzelereignis → Stimme) gleich mitgedacht werden.
6. **Diagnosen hängen an Knoten-IDs, die GUI zeigt nur Kartenfehler.** Fehler an Kacheln und Einträgen
   (`AnyId::Tile`, `AnyId::Entry`) werden berechnet, aber noch nicht am Element dargestellt;
   die Fehlerzeile in der Mitte zeigt nur die erste Meldung.

## Rückmeldung aus dem ersten Ausprobieren (Quentin, 2026-12-21)

Für die nächste Konzeptrunde, noch nicht umgesetzt:

- **Tonart nicht global fest.** Globale Namen nur als *Vorgaben*, lokal überschreibbar (z. B. Tonart je
  Spur, Eintrag oder Abschnitt). Betrifft `key`/`tempo` als einzige globale Bindings und die Regel
  "Namen = Songzeit": ein Vorgabewert muss an einer Stelle der Kette überschrieben werden können, ohne dass
  ein eigener Name nötig ist.
- **Song loopt nahtlos, Fokusbereich.** Standard: der ganze Takbereich läuft in Schleife statt ins Leere.
  Der Nutzer grenzt per Kürzel einen Bereich ein, nur auf Taktgrenzen. Im Transport heißt das: Schleifenbereich
  als Takt-`Span`, Sprung am Ende ohne Knacken (gehaltene Töne laufen über die Naht, `adopt` ist schon da).
  Offen: was mit Noten, die über das Schleifenende hinausragen (abschneiden vs. ausklingen lassen).
- **Oktaven.** Im Modell sind Stufen schon oktavübergreifend (`8` = Grundton eine Oktave höher, `0` = Septime
  darunter), die GUI zeigt aber nur 1..9. Vorschlag: Oktavversatz im Muster notieren (`+1`/`-1` an der
  Kachel), Eingang `octave` der Karte bleibt als Grundlage. Die Pfeiltasten gehen jetzt auch unter 1 und über 7;
  die Vorschau passt ihren Bereich an.

## Technik

- **Ereignisabfrage im Audio-Thread ist begrenzt** (`query_bounded`: Ereignisse über die vorreservierte
  Kapazität von 256 je Block werden verworfen statt Speicher anzulegen).
- **Zeit als `Ratio<i64>`:** `apply` lehnt Unterteilungen ab, deren gemeinsamer Nenner 2^20 überschreitet
  (und mehr als 64 Teile je Teilung), damit die exakte Zeit nicht überläuft.
- **Tempowechsel im Spiel:** Der Audio-Thread rechnet die Position beim Plan-Tausch um (Taktposition bleibt).
  Laufende Noten behalten ihre Restlänge in Abtastwerten (klingen bei Tempowechsel minimal zu lang/kurz).
- **Offen aus dem Review:** Plan-Tausch übernimmt nur Spur-Wurzel und deren direkte Kette gleicher IDs,
  Einfügen/Entfernen einer Karte kann Töne abbrechen.
- **Plan-Tausch mit Zustandsübernahme über Knoten-ID funktioniert** (Test: identischer Tausch bei gehaltener
  Note ist bit-gleich zur Referenz). Parameteränderungen (Grenzfrequenz, Release) wirken sofort auch auf
  schon klingende Stimmen, Pegeländerungen werden über den Block geglättet.
- **Nicht umgesetzt aus der Spec:** Schleife im Transport, Klick-Anspielen, Paketierung (siehe PR-Text),
  Rechner-seitig ungeprüft: echte Audioausgabe (Container hat kein Tongerät; Klang nur per Offline-Render
  und Attrappen-Callback getestet).
- **egui 0.38:** `eframe::App::ui` statt `update`; fehlende Glyphen (z. B. `→`, `♯`) lösen eine Panik aus,
  daher nur ASCII und Latin-1 in Beschriftungen. Bildvergleiche laufen mit wgpu + lavapipe.

## Stufe 2, PR 1 (Umsetzung)
- `Content::List(Elem)` statt `List(Box<Content>)`: `Elem` ist Copy (Nummer/Index/Tonhöhe/Klang). Listen von Listen oder Mustern gibt es erst mit Stufe 5; dann entfällt Copy.
- Funktionseingänge sind typisiert (`InputId`), keine Strings mehr; Umbenennen kann keine Kette sprengen.

## Stufe 1, PR A (Umsetzung, Sprachgerüst)
- **Eingänge: beliebig viele unbenannt.** `adsr(e.tor, 1 ms, 400 ms, 0, 30 ms)`, `jede(4, f)` und `oszillator(f, säge)` brauchen mehr als einen Zweiteingang. Der Parser füllt unbenannte Argumente der Reihe nach in freie Eingänge. Der Drucker schreibt kanonisch: Haupteingang als Kette (nur bei `in` und `nummer` als erstem Eingang), danach höchstens ein unbenannter, der Rest benannt. Auf Baumebene gibt es nur aufgelöste Eingangsschlüssel.
- **Bloßer Name.** Eine Funktion ohne Pflichteingang (`rauschen`, `moll`, `pi`) wird beim bloßen Namen aufgerufen; eine mit Pflichteingang (`sinus`, `kick`) bleibt Funktionswert. Rechts von `|` ist ein bloßer Name immer ein Aufruf mit Haupteingang.
- **Bruchliteral.** `3/16 T` ist ein Bruchliteral (Zahl, `/`, Zahl ohne Leerzeichen, Einheit `T`). Mit Leerzeichen (`1 / 50 ms`) ist es eine Division. Ohne `T` ist `3/16 s` eine Division `3 / (16 s)`.
- **Notennamen** deutsch: `c cis d es e f fis g as a b h`, immer mit Oktave (`a4` = 440 Hz). Namen, die so aussehen, sind als Definitionsnamen unbrauchbar (`d1`). Gespeichert wird die Halbtonzahl über `c0`.
- **Doppelte Namen:** Beim Drucken `name~2`, `name~1` (statt `#2`, weil `#` Kommentar ist). Eigene Definitionen haben Vorrang vor gleichnamigen der Bibliothek.
- **Feldnamen** stehen in einer Tabelle des Projekts und werden beim Einlesen angelegt, auch bei bloßem Zugriff (`e.akzent`); fehlende Felder meldet erst der Prüfer. In Ereignisausdrücken (`wo`, `abschneiden`) haben bekannte Felder Vorrang vor Definitionen.
- **Stücke abgeschrieben mit Anpassungen:** 02, 08, 09, 10 haben kleine Vorspänne (`tonart`, `bass_m`, `groove`, `ablauf`), weil die Datei allein stehen muss. Stück 7: `(6 / s)` ist `(6 / 1 s)` (eine bloße Einheit ist kein Wert). Stück 13: `noten(...)` und `kurve(...)` sind Platzhalter und lesen nicht. Stück 14: `kurve([0 T: 0, ...])` hat Ausdrücke als Schlüssel in der Liste, `euklid(k:, n:)` ohne Eingang, `mal_wert`, `dorisch` und `überblenden(saat:)` sind nicht definiert. Stück 15: `3#`/`7b` (Versatz im Muster) und `lage_halten` fehlen. Das sind Stufe 4 oder später.
- **Eine Bibliothek** (`bibliothek/standard.mus`) wird zusammen mit jedem Stück eingelesen; sie enthält schon die Klänge und Stimmen der Stücke (nur lesbar, klingt ab Stufe 2).
- **`musika-eval`, `-audio`, `-app`** sind vorläufig aus dem Workspace genommen (`exclude`) und bleiben als Vorlage im Baum (DSP, Audio-Ring, Kachel-Editor). Sie bauen nicht mehr allein, weil sie Workspace-Abhängigkeiten erben; sie werden in Stufe 2 und 3 ersetzt.

## Stufe 1, PR B (Prüfer)
- **Keine zweite Baumform.** Der Prüfer liefert Typen und Meldungen, schreibt den Baum aber nicht um. Die Auswertung rechnet die Regeln 1 bis 4 dynamisch nach denselben Vorschriften (Anheben, Halten, Ablesen, Verteilen ergeben sich aus der Art der Werte). Ein geprüftes Projekt läuft ohne Typfehler; Stufe 2 liest die Typen bei der Übersetzung in Blockknoten. Das spart den zweiten Baumtyp und den zweiten Drucker; Preis: Die Regeln stehen zweimal (Prüfer, Auswerter), Tests prüfen beide an denselben Stücken.
- **Meldungen** bestehen aus Text mit Platzhaltern für Knoten (`{0}`); die Stelle wird in der kanonisch gedruckten Definition markiert (`musika pruefe`). Liegt die Stelle in einer Stimme oder Bibliotheksfunktion, steht sie dort, dazu "aufgerufen von: ...". Fehler zählen zur Definition, deren Prüfung sie auslöst.
- **Stück 8** besteht Fehlerfall 3: `bass` ruft `säure` auf, die `e.akzent` liest; das Muster `fill` hat kein Feld `akzent`. Das Stück braucht `| mit(akzent: 0)`. Die Meldung nennt beide Wege (`mit(akzent: 0)` am Muster, `e.akzent | sonst(0)` in der Stimme). Die Datei bleibt, wie abgeschrieben.
- **Pegel mal Zahl** ist eine Verstärkung (`x * -6 dB`, Ergebnis ohne Einheit), auch für Zahlen links. Skalierte Pegel (`2 * -6 dB`) gibt es nicht; wer das will, schreibt `-12 dB`.
- **Mischbar** sind Zahlen und Formen (nur eingebaute Funktionen in der Liste), nicht Klänge (eigene Funktionen). Das ist eine Heuristik für Fehlerfall 8; sauberer wäre ein eigener Typ `Form`.
- **Ein Lambda-Wert** merkt sich die Typen seiner Umgebung unter seiner Knoten-ID. Wird eine Funktion mit Lambda-Ergebnis mit verschiedenen Typen aufgerufen, gilt der letzte Aufruf. Reicht für die Stücke; sonst Typ je Aufruf führen.
- **Noch nicht** geprüft: Hinweis 1 (Regel 3, ungenutzte Ereignisse rechts), alle anderen Hinweise und Laufzeitmeldungen, Fehlerfall 5, 11.

### Nach dem Review von PR B
- **Regel 1 im Prüfer:** fester Wert (Zahl) mit Ereignissen ergibt Ereignisse (`1 + "1 3"`), nur ein Signal links ergibt durch Halten ein Signal. `sonst` auf Ereignissen bleibt Ereignisse. PR C übernimmt dieselbe Entscheidung dynamisch.
- **`binden`** ist jetzt typisiert (Ereignisse rein, Ereignisse raus, das Feld muss vorhanden sein); Stück 2 ist mit `#! stufe1: linie` wieder in der CI.
- **Verschoben nach PR C** (gemeinsames Modul `rules.rs` mit Kreuztest Prüfer/Auswerter, Meldungen mit Verweisen statt eingebackener Namen, Konflikt bei mehreren Funktionskandidaten, Pflichteingänge der Klangfunktionen, Merken je Aufruf und Stapel statt Tiefe 40) sowie P3.

## Stufe 1, PR C (Auswertung 1)
- **`musika-eval` neu** (die alte Kartenauswertung liegt in `alt/`). Werte: Zahl mit Dimension, Liste mit Fortsetzung (Skalen oktavversetzt), Bündel, Funktion, Ereignisse (träge abfragbares Muster), Signal (reine Funktion der Zeit). Der Auswerter rechnet dynamisch nach den Regeln 1 bis 4; die Regeln für die Rechnung stehen in `arith.rs`, die für die Form in `interp.rs` (`bin`, `lift1`).
- **`jede(n, f)`** wie Tidals `every`: `f` wirkt auf die Durchläufe `c mod n == 0` (Durchlauf 0 zuerst).
- **`rampe(von, bis)`** läuft über den Durchlauf, in dem das Ereignis liegt (Bruchteil der Taktzeit), nicht relativ zum umgebenden Muster. Reicht für Stück 8; Kachelbezug folgt mit `abschnitt` (Stufe 4).
- **`zufall(saat)`** ist ein Hash aus Saat und exakter Zeit, damit unabhängig von der Abfragegröße. `manchmal_weg` hashed den Beginn des Ereignisses (zwei gleichzeitige Ereignisse fallen zusammen aus).
- **`folge(liste)`**: ein Takt je Element, endlich (danach leer).
- **`abschneiden`/`binden`** schauen einen Takt voraus. Längere Lücken werden nicht erkannt.
- **Fehler im Auswerter** (Fehler in einem Ereignis) lassen das Ereignis still wegfallen; der Prüfer soll sie vorher abfangen (Kreuztest steht noch aus, siehe P2.1 des Reviews).
- **Paket-Workflow** (`.github/workflows/package.yml`) baut noch `musika-app`, das in `alt/` liegt; er greift erst wieder mit der Werkbank (Stufe 3).

## Stufe 1, PR D
- **Kreuztest** (`crates/musika-eval/tests/kreuz.rs`): für alle `stufe1`-Definitionen passt die Art des ausgewerteten Werts zum geprüften Typ. Stücke 1, 2, 3, 5, 8 sind damit auch dynamisch abgedeckt. Dazu ein Test, dass Zufall unabhängig von der Abfragegröße ist.
- **Gemeinsames `rules.rs`** (Review P2.1) bleibt offen: Der Kreuztest fängt Abweichungen der Form ab; die Rechnung steht einmal im Auswerter (`arith.rs`) und die Typregeln im Prüfer (`Dim::add/times/over` sind schon gemeinsam). Zusammenführen lohnt, sobald Stufe 2 weitere Funktionen bringt.

## Stufe 2 (Klang)
- **Aufbau:** `audio.rs` beschreibt Klang als Graph (`Au`) mit Knoten für Oszillatoren, Rauschen, `abfall`, `adsr`, `glätten`, Filter, `pan`, `hall`, `echo`, Grenze; `Proc` rechnet ihn je Abtastwert (44,1 kHz, Paare links/rechts, gemeinsame Knoten einmal). Jedes Ereignis bekommt beim Rendern einen frischen Graphen aus dem Stimmenfunktionsaufruf (`e.wert`, `e.stärke`, `e.tor` als Tor-Knoten, `e.beginn`, `e.dauer`, eigene Felder). Ein Vorrat von Stimmeninstanzen ist offline unnötig; `stimmen: 1` (Legato) wird noch ignoriert.
- **Spuren:** `spielen` liefert eine `Spur`; `*` mit Zahl oder Signal verstärkt (`bass * ducken`), `+` und `summe` mischen, Wirkungen (`tiefpass`, `hall`, `begrenzen`, ...) auf Spuren laufen als Graph mit Eingang. Wirkungen verteilen sich über Listen (`[links, rechts] | tiefpass(...)`).
- **`ausgang`:** Spur, oder Liste mit zwei Spuren (links, rechts), oder Liste beliebig vieler Spuren (Summe).
- **`auslösen(ereignisse, kurve)`** rechnet die Kurve einmal in eine Tabelle (1 kHz, 4 s) und liest sie ab dem letzten Ereignis. Vor dem ersten Ereignis ist der Wert 0.
- **Tempo:** `tempo` in Schlägen je Minute, 4/4: ein Takt dauert `240 / tempo` Sekunden. Ohne `tempo` 120.
- **Abfall** fällt auf -40 dB (0,01) nach der angegebenen Zeit. `adsr` ist linear.
- **CLI:** `musika render <datei> <aus.wav> [sekunden] [name]` schreibt 16-Bit-Stereo-WAV; wird es lauter als 0,95, zieht der Befehl die Datei herunter (ein `begrenzen` im Stück ist besser).
- **Noch nicht:** `breit` (Listenverteilung in `oszillator`), `wählen` über Funktionen mit Überblenden, `verzögerung`, `integral`, `pegel`, Kompressor, `spiele` (Echtzeit). Der Echtzeitweg kommt mit der Werkbank (Stufe 3) auf der alten Audio-Ringlogik aus `alt/musika-audio`.

### Stufe 2, nach dem Review (PR #10)
- **Umgesetzt:** Spur mal Pegel rechnet in Verstärkung um, Spur mal Klang läuft als Wirkung auf der Spur; `echo`-Fahnen in Stimmen bleiben (Stille erst nach der längsten Verzögerung); `rückgabe` auf ±0,99 begrenzt, nicht endliche Werte werden je Knoten auf 0 gesetzt; Einheiten für `abstand` (Zeit oder Musikzeit), `rückgabe` (Zahl oder Pegel), `größe`, `breite` werden geprüft; `summe` auf Signalen bleibt ein Signal; Rauschen bekommt je Stimme einen eigenen Samen (aus dem Beginn); `auslösen` liest mit 1 kHz ohne Drift und hält den letzten Wert; `run_chunk` liest den Eingang ab `from`; `needless_range_loop` nur noch lokal erlaubt; Stücke 2, 3, 5 haben jetzt einen `ausgang` mit `begrenzen`.
- **`begrenzen` ist `tanh`**, also eine Sättigung, kein Spitzenbegrenzer. Ein echter Peak-Limiter kommt später.
- **Für Stufe 3 (Echtzeit) vorgemerkt:** Steuerrate statt Abtastung je Abtastwert (`Ctl`, `Track::Gain`, `auslösen`), Stimmenvorrat mit `reset()` und `run_into`, Filterkoeffizienten nur bei Änderung, `Weak` statt `Rc<Interp>` in Spuren.
- **Offen aus dem Bauplan Stufe 2:** `pegel`, `stimmen`, CLI `spiele` (Echtzeit, Stufe 3), eigenes `standard.mus` mit Kit und zwei Klängen ist vorhanden, die übrigen Bibliotheksklänge liegen schon darin.
- **Klang, später:** Dreieck mit Anti-Aliasing, Through-Zero-FM, Hall in Stereo mit Dämpfung und echten Allpässen, `pan` als Balance auf Stereoquellen, `auslösen` mit längerer Tabelle.

## Stufe 3 (Werkbank 1)
- **Aufbau:** `musika-app` (Binärdatei `musika-werkbank`) zeigt den Quelltext als Blatt von Zellen. Der Quelltext ist die einzige Wahrheit: Zellen werden aus ihm geschnitten (`doc.rs`: eine Zelle beginnt mit einer Zeile in Spalte 1, Kommentarzeilen darüber gehören dazu, Kopfzeilen `#!` und Kommentare vor der ersten Definition stehen in der ersten Zelle) und wieder zusammengesetzt. Typ, Meldungen und Sonden kommen aus Prüfer und Auswerter (`analysis.rs`).
- **Übernehmen:** beim Verlassen der Zelle, mit Strg+Enter und sofort beim Zahlendrehen (Alt+Pfeil hoch/runter, Schrittweite aus der Einheit). Nach dem Übernehmen wird neu geprüft und der Klang neu gerechnet.
- **Live-Wiedergabe ohne Echtzeitrechnung:** Ein Hintergrundfaden (`render.rs`) rechnet die Schleife (Standard 8 Takte, plus zwei Takte Ausklang, der auf den Anfang gefaltet wird) in einen Puffer; der Audio-Rückruf (`musika-audio`) spielt den Puffer und tauscht ihn bei Fertigstellung, die Position bleibt. Neueste Aufträge überholen ältere. Eine Änderung braucht so ein bis zwei Sekunden bis zum Hören (Stück 1, 8 Takte). Fehlerhafte Zellen schweigen und der letzte gültige Puffer läuft weiter (werkbank.md Abschnitt 6).
- **Sonden:** Ereignisse als Notenband über vier Takte (Höhe aus dem Wert, Helligkeit aus der Stärke), Signale als Kurve über vier Takte, Zahlen und Listen als Text. Klang-Zellen (Spuren) haben die Taste Hören (Solo, rechnet nur diese Zelle); Wellenform und Spektrum folgen.
- **Noch nicht:** "zum Ausgang"-Schalter und die Seite Mischung (der `ausgang` aus dem Text gilt), Sonde auf Teilausdrücke, Typvorschläge nach `|`, Verwendungen, Seiten, Abspielposition als Linie in den Sonden, echte Echtzeitrechnung (Steuerrate, Stimmenvorrat).
- **egui 0.38** stürzt bei fehlenden Glyphen ab (kein ▶, ■, Pfeile, typografische Anführungszeichen in der Oberfläche).

### Fehler: Schleife war in den ersten zwei Takten lauter (gefunden von Quentin)
- Der Rechner spielte auch Ereignisse aus dem Ausklangsbereich (die zwei Takte hinter der Schleife) und faltete sie auf den Anfang. Dadurch klangen die ersten zwei Takte doppelt so laut (+6 dB). Jetzt beginnen nur Ereignisse der Schleife, der Ausklang läuft weiter (`render_def_limited`). Regressionstest `loop_has_the_same_level_in_every_bar`.

## Stufe 4a: Abschnitte (Ablauf)
- **`sequence` über Bündel** gibt einen `flow` (Typ `Flow`): Abschnitte hintereinander, jeder mit `length` (Pflicht, sonst Laufzeitmeldung; Vorgabe nach F16 noch offen). Benannte Elemente (`s1: a`) werden über `flow.s1` zu einem Bündel mit `start`, `end`, `length` und den Feldern des Abschnitts. `flow.start/end/length` gelten für den ganzen Ablauf.
- **`flow.feld`**: Ereignisfelder werden zu einem Muster in Songzeit (jeder Abschnitt in lokaler Zeit, am Abschnittsende abgeschnitten); feste Werte und Signale zu einem Signal, das in der lokalen Zeit des Abschnitts gelesen wird und dort, wo das Feld fehlt, nicht definiert ist (`fallback` füllt die Lücke).
- **`ramp(a, b)`** in einem Bündel mit `length` läuft über diese Länge (danach gehalten), sonst wie bisher je Takt. Umsetzung: `Interp::ambient_len`, im Bündel zuerst `length`, dann die übrigen Felder. Annahme, kippbar: später ein Feld `progress` statt stiller Umgebung.
- Listen von Bündeln mit verschiedenen Feldern sind erlaubt (Vereinigung der Felder); ein fehlendes Feld bemerkt erst `flow.feld` bzw. die Laufzeit.
- `change`, `only`, `without` auf Bündeln; `at_end`/`at_start` folgen mit 4b.
- `pick(index, of: ...)`: `of` darf ein Signal oder gehaltene Ereignisse von Listen sein (Tonart im Ablauf), `index` darf eine Liste sein (wählt je Nummer, Liste bleibt innen). `play` über Ereignisse von Listen spielt jedes Element als eigene Stimme (Akkord).
- Stück 4 klingt (Akkordgang, Tonartwechsel im Schluss); Stück 9 prüft, hat aber noch keinen `output` (Schlagzeug, Bass fehlen im Stück selbst).

## Stufe 4b: Hilfen für lange Form
- `replace(in, from, to?, replacement)`: Ereignisse ab `from` (bis `to`, sonst bis zum Ende) werden durch die Ersetzung ausgetauscht; deren erster Takt liegt bei `from`. `overlay(in, b)` legt Ereignisse dazu.
- `at(zeit, muster)` ist ein Bündel mit `start` und `value`; `arrangement([at(...)])` setzt jedes Muster einmalig (ein Takt) an seinen Zeitpunkt in Songzeit.
- `at_end(bundle, duration, field: wert)` und `at_start(...)`: Ereignisfelder bekommen das Muster im Fenster dazu (erster Takt des Musters am Fensterbeginn), andere Felder wechseln im Fenster auf den neuen Wert. Das Bündel braucht `length`.
- `each(liste, f)` bildet eine Liste ab. Stück 13 schreibt `sequence([...]) | each(...)`, also `each` auf dem Ablauf. Das trägt der Typ nicht (der Ablauf kennt seine Abschnitte nur vereinigt). Vorschlag: `sequence([...] | each(...))`; Konzept-Thread bitte entscheiden.
- Zeiten bei `replace`, `at`, `at_end`: Musikzeit (`8 bar`, bloße Zahl zählt Takte), keine Sekunden.
- In Stück 13 war `ab:` bei `ersetzen` durch die Umbenennung zu `decay:` geworden; jetzt `from:`; `lautstärke` heißt `volume`.

## Stufe 4c: Kurven, Marken, lineares Material
- **`curve([at(zeit, wert), ...])`** statt `[zeit: wert]`: ein Signal, stückweise linear in Songzeit, vor dem ersten und nach dem letzten Punkt gehalten. Zeiten dürfen Marken sein (`marks.peak`, ein Bündel aus Takten). Die Schreibweise `[0 bar: 0, marks.x: 1]` aus `stuecke.md` hat Ausdrücke als Schlüssel; die Liste kennt bisher nur Namen als Schlüssel. Kippbar: Parser nachziehen.
- **`between(in, from, to)`** lässt Ereignisse nur im Bereich durch.
- **`notes(...)`** (Textform des Notenblatts): beliebig viele Bündel `{ start: 0 bar, duration: 1/4 bar, value: 5 }`, jede Note genau einmal (keine Schleife). Der Fach-Editor (Stufe 5) schreibt genau diese Form.
- **`euclid(k:, n:)`** als eigene Quelle (Treffer `1`); `k` darf ein Verlauf sein, gelesen je Takt am Taktbeginn. `step(in, duration)`: Elemente im festen Abstand, der Durchlauf ist so lang wie die Zahl der Elemente (verschiebt sich gegen den Takt). `crossfade(a, b, amount:, seed:)`: jedes Ereignis gehört mit Wahrscheinlichkeit `amount` zu `b`, sonst zu `a` (feste Würfel je Beginn). `drop_sometimes` nimmt `p` als Verlauf.
- Skalen `dorian`, `mixolydian`, `phrygian`, `lydian`.
- `echo(feedback:)` darf ein Verlauf sein (Graphknoten statt fester Zahl, ±0.99 je Abtastwert begrenzt).
- Prüferfehler behoben, die Stücke 2, 13 und die Bibliothek (`wide`) betrafen: `smooth` behielt die Größe nicht (geglättete Frequenz galt als Zahl), `square(0.3)` ohne Frequenz galt als Signal statt als Form. Beides zeigte erst `musika check` ohne Kopfzeile; Bibliotheksfehler sind unsichtbar (Kandidat: Bibliothek im Prüftest prüfen).
- Stück 13 geändert: `each` auf dem Ablauf ersetzt durch eine Funktion `fill(a)` je Abschnitt; `notes(...)` und `tension` ausgeschrieben; `with(accent: 0)` für `acid`. Stück 14 nutzt `at(...)` in `curve` und englische Markennamen. Beide haben Kopfzeilen (CI scharf) und Klangtests (4 s).
- **Rechenzeit**: Stück 13 ganz (205 s) braucht im Release-Build rund 9,5 min, also 2,7-fache Echtzeit. Für die Werkbank (Schleife von 8 Takten) kein Thema, für Ganz-Song-Wiedergabe schon (Steuerrate, Stimmenvorrat, Filterkoeffizienten, siehe offene Punkte).

## Stufe 4d und Review zu 4c
- Ablaufansicht in der Zelle eines `sequence`-Ablaufs: Abschnittsblöcke mit Namen, je Feld eine Spur, Schleifenfenster markiert. Feld „from bar“ setzt den Schleifenanfang; Wiedergabe und Sonden rechnen ab dort (Hall/Echo ohne Vorlauf, siehe bauplan 4e).
- `curve` behält die Größe der Werte (Hz bleibt Hz). Formen wie `square(0.3)` sind nicht aufrufbar (`each`, `every`).
- `step` bleibt Momentaufnahme von Takt 0 (kein fester Takt bei wechselnder Elementzahl).
- Konzept-Thread (14:47): `curve([at(..)])` ist die gültige Form. `each` steht vor `sequence` auf der Abschnittsliste und muss Namen behalten (Element, das nur auf eine Definition verweist, trägt deren Namen); Nachzug folgt, Stück 13 danach wieder so. Rechenzeit: erst messen, dann Maßnahmen (bauplan 4e).

## each vor sequence (Nachzug)
- `[intro, s1: verse, ...] | each(f) | sequence` geht: Prüfer und Auswerter lesen die Abschnittsnamen aus der Listenquelle (`check::flow_source`). Ein Element, das nur auf eine Definition verweist, trägt deren Namen, sofern dieser Name als Feld vorkommt (`implicit_label`; Suche über den Namen in der Feldtabelle, kippbar). Stück 13 nutzt es.

## Rechenzeit (Bauplan 4d, Messung)
- Profil (callgrind, Stück 13, Release): 78 % der Zeit in `Pat::held_at` — jedes Halten eines Ereignismusters als Signal fragte je Abtastwert (44100/s) das Muster neu ab (bei `flow.feld` über alle Abschnitte). Darin dominierte Bruchrechnung (`Ratio`-Vergleiche, `reduce`).
- Maßnahme: `held_at` merkt sich je Muster ein Fenster (Ereignis zu Beginn plus Ereignisse der nächsten 2 Takte). Ergebnis bit-identisch (Wellenvergleich), Stück 13 ganz: 205 s in 20 s (vorher 9,5 min), also etwa 10× Echtzeit auf einem Kern. Ziel „mindestens 2×“ damit erfüllt; Stimmenvorrat/Koeffizienten/blockweise Steuersignale sind vorerst nicht nötig, die Messung bleibt Maßstab (`musika render` mit Stück 13).
- Fenster teilen sich alle Klone eines Musters (Rc); rückwärts springende Abfragen laden das Fenster neu (nur Zeit, kein Fehler).

## Ganzer Song in der Werkbank
- Schleifen über 8 Takte liefern zuerst eine Vorschau der ersten 8 Takte (Klang sofort, Wiedergabe startet), dann den ganzen Puffer; die Position bleibt beim Tausch. Neuere Aufträge unterbrechen den Rest eines alten. Taste „Whole song“ (bei einem `sequence`-Ablauf) setzt Länge auf den ganzen Song ab Takt 1; bis 512 Takte.
- Vorlauf: Start mitten im Song rechnet bis zu 2 Takte davor mit und schneidet sie ab (Hall/Echo-Schwänze stimmen). Taktleiste dunkelt den noch nicht fertigen Teil ab („computing ...“).
- Noch nicht: Puffer je Definition (Änderung am Bass rechnet nur den Bass; bei 10× Echtzeit zurückgestellt). Das sind Verfeinerungen; Stück 13 ganz braucht rund 20 s bis zum fertigen Puffer, die ersten 8 Takte unter 2 s.

## Stufe 5a: Kacheln (erster Fach-Editor)
- Zellen, deren erstes Zeichenkettenliteral nur aus einfachen Kacheln besteht (Zahlen, Namen, Notennamen, `~`), zeigen eine Kachelreihe: Klick schaltet ein/aus (Pause wird zum letzten Wert der Zeile, sonst `1`), Mausrad ändert Zahlen. Das Literal wird im Zellentext umgeschrieben (`tiles.rs`), danach wie ein Tippen übernommen; der Text bleibt die Wahrheit.
- Bewusst klein: Gruppen, `*`, `/`, `<>`, Schritte mit Länge bleiben Text (keine Kacheln). Nächste Schritte: Kacheln für diese Formen, Regler für Zahlenliterale (`SetLiteral`), Notenblatt für `notes(...)`, Kurve für `curve(...)`, "nur hier".

## Stufe 5b: Regler
- Zellen der Form `name = zahl [einheit]` (erste Codezeile; Kommentar dahinter erlaubt) zeigen einen Regler (`knob.rs`): Hz und kHz logarithmisch, ms, s, dB, % mit festem Bereich, sonst 0..1 oder 0..2×Wert. Bewegen schreibt die Zahl in den Text (Nachkommastellen des Originals, bei Zahlen bis 1 ohne Einheit zwei) und rechnet neu; während der Wiedergabe hört man die Änderung nach dem Nachrechnen der Schleife. Werte außerhalb des Bereichs bleiben erlaubt (Eintippen).
- Noch nicht: Regler für Literale mitten in Ausdrücken (`SetLiteral` auf einem Knoten, Pult aus `regler`).

## Stufe 5c: Notenblatt
- Zellen mit `notes({ start: .. bar, duration: .. bar, value: n }, ...)` (nur ganze Zahlen als Wert, Zeiten als Bruch oder Zahl mit `bar`) zeigen ein Notenblatt (`roll.rs`): Klick auf eine leere Stelle setzt eine Note (Achtelraster, Viertel lang), Klick auf eine Note entfernt sie; der Text wird umgeschrieben (Bündel eingefügt oder samt Komma entfernt).
- Noch nicht: Verschieben/Verlängern durch Ziehen, Notennamen und Tonhöhen als Werte (Beschriftung aus dem Kontext), Wertebereich nach Tonart, Abspielen beim Setzen.

## Stufe 5d: Kurve
- Zellen mit `curve([at(zeit, zahl), ...])` (nur einfache Zahlen) zeigen einen Kurveneditor (`curve.rs`): Klick setzt einen Punkt (Achtelraster), Klick auf einen Punkt entfernt ihn; der Text wird umgeschrieben. Punkte werden hinten angehängt (die Kurve sortiert selbst).
- Noch nicht: Ziehen von Punkten, Marken als Zeiten (`marks.peak`), Werte mit Einheit, Kurve in `pick`/Ausdrücken mitten in der Zelle bleibt erreichbar nur, wenn sie das erste `curve([` der Zelle ist.

## Teilweise rechnen (Quentin 17:46)
- Lange Schleifen rechnen in Teilen von 8 Takten (`render_parts`): nach jedem Teil geht der bisherige Puffer an den Player, der am Pufferende still wartet (`Core::set_growing`) statt von vorn zu beginnen; erst der letzte Teil faltet den Ausklang auf den Schleifenanfang. Jeder Teil rechnet bis zu 2 Takte davor mit (Vorlauf) und verwirft seinen eigenen Ausklang (der nächste Teil bringt ihn über seinen Vorlauf mit). Grenze: Klänge, die länger als 2 Takte vor dem Teilbeginn anfingen, fehlen an der Teilgrenze.

## Stufe 6a: Umbenennen nach Bindung
- Der Auflöser merkt sich für jede Namensstelle Position und Bindung (`Parsed::occurrences`: Definition, Eingang/lokaler Name, Feld). Dafür tragen Listenbeschriftungen, Bündelfelder und `.feld` jetzt ihre Position im Oberflächenbaum. `musika_text::rename::rename` ersetzt alle Stellen derselben Bindung und prüft danach, dass das Stück nicht schlechter lesbar ist (neue Fehler = Ablehnung); bibliotheksgebundene Namen, eingebaute Namen und doppelte Namen werden abgelehnt.
- Werkbank: F2 auf einem Namen öffnet den Dialog mit Vorschau der betroffenen Zeilen, Enter übernimmt (alle Zellen sofort neu gelesen und neu gerechnet). Voraussetzung: alle Zellen sind übernommen.
- Felder haben eine ID je Name (eine Feldtabelle): Umbenennen eines Feldes trifft alle Bündel, in denen dieses Feld steht, nicht nur die eines Ablaufs (E2b verlangt die Einschränkung auf denselben Ablauf; siehe offen). Gleichnamige Definition und Feld (`drum_parts` in Stück 13) werden getrennt behandelt.
- Offen aus 6a: Fach-Editoren und Alt+Auf/Ab über Knotenbereiche statt "erstes Literal der Zelle" (kommt mit 6d, wenn die Knoten unter der Marke ausgewählt werden); Feld-Umbenennen eingeschränkt auf denselben Ablauf; Positionen in Klammerausdrücken (Name direkt hinter `(`) werden als "nicht schlicht geschrieben" abgelehnt statt falsch ersetzt.

## Offen nach 6d (Opus-Review PR #36)

- Teilausdruck abhören: Die Sonde meldet bei Klängen nur "play it with the Listen button"; Listen spielt die ganze Zelle, nicht den gewählten Knoten (Solo auf den Knoten fehlt).
- Fach-Editoren fehlen noch für Notennamen (Klaviatur) und Wellenformen (`saw`, ...); Ziehen direkt auf der Zahl fehlt. Die Skalenliste in `node_editor` ist fest verdrahtet (besser aus der Signaturtabelle lesen).
- Brüche `3/4`: Zähler, Nenner und Division haben denselben Textbereich; gewählt wird der Zähler (`Int(3)`) statt der Division.
- Eine Auswahl in Zelle k bleibt nur über `reanalyze` gültig (Text unverändert); `first_line` nutzt jetzt den übernommenen Text.

## K-a: Zeilen ohne Namen (2026-12-22)
- Umgesetzt wie `docs/kuerze.md` K1 und `sprache.md` 7a: Leser nummeriert `_1`, `_2`; Drucker gibt nur den Ausdruck aus; `parse_with_auto_output` bildet den Ausgang von selbst (hängt `output = [...] | sum | limit` an das Textende, der Rechner sagt über `sound_flags`, welche Zeilen Klang sind); Zellenkopf zeigt "(unnamed)" und "not in output".
- Zellen werden den Definitionen nach Reihenfolge zugeordnet (k-te Zelle mit Definitionszeile = k-te eigene Definition), nicht mehr über den Namen im Text.
- Stummschalter im Kopf (`#- ` vor jede Zeile, `Unmute`); Namen `_N` sind reserviert (Lesefehler beim Schreiben und Verweisen); eine namenlose Funktion braucht einen Namen.
- **Offen:** Umbenennen einer namenlosen Zeile (F2), Verweis "used by `_1`" zeigt den Zahlennamen, stummgeschaltete Zeile verliert nach Speichern und Laden ihre eigene Zelle, Mute ist kein eigener Rückgängig-Schritt.

## K-b: Muster und Tonleiter (2026-12-22)
- `-` als Pause (Pat-Leser), `scale` in der Kette (Auflöser + Drucker), `step` berichtigt (`Pat` trägt die Schrittzahl des Literals, `step` = `slow(d * Schritte)`). Stück 10 und 14 klingen unverändert.
- Abweichung von `kuerze.md`: `m | pick(scale(..))` wird beim Formatieren zur kurzen Form `m | scale(..)`. `-` bleibt stehen (`Tiles::Rest(bool)`).
- `step` hinter einem Stapel (`"a, b"`), `|`-Takten oder `*n` außerhalb der Anführungszeichen: Schrittzahl unbekannt, Fehler (Idee: kgV der Schichten). Hinter `+` gilt die Schrittzahl von links. `"<1 - 2 3>*4"` und `step` stimmen überein, solange kein `< >` verschachtelt ist; ein verschachteltes `<7 6>` wechselt bei `step` je Durchlauf des ganzen Musters.

## K-c: Instrumente (2026-12-22)
- Stimmen heißen jetzt `bass_voice`, `pad_voice`, `strings_voice`, … (vorher `saw_bass`, `soft_pad`, `wide`); Stücke und Tests nachgezogen. Wo ein Stück eine eigene Zelle `bass`/`pad`/`glass` hat, bleibt `play(x_voice)`.
- `fallback` greift jetzt auch bei fehlenden Ereignisfeldern (`e.accent | fallback(0.5)`).
- Gefunden: `oscillator(Liste, ...)` verteilt nicht über Listen (Regel 4 fehlt dort); `wide` hat deshalb nie geklungen. `strings_voice` nutzt fünf einzelne Oszillatoren. Stereo-Listen aus `pan` lassen sich im Prüfer nicht mit `lowpass`/`times` verketten (Fehlermeldung "signal and number"): offen.
- Namensfalle (Konzept, offen): `bass = ... | bass` verweist auf sich selbst, weil die eigene Zelle das Instrument verdeckt; Stücke mit solchen Zellen nutzen `play(bass_voice)`. Idee: eine Definition, die ihren eigenen Namen nutzt, meint die Bibliotheksfassung, sonst klare Meldung mit Reparatur "Zelle umbenennen".
- Instrumente sind auf gleichen Pegel abgeglichen (Test `every_library_instrument_sounds_from_a_pattern`); `piano`/`epiano`/`bell` klingen ohne Tor-Hüllkurve aus (kurze Noten können schneiden, offen); Stücke 10 und 14 könnten `scale(f3, dorian) | pluck` statt `pick(key)` nutzen (offen).

## F3: Auswahl und Tasten (2026-12-22)
- Die Blätter haben feste Ids (`editor` + Zellennummer aus `app.rs`), sonst ginge Auswahl und Fokus verloren, sobald sich der Aufbau einer Zelle ändert. Ein Blatt hält die Pfeiltasten (egui würde sonst den Fokus weiterreichen) und holt sich den Fokus nach einer Neuberechnung zurück.
- Offen: Auswahl im Musterblatt ist nach Anfangsspalte benannt (Noten können sich nicht überholen); Strg+Ziehen und Strg+D im Musterblatt kopieren nur, wenn die Kopie in freie Spalten passt (das Blatt wächst dabei nicht, sonst würden alle Noten schneller; offene Frage für das Konzept: `step(...)` mit Wachsen koppeln); Rahmen und Strg+D der Kurve nur für feste Zeiten; keine Auswahl über mehrere Zellen; Raster der Kurve gilt auch für das Setzen neuer Punkte.
- Die Auswahl gehört zum Inhalt des Blatts (Schlüssel aus Spalten/Zeiten); ändert sich der Text von Hand oder wechselt die Marke in ein anderes Literal, gilt keine Auswahl mehr. Gruppen behalten beim Ziehen ihre Abstände, auch am Rand des Wertebereichs.

## F4: Zeilennamen (2026-12-22)
- Beschriftet werden Muster, die direkt (`m | pick(x)`) oder über eine Zelle mit nur dem Literal oder einer Rechnung davor in `pick(Liste)` gehen. Nicht beschriftet: Ketten über `stack(a, b) | pick(kit)` (so haben `hat_m` und `clap_m` keine Klangnamen), Muster hinter `flow.x`, Nummern aus mehreren Zellen. Klangnamen mit Rechnung davor entfallen ganz.
- Offen aus F4: Regel 8 (Note klingt beim Setzen kurz an) braucht einen Kanal vom Blatt zur Audiosteuerung; Abschnittsstreifen hinter der Kurve brauchen die Abschnittszeiten aus der Analyse.
- Review F4 (offen): Namen hängen an der Zelle, nicht am Literal (ein zweites Literal der Zelle bekommt dieselben Namen); Schreibweise nach Tonart (c-Moll zeigt `d#` statt `eb`); Regel 7 "das erste Ziel gewinnt, die anderen stehen zur Wahl" ist nicht gebaut; `stack(a, b) | pick(kit)` und wechselnder Versatz (`+ "<0 3>"`) ergeben keine Namen, auch der Weg über `| drums` löst das nicht für Stapel.

## F5 Teil (2026-12-22)
- Das Blatt kennt Blöcke nur als Ganzes: ein Literal wie `"<-1 - 2 - 3 - <8 7> - 6>*6"` (Stück 16) ist ein einziger gesperrter Block, bis das Aufklappen von `<..>*n` gebaut ist. (Erledigt: die äußere Form `<…>*n` klappt jetzt auf.)
- Gemischte Pausenzeichen (`~` und `-` in einem Muster) werden beim Schreiben vereinheitlicht (Review #46 P2.4, offen).
- Das Blatt zerlegt Schritte selbst (`tiles::split_top`) statt den Parser zu nutzen; `<1 2> *6` mit Leerzeichen öffnet sich, obwohl der Parser es ablehnt (Review #46 P2.6, offen: Schritte aus dem `Seq` des Parsers nehmen).
- Zeilenbereich unter 0 bei Stufenmelodien mit `scale(...)` (Review #46 P2.7, offen; verschiebt die Bildtest-Koordinaten).

## 6e/6f Teil (2026-12-23)
- 6e gebaut: Einheiten nach einer Zahl, Erklärsatz je häufiger Funktion (`complete::describe`, nicht für alle), Signatur mit hervorgehobenem Eingang unter dem Cursor (`complete::call_hint`). Offen: Felder nach `.` stammen noch aus allen Ereignisfeldern statt aus dem Typ, Rangfolge nach Typpassung, Erklärsätze für alle Eingebauten und aus Kommentaren eigener Definitionen, Schweben über einem Knoten zeigt keinen Wert an der Abspielmarke.
- 6f gebaut: "extract as definition" und "insert definition" in der Knotenleiste (`repair.rs`). Offen: Meldungen mit Ausweg als Taste (`with(accent: 0)`, Einheit ergänzen; Diagnosen tragen noch keine strukturierte Reparatur), leere Zelle schlägt `output`/`tempo` vor.

## 6g Teil (2026-12-23)
- `progress` ist als Eingang benannt (Signal 0 bis 1 über den Abschnitt, sonst je Takt); `ramp(a, b)` ist `a + (b - a) * progress` und bleibt eingebaut (gleicher Klang, Stücke 4, 9, 13 unverändert). Offen: `length` und `instance` (der Name `length` ist die Listenfunktion), eigene Farbe für Zusammenhangs-Eingänge, Behälter im Zellenkopf, `ramp` in die Bibliothek. E5 (Taktleiste = Song, Schleife als Auswahl) ist mit #24/#31/#40 gebaut.
- Review #47 offen (P2): `call_hint` zählt Kommas/Klammern in Zeichenketten mit und markiert bei zu vielen Argumenten den letzten Eingang; Signatur zeigt keine Einheit/Vorgabe, eigene Funktionen haben keine Signaturhilfe; kein Bildtest für die Signaturhilfe; "insert definition" lehnt mehrzeilige Definitionen ab (Hover sagt warum); "extract as definition" hat keinen eigenen Rückgängig-Schritt; kein `App::insert_cell`-Helfer (Indizes von popup/curve_times/edit_clock werden geleert).
- 6f: Meldungen tragen einen Ausweg als Text (`Diagnostic::fix`); gebaut nur für fehlende Ereignisfelder (`e.accent` wird `(e.accent | fallback(0))`, Taste "fix:" unter der Meldung). `fallback` verträgt dafür jetzt ein fehlendes Feld im Prüfer (`Cx::tolerant`, Typ vorerst Zahl). Offen: Einheit ergänzen (Fehlerfall 1), `with(accent: 0)` am Muster, `sum`/`pan` bei fünf Kanälen, Fix nur wenn der Ausdruck `e.` beginnt.

## Stufe 7, Mustertransformationen (Annahmen, 2026-12-23, bis zur Spezifikation)
- `swing(amount)`: Raster = Schritte des Literals, bei nur einem Schritt (`"3*8"`) Achtel; jedes zweite Rasterereignis wird um `(amount - 0.5) * 2 / Schritte` Takte verschoben (60 % von 1/8: das zweite Achtel liegt bei 0,6 des Paares). `amount` ist eine Zahl ohne Einheit oder Prozent.
- `humanize(time?, strength?, seed?)`: Beginn zufällig um bis zu ±`time` (Sekunden oder Takt, gerechnet mit dem Tempo), `strength` fällt um bis zu den Anteil `strength` (fehlt das Feld, gilt 1); der Zufall hängt am Beginn und am Seed, ist also wiederholbar.
- `grid(n)`: Beginn rastet auf `1/n` Takt ein (Dauer bleibt). `rotate(list, n)`: nach links drehen. `mean(list)`: Mittelwert. `range(x, from, to)`: bildet 0..1 auf `from..to` ab (auch Einheiten, über Signale und Ereignisse).

## S1 (2026-12-23)
- `count` (Liste), `length`, `instance` (Behälter-Eingänge, Signale) gebaut; `instance` zählt je Quelldefinition im Ablauf und wertet nur Abschnitte neu aus, die es lesen (auch über Verweise). Offen: in einer Stimme `length = e.duration` und `instance` = Ereignisnummer; verschachtelte Definitionen (`intro = verse | change(...)`) sehen die Nummer nur, wenn sie selbst im Ablauf stehen; Hervorhebung in der Einfärbung.

## S2 (2026-12-23)
- Nach `klang.md` Abschnitt 2 gebaut: swing (Zeitverzerrung je Paar, `division`), humanize (Dreieck, Würfel je Seed/Beginn/Nummer unter gleichzeitigen Ereignissen; `time` mit Tempo gerechnet, konstantes Tempo), grid (`division`, `amount`), sometimes (`stack(nicht gewählte, f(gewählte))`), slice, mean (Frequenzen geometrisch), range, rotate (nur fester `n`, kein Verlauf), `window`, `lfo` (eingebaut: Signal 0..1, Formen sine/triangle/saw/square), `voice_lead` (eingebaut, ab Behälterbeginn ohne Zwischenspeicher: jede Abfrage rechnet vom Anfang), Vorzeichen `3#`/`7b` (`Lit::Signed`, Feld `offset`), `pitch` und `m | scale(..)` rechnen den Versatz ein, `pick` bleibt ohne Vorzeichen; `reorder` ist gestrichen.
- Abweichungen: `lfo`/`window` sind eingebaut statt Bibliothek (die Bibliothek hat keine Sinusfunktion für Steuerwerte). Stück 10 ist bis auf `hats` und `tempo` scharf (Tempo als Verlauf: S9). Stück 15 braucht noch `weiches_klavier` (Stück-Definition fehlt) und `flow.progress`. `humanize` ohne Tempo-Verlauf. `lfo` nimmt nur eine feste Frequenz (Prüfer meldet Verläufe; echtes Integral folgt mit dem Phasenintegral aus S6). P2 aus Review #51 (Bündel-Umweg der Vorzeichen, Randfälle `voice_lead`, `shape` im Prüfer) offen.
- Der Stückvergleich `pick(scale(..))` druckt jetzt `pick(..)` statt der Kurzform; `scale` in der Kette ist `pitch(scale(..))`.
- S3 (`klang.md` Abschnitt 3) gebaut: `level`, `compressor` (Knie, `side:`), `width`, `equalizer`/`lowshelf`/`highshelf`/`allpass`, `saturate`, `distort`, `fold`, `crush`, `resample`. Abweichungen: `saturate`/`distort`/`fold` sind eingebaut statt Bibliothek; eine eigene `shape:`-Funktion in `saturate` fehlt (Meldung "not built yet"); kein `mix`-Parameter. `width` auf einem `pan`-Paar rechnet Mitte/Seite über Rechenknoten.
- S3-Nachtrag (Review #52): `distort` gleicht im Abtastwert mit `-drive/2` aus (Verläufe ok); `crush` mit Stufen symmetrisch um 0 (Stille bleibt Stille); `compressor(side: spur)` mit Spur als `in` und `side` über `Track::Fx2`/`Au::Input2`. Offen: Überabtastung der Verzerrer im Export, Shelf-`q` 1.0 statt 0.707, Listen/Akkorde in `compressor`/`level`, EQ-Koeffizienten je Abtastwert neu gerechnet, `mix`. **Spec-Frage an Konzept:** `distort(drive: intensity * 24 dB)` (Stück 8) geht im Prüfer nicht auf, weil Pegel mal Zahl ohne Einheit eine Verstärkung (Zahl ohne Einheit) ergibt, keine skalierten dB. `24 dB / ramp(..)` geht, ist aber unnatürlich.
- S4 (`klang.md` Abschnitt 4, ohne Kreis) gebaut: `delay(in, time)` mit fester oder bewegter Zeit (Verlauf als Signal), Puffer exakt bei fester Zeit, sonst bis 0.5 s; lineare Interpolation (kubisch im Export fehlt). `chorus(in, rate: 0.8 Hz, depth: 4 ms, delay: 15 ms, voices: 3, mix: 0.5)` als Knoten statt Bibliothek (Stimmenphasen gleich verteilt, Stereoverteilung, Ausgang stereo). Noch ohne `integral` und Kreise (S5/S6).
- S4 Review #53: bewegte `delay`-Zeit klemmt still bei 0.5 s, feste Zeit bei 10 s, `chorus` `depth`/`delay` bei 0.5 s und sind nur fest (Meldung statt Klemme folgt); bewegte Musikzeit geht ungerechnet durch `rc`; Kubik im Export fehlt.
- S5 (`klang.md` Abschnitt 5, ohne `integral`) gebaut: Rückbezüge in Blöcken und zwischen Definitionen (`Au::Rec`, vorläufiger Verweis bis der Wert fertig ist), `delay` mit Rückbezug im Eingang wird zur Kreis-Verzögerung (`DelayLoop`: Ausgang aus dem Zustand, Eingang am Schrittende geschrieben, mindestens ein Abtastwert); Prüfer: Rückbezug im Eingang von `delay`/`integral` gilt als Signal der Einheit von `start:` (sonst ohne Einheit), danach Gegenprüfung mit Meldung. Wächter: Zustand über 1000 stoppt die Stimme, Laufzeitmeldung über `musika_eval::audio::take_notes()` (noch nirgends in der Oberfläche angezeigt). Meldung für Kreise durch `play` ("feedback cannot pass through `play`") fehlt. `comb` in der Bibliothek, `phaser` eingebaut (Allpass-Kette, Tiefe als Gesamtspanne). Runaway nur über Verzögerungs-Eingänge geprüft; NaN in Knoten wird still zu 0.
- S6 (`klang.md` Abschnitt 4/5, `integral`) gebaut: `integral(in, start: 0)` als Zustandsknoten (Ausgang aus dem Zustand, Fortschreiben am Schrittende in Schreibreihenfolge, reine Rechenknoten dazwischen neu gerechnet = halbimplizites Euler); Graphen mit `integral` rechnen ganz überabgetastet (live 4, Export/CLI-`render` 16; Ausgang als Mittel der Teilschritte, Außeneingänge gehalten statt linear geführt, Filter rechnen mit der erhöhten Rate). Prüfer: Einheit = Einheit von `in` mal Sekunde, `start:` muss passen, Rückbezug gilt als Zahl ohne Einheit, nur der eigene Rückbezug eines Integrals mit `start:` nimmt dessen Einheit. Wächter: Zustand eines Integrals über 1e6 (nicht 1000: Stück 7 startet mit w bis 1382), Verzögerungseingang über 1000, nicht endlich. Laufzeitmeldungen: `audio::take_notes()` (prozessweit), die App zeigt die erste in der Statuszeile, die CLI schreibt `Note:`. Review #54: Prüfer lässt Annahmen nur zu, wenn der Rückbezug über ein `delay`/`integral` läuft, das nach dem Ziel betreten wurde; `phaser(depth:)` als Intervall. Offen: Meldung ohne Name der Definition, `dead` stoppt die Stimme/Spur für immer statt nur den Verbund zu leeren, `has_rec` macht jedes `delay` im selben Graphen wie ein Rückbezug zum Kreis, Kreis durch `play` ohne eigene Meldung, `comb` prüft `feedback` nicht.
- Pegelrechnen nach klang.md Abschnitt 3 (Konzept-Entscheidung 2026-12-23) gebaut: `Zahl * Pegel` skaliert (Dim und Auswerter), `Pegel / Pegel` ist eine Zahl, `Pegel * Pegel` Fehler; `gain(in, level)` (Zahl, Signal, Liste, Spur) und `to_db(x)`; Pegel als Faktor-Eingang (`feedback:`, `size:`...) meldet "amplify with `gain(...)`". Lücke: `sound * -6 dB` wird im Prüfer nicht abgelehnt (ein Signal ist von einer Zahl nicht zu unterscheiden), sondern ergibt ein Signal von Pegeln; bei Spuren meldet der Auswerter den Fehler. Feldname `gain` ist jetzt eingebaut (Umbenennen-Test nutzt `volume`).
- S6 Review-Fixes: Überabtastung nur im Verbund (Zustandsknoten und was zwischen ihnen und den Schreibstellen liegt); Vorderes rechnet einmal je Abtastwert (gehalten), Nachfolgendes nach dem Herunterteilen, Rauschen bleibt gleich laut. Wächter nach der neuen Regel in `klang.md`: nicht endlich oder Zustand über 1e9 bricht ab, ein Ausgang über 8 verlässt den Verbund nicht (geprüft am Ausgang der Stimme, nicht je Teilschritt und nicht für Zwischenwerte mit Einheit), 5 ms Ausblende ab dem letzten gültigen Wert, danach Stille der Stimme (nicht nur des Verbunds; bei Spureffekten schweigt der Rest der Spur). Senken: erst alle `delay`, dann die Integrale nach Knotenfolge. App: Laufzeitmeldungen in `App::notes` bis zur nächsten Rechnung, getrennte Zeile in Warnfarbe (ohne eigenen GUI-Test). Offen: `integral` ist mono (nur linker Kanal fortgeschrieben), Außeneingänge gehalten statt linear geführt, Export teilt per Mittel statt Halbbandfilter, Meldungen ohne Namen der Definition, Stück 7 Ausschlag bis 1.8 weil die Spannung nachlässt (die Spec nennt "rund 1" für den ungedämpften Schwinger, der hält 1.0).
- PR 55 Review-Fixes: Wurzeln des Verbunds sind alle Schreibziele (`delay` und `integral`), damit ein `delay`-Kreis neben einem `integral` nicht je Teilschritt beschrieben wird; Wächter über 8 je Teilschritt an den Ausgängen des Verbunds (nur dort, wo Klang gelesen wird, nicht als Frequenz/Zeit/Güte; Lücke: ein Zwischenwert mit Einheit, der außen als Klangeingang in `*`/`+` dient, zählt mit); nach der 5-ms-Ausblende rechnet die Stimme mit leeren Zuständen weiter (`start:` wird neu gelesen), die Meldung kommt einmal; `output = x * -6 dB` und namenlose Klangzeilen mit Pegel sind Prüferfehler mit `gain`-Hinweis. Offen: `max_delay_samples` rechnet Puffer außerhalb des Verbunds mit `os` zu lang, `to_db` auf Listen scheitert erst im Auswerter, Meldungen ohne Namen der Definition, kein Bildtest der Warnzeile, Schreibreihenfolge der Integrale nach Knotenfolge statt Quelltext. Hinweis an den Konzept-Thread: Stück 7 schwingt bis Ausschlag 1.8, weil die Spannung nachlässt (Energieerhaltung); "rund 1" gilt für den ungedämpften Schwinger.
- S7 (`klang.md` Abschnitt 7) gebaut: Klangzellen (Spur, Klangsignal, Paar) zeigen die Tabs scope (20 ms, auf steigenden Nulldurchgang gerastet) und spectrum (4096 Abtastwerte, Hann, 240 Spalten logarithmisch 20 Hz bis 20 kHz, dB, 0 dB = Sinus mit Spitze 1) um die Abspielmarke; gerechnet wird beim Zeichnen (`Interp::sound_window` ab dem Taktbeginn, Zwischenspeicher je Zelle/Tab auf 1/32 Takt) im Oberflächenthread, bei schweren Zellen kann das ruckeln. Gilt auch für den Teilausdruck unter der Marke; Knopf "listen to this part" rechnet ihn als eigene Definition `heard_part` (nur Ausdrücke ohne Funktionsparameter/Blockvariablen). Offen: Rechnen im Hintergrund, Pegelanzeige, Wellenform bei Stille zeigt nur die Mittellinie.
- S7 Review-Fixes: die Sonde rechnet je Zelle einmal pro Takt (Vorlauf ein Takt, `Interp::sound_buffer`) und schneidet Scope/Spektrum daraus; Scope-Maßstab ±max(1, Spitze) mit beschrifteten ±1-Linien; dB-Linien beschriftet; schmale Spektrumspalten interpolieren in dB; `heard_part` bekommt einen freien Namen und die Statuszeile sagt, wenn der Teilausdruck nicht allein hörbar ist. Lücke: Klangsignale (`Value::Audio`) starten in der Sonde mit leeren Zuständen (`integral`/`delay` laufen nicht über Takte durch), außer dem einen Vorlauftakt.
- V1 bis V4 (Verlässlichkeit, `klang.md` Abschnitt 10): (V1) eigene Namen schlagen Notennamen im Auflöser (`AK::Note` trägt den Wortlaut, `is_bound` prüft Eingänge, lokale Namen, Definitionen; gilt auch in Musterzeichenketten). Der Hinweis an der Definition ("`f0` is also the note F0") fehlt: es gibt noch keinen Kanal für Hinweise ohne Fehler. (V2) Ursache war `au_of` für Steuersignale (`Value::Sig`): Einheit immer "ohne Einheit"; jetzt aus einem Probewert (`sig_dim`). Neuer Kreuztest in kreuz.rs über Operanden (feste Werte, Steuersignale, Klang mal Einheit) und `+ - * /`; er prüft nur, ob Prüfer-Annahmen sich rechnen lassen und die Einheit im Typ vorkommt, nicht die Werte. (V3) `limit()` in audio.rs und `lim()` in interp.rs begrenzen und melden einmal je Art (nicht je Definition: Meldungen kennen die Definition noch nicht): Filter (ab 0,01 Hz), Güte, Pan, Rückkopplungen, Oszillatorfrequenz, Echo/Delay/Chorus-Zeiten, Glättungszeit, `grid`-Anteil. Nicht erfasst: Stimmenzahl-Grenzen, Euklid `n`, Rechteckbreite. `smooth(in, time, start?)`. (V4) `noise(color?, seed?)`: ohne `seed` Strom aus Knotennummer der Aufrufstelle und Stimmenbeginn, mit `seed` unabhängig von der Stimme; `color` wird weiterhin nicht ausgewertet. `wander(rate, seed?)`: Zufallswerte im Abstand 1/rate, zwischen ihnen Hermite mit Steigung null (bleibt sicher in -1 bis 1, aber nicht "kubisch glatt" im Sinn von Catmull-Rom). Die Knotennummern ändern sich, wenn der Text davor sich ändert (Strom ist "feste Funktion der Textstelle" nur bei gleichem Text davor).
- PR 57 Review: Grenzmeldungen kosten nur beim ersten Mal (Bitmaske `REPORTED`, Schlüsselliste `LIMIT_KEYS`, `take_notes` setzt sie zurück); Zufallsstrom ohne `seed` aus Name der Definition, Nummer unter gleichnamigen und laufender Nummer der Stelle (`noise_sites`), also stabil gegen neue Zeilen davor; `wander` ohne `rate` = 1 Hz; `smooth(..., 0 ms)` meldet nichts. Offen (P2): Funktion mit `noise` im Rumpf liefert bei mehreren Aufrufen denselben Strom (Stelle ist die im Rumpf), Meldungen global statt je Definition, weitere stille Grenzen (mix, Rechteckbreite, Hallgröße, Stimmenzahl), `sig_dim` statt mitgeführter Einheit, Kreuztest für Ereignisse und Nicht-Klang-Ergebnisse, Einfärbung gebundener Notennamen ungeprüft.
