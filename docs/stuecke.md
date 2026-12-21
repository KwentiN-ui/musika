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

## Was die Stücke über die Sprache sagen

1. Alles ließ sich mit Zahlen, Listen, Bündeln, Funktionen und zwei Zeitformen schreiben.
2. Mehrere frühere Sonderfunktionen sind verschwunden: Arpeggio, Akkord, Transponieren, Sidechain, LFO,
   FM, Abwürgen, Vorgaben-Kaskade, Kit, Tonart.
3. Neu und tragend sind: Stimme als Bündel von Signalen mit Tor, Verteilen über Listen, Struktur von links,
   Rückkopplung über Gedächtnis, Frequenz als logarithmische Größe.
4. Nirgends kam eine Frage auf, die nur eine bestimmte Oberfläche beantworten könnte. Die Sprache trägt ohne GUI.
