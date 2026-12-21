# Musika – Konzept (Entwurf 5)

Stand: 2026-12-21. Ersetzt Entwurf 4. Anwendungsfälle in `durchspiel.md`, Bedienung in `oberflaeche.md`,
Rückmeldungen aus dem Prototypen in `befunde.md`.

## Leitbild

Musika ist eine **Programmiersprache für Musik mit grafischem Editor**, kein Nachbau einer DAW.
Die Sprache ist klein, typisiert und allgemein; die Oberfläche macht sie einsteigerfreundlich.
Onshape statt Blender: alles bleibt parametrisch und nachträglich änderbar.

Schwerpunkt ist **Klangerzeugung und Effekte**, sehr tief steuerbar. Aufnahmen (WAV) sind nutzbar,
aber wie importierte STEP-Geometrie: verwendbar, nicht von innen bearbeitbar.

## Die Sprache

### Vier Begriffe
1. **Verlauf** – typisierte Funktion der Zeit. Melodie, Reglerwert, Tempo, Tonsignal: alles Verläufe.
2. **Quelle** – von Hand gemachter Wert mit Editor: Zahl, Kurve, Kacheln, Piano Roll, Anordnung, Liste, Aufnahme.
3. **Funktion** – nimmt Werte, liefert einen Wert. Jeder Eingang nimmt selbst einen Verlauf.
4. **Name** – jeder Wert und jede Funktion kann benannt und überall verwendet werden.

Ein Stück ist eine Menge benannter Ausdrücke.

```
motiv  = Kacheln [1 3 5 <4 6>]                       # nur Zahlen mit Zeitbezug
melodie = motiv | wählen(aus: tonart) | synth()
trommel = motiv | wählen(aus: kit)    | spielen()    # dasselbe Muster, andere Liste
bass    = motiv - 7 | wählen(aus: tonart) | synth(welle: säge)
```

(Schreibweise zur Erklärung und für Tests. Bedient wird grafisch.)

### Muster sind allgemein
Ein Muster ist eine Folge von **Zahlen mit Zeitbezug**, sonst nichts. Es weiß nicht, ob es
eine Melodie oder ein Schlagzeug ist. Bedeutung entsteht erst durch die Funktion, die es verwendet.
Je allgemeiner die Muster, desto mächtiger das Werkzeug: Jede Musterfunktion (umkehren, dehnen,
rechnen, ersetzen) gilt für alles.

### Listen und Indizieren
- **Liste<T>** – Werte nach Nummer, gezählt ab 1. Mit Fortsetzungsregel für Nummern außerhalb:
  *wiederholen* (Kit), *versetzt wiederholen* (Tonleiter: je Umlauf eine Oktave), *begrenzen*.
  Eine Liste ist für die Nummer, was ein Verlauf für die Zeit ist.
- **`wählen(muster, aus: Liste<T>)`** macht aus Zahlen Werte vom Typ T. Das ist die eine Funktion,
  die Mustern Bedeutung gibt.

| Liste | Elemente | ergibt |
|---|---|---|
| Tonart (`skala(grundton, art)`) | Tonhöhen | Melodie |
| Akkord | Tonhöhen | Akkordtöne, Arpeggio |
| Kit | Klänge | Schlagzeug |
| Liste von Zahlen | Zahlen | Umsortieren ("1 → 3"), Reglerwerte |
| Liste von Mustern | Muster | Mustervarianten wählen |

Folgen:
- Kein eigener Typ für Stufe, Schlag, Tonart, Kit oder Akkord. Es gibt Zahlen und Listen.
- Transponieren ist Addieren (`motiv + 2`), auch für Schlagzeug.
- "Bezug Akkord" ist kein Modus mehr: man wählt aus der Akkordliste statt aus der Tonart.
- Ein Akkord ist selbst eine Auswahl aus der Tonart: `wählen([1 3 5] + n, aus: tonart)`.

### Drei Regeln
1. **Behälter platzieren.** Anordnung (freie Position) und Kacheln (teilen sich die Zeit) enthalten
   feste Werte oder Verläufe. Ein fester Wert im Behälter ist ein Ereignis.
2. **Zeit.** Namen meinen den Verlauf in Songzeit. Behälter, `spielen` und `neu_starten` starten
   ihren Inhalt bei null. Quellen haben eine natürliche Länge und eine Danach-Regel.
   Ein Eintrag beendet Noten an seinem Ende, der Ausklang läuft weiter; ebenso das Schleifenende.
   Zeit zählt in Takten als Bruchzahl.
