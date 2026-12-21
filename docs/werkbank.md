# Musika – Die Werkbank

Stand: 2026-12-21. Entwurf 1. Die Werkbank ist die Arbeitsumgebung für die Sprache aus `sprache.md`.
Leitgedanke: Wir kennen den Arbeitsablauf noch nicht. Also bauen wir keine Bildschirme für vermutete Abläufe,
sondern ein allgemeines Werkzeug, in dem sich Abläufe bilden können. Vorbild im Geist: Vim, ein Oszilloskop
und ein Notebook. Zielgruppe: Leute, die bereit sind, ein Werkzeug zu lernen.

## 1. Das Blatt: Definitionen als Zellen

Das Projekt erscheint als Blatt voller **Zellen**. Eine Zelle ist eine Definition.

```
+- bass ------------------------------------------- Signal<Zahl> --+
|  bass_m | pick(key) | play(acid, voices: 1)            |
|  [ Wellenform / Spektrum, läuft with ]            (hören) (stumm) |
+------------------------------------------------------------------+
+- bass_m ------------------------------------ Ereignisse<Ganz> ---+
|  "1 ~ 1 3 ~ 1 5 ~" - 14                                          |
|  [ abgerollte Vorschau über 4 Takte ]                            |
+------------------------------------------------------------------+
```

- Jede Zelle zeigt: Name, Ausdruck, Typ, und ihr **Ergebnis live** (siehe Sonden).
- Zellen hängen reaktiv zusammen wie in einer Tabellenkalkulation. Die Reihenfolge ist frei.
- Zellen lassen sich auf **Seiten** ordnen. Seiten sind die Arbeitsbereiche, aber vom Nutzer gebildet
  ("Schlagzeug", "Klänge", "Ablauf"), nicht vom Programm vorgegeben.
- Eine Zelle lässt sich groß stellen. Die groß gestellte Anordnung ist die Timeline, die groß gestellte
  Klangfunktion ist der Synth-Editor. Es sind keine eigenen Programmteile.

## 2. Drei Darstellungen eines Ausdrucks

Jeder Ausdruck hat dieselbe Struktur, aber drei Ansichten, je Zelle umschaltbar:

| Ansicht | Stärke | Typischer Einsatz |
|---|---|---|
| **Text** | schnell, dicht, kopierbar | Muster, Formeln, alles Kurze |
| **Graph** | zeigt Verzweigung und Rückkopplung | Klangfunktionen, Signalwege |
| **Fach-Editor** | direkte Manipulation einer Quelle | Kacheln (Muster), Kurve, Liste als Tabelle, Folge als Timeline, Pult für Regler |

- Der Graph ist dort, wo er das beste Werkzeug ist: bei Signalflüssen. Er ist eine Ansicht, keine eigene Datenwelt.
  Was im Graph ein Kabel ist, ist im Text ein Name oder eine Kette.
- Fach-Editoren gibt es nur für Quellen. Sie bearbeiten ein Literal im Ausdruck, der Rest bleibt Text oder Graph.
- Alle Ansichten werden aus den Signaturen der Funktionen erzeugt. Eine neue Funktion braucht keine eigene Oberfläche.

## 3. Sonden: alles ist sichtbar

Wie man im Schaltungssimulator an jeden Knoten ein Oszilloskop hängt:

- Der Cursor auf einem beliebigen Teilausdruck zeigt dessen Wert: Muster als abgerollte Vorschau,
  Signal als Wellenform und Spektrum, Liste als Tabelle, Zahl mit Einheit.
- Muster sind rein, ihre Vorschau ist sofort da und zeigt auch die Zukunft. Signale mit Gedächtnis laufen mit der Wiedergabe.
- Jeder Teilausdruck lässt sich **allein anhören** (Solo auf die Sonde).
- Typen und Einheiten stehen als blasse Hinweise im Text, Fehler direkt an der Stelle.

Das ist zugleich das Lernwerkzeug: Man sieht, was jede Funktion mit dem macht, was hineingeht.

## 4. Bedienung nach Art von Vim

Tastatur zuerst, Maus möglich. Bearbeitet wird die **Struktur**, nicht Zeichen.

- **Modi**: Normal (bewegen, Befehle), Einfügen (Text einer Stelle tippen), Auswahl, Fach-Editor.
- **Grammatik** `Anzahl + Verb + Objekt`:

