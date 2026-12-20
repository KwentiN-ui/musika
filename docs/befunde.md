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