3. **Funktionen als Werte.** Eine Kette mit offenen, benannten Eingängen ist eine Funktion.
   Nach außen zeigt sie ihre Eingänge (Fassade), innen lässt sie sich öffnen.

### Typen
Typ = **Inhalt** × **Zeitform**.

- Inhalt: Zahl[Einheit: Hz | s | Takte | dB | Anteil | Halbton | ohne], ganze Zahl, Tonhöhe, Amplitude,
  Klang, Liste<T>, Bündel, Funktion. Einheiten werden mitgerechnet.
- Zeitform: **fest**, **stetig**, **Ereignisse**. Fest passt überall. Das Tonsignal ist stetige Amplitude.
- **Bündel** = benannte Felder (struct). Ein Ereignis ist ein Bündel `{ wert, stärke, dauer, ... }`.
- **Klang** = Funktion Ereignis → Tonsignal (eine Stimme).
- Automatisch: fest → alles; Ereignisse → stetig durch Halten; einheitenlos → Einheit über "von–bis".
  Sonst nur über Funktionen.
- Die Typsicherheit sitzt hinter dem `wählen`: Ein Synth verlangt Tonhöhen, `spielen` verlangt Klänge.
  Das Zahlenmuster davor ist absichtlich frei.
- Eigener Typprüfer, läuft bei jeder Änderung. Fehler sind sichtbar, nichts verschwindet still.

## Klang (Schwerpunkt)

Ziel: maximale Kontrolle. Mittel: wenige Grundbausteine, und **jeder Eingang nimmt einen Verlauf,
ausgewertet je Abtastwert**.

- Grundbausteine: `oszillator`, `rauschen`, `filter` (mehrere Arten), `hüllkurve` (Kurve in Notenzeit),
  `verzerrer`, `verzögerung`, `hall`, Rechnen und Mischen.
- Was daraus ohne Zusatz folgt:
  - LFO = langsamer Oszillator an einem Eingang.
  - FM, AM, Ringmodulation, Filter-FM = Oszillator am Eingang eines anderen Bausteins.
  - Additive Synthese = `oszillator(obertöne: Liste<Zahl>)`.
  - Schlagzeugklänge = dieselben Bausteine (Kick: Oszillator mit fallender Frequenzkurve; Hi-Hat: gefiltertes Rauschen).
- `spielen(ereignisse, stimme)` wertet die Stimme je Ereignis in Notenzeit aus und summiert.
  Ist keine Stimme angegeben, bringt jedes Ereignis seinen eigenen Klang mit (Schlagzeug).
  `synth` ist `spielen` mit einer mitgelieferten, öffnbaren Stimme.
- Ein **Kit** ist eine Liste von Klängen. Mitgelieferte Kits sind berechnet, nicht aufgenommen,
  und damit vollständig öffnbar und verstellbar.
- Effekte in der Stimme wirken je Note, dahinter auf die Summe.
- Beschreibung statt Abtastung: Die Abtastrate existiert nur beim Rendern (Profile *Live*, *Export*).

### Aufnahmen (WAV)
- Eine Aufnahme ist ein Klang bzw. ein Tonsignal als Quelle. Sie lässt sich abspielen, schneiden,
  in der Tonhöhe versetzen (durch Umrechnen der Abspielgeschwindigkeit) und durch Effekte schicken.
- Sie lässt sich nicht öffnen: keine Obertöne, keine Hüllkurve zum Anfassen. Das ist die STEP-Geometrie.
- Eine Aufnahme kann Element einer Liste sein, also auch Teil eines Kits.
- **Brücke in die Synthese (später, begrenzt):** `spektrum(aufnahme)` misst die Obertonstärken eines
  gehaltenen Klangs und liefert eine Liste für `oszillator(obertöne: ...)`. Das überträgt die Klangfarbe,
  nicht den Verlauf. Eine vollständige Zerlegung in zeitveränderliche Teiltöne wäre ein eigenes
  Forschungsprojekt und versagt bei Schlägen und Geräuschen; sie ist nicht geplant.

## Songstruktur

- **Abschnitt** = Bündel mit einem Feld je Spur. `ablauf` = Anordnung von Abschnitten.
  Jede Spur hat eine Kette über den ganzen Song und liest ihr Feld (`ablauf.bass | ...`).
