# Musika – Fach-Editoren: Musterblatt, Notenblatt, Kurve, Zahl

Stand: 2026-12-21. Anlass: Quentin findet die Kacheln mit Balkenvorschau darunter "nicht sonderlich nutzbar"
und will Noten direkt verschieben. Scrubben gibt es nur in der Taktleiste. Diese Spec ersetzt die Beschreibung
der Fach-Editoren in `bauplan.md` Stufe 5 und ergänzt `standort.md` Schritt 6d. Umsetzung in den Schritten
aus Abschnitt 6.

## 1. Was am jetzigen Stand nicht trägt

Die Zelle zeigt dasselbe Muster zweimal: oben Kacheln (bearbeitbar, aber ohne Tonhöhe und Zeit im Bild),
unten Balken (mit Tonhöhe und Zeit, aber nicht bearbeitbar). Man schaut auf das eine und klickt in das andere.
Ändern heißt Klicken und Mausrad statt Ziehen. Das Bild, das man versteht, muss das sein, das man anfasst.

## 2. Regeln für alle Fach-Editoren

1. **Ein Bild, das zugleich Anzeige und Editor ist.** Keine zweite Darstellung desselben Knotens daneben.
2. **Ziehen ist die Hauptsache.** Ziehen verschiebt, Klick auf Leeres setzt, Rechtsklick oder Entf löscht,
   Ziehen am rechten Rand ändert die Länge. Keine Werkzeug-Umschalter, keine Modi.
3. **Eine Auswahl, überall gleich.** Klick wählt, Umschalt-Klick ergänzt, Ziehen auf Leerem zieht einen Rahmen.
   Pfeiltasten verschieben die Auswahl um einen Rasterschritt oder einen Wert, Strg+D verdoppelt dahinter,
   Strg+Ziehen kopiert. Esc hebt auf.
4. **Raster aus dem Zusammenhang.** Im Muster ist das Raster die Schrittteilung des Literals, in Notenblatt
   und Kurve 1/16 Takt (kleine Auswahl am Rand: 1/4, 1/8, 1/16, 1/32, Triolen). Alt beim Ziehen: ohne Raster.
5. **Der Text läuft mit.** Während des Ziehens ändert sich der Text der Zelle sichtbar; so lernt man die
   Schreibweise nebenbei. Neu gerechnet wird beim Loslassen, das Ganze ist ein Schritt im Rückgängig.
   Der Editor ändert nur den Textbereich seines Knotens.
6. **Kein Scrubben im Editor.** Klicks im Editor bewegen die Abspielmarke nie. Die Marke wird überall als
   Linie gezeigt; gesetzt wird sie nur in der Taktleiste (und in der Ablaufansicht, die eine Taktleiste ist).
7. **Beschriftung aus dem Zusammenhang.** Die Zeilen heißen, was die Werte später bedeuten: Geht das Muster
   in `pick(key)`, stehen Notennamen neben den Nummern und die Grundtöne sind hervorgehoben; geht es in
   `pick(kit)`, stehen die Namen der Klänge da (das Musterblatt ist dann ein Schlagzeugraster). Sonst Zahlen.
   Gesucht wird entlang der Verwendungen ("used by"); bei mehreren Zielen gewinnt das erste, die anderen
   stehen zur Wahl.
8. **Hören, was man setzt.** Eine neu gesetzte oder in der Höhe verschobene Note klingt einmal kurz über die
   Stimme, mit der das Muster gespielt wird (wenn eindeutig), sonst über einen Sinus. Abschaltbar.
9. **Was das Bild nicht darstellen kann, bleibt sichtbar und gesperrt**, als beschrifteter Block über seiner
   Zeit. Bearbeitet wird es im Text. Nichts verschwindet, nichts wird stillschweigend umgeschrieben.
10. **Gleiche Farben wie im Text** (Schritt 6c). Auswahl hell umrandet, Abgeleitetes mit 40 % Deckkraft.

## 3. Musterblatt (ersetzt Kacheln und Balkenvorschau)