| Verben | Objekte |
|---|---|
| ändern, löschen, kopieren, einfügen, umhüllen (mit Funktion), herauslösen (zu eigener Definition), vertauschen | Zahl, Eingang, Aufruf, Kettenglied, Kachel, Unterteilung, Takt, Zelle |

  Beispiele: "ändere Eingang", "umhülle Kette mit `every(4, ...)`", "löse Aufruf heraus als Definition",
  "lösche 2 Kacheln", "wiederhole letzten Befehl".
- **Befehlszeile**: jede Aktion hat einen Namen und ist dort aufrufbar; Funktionen einfügen per Tippen und Unschärfesuche.
- **Springen**: zur Definition, zurück, alle Verwendungen, nächster Fehler.
- **Zahlen drehen**: ein Tastenpaar erhöht und senkt die Zahl unter dem Cursor in sinnvollen Schritten
  ihrer Einheit (Halbton, dB, Rasterwert), bei laufender Wiedergabe.
- **Makros und Wiederholen** wie in Vim. Tastenbelegung liegt in einer Datei und ist frei änderbar.
- **Transport** immer auf denselben Tasten: Start, Schleife, Solo der Zelle unter dem Cursor.

Im Kachel-Editor gilt dieselbe Grammatik mit Kacheln als Objekten.

## 5. Parametrik sichtbar machen

- **Herauslösen** und **Einsetzen** sind die beiden Grundumbauten (Unterbaugruppe bilden und auflösen).
- **Verwendungen**: Zu jeder Definition zeigt die Werkbank, wo sie benutzt wird. Beim Bearbeiten leuchten die Stellen auf.
- **Abwandeln**: erzeugt eine neue Definition, die auf die alte verweist (`hook | change(...)`).
- **Pult**: Alle `knob(...)` des Projekts erscheinen als Bedienfläche und lassen sich Hardware-Reglern zuordnen.
- **Varianten**: benannte Sätze von Reglerwerten (wie Konfigurationen im CAD), umschaltbar.
- **Verlauf**: Rückgängig als Baum, nicht als Stapel. Stände lassen sich benennen.

## 6. Live

- Änderungen wirken ohne Unterbrechung; wahlweise erst an der nächsten Takt- oder Durchlaufgrenze.
- Fehlerhafte Zellen schweigen, der letzte gültige Stand kann weiterklingen, bis der Fehler behoben ist.

### Wiedergabe ganzer Songs: vorausrechnen statt Echtzeit

Musika rechnet wie ein CAD-Kern neu, nicht wie ein Instrument (Live ist kein Muss). Die Wiedergabe spielt
immer aus einem gerechneten Puffer; gerechnet wird im Hintergrund, zuerst ab der Abspielmarke.
- **Stückelung:** Der Song wird in Stücken von einigen Takten gerechnet. Die Taktleiste zeigt, was fertig ist
  (wie die Renderleiste eines Videoschnittprogramms). Holt die Marke die Rechnung ein, wartet sie.
- **Vorlauf:** Ein Stück ab Takt N rechnet einige Takte davor mit (Vorgabe 2), damit Hall, Echo und Filter
  eingeschwungen sind. Muster brauchen das nicht (wahlfreier Zugriff). Der Export rechnet immer von vorn.
- **Nur neu rechnen, was sich geändert hat:** Gepuffert wird je Definition vom Typ Signal, die in `output`
  eingeht (Schlüssel: ID und Inhalt der Definition samt Abhängigkeiten, Zeitbereich). Wer den Bass ändert,
  rechnet nur den Bass und die Summe neu. Unabhängige Definitionen rechnen parallel auf mehreren Kernen.
- **Tempo des Rechners:** Ziel ist mindestens doppelte Echtzeit auf einem Kern für Stück 13, sonst läuft die
  Marke auf. Das Profil *Live* darf dafür vereinfachen, solange es gleich klingt: Steuersignale in Blöcken
  mit Interpolation, Filterkoeffizienten nur bei Änderung, Stimmenvorrat. Regel 7 (Bedeutung je Abtastwert)
  bleibt die Bedeutung; *Export* rechnet genau.
- Kippbar: echter Echtzeit-Rechner (für Regler ohne Verzögerung, MIDI-Eingang) erst, wenn das gebraucht wird.

## 7. Lange Form: drei Dinge über das Notebook hinaus

Geprüft am ganzen Song in `stuecke.md`, Stück 13. Ein reines Notebook würde in Schleifen zerfallen. Dagegen:

1. **Ablaufleiste**, fest am oberen Rand jedes Blatts: die Abschnitte des Songs über der Zeit, mit Abspielposition.
   Klick springt, Auswahl setzt die Schleife, Doppelklick öffnet den Abschnitt. Der Song ist immer als Ganzes im Blick.
   Marken (benannte Zeitpunkte) erscheinen dort als Fähnchen und lassen sich ziehen; Kurven über den Song liegen darunter.
