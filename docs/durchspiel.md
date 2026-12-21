# Musika – Durchspiel des Konzepts (Runde 1)

Stand: 2026-12-20. Prüft `konzept.md` (Entwurf 2) an Anwendungsfällen.
Ergebnis je Schritt: ✔ hält, ⚠ Lücke mit Lösung, ✖ offen.

## Vorab: Auswertung pro Note

Problem: Ein Synth braucht je Note eine eigene Hüllkurve und Stimme.

Lösung ohne neuen Begriff:
- Eine Kette mit offenem Eingang ist eine **Funktion** und darf in einem Feld stehen.
- `spielen(noten, stimme)` wertet `stimme` für jedes Ereignis einzeln aus und summiert.
  Mehrstimmigkeit ergibt sich von selbst.
- In der Stimme läuft die Zeit ab Notenbeginn. Die Werte der Note sind als Namen
  verfügbar (`tonhöhe`, `stärke`, `dauer`).
- Eine Hüllkurve ist damit nur eine Kurve in Notenzeit, kein eigener Begriff.
- Effekte in der Stimme wirken pro Note, Effekte dahinter auf die Summe.
- Kosten: Das Typsystem bekommt Funktionstypen (`Note → Amplitude`).
- Nebenwirkung: Der zweite offene Punkt (eigene Funktionen) ist damit erledigt:
  Eine benannte Kette mit offenem Eingang ist eine eigene Funktion.

## Fall 1: Einsteiger baut ein Stück mit 32 Takten

| # | Schritt | Befund |
|---|---------|--------|
| 1 | Neue Spur, Kacheln `1 3 5 3` eintragen, Ton kommt | ⚠ Typkette verlangt Stufe → Tonhöhe → Klang. Einsteiger darf das nicht selbst bauen müssen. **Lösung:** neue Spur entsteht aus Vorlage `Anordnung → Tonart → Synth`. |
| 2 | Eintrag auf 4 Takte ziehen, Muster wiederholt sich | ⚠ Was passiert, wenn eine Quelle kürzer ist als ihr Platz? **Lösung:** jede Quelle hat eine natürliche Länge und eine Danach-Regel (wiederholen, halten, still). |
| 3 | Akkordfolge I–V–vi–IV über 4 Takte als `akkord` | ⚠ Kacheln brauchen eine Gesamtlänge. **Lösung:** dieselbe natürliche Länge wie in 2, Vorgabe 1 Takt. |
| 4 | Bass folgt dem Akkord | ⚠ `akkord` ist eine Ereignisfolge, das Feld will "welcher Akkord gilt gerade". **Lösung:** Ereignisse → stetig geschieht automatisch durch Halten. Umgekehrt weiter nur per Funktion. |
| 5 | Akkord gilt in Songzeit, das Motiv im Eintrag startet aber bei null | ⚠ Wichtigster Fund: Es fehlte eine Zeitregel. **Lösung:** Namen meinen Songzeit. Nur Behälter (Anordnung, Kachel, Note) starten ihren Inhalt neu. |
| 6 | Vierte Wiederholung des Motivs endet anders | ⚠ Wo bearbeitet man `motiv_2 = motiv \| ersetzen`? **Lösung:** der untere Bereich zeigt die Kette des gewählten Verlaufs, nicht nur von Spuren. Geste "Abwandeln" am Eintrag. |
| 7 | Einzelne Note der Ableitung ändern | ⚠ Auf welche Note zeigt die Änderung, wenn sich das Motiv ändert? (Entspricht dem Topological-Naming-Problem im CAD.) **Lösung:** Elemente von Quellen (Kacheln, Piano-Roll-Noten) haben stabile interne IDs; eine Ausnahme hängt an der ID und übersteht Einfügen und Verschieben. Wird das Element gelöscht, wird die Ausnahme als verwaist markiert. Nur für *berechnete* Noten ohne eigenes Quellelement (bestimmter Durchlauf, Arpeggio, Zufall) gilt `ersetzen(bereich, durch)` per Zeitbereich. |
| 8 | Schlagzeug: Kick, Snare, Hi-Hat | ⚠ Schläge sind keine Stufen. **Lösung:** Kacheln dürfen Namen enthalten, also Samples direkt platzieren. Kachel-Editor und Anordnung sind dieselbe Familie "Behälter". ✖ Anschlagstärke je Schlag noch offen. |
| 9 | Jeder vierte Takt ein Fill | ✔ Kartenstapel mit `groove, groove, groove, fill`. |
| 10 | Filterfahrt in Takt 13–16 | ⚠ Eine Kurve im Feld liefe über den ganzen Song. **Lösung:** ein Feld lässt sich als Zeile unter der Spur öffnen und ist dann eine Anordnung aus Kurvenstücken. Stücke sind benennbar, die Fahrt also wiederverwendbar. |
| 11 | Nachträglich Tonart und Akkordfolge ändern | ✔ Alles folgt. |
| 12 | Refrain über mehrere Spuren wiederverwenden | ✖ Das Modell erlaubt es (Abschnitt = Mischung von Spuren, Song = Anordnung von Abschnitten, wie Unterbaugruppen), aber die Bedienung einer Timeline in der Timeline ist nicht entworfen. Vorschlag: nach Version 1. |

