# Musika – Fehler, Hinweise, Laufzeitmeldungen

Stand: 2026-12-21. Methode wie bei den Stücken: typische Irrtümer durchspielen und sehen, ob die Sprache
eine klare Antwort hat. Jeder Fall prüft zugleich, ob die Regeln aus `sprache.md` eindeutig sind.

## Grundsätze

- Drei Klassen: **Fehler** (die Definition schweigt), **Hinweis** (klingt, ist aber vermutlich nicht gemeint),
  **Laufzeitmeldung** (während des Klingens).
- Eine fehlerhafte Definition schweigt. Alles, was von ihr abhängt, läuft mit dem letzten gültigen Stand weiter.
- Jede Meldung nennt die Stelle, das Erwartete, das Gefundene und möglichst einen Vorschlag.
- Nichts stürzt ab, nichts verschwindet still.

## Voraussetzung: Typen werden abgeleitet

Niemand schreibt Typen hin. Der Typ jedes Ausdrucks und die Signatur jeder eigenen Funktion werden aus dem
Rumpf abgeleitet und im Kopf der Zelle angezeigt. Für die Stimme heißt das: Aus `sinus(e.wert)` folgt, dass
`e.wert` eine Frequenz sein muss. Verlangt werden nur die Felder, die die Funktion tatsächlich liest.
Dadurch erscheinen Fehler an der Aufrufstelle, nicht tief im Inneren.

## Fehler

| # | Irrtum | Meldung |
|---|---|---|
| 1 | `tiefpass(grenze: 50 ms)` | erwartet Frequenz, gefunden Zeit. Vorschlag: `1 / 50 ms` (20 Hz). |
| 2 | `"1 3 5" \| spielen(glas)` | `glas` verlangt `e.wert` als Frequenz, das Muster liefert ganze Zahlen. Fehlt `wählen(tonart)`? |
| 3 | Stimme liest `e.akzent`, Muster hat das Feld nicht | Feld `akzent` fehlt. Vorschlag: `mit(akzent: 0)` am Muster oder `e.akzent \| sonst(0)` in der Stimme. |
| 4 | `a = b + 1`, `b = a * 2` | Kreis ohne Gedächtnis: `a → b → a`. Ein Kreis braucht `verzögerung` oder `integral`. |
| 5 | `ausgang = [o1, o2, o3, o4, o5]` | Ausgang erwartet einen oder zwei Kanäle, gefunden fünf. Fehlt `summe` oder `pan`? |
| 6 | `schnell(2 s)` | erwartet eine Zahl ohne Einheit, gefunden Zeit. |
| 7 | `a4 + 3` | Frequenz plus einheitenlose Zahl ist nicht definiert. Gemeint `3 ht`, `3 Hz` oder `* 3`? |
| 8 | `wählen(1.5, aus: kit)` | gebrochene Nummer verlangt mischbare Elemente; Klänge sind nicht mischbar. `runden`? |
| 9 | `tiefpas(800 Hz)` | unbekannt. Ähnlich: `tiefpass`. (Gilt nur beim Eintippen; danach hängt der Verweis an der ID.) |
| 10 | `tiefpass(frequenz: 800 Hz)` | `tiefpass` hat keinen Eingang `frequenz`. Vorhanden: `grenze`, `güte`. |
| 11 | Gelöschte Definition wird noch verwendet | "fehlt (hieß `riff`)". Wiederherstellen oder ersetzen. |
| 12 | `wenn(dichte, a, b)` | erwartet Wahrheitswert, gefunden Zahl. Vergleich fehlt, etwa `dichte > 0.5`. |

## Hinweise

| # | Lage | Hinweis |
|---|---|---|
| 1 | `muster_a + muster_b`, rechts liegen Ereignisse, die nie abgelesen werden | Struktur kommt von links; 5 von 8 Ereignissen rechts wirken nicht. Gemeint `stapeln` oder `überlagern`? |
| 2 | Stimme ohne abklingenden Faktor | Diese Stimme endet nie von selbst; Stimmen stauen sich. Hüllkurve mit Tor ergänzen. |
| 3 | Ausgang über 0 dB | Spitze +3,2 dB bei Takt 41. `begrenzen` oder Pegel senken. |
| 4 | Feld heißt wie eine Definition | In diesem Ausdruck meint `stärke` das Feld des Ereignisses, nicht die Definition. |
| 5 | Zwei Definitionen mit gleichem Namen | Erlaubt, aber beim Eintippen mehrdeutig; die Werkbank fragt nach. |
| 6 | Definition wird nirgends verwendet und geht nicht zum Ausgang | ungenutzt. |
| 7 | Aufnahme mit anderer Tonhöhe abgespielt als aufgenommen | Hinweis auf Qualitätsgrenze beim starken Versetzen. |

## Laufzeitmeldungen

| # | Lage | Verhalten |
|---|---|---|
| 1 | Eigene Gleichung läuft davon (Werte wachsen über alle Grenzen) | Zelle verstummt mit Zeitpunkt; Vorschlag: mehr Dämpfung, feinerer Löser. |
| 2 | Mehr Ereignisse gleichzeitig als Stimmen | älteste Stimme wird beendet; Zähler an der Zelle. |
| 3 | Rechenlast zu hoch | Meldung nennt die teuersten Zellen; nichts wird still weggelassen. |
| 4 | Muster wird extrem dicht (`schnell` mit großem Faktor) | Obergrenze je Takt, Meldung an der Zelle. |

## Was dabei über die Sprache herauskam

1. **Typableitung mit Feldern** ist nötig (Fälle 2 und 3). Ohne sie stünden die Meldungen an der falschen Stelle.
2. **Regel 3 (Struktur von links) ist die häufigste Falle** (Hinweis 1). Die Sonde zeigt das Ergebnis sofort,
   der Hinweis erklärt es. Eine andere Vorgabe (Vereinigung beider Seiten) wäre nicht besser, nur anders überraschend.
3. **Eingänge stehen mit Namen**, außer dem Haupteingang und höchstens einem weiteren, den die Funktion
   als "ohne Namen erlaubt" kennzeichnet (`schnell(2)`, `tiefpass(800 Hz)`). Das hält Aufrufe lesbar und Fall 10 selten.
4. **Frequenz ist heikel** (Fall 7): Es gibt drei sinnvolle Arten zu rechnen (Hz addieren, Intervall addieren,
   Verhältnis malnehmen). Alle drei sind typisiert erlaubt, nur die einheitenlose Addition nicht.
5. Die Regeln blieben in allen Fällen eindeutig. Keine Meldung brauchte eine Ausnahme von den acht Regeln.