2. **Gesamtansicht**: die groß gestellte Sonde auf `flow`. Zeilen sind die Felder (Trommeln, Bass, Melodie ...),
   die waagerechte Achse ist die Songzeit. Sie sieht aus wie das Arrangement einer DAW, hat aber keine eigenen Daten.
   Abwandlungen sind farblich abgesetzt, Ausnahmen markiert.
3. **"Nur hier" als Vorgabe.** Eine direkte Änderung in der Gesamtansicht oder in einem geöffneten Exemplar wirkt nur
   an dieser Stelle und legt selbsttätig eine Ausnahme am Exemplar an. Eine zweite Taste ändert stattdessen die Quelle;
   dabei leuchten alle betroffenen Stellen auf. Jedes Exemplar zeigt die Zahl seiner Ausnahmen und lässt sich "auslegen".

Dazu das **Notenblatt** (Piano Roll) als Fach-Editor für `notes(...)`: lineares, durchkomponiertes Material.
Zeilen sind Nummern, beschriftet aus dem Kontext wie bei den Kacheln.

Springen ist billig: Muster sind direkt abfragbar; für Hall und Echo wird ein Takt vorgerechnet.

## 8. Eine Sitzung, durchgespielt

Zehn Minuten vom leeren Blatt zum Groove aus `stuecke.md`, Stück 1. Jede Lücke bekam eine Antwort.

| Schritt | Lücke | Antwort |
|---|---|---|
| Erste Zelle `kick = ...` getippt, nichts klingt | Jede Zelle müsste von Hand in `output` | Schalter "zum Ausgang" je Tonsignal-Zelle. Ohne eigene Definition ist `output` die Summe aller eingeschalteten. |
| Tippen bei laufender Schleife | Halbfertiger Text wäre ein Fehler | Übernommen wird beim Verlassen des Einfügemodus, auf Wunsch zur nächsten Taktgrenze. Bis dahin klingt der alte Stand. |
| Welche Funktion kommt nach `\|`? | Katalog ist groß | Vorschläge nach Typ: Nach einer Kette werden nur Funktionen angeboten, die ihren Typ annehmen. Das Typsystem ersetzt das Suchen im Menü. |
| `180 ms` nach Gehör einstellen | Tippen ist zu grob | Zahl unter dem Cursor mit Tasten drehen oder mit der Maus ziehen, Schrittweite aus der Einheit. |
| Muster ändern | Kurzschreibweise ist für Rhythmen unhandlich | Fach-Editor Kacheln auf dem Musterliteral öffnen, Text und Kacheln bleiben synchron. |
| Dreißig Zellen später | Übersicht fehlt | Seiten, Einklappen, Suche, Sprung zur Definition. Dazu eine erzeugte Seite **Mischung**: alle Ausgangs-Zellen mit Pegelanzeige, Stumm, Solo. |
| Es knackt | Wo geht die Rechenzeit hin? | Jede Zelle zeigt auf Wunsch ihre Rechenlast. |
| Klang in ein anderes Projekt mitnehmen | Kein Weg | Definitionen samt Abhängigkeiten als Text kopieren und einfügen. Verknüpfte Bibliotheken später. |

Erkenntnis: Der Arbeitsablauf ist "Zelle schreiben, sehen, hören, drehen". Alles, was diesen Kreis verkürzt
(Sonden, Typvorschläge, Zahlen drehen, sofortiges Übernehmen), ist wichtiger als jeder Spezialbildschirm.

## 9. Reihenfolge, in der die Werkbank entsteht

1. **Textzellen mit Sonden, Ton, Ablaufleiste und Gesamtansicht (nur lesend).** Die kleinste Umgebung, in der man
   einen ganzen Song schreiben und den Arbeitsablauf kennenlernen kann.
2. **Fach-Editoren**: Notenblatt und Kacheln zuerst, dann Kurve, Pult; Gesamtansicht mit "nur hier".
3. **Tastaturgrammatik** über Text hinaus auf Struktur.
4. **Graph-Ansicht**.

Erst nach Schritt 1 wissen wir, welche der späteren Schritte wirklich nötig sind und in welcher Form.

## 10. Offene Fragen

- Wie viel Text mutet man im ersten Schritt zu, bevor Kacheln und Kurve da sind?
- Layout des Blatts: frei verschiebbar wie eine Pinnwand oder linear wie ein Notebook?
- Wie zeigt der Graph lokale Definitionen und Funktionswerte, ohne unübersichtlich zu werden?
