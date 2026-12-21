# Musika – Konzept (Entwurf 4)

Stand: 2026-12-20. Geprüft an sechs Anwendungsfällen, siehe `durchspiel.md`.
Bedienung siehe `oberflaeche.md`.

## Ziel

Musikproduktion über Muster, Mathematik und Beziehungen ("Essenz von Strudel"),
als einsteigerfreundliche GUI mit Timeline. Leitbild: Onshape statt Blender.
Alles Nötige ist eingebaut.

## Kern: vier Begriffe

1. **Verlauf** – typisierte Funktion der Zeit. Alles ist ein Verlauf:
   Melodie, Reglerwert, Tonart, Tempo, das Tonsignal.
2. **Quelle** – von Hand gemachter Verlauf mit eigenem Editor:
   Zahl, Kurve, Kacheln, Piano Roll, Sample/Aufnahme, Anordnung.
3. **Funktion** – nimmt Verläufe, liefert einen Verlauf. Jeder Eingang ist selbst ein Verlauf.
4. **Name** – jeder Verlauf und jede Funktion kann benannt und überall verwendet werden.

Ein Stück ist eine Menge benannter Ausdrücke aus Quellen und Funktionen.

```
motiv   = Kacheln [1 3 5 <4 6>]
schwung = Kurve ╱╲_╱
bass    = motiv | tonart(oktave: -1) | synth(welle: säge)
                | filter(grenze: schwung) | hall(anteil: 0.3)
```

(Schreibweise nur zur Erklärung. Bedient wird grafisch.)

## Drei Regeln

1. **Behälter platzieren.** Anordnung (freie Position) und Kacheln (teilen sich die Zeit)
   enthalten feste Werte oder Verläufe. Ein fester Wert im Behälter ist ein Ereignis.
   Behälter dienen für Noten, Schlagzeug, Clips, Reglerfahrten und den Songablauf.
2. **Zeit.** Namen sind global und meinen den Verlauf in Songzeit.
   Nur Behälter, `spielen` und `neu_starten` starten ihren Inhalt bei null.
   Jede Quelle hat eine natürliche Länge und eine Danach-Regel (wiederholen, halten, still).
   Ein Behälter-Eintrag beendet Noten an seinem Ende (wie Loslassen der Taste); der Ausklang läuft weiter.
   Dasselbe gilt am Ende des Schleifenbereichs.
   Zeit zählt in Takten als Bruchzahl; Aufnahmen merken sich ihr Aufnahmetempo.
3. **Funktionen als Werte.** Eine Kette mit offenen Eingängen ist eine Funktion.
   Die Eingänge haben Namen und Vorgaben. Sie darf in einem Feld stehen oder einen Namen tragen.
   Nach außen zeigt sie nur ihre Eingänge (Fassade), innen lässt sie sich öffnen.

## Typen

Typ = **Inhalt** × **Zeitform**.

- Inhalt, mit Einheit: Zahl[Hz | s | Takte | dB | Anteil | ohne], Stufe, Tonhöhe, Schlag, Klang, Kit,
  Tonart, Akkord, Amplitude. Einheiten werden mitgerechnet.
  Punkt und Abstand sind getrennt (Zeitpunkt/Dauer, Stufe/Stufenabstand).
- Zeitform: **fest**, **stetig**, **Ereignisse**. Fest passt überall.
  Das Tonsignal ist stetige Amplitude.
- **Bündel**: benannte Werte zusammen (wie ein struct), Zugriff per Punkt, Felder optional.
  Ein Ereignis ist ein Bündel `{ wert, stärke, dauer, ... }`. Behälter reichen Feldzugriff durch.
- **Funktionstyp** für Ketten mit offenen Eingängen.
- Umwandlung automatisch: fest → alles; Ereignisse → stetig durch Halten;
  einheitenlos → Einheit über "von–bis" am Feld. Alles andere nur über Funktionen.
- Jeder Eingang deklariert seinen Typ, Unpassendes lässt sich nicht einsetzen.
  Ein eigener Typprüfer läuft bei jeder Änderung.