## Fall 2: Fortgeschritten

| # | Schritt | Befund |
|---|---------|--------|
| 1 | Zwei Spuren spielen `motiv`, eine mit `tempo(1.5)` | ✔ |
| 2 | Tempofaktor als Kurve | ✔ Kurve im Feld, Zeitregel aus Fall 1 trägt. |
| 3 | Filter pro Note per Pattern (`mit(noten, grenze: Kacheln)`) | ✔ Wert reist mit der Note und ist in der Stimme ein Name. |
| 4 | Hall nur auf jeder vierten Note | ⚠ In der Stimme bräuchte jede Note einen eigenen Hall, das ist teuer und schneidet den Nachklang ab. **Grenze V1:** Effekte mit Nachklang nur hinter `spielen`, dort per Pattern in Songzeit steuerbar. Bei gedehnten Clips kann das auseinanderlaufen. |
| 5 | Gleiten zwischen Noten (Glide) | ✖ Stimmen sind unabhängig, Gleiten ist so nicht ausdrückbar. Später. |

## Fazit

Die vier Begriffe halten. Nötig waren drei Präzisierungen (jetzt in `konzept.md`):

1. **Behälter**: Anordnung und Kacheln platzieren feste Werte oder Verläufe.
2. **Zeitregel**: Namen meinen Songzeit, Behälter starten neu.
3. **Funktionen als Werte**: Kette mit offenem Eingang, Grundlage für `spielen`.

Offen bleiben: Anschlagstärke beim Schlagzeug, Abschnitte über mehrere Spuren,
Nachklang-Effekte pro Note, Gleiten.

---

# Runde 2: Songstruktur mit wiederverwendetem Refrain

Fall: Intro – Strophe – Refrain – Strophe – Refrain (abgewandelt). Drei Spuren: Bass, Melodie, Schlagzeug.
Ändert man den Refrain, ändern sich beide. Der Refrain lässt sich als Ganzes verschieben.

## Verworfen: Abschnitt als fertiger Klang

`refrain = mischen(bass | synth, melodie | synth, drums)`, Song = Anordnung solcher Abschnitte.
Scheitert dreifach: Instrumentketten liegen in jedem Abschnitt doppelt, Nachklang wird an der
Abschnittsgrenze abgeschnitten, und es gibt keinen einen Ort für "Lautstärke Bass im ganzen Song".

## Gewählt: Abschnitt als Bündel von Mustern

- **Bündel** = mehrere benannte Werte zusammen, Zugriff per Punkt. Das gab es schon:
  eine Note ist ein Bündel (`tonhöhe`, `stärke`, `dauer`). Jetzt wird es allgemein.
