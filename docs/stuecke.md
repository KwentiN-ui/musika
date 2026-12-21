# Musika – Stücke auf dem Papier

Stand: 2026-12-21. Methode: Bevor irgendetwas gebaut wird, schreiben wir echte Musik in der Sprache
und sehen, wo sie klemmt. Jedes Stück endet mit Funden; die Funde sind in `sprache.md` eingearbeitet.
Die Schreibweise ist die Textform der Sprache (siehe dort).

## 1. House-Groove mit Sidechain

```
tempo  = 124
tonart = skala(a, moll)

kick_m = "1 1 1 1"
hut_m  = "~ 3 ~ 3"
klatsch_m = "~ 2 ~ 2"

kick    = kick_m | wählen(kit) | spielen
beiwerk = stapeln(hut_m, klatsch_m) | wählen(kit) | spielen

bass_m = "1 ~ 1 3 ~ 1 5 ~" - 14
bass   = bass_m | wählen(tonart) | spielen(säge_bass)

ducken = 1 - 0.8 * (kick_m | auslösen(abfall(180 ms)))
ausgang = [kick, beiwerk, bass * ducken] | summe | begrenzen
```

Funde:
- **F1** Sidechain ist eine Zeile. Besser als in einer DAW: Die Absenkung kommt aus dem *Muster* der Kick
  (`auslösen`), nicht aus ihrem Tonsignal. Kein Nachlauf, kein Pumpen durch Messfehler.
  Wer den klassischen Weg will: `1 - 0.8 * pegel(kick)`.
- **F2** Es braucht `auslösen(kurve)`: Ereignisse starten jeweils eine Kurve. Das ist die Brücke Ereignisse → Signal neben dem Halten.
- **F3** Die Mischung ist kein eigenes Konzept. `ausgang` ist die Definition, die klingt; das Mischpult ist ein Editor für diesen Ausdruck.

## 2. Acid-Linie (einstimmig, mit Gleiten und Akzent)

```
linie = "1 1 8 1 4 1 ~ 6" - 7
      | mit(akzent: "0 0 1 0 0 1 0 0", bindung: "0 0 0 1 0 0 0 1")
      | binden(feld: bindung)                  # gebundene Note reicht bis in die nächste

säure(e) =
    f   = e.wert | glätten(60 ms)              # Gleiten: nur hörbar, wenn Noten überlappen
    hk  = abfall(200 ms, tor: e.tor) * (0.5 + 0.5 * e.akzent)
    oszillator(f, säge) | tiefpass(300 Hz + 4 okt * hk, güte: 0.85) | mal(hk)

acid = linie | wählen(tonart) | spielen(säure, stimmen: 1)
```

Funde:
- **F4** Eine Stimme sieht ihr Ereignis als **Bündel von Signalen** plus Tor (`e.tor`), wie Steuerspannung und Gate
  am Modularsynth. Bei `stimmen: 1` bleibt die Stimme bestehen, die Felder springen von Note zu Note,
  und `glätten` ergibt das Gleiten. Mehrstimmig und einstimmig sind derselbe Mechanismus mit anderer Stimmenzahl.
- **F5** Frequenz ist eine logarithmische Größe: `300 Hz + 4 okt * hk` muss typisiert funktionieren
  (Frequenz + Intervall = Frequenz). Das ersetzt jedes "von–bis" an Reglern.
- **F6** `binden` nutzt, dass Muster vorausschauen können: Die Dauer einer Note darf von der nächsten abhängen.

## 3. Generatives Ambient mit Phasenverschiebung

```
tonart = skala(d, pentatonik_moll)

würfel  = zufall(saat: 7) * 9 + 1 | runden          # Signal, jederzeit auswertbar
tupfer  = "1*8" | manchmal_weg(0.6, saat: 3) | mit(wert: würfel)

glas(e) = sinus(e.wert) * sinus(e.wert * 2.01) | mal(abfall(3 s)) | mal(e.stärke)

links  = tupfer | wählen(tonart) | spielen(glas)
rechts = tupfer | schnell(1.01) | wählen(tonart) | spielen(glas)     # driftet langsam weg

fläche = [links, rechts] | tiefpass(600 Hz + 2 okt * sinus(0.03 Hz)) | hall(größe: 0.9)
ausgang = fläche
```

Funde:
- **F7** `mit(wert: signal)` tastet ein Signal an den Ereignisanfängen ab. Regel "Struktur von links":
  Links bestimmt, *wann* etwas passiert, rechts liefert nur Werte. Eine eigene Funktion "abtasten" entfällt.