## Tonart, Stufe, Akkord

- **Tonart** = Grundton + Skala. `tonart` ist ein globaler Name, Vorgabe fest.
- **Stufe** = ganze Zahl, 1 = Grundton, durchlaufend über Oktaven, optional ♯/♭.
  Angezeigt wird sie als Stufe innerhalb der Skala plus Oktavversatz (`3`, `3 +1`, `7 -1`). Das Modell bleibt eine Zahl.
- **Akkord** = Grundstufe + Bauart + Umkehrung; Bauart folgt als Vorgabe aus der Skala.
- Funktion `tonart(stufen, oktave, bezug)` macht aus Stufen Tonhöhen.
  `bezug`: Tonart | Akkord (Skalenstufen ab Akkordgrundton) | Akkordtöne.
- `akkord | töne` liefert die Töne des Akkords als gleichzeitige Stufen.

## Klang

- `spielen(ereignisse, stimme)` wertet die Funktion `stimme` je Ereignis in Notenzeit aus
  und summiert. Die Felder des Ereignisses sind dort Namen. Mehrstimmigkeit folgt daraus.
- Eine Hüllkurve ist eine Kurve in Notenzeit. Ein LFO ist ein langsamer Oszillator.
- Effekte in der Stimme wirken je Note, Effekte dahinter auf die Summe.
- Synth, Mono-Synth (mit Gleiten) und Schlagzeug sind mitgelieferte, öffnbare Funktionen.
- Vorhören: ein einzelnes Ereignis direkt durch seine Stimme (Klick auf Kachel).

## Schlagzeug

Leitsatz: **Das Kit ist für das Schlagzeug, was die Tonart für die Melodie ist.**

| | abstrakt im Muster | Kontext löst auf | konkret |
|---|---|---|---|
| Melodie | Stufe | Tonart | Tonhöhe → Stimme des Synths |
| Schlagzeug | Schlag (Rolle) | Kit | Klang (eigene Stimme je Rolle) |

- **Schlag** = eine Rolle ohne Tonhöhe: `kick`, `snare`, `hat`, `hat_offen`, `clap`, `tom_hoch` ...
  Im Muster stehen nur Rollen, nie konkrete Klänge.
- **Klang** = eine Stimme (Funktion Ereignis → Tonsignal) mit eigenen Eingängen
  (z. B. Stimmung, Ausklang, Pegel). Braucht keine Tonhöhe.
- **Kit** = Bündel von Klängen, ein Feld je Rolle. `kit` ist eine globale Vorgabe wie `tonart`.
  Kit tauschen ändert den Klang aller Muster; einzelne Klänge lassen sich im Kit überschreiben.
- `schlagzeug(in: Ereignisse<Schlag>, kit)` spielt jedes Ereignis mit dem Klang seiner Rolle.
  Fehlt die Rolle im Kit: sichtbarer Fehler, Stille.
- Die Dauer eines Schlags wird ignoriert, der Klang klingt selbst aus. Die Stärke ist der Akzent.
- Mitgelieferte Kits sind **berechnet, nicht aufgenommen** (Sinus mit fallender Tonhöhe, Rauschen, Filter).
  Passt zu "Beschreibung statt Abtastung": keine Dateien, jede Abtastrate, alles einstellbar.
  Samples kommen später als weitere Art von Klang.
- Kacheln bringen mehr als ein Lauflicht: Unterteilen ergibt Wirbel, jede Zeile kann eine
  eigene Schrittzahl haben (3 gegen 4), Kartenstapel ergeben Fills.
- Später: gestimmte Schläge (Ereignis trägt zusätzlich eine Tonhöhe, z. B. 808-Bass),
  Abwürgen (offene Hi-Hat endet bei geschlossener), Samples.

## Vorgaben und lokales Überschreiben (Vorschlag)