Für ein Musterliteral. Spalten sind die Schritte des Literals, Zeilen die Werte.

```
bass_m = "1 ~ 1 3 ~ 1 5 ~" - 14
      +----+----+----+----+----+----+----+----+
 5 e  |    |    |    |    |    |    |####|    |
 4 d  |    |    |    |    |    |    |    |    |
 3 c  |    |    |    |####|    |    |    |    |
 2 b  |    |    |    |    |    |    |    |    |
 1 a  |####|    |####|    |    |####|    |    |
      +----+----+----+----+----+----+----+----+
```

- Ziehen senkrecht ändert den Wert, waagrecht den Schritt (der alte Schritt wird `~`). Klick auf ein leeres
  Feld setzt eine Note mit diesem Wert, Rechtsklick macht `~`.
- Ziehen am rechten Rand einer Note verlängert sie über folgende Schritte (`1@3`).
- Doppelklick auf eine Spalte teilt sie (`[1 1]`), noch einmal teilt feiner; eine geteilte Spalte hat
  entsprechend schmalere Felder. Zusammenlegen: alle Teile bis auf einen löschen.
- Der Zeilenbereich reicht vom kleinsten bis zum größten Wert plus zwei Zeilen Rand und wächst, wenn man
  darüber hinaus zieht. Mindesthöhe einer Zeile 12 Punkt; mehr als 16 Zeilen rollen.
- Taktstriche `|` sind dicke Linien; ein Takt anhängen ist ein Knopf am rechten Rand.
- Abgeleitete Formen: `1*4` zeigt die erste Note fest und die Wiederholungen blass (Ziehen der ersten zieht
  alle; Ziehen am Rand der Gruppe ändert die Anzahl). `1(3,8)` zeigt die Treffer blass, zwei kleine Zahlen
  am Block ändern k und n. `<4 6>` zeigt beide Werte übereinander, der gerade nicht gespielte blass.
  `1?` trägt ein Fragezeichen. Alles andere nach Regel 9.
- **Ergebnis-Sonde nur, wenn sie etwas anderes zeigt.** Besteht die Zelle nur aus dem Literal, gibt es nur das
  Musterblatt. Folgen Umformungen (`| fast(2) | every(4, reverse)`), steht darunter flach und blass die Sonde
  des Ergebnisses über die Schleife, beschriftet mit "result". Sie ist nie bearbeitbar.
- Das Musterblatt gehört zum Musterliteral unter der Schreibmarke (Schritt 6d), ohne Marke zum ersten der Zelle.

Wächst ein Muster über die Kurzschreibweise hinaus, wandelt der Befehl "write out as notes" es in `notes(...)` um.

## 4. Notenblatt (`notes(...)`)

Wie das Musterblatt, aber mit freier Zeit: Ziehen verschiebt in Zeit und Wert, Ziehen am rechten Rand ändert
die Dauer, Klick auf Leeres setzt eine Note mit der zuletzt benutzten Dauer. Regeln 3, 4, 7, 8 gelten.
- Breite: die ganze Länge des Materials; Strg+Mausrad zoomt, Mausrad rollt senkrecht.
- Darunter eine schmale Spur für ein Zahlenfeld der Ereignisse (Vorgabe `strength`, wählbar): ein Balken je
  Note, Ziehen ändert die Höhe. Fehlt das Feld im Text, schreibt der erste Zug es hinein.
- Im Text klappt `notes(...)` auf eine Zeile zusammen (`notes(28 notes)`), solange das Blatt offen ist.

## 5. Kurve und Zahl

**Kurve** (`curve([at(..), ...])`): Punkte ziehen (Zeit und Wert), Klick auf die Linie setzt einen Punkt,
Rechtsklick löscht. Die senkrechte Achse hat Beschriftung mit Einheit; ihr Bereich folgt den Werten.
Ein Punkt, dessen Zeit ein Ausdruck ist (`flow.r1.start`, `marks.peak`), trägt dessen Namen und lässt sich nur
senkrecht ziehen. Liegt die Kurve in Songzeit und gibt es einen Ablauf, stehen dessen Abschnitte als
Hintergrundstreifen im Bild. Punkte werden in Zeitreihenfolge in den Text geschrieben.