- **F8** Eine Liste aus zwei Signalen ist Stereo. Funktionen verteilen sich über Listen (`tiefpass` läuft zweimal).
- **F9** Zufall ist eine reine Funktion der Zeit mit Startwert. Deshalb ist das Stück bei jedem Abspielen gleich
  und an jeder Stelle direkt anspringbar.
- **F10** Ein LFO ist `sinus(0.03 Hz)`. Die Einheiten erledigen die Umrechnung (`2 okt * ...`).

## 4. Song mit Abschnitten, Akkorden und Tonartwechsel

```
strophe = {
    länge:   8 T,
    akkorde: "1 6 4 5" | langsam(4),
    bass:    "1 ~ 1 1 ~ 1 3 5",
    melodie: "5 ~ 6 5 3 ~ 1 ~" | jede(4, umkehren),
}
refrain = strophe | ändern(
    akkorde: "4 5 6 6" | langsam(4),
    melodie: "8 8 7 5 6 ~ 5 ~",
)
schluss = refrain | ändern(tonart: skala(e, moll))

ablauf = folge([strophe, strophe, refrain, strophe, refrain, schluss])

tonart   = ablauf.tonart | sonst(skala(d, moll))
dreiklang = (ablauf.akkorde + [0, 2, 4]) | wählen(tonart)     # Liste von drei Frequenzen, wechselt je Akkord

bass    = ablauf.bass + (ablauf.akkorde - 1) - 7 | wählen(tonart) | spielen(säge_bass)   # 1 = Akkordgrundton
melodie = ablauf.melodie  | wählen(tonart) | spielen(glas)
fläche  = dreiklang | spielen(weiche_fläche)
arp     = "1 2 3 2" | schnell(4) | wählen(dreiklang) | spielen(zupfen)

ausgang = [bass, melodie, fläche * 0.6, arp * 0.5] | summe
```

Funde:
- **F11** Ein Abschnitt ist ein Bündel, `ablauf` reiht Bündel. `ablauf.feld` ist das Feld über die Songzeit.
- **F12** Die frühere "Vorgabe mit lokalem Überschreiben" löst sich auf: `tonart = ablauf.tonart | sonst(...)`.
  Kein eigener Mechanismus, nur ein Feld, das mitwandert.
- **F13** Ein Akkord ist `stufe + [0, 2, 4]`, also Rechnen mit einer Liste. Ein Arpeggio ist `wählen` aus dem
  gerade geltenden Akkord. Der Bass folgt dem Akkord, indem die Akkordstufe addiert wird. Drei frühere Sonderfunktionen entfallen.
- **F14** `wählen(aus: ...)` muss eine Liste annehmen, die sich über die Zeit ändert. Folgt aus "jeder Eingang nimmt einen Verlauf".
- **F15** Ein Ereignis, dessen Wert eine Liste ist, klingt als Akkord: `spielen` verteilt sich.
- **F16** Abschnitte brauchen eine Länge; ohne Angabe gilt der längste Durchlauf ihrer Felder.

## 5. Schlagzeug aus Grundbausteinen, mit Abwürgen

```
kick(e)   = sinus(45 Hz + 3 okt * abfall(35 ms)) | mal(abfall(300 ms)) | mal(e.stärke)
snare(e)  = (rauschen | bandpass(1.8 kHz)) * abfall(120 ms) + sinus(180 Hz) * abfall(80 ms)
hut(e)    = rauschen | hochpass(7 kHz) | mal(abfall(40 ms))
hut_auf(e) = rauschen | hochpass(7 kHz) | mal(adsr(e.tor, 1 ms, 400 ms, 0, 30 ms))

kit = [kick, snare, hut, hut_auf]

groove = stapeln("1 ~ ~ 1 ~ ~ 1 ~", "~ ~ 2 ~ ~ ~ 2 ~", "3 3 4 3 3 3 4 [3 3]")
       | abschneiden(wert >= 3)        # ein neuer Hut beendet den vorigen
schlagzeug = groove | wählen(kit) | spielen
```

Funde:
- **F17** Ein Kit ist eine Liste von Funktionen. `wählen` liefert dann Ereignisse, deren Wert ein Klang ist,
  und `spielen` ohne Stimme nimmt den Klang aus dem Ereignis.