- Globale Namen wie `tonart` und `kit` sind **Vorgaben**, keine festen Werte.
- Behälter-Einträge, Abschnitte und Spuren können eine Vorgabe überschreiben. Technisch geben sie
  ihren Ereignissen ein Feld mit (`tonart`, `kit`); die auflösende Funktion nimmt das Feld des
  Ereignisses, sonst die globale Vorgabe. Es entsteht kein neuer Mechanismus: Werte reisen mit dem Ereignis.
- Reihenfolge: Eintrag vor Abschnitt vor Spur vor Projekt. Ein ausdrücklich gesetzter Eingang gewinnt immer.
- `tempo` gehört nicht dazu, es ist die Zeitachse des Songs und bleibt ein Verlauf in Songzeit.

## Songstruktur

- **Abschnitt** = Bündel mit einem Feld je Spur: `refrain = { bass, melodie, drums, akkord }`.
- `ablauf` = Anordnung von Abschnitten. Jede Spur hat *eine* Kette über den ganzen Song
  und liest ihr Feld (`ablauf.bass | ...`). Fehlendes Feld heißt Stille.
- Akkordfolge und Tonart können im Abschnitt liegen und wandern mit.
- Abwandlung = Abschnitt verwenden und Felder überschreiben.
- Freie Einträge neben dem Ablauf sind möglich. Abschnitte sind schachtelbar.
- Einstieg ohne Abschnitte; "Abschnitt aus Auswahl bilden" baut später um.

## Ableiten und Ausnahmen

- Ableiten = Name + Funktionen (`motiv | umkehren`).
- Ausnahme an handgemachten Elementen (Kachel, Note): hängt an der internen ID.
  Verwaiste Ausnahmen werden markiert.
- Ausnahme an berechneten Noten: `ersetzen(bereich, durch)` per Zeitbereich.
- Einfrieren = Ergebnis als neue Quelle übernehmen. Normaler Schritt nur beim Einsummen.

## Eigenschaften, die aus dem Kern folgen

- **Parametrisch**: Nichts wird eingebrannt, Änderungen an Quellen wirken überall.
- **Tief konfigurierbar**: Jeder Eingang nimmt Kurve, Pattern oder Ausdruck.
- **Beschreibung statt Abtastung**: Abtastrate nur beim Rendern (Profile *Live*, *Export*).
  Filter, Hall und Aufnahmen bleiben intern numerisch.
- **Rückgängig unbegrenzt**: Das Projekt ist eine unveränderliche Beschreibung, jeder Schritt ein neuer Stand.
- **Nahtlose Änderung** bei laufender Wiedergabe (gleicher Mechanismus).
- **Gute Vorgaben**: Jeder Eingang hat einen Standardwert, neue Spuren kommen aus Vorlagen.
- **Reproduzierbarer Zufall**: fester Startwert, neu würfelbar.
- **Sichtbare Fehler**: fehlende Namen, Zyklen, Typfehler, verwaiste Ausnahmen. Nichts verschwindet still.

## Was es nicht gibt

Bedingungen/Löser, Node-Editor, Inspektor, getrennte Konzepte für Variable, Clip,
Automation, Instrument, Effekt, LFO, Hüllkurve. VST-Plugins.
Grenze in Version 1: Time-Stretching von Samples.

## Reihenfolge der Umsetzung (Vorschlag)

1. **Erster Ton**: Kern, Typprüfer, eine Spur, Kacheln, Tonart, Synth, Wiedergabe, Rückgängig.
2. **Parametrik**: Namen, Ableiten, Ausnahmen, Kurven und Ausdrücke in Feldern, Anordnung, Schlagzeug.
3. **Klangtiefe**: Effekte, Stimme öffnen, eigene Funktionen, Export, Projektdatei.
4. **Songstruktur**: Abschnitte, Ablauf, Akkorde.
5. **Einsummen**: Aufnahme, Tonhöhenerkennung.

## Rahmen

- Rust, voraussichtlich egui, Windows + Linux, CI für MSI und AppImage.
- Projektdatei binär mit Versionsnummer. Keine Rückwärtskompatibilität bis 1.0.
- GUI-Umsetzung testet sich selbst (automatisierte GUI-Tests mit Bildvergleich,
  Logik ohne Fenster testbar).