- Ein Abschnitt ist ein Bündel mit einem Feld je Spur: `refrain = { bass, melodie, drums, akkord }`.
- `ablauf` ist eine Anordnung von Abschnitten (die Songform).
- Jede Spur behält *eine* Kette über den ganzen Song und liest ihr Feld: `ablauf.bass | Tonart | Synth | Hall`.
- Entspricht den Patterns von FL Studio (ein Pattern enthält Noten für mehrere Instrumente),
  nur mit Verweisen und Typen.

| # | Schritt | Befund |
|---|---------|--------|
| 1 | Refrain zweimal im Ablauf platzieren, einmal ändern | ✔ Ein Eintrag, ein Name. |
| 2 | Nachklang über Abschnittsgrenzen, Mischpult je Spur | ✔ Effekte sitzen in der Spurkette in Songzeit. |
| 3 | Intro hat keinen Bass | ✔ Fehlendes Feld heißt Stille. Felder sind optional, aber typgeprüft. |
| 4 | Akkordfolge gehört zum Abschnitt | ⚠ Korrektur zu Runde 1: `akkord` ist nicht mehr eigenständig, sondern `ablauf.akkord`. Ebenso kann `tonart` aus dem Abschnitt kommen (Tonartwechsel im letzten Refrain wandert mit). |
| 5 | Zweiter Refrain abgewandelt (Melodie höher) | ✔ `refrain_2 = refrain` mit überschriebenem Feld `melodie`. Gleiche Mechanik wie Ausnahmen per ID. |
| 6 | Abschnitt bearbeiten | ⚠ Bedienung nötig: Doppelklick öffnet den Abschnitt, die Timeline zeigt dann nur ihn, Zeilen sind seine Felder. Pfadleiste "Song › Refrain". Derselbe Editor auf beiden Ebenen. |
| 7 | Gemeinsam oder nur hier ändern? | ⚠ Klassische Verwechslungsgefahr. **Regel:** Beim Bearbeiten leuchten alle Verwendungen auf. "Nur hier ändern" ist die Geste Abwandeln. |
| 8 | Abschnitt allein anhören | ✔ Im geöffneten Abschnitt spielt nur er, in Schleife. |
| 9 | Übergangseffekt, der über eine Grenze reicht | ⚠ Spur braucht freie Einträge neben dem Ablauf. **Lösung:** Spurzeile hat zwei Lagen, Abschnittsinhalt (blass) und freie Einträge. Intern `stapeln`. |
| 10 | Filterfahrt gehört zum Ende der Strophe | ✔ Ein Kartenfeld kann "in den Abschnitt gelegt" werden und liest dann `ablauf.<feld>`. ⚠ Namen dafür automatisch vergeben. |
| 11 | Spur umbenennen | ✔ Felder hängen intern an IDs. |
| 12 | Einsteiger ohne Abschnitte | ⚠ Zwei Wege zu arrangieren sind einer zu viel. **Lösung:** Start ohne Ablauf mit freien Einträgen. Später "Abschnitt aus Auswahl bilden" als Umbau (wie Unterbaugruppe erstellen). |
| 13 | Abschnitte in Abschnitten (Refrain = A A B A) | ✔ Fällt aus dem Modell, keine eigene Bedienung nötig außer der Pfadleiste. |

## Nebenfund: Schlagzeug gelöst

Ein Ereignis ist ein Bündel `{ wert, stärke, dauer }`. Bei Melodien ist `wert` eine Stufe,
beim Schlagzeug ein Klang (Sample). Beide laufen durch dasselbe `spielen`.
Die Anschlagstärke ist damit für beide gleich vorhanden (im Kachel-Editor als zweite Eigenschaft der Kachel).
Ersetzt den Vorschlag aus Runde 1, Samples direkt in Kacheln zu platzieren.

## Fazit Runde 2

Der Kern hält erneut. Neu ist ein Typ, kein Begriff: das **Bündel**. Es erklärt Noten,
Schlagzeug und Abschnitte mit einer Mechanik.
Kosten: Typsystem braucht Bündel mit optionalen Feldern; Behälter reichen den Feldzugriff durch.