- **F18** Abwürgen der offenen Hi-Hat ist kein Sonderfall der Klangerzeugung, sondern Musterbearbeitung:
  `abschneiden` kürzt Dauern bis zum nächsten Ereignis der Gruppe, der Klang reagiert auf sein Tor.
- **F19** Wann endet eine Stimme? Regel: nach Ende des Tors, sobald ihr Ausgang eine Weile still ist.
- **F20** Eine Kick ist ein Oszillator mit fallender Frequenz. Schlagzeug braucht keine eigenen Bausteine.

## 6. Glocke (FM) und gezupfte Saite (Rückkopplung)

```
glocke(e) =
    mod = sinus(e.wert * 3.5) * 800 Hz * abfall(2 s)
    sinus(e.wert + mod) | mal(abfall(4 s))

saite(e) =
    anregung = rauschen * abfall(4 ms)
    y = anregung + verzögerung(y | tiefpass(5 kHz) | mal(0.995), 1 / e.wert)
    y
```

Funde:
- **F21** FM ist kein Feature, sondern ein Signal im Frequenzeingang. Voraussetzung: Eingänge werden je Abtastwert ausgewertet.
- **F22** Die Saite verweist auf sich selbst. Das ist erlaubt, weil der Kreis durch eine Verzögerung läuft.
  Regel wie bei Simulink: kein Kreis ohne Gedächtnis.
- **F23** `1 / e.wert` ist eine Zeit (1/Hz = s). Die Einheitenrechnung prüft solche Formeln mit.

## 7. Trommel als Feder-Masse-System

```
fell(e) =
    f = 55 Hz + 2 okt * abfall(30 ms)             # Spannung lässt nach
    w = 2 * pi * f
    v = integral(-w*w * x - (6 / s) * v, start: w)     # Anstoß als Anfangsgeschwindigkeit
    x = integral(v)
    x
```

Funde:
- **F24** Mit `integral` als Grundbaustein lassen sich Klänge als Differentialgleichungen schreiben.
  Das ist die strenge Form von "Beschreibung statt Abtastung": Das Modell ist zeitkontinuierlich,
  die Abtastrate gehört dem Löser. Live rechnet ein einfacher Löser, der Export ein feiner.
- **F25** Die Einheiten prüfen die Gleichung: `w*w * x` hat 1/s², das Integral macht daraus 1/s.
- **F26** Eingebaute Filter können in derselben Sprache geschrieben und geöffnet werden. Nur wenige Bausteine
  müssen wirklich fest eingebaut sein.

## 8. Variationen und Live-Eingriff

```
motiv = "1 3 5 <4 6>"
antwort = motiv | umkehren | plus(2)
frage_antwort = folge([motiv, antwort])
fill = frage_antwort | jede(4, m -> m | schnell(2) | mit(stärke: rampe(0.4, 1)))

intensität = regler(0.5)                          # erscheint als Knopf auf dem Pult
bass = fill - 7 | wählen(tonart) | spielen(säure, stimmen: 1)
     | verzerren(antrieb: intensität * 24 dB)
```

Funde:
- **F27** Funktionen höherer Ordnung (`jede(4, ...)`) brauchen Funktionswerte in Kurzform.
- **F28** `regler(...)` ist eine Quelle, die sich von außen bewegen lässt. Alle Regler zusammen ergeben
  ohne weiteres Zutun eine Bedienfläche (wie die Eingänge einer Node Group im Modifier-Panel).

## 9. Aufbau und Drop

```
aufbau = {
    länge:    8 T,
    trommeln: groove | wo(wert != 1),                       # ohne Kick
    wirbel:   "2*4 2*8 2*16 2*32" | langsam(8) | mit(stärke: rampe(0.3, 1)),
    fahrt:    rampe(0, 1),                                  # läuft über die Länge des Abschnitts
}
drop   = { länge: 16 T, trommeln: groove, fahrt: 1 }
ablauf = folge([aufbau, drop])

fahrt  = ablauf.fahrt | sonst(1)
bass   = bass_m | wählen(tonart) | spielen(säge_bass) | tiefpass(200 Hz + 5 okt * fahrt)
zischen = rauschen | bandpass(500 Hz + 4 okt * fahrt) | mal(wenn(fahrt < 1, fahrt, 0))
```

Funde:
- **F29** Ein Signal als Feld eines Abschnitts ist eine Reglerfahrt, die mit dem Abschnitt wandert.
  `rampe` bezieht sich auf die Länge ihres Behälters (Regel 5). Automation ist kein eigenes Konzept.