**Zahl**: Waagrechtes Ziehen direkt auf der Zahl im Text ändert sie (Umschalt: fein). Der Regler unter der
Zelle bleibt für die Zahl unter der Marke; Bereich und Skala aus der Einheit wie bisher.

## 6. Schritte

| Schritt | Inhalt | Abnahme (Bildtest) |
|---|---|---|
| **F1 Musterblatt** | Abschnitt 3 ohne abgeleitete Formen und Teilen: Ziehen, Setzen, Löschen, Länge, Zeilenbereich; Kacheln und doppelte Sonde entfallen; Regeln 5 und 6 | `bass_m` aus Stück 1: Note von 3 auf 5 ziehen, Text zeigt es |
| **F2 Notenblatt und Kurve ziehen** | Abschnitte 4 und 5 ohne Feldspur und Hintergrundstreifen | `vocals` und `tension` in Stück 13 |
| **F3 Auswahl und Tasten** | Regel 3 für alle drei, Regel 4 mit Rasterwahl | Rahmen ziehen, mit Pfeiltasten verschieben |
| **F4 Zusammenhang** | Regeln 7 und 8; Schlagzeugraster über `pick(kit)`; Abschnitte hinter der Kurve | `kick_m` zeigt Klangnamen, `bass_m` Notennamen |
| **F5 Abgeleitete Formen** | `*`, `@`, Teilen, `( , )`, `< >`, `?`, Regel 9; Feldspur im Notenblatt; "write out as notes"; Ziehen auf der Zahl | `roll` und `root_note` aus Stück 13 |

Testpunkt für Quentin nach F2.

**Stand 2026-12-22:** F1 bis F3 sind gebaut. F3: Klick wählt, Umschalt ergänzt, Rahmen auf Leerem, Ziehen einer gewählten Note nimmt die Auswahl mit, Strg beim Greifen kopiert, Pfeile (ein Schritt/Wert), Entf, Strg+D (Musterblatt: Blatt wächst), Esc; Rasterwahl 1/4 bis 1/32 und Achteltriolen im Notenblatt und in der Kurve (Alt = frei). Ausdrücke als Zeit bleiben beim Verschieben stehen (nur der Wert ändert sich).

**F4 (teilweise, 2026-12-22):** Regel 7 gebaut: Zeilennamen am rechten Blattrand aus `pick(...)` (`Analysis::labels`): Notennamen mit hervorgehobenem Grundton, bei `pick(kit)` Klangnamen und alle Klänge als Zeilen (Schlagzeugraster). Steht Rechnung dazwischen (`- 14`), zeigt das Blatt nur Tonhöhennamen ohne Oktave. Offen aus F4: Regel 8 (Hören beim Setzen) und die Abschnittsstreifen hinter der Kurve.

**F5 (Teil, 2026-12-22):** Das Musterblatt öffnet jetzt auch Literale mit Gruppen, `<a b>`, `*n`, `/n`: die einfachen Schritte bleiben Noten, alles andere steht als gesperrter blasser Block mit seinem Text (Regel 9) und lässt sich verschieben, verlängern und löschen. `-` gilt als Pause und bleibt beim Schreiben erhalten, negative Zahlen sind Werte. Stapel (`"a, b"`) bleiben im Text. Ist das ganze Muster eine äußere Form (`<a b c>*6`, `<a b>`, `[a b]`), klappt das Blatt sie auf: die Schritte darin sind Spalten, dicke Linien markieren die Takte (`*n` Schritte je Takt). Blöcke sind gesperrt: nur waagrecht verschiebbar, nicht löschbar oder verlängerbar, über die ganze Höhe gezeichnet. Ein Muster nur aus Blöcken öffnet kein Blatt. Offen aus F5: Aufklappen innerer Formen mit blassen Kopien, Euklid-Treffer, `?`, Feldspur im Notenblatt, "write out as notes", Ziehen auf der Zahl.