Offen: Nachklang-Effekte pro Note, Gleiten, Bedienung von Tonart/Akkord im Detail, Einsummen.

---

# Runde 3: Allererster Start

Fall: Programm zum ersten Mal offen, in fünf Minuten soll etwas klingen.

| # | Schritt | Befund |
|---|---------|--------|
| 1 | Programm startet | ⚠ Leere Fläche schreckt ab. **Lösung:** Startprojekt mit einer Spur und einem Eintrag mit vier Kacheln. Leertaste spielt sofort. |
| 2 | Eintrag anklicken | ⚠ Unten konkurrieren Spurkette und Kette des Eintrags. **Lösung:** immer die Spurkette; die erste Karte (Quelle) klappt die Kette des gewählten Eintrags in sich auf. Darunter der Editor der gewählten Karte. |
| 3 | Kachel anklicken, Ziffer tippen | ✔ Klingt sofort (nahtlose Änderung). Ergänzung: Klick auf eine Kachel spielt sie an. |
| 4 | Anderer Klang | ⚠ Der Synth ist innen ein `spielen` mit Stimmenkette, das darf man nicht sehen müssen. **Lösung:** eine eigene Funktion hat *benannte offene Eingänge mit Vorgaben*. Die Karte zeigt nur diese (Fassade), "Öffnen" zeigt das Innere. Klangvorlagen sind solche Funktionen. |
| 5 | Schlagzeugspur | ⚠ Kachel-Editor sollte sich wie ein Lauflicht anfühlen. **Lösung:** eine Zeile kann einen festen Wert haben (Kick), Klick schaltet die Kachel nur an und aus. |
| 6 | Filter soll sich bewegen | ✔ Kurve im Feld, natürliche Länge 1 Takt, wiederholt sich. Fund: ein langsamer `oszillator` ist ein LFO, es braucht dafür nichts Eigenes. ⚠ Sinus liefert −1..1, das Feld will Hertz. **Lösung:** erhält ein Feld mit Einheit einen einheitenlosen Verlauf, zeigt es "von–bis" und rechnet um. |
| 7 | Etwas Benutztes löschen | ⚠ **Regel:** Nachfrage; Verwendungen werden rot als "fehlt" markiert, nichts verschwindet still. |
| 8 | Rückgängig | ⚠ Fehlte bisher ganz. Folgt billig aus dem Modell: Das Projekt ist eine unveränderliche Beschreibung, jeder Schritt ein neuer Stand. Unbegrenztes Rückgängig, und derselbe Mechanismus liefert den nahtlosen Tausch bei laufender Wiedergabe. |

# Runde 4: Tonart und Akkord

| # | Thema | Befund |
|---|-------|--------|
| 1 | Tonart | Typ aus Grundton und Skala (Dur, Moll, Pentatonik ...). `tonart` ist ein Feld im Transport, fest als Vorgabe; als Zeile geöffnet wird es eine Anordnung (Tonartwechsel). ✔ Gleiche Mechanik wie Reglerfahrten. |
| 2 | Stufe | Ganze Zahl, 1 = Grundton, durchlaufend (8 = Oktave höher bei sieben Tönen, 0 und negativ darunter). Optionale Versetzung ♯/♭ für Töne außerhalb der Skala. Oktavlage ist ein Eingang der Karte Tonart. |
| 3 | Akkord | Typ aus Grundstufe, Bauart, Umkehrung. Bauart folgt als Vorgabe aus der Skala, man tippt nur `1 5 6 4`. Eingabe im normalen Kachel-Editor. |
| 4 | Stufe relativ zum Akkord | ⚠ Zwei sinnvolle Lesarten. **Lösung:** Eingang `bezug` der Karte Tonart mit drei Werten: Tonart, Akkord (Skalenstufen ab Akkordgrundton, "1 3 5" bleibt gültig), Akkordtöne (1 2 3 = Grundton, Terz, Quinte). |
| 5 | Akkord fehlt | ✔ Klartextfehler "kein Akkord festgelegt" mit Knopf "Akkordzeile anlegen". |
| 6 | Akkorde selbst spielen | ✔ `akkord \| töne` liefert gleichzeitige Stufen, eine Flächenspur spielt damit direkt die Akkordfolge. |