- **F30** Wahrheitswerte werden nicht stillschweigend zu Zahlen; `wenn(bedingung, dann, sonst)` ist ausdrücklich.

## 10. Polymeter, Schwung, Tempofahrt

```
fünf_gegen_vier = stapeln("1*5", "2*4") | wählen(kit) | spielen
dreier = "1 2 3" | schrittweite(1/8 T)                      # Durchlauf dauert 3/8 Takt, verschiebt sich gegen den Takt
hüte   = "3*8" | schwung(60 %) | vermenschlichen(zeit: 8 ms, stärke: 0.15, saat: 2)

tempo  = 120 + 8 * (ablauf.fahrt | sonst(0))                # zieht im Aufbau an
echo_bass = bass | echo(abstand: 3/16 T, rückgabe: 0.4)     # Echozeit folgt dem Tempo
```

Funde:
- **F31** `tempo` ist die zweite besondere Definition neben `ausgang`. Es darf ein Signal sein.
  Muster leben in Musikzeit und merken davon nichts.
- **F32** Wo eine Zeit erwartet wird, darf Musikzeit stehen; umgerechnet wird laufend über `tempo`.
- **F33** Für Polymeter braucht es `schrittweite` (Länge eines Schritts statt Länge des Durchlaufs).

## 11. Klangtiefe: Wavetable, Schwebung, Stereobreite

```
formen = [sinus, dreieck, säge, rechteck(0.3)]

breit(e) =
    lage  = 1 + 3 * e.verlauf                               # wandert während der Note durch die Formen
    stimm = [-12, -5, 0, 5, 12] * 1 cent                    # fünf leicht verstimmte Oszillatoren
    oszillator(e.wert + stimm, wählen(lage, aus: formen))
      | pan([-1, -0.5, 0, 0.5, 1]) | summe
      | tiefpass(e.wert + 3 okt * adsr(e.tor, 10 ms, 300 ms, 0.3, 500 ms))
      | mal(adsr(e.tor, 5 ms, 100 ms, 0.8, 400 ms))
```

Funde:
- **F34** `wählen` nimmt auch ein Signal als Nummer. Mit gebrochener Nummer und einer Liste von Formen ist das ein Wavetable.
- **F35** Verstimmte Schwebung ist Rechnen mit einer Liste; fünf Oszillatoren entstehen durch Verteilen.
- **F36** `summe` addiert die Elemente der äußeren Liste; sind sie selbst Listen (Stereo), bleibt die innere erhalten.
- **F37** Der Filter folgt der Tonhöhe, weil seine Grenze `e.wert + ...` ist. Kein eigener Schalter dafür.

## 12. Aufnahmen: Zerschneiden und Körner

```
schleife = aufnahme("trommelschleife.wav")
stücke   = scheiben(schleife, 8)                            # Liste von acht Klängen
zerhackt = "1 1 4 3 5 5 8 [7 7]" | wählen(stücke) | spielen

atem   = aufnahme("atem.wav")
körner = "1*48" | mit(ab: zufall(saat: 5) * 2 s)
       | spielen(e -> abspielen(atem, ab: e.ab, tempo: 0.5) * fenster(e.verlauf))
```

Funde:
- **F38** Eine zerschnittene Aufnahme ist eine Liste von Klängen. Umstellen eines Schlagzeug-Loops ist wieder `wählen`.
- **F39** Körnersynthese braucht nichts Eigenes: viele kurze Ereignisse, jedes spielt einen Ausschnitt.
- **F40** Die Aufnahme bleibt undurchsichtig, aber alles um sie herum ist Sprache. Das ist der richtige Platz für "STEP-Geometrie".

## Was die Stücke über die Sprache sagen

1. Alle zwölf Stücke ließen sich mit Zahlen, Listen, Bündeln, Funktionen und zwei Zeitformen schreiben.
2. Mehrere frühere Sonderfunktionen sind verschwunden: Arpeggio, Akkord, Transponieren, Sidechain, LFO,
   FM, Abwürgen, Vorgaben-Kaskade, Kit, Tonart, Automation, Wavetable, Körnersynthese, Sample-Zerschneiden.
3. Neu und tragend sind: Stimme als Bündel von Signalen mit Tor, Verteilen über Listen, Struktur von links,
   Rückkopplung über Gedächtnis, Frequenz als logarithmische Größe.
4. Nirgends kam eine Frage auf, die nur eine bestimmte Oberfläche beantworten könnte. Die Sprache trägt ohne GUI.