- Abwandlung = Abschnitt verwenden und Felder überschreiben. Abschnitte sind schachtelbar.
- Einstieg ohne Abschnitte; "Abschnitt aus Auswahl bilden" baut später um.

## Vorgaben und lokales Überschreiben (Vorschlag)

- `tonart` und `kit` sind globale **Vorgaben**: Der Eingang `aus` von `wählen` verweist darauf, wenn nichts gesetzt ist.
- Einträge, Abschnitte und Spuren können eine Vorgabe überschreiben. Sie geben ihren Ereignissen
  ein Feld mit; die Funktion nimmt das Feld des Ereignisses, sonst die globale Vorgabe.
- Reihenfolge: Eintrag vor Abschnitt vor Spur vor Projekt. Ein gesetzter Eingang gewinnt immer.
- `tempo` ist ausgenommen (Zeitachse des Songs).

## Ableiten und Ausnahmen

- Ableiten = Name + Funktionen (`motiv | umkehren`, `motiv + 2`).
- Ausnahme an handgemachten Elementen: hängt an der internen ID. Verwaiste Ausnahmen werden markiert.
- Ausnahme an berechneten Noten: `ersetzen(bereich, durch)`.
- Einfrieren = Ergebnis als neue Quelle übernehmen (Ausnahmefall).

## Identität: IDs, nie Namen

- Jede Definition, jeder Knoten, jede Kachel, jeder Eintrag und jeder Eingang einer eigenen Funktion
  hat eine interne ID. **Verweise speichern ausschließlich IDs.**
- Namen sind reine Beschriftung. Umbenennen ändert nie, worauf etwas zeigt; doppelte Namen sind erlaubt
  (Warnung, kein Fehler).
- Ausdrücke wie `schwung * 3` speichern die ID von `schwung` und zeigen den aktuellen Namen an.
  Die Textform löst Namen nur beim Eintippen oder Einlesen auf, danach gilt die ID.
- Im Code gilt das auch für Eingebautes: Eingänge und Funktionen über Typen (Enums, IDs), nicht über Zeichenketten.

## Eigenschaften, die aus der Sprache folgen

Parametrisch; unbegrenztes Rückgängig (Projekt ist unveränderliche Beschreibung); nahtlose Änderung
bei laufender Wiedergabe; reproduzierbarer Zufall; gute Vorgaben und Vorlagen für neue Spuren.

## Was es nicht gibt

Eigene Typen für Stufe, Schlag, Tonart, Kit, Akkord. Bedingungen/Löser, Node-Editor, Inspektor,
getrennte Konzepte für Variable, Clip, Automation, Instrument, Effekt, LFO, Hüllkurve, Transponieren.
VST-Plugins. Time-Stretching und Zerlegung von Aufnahmen.

## Offen

- Töne außerhalb der Tonleiter (♯/♭): als zweites Feld am Ereignis oder als eigene Liste (chromatisch)?
- Listen als gleichzeitige Werte (ein Eingang bekommt eine Liste und der Baustein vervielfacht sich,
  z. B. verstimmte Oszillatoren): mächtig, aber eigene Semantik. Entscheidung bei der Klangtiefe.
- Textform der Sprache: als Format für Tests und Beispiele sinnvoll, als Bedienweg nicht geplant.

## Reihenfolge der Umsetzung

1. **Erster Ton** (erledigt): Kern, Typprüfer, Kacheln, Synth, Wiedergabe, Rückgängig.
2. **Listen**: Muster als Zahlen, `wählen`, Tonart und Kit als Listen, `spielen` mit berechneten Klängen. Siehe `spec-listen.md`.
3. **Namen und Arbeitsbereiche**: jede Quelle benannt, Bereiche Muster / Klang / Song (siehe `oberflaeche.md`);
   Wert, Name, Kurve oder Kette in jedem Eingang; Rechnen mit Mustern. Das ist die Oberfläche der Sprache.
4. **Klangtiefe**: Stimme öffnen, Grundbausteine, Modulation je Abtastwert, Effekte, eigene Funktionen.
5. **Songstruktur**: Abschnitte, Ablauf, Vorgaben überschreiben.
6. **Aufnahmen**: WAV einbinden, Projektdatei, Export. Danach Einsummen.

## Rahmen

Rust, egui, Windows + Linux, CI für MSI und AppImage. Projektdatei binär, keine Rückwärtskompatibilität bis 1.0.
GUI-Umsetzung testet sich selbst.