# Runde 5: Melodie einsummen

Kette: `aufnahme | tonhöhe_erkennen | einrasten(tonart, raster)` ergibt Ereignisse mit Stufen.

| # | Schritt | Befund |
|---|---------|--------|
| 1 | Aufnehmen zum Metronom | ✔ Aufnahme ist eine Sample-Quelle im Projekt. |
| 2 | Raster, Empfindlichkeit, Tonart nachträglich ändern | ✔ Großer Gewinn des Modells: Die Aufnahme bleibt, die Erkennung ist nur eine Funktion. |
| 3 | Einzelne erkannte Noten von Hand ändern | ⚠ Erkannte Noten sind berechnet und haben keine stabilen IDs. **Lösung:** hier ist "Übernehmen" (einfrieren zur Piano Roll) der normale letzte Schritt. |
| 4 | Tempo später ändern | ⚠ Aufnahmen leben in Sekunden, Noten in Takten. **Regel:** jede Aufnahme merkt sich ihr Aufnahmetempo. |
| 5 | Allgemeiner Fund | ✖ Grenze: Samples dem Tempo anpassen ohne Tonhöhenänderung (Time-Stretching) ist nicht in Version 1. Einzelschläge sind nicht betroffen. |
| 6 | Technik | Braucht Mikrofoneingang und Latenzausgleich, nur einstimmig. Spät einplanen. |

# Runde 6: Die zwei alten Grenzfälle

| Fall | Befund |
|------|--------|
| Hall nur auf jeder vierten Note | ✔ Lösbar ohne Neues: Muster vor dem Spielen teilen. `a = noten \| wo(maske)`, `b = noten \| wo(nicht maske)`, beide durch dieselbe benannte Klangfunktion, nur `a` durch den Hall, dann mischen. Die Maske liegt in Clipzeit, läuft also auch bei gedehnten Clips nicht auseinander. |
| Gleiten zwischen Noten | ✔ Lösbar ohne Neues: einstimmiger Klang ohne `spielen`. Die Tonhöhe wird gehalten (automatische Umwandlung) und mit `gleiten` geglättet, die Hüllkurve mit `neu_starten(kurve, bei: noten)` je Note ausgelöst. Wird eine fertige Vorlage "Mono-Synth". |

# Gesamtfazit nach sechs Runden

- Kern unverändert: Verlauf, Quelle, Funktion, Name. Dazu drei Regeln und der Typ Bündel.
- Alle Funde waren Präzisierungen oder Bedienfragen, kein Fall hat den Kern gesprengt.
- Verbleibende echte Grenze in Version 1: Time-Stretching von Samples.

---

# Runde 7: Schlagzeug (nach dem MVP)

Anlass: Schlagzeug nutzt keine Tonhöhe. Wie passt es in Typen und Bedienung?

Verworfen:
- *Klang direkt in der Kachel* (Stand Runde 2): Muster hängen dann an konkreten Klängen, ein Kit-Tausch
  müsste jedes Muster anfassen. Nicht parametrisch.
- *Je Instrument eine eigene Spur*: sauber typisiert, aber ein Groove zerfällt in viele Teile und
  passt nicht als ein Feld in einen Abschnitt.

Gewählt: Rolle im Muster, Kit als Kontext (wie Stufe und Tonart).

| # | Schritt | Befund |
|---|---------|--------|
| 1 | Neue Schlagzeugspur, vier Kicks setzen | ✔ Vorlage `Anordnung → Schlagzeug`. Typ `Ereignisse<Schlag>`, keine Tonhöhe nötig. |
| 2 | Schlagzeugmuster versehentlich in einen Synth stecken | ✔ Typfehler in Klartext: Synth erwartet Tonhöhen, bekommt Schläge. |
| 3 | Anderes Kit wählen | ✔ Ein Feld, alle Muster klingen neu. |
| 4 | Kick tiefer stimmen | ✔ Kit-Karte aufklappen, Eingang des Klangs ändern. Gilt als Überschreibung im Kit. |
| 5 | Hi-Hat-Wirbel am Taktende | ✔ Kachel unterteilen. |
| 6 | Drei gegen vier | ✔ Zeilen mit verschiedener Schrittzahl. |
| 7 | Fill in jedem vierten Takt | ✔ Kartenstapel; laut Befund 1 zählen alle Stapel gemeinsam, hier erwünscht. |
| 8 | Akzente | ✔ Stärke je Kachel. |
| 9 | Hall nur auf der Snare | ⚠ Alle Rollen werden in `schlagzeug` summiert. Wege: `wo(rolle)` teilen und getrennt weiterführen (Runde 6), später Einzelausgänge. Für den Anfang hinnehmbar. |
| 10 | Rolle fehlt im neuen Kit | ✔ Diagnose an der Kachel, Stille statt falschem Klang. Mitgelieferte Kits teilen einen festen Satz Rollen. |
| 11 | Offene Hi-Hat soll von geschlossener beendet werden | ✖ Abwürgen braucht Wissen über Nachbar-Ereignisse. Später. |
| 12 | Schlagzeug als Feld im Abschnitt | ✔ Ein Muster, ein Feld. |

Fazit: Kein neuer Begriff. Zwei Inhaltstypen (Schlag, Klang) und das Kit als Bündel von Klängen.
Das Kit verhält sich wie die Tonart, also greift dieselbe Regel für Vorgaben und lokales Überschreiben.

---

# Runde 8: Schlagzeug über Listen (ersetzt Runde 7)

Einwand von Quentin: Ein eigener Typ "Schlag" ist unelegant. Ein Muster ist nur eine Zahlenfolge
mit Zeitbezug und soll als Index in die Klänge eines Kits dienen, damit dasselbe Muster überall verwendbar ist.

Ergebnis: Der Einwand führt weiter als gedacht. Auch die Tonart ist nur eine Liste, in die ein Muster zeigt.
Stufe, Schlag, Tonart, Kit und Akkord fallen als eigene Typen weg; es bleiben Zahl, Liste und `wählen`.

| # | Schritt | Befund |
|---|---------|--------|
| 1 | Dasselbe Muster als Melodie und als Schlagzeug | ✔ Zwei Ketten, zwei Listen, ein Name. |
| 2 | Klänge umsortieren ("1 → 3") | ✔ Liste von Zahlen dazwischen: `wählen(aus: [3 1 2])`. Dieselbe Funktion. |
| 3 | Transponieren | ✔ Wird Addieren. Eine Funktion weniger. |
| 4 | Bass folgt dem Akkord | ✔ Aus der Akkordliste wählen statt aus der Tonart. Der Modus "Bezug" entfällt. |
| 5 | Zahl größer als die Liste | ✔ Fortsetzungsregel der Liste: Kit wiederholt, Tonleiter geht eine Oktave höher. |
| 6 | Typsicherheit | ✔ Bleibt hinter dem `wählen`: Synth verlangt Tonhöhen, `spielen` verlangt Klänge. |
| 7 | Editor weiß nicht mehr, was das Muster bedeutet | ⚠ Beschriftung kommt aus der Liste am Ende der Kette. Wird ein Muster mehrfach verwendet, gilt die Kette, aus der heraus es geöffnet wurde. |
| 8 | Töne außerhalb der Tonleiter | ✖ Offen: zweites Feld am Ereignis oder chromatische Liste. |
| 9 | Hall nur auf der Snare, Abwürgen der Hi-Hat | wie Runde 7, unverändert offen. |
