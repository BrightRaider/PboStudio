# Anleitung: PboStudio (Rust)

Für den, der das Programm benutzt. Wie es gebaut ist und was geprüft wurde, steht in [README.md](README.md); jeder Befehl
mit seinen Schaltern in [`rust/README.md`](../../rust/README.md).

## Was es tut

Es sucht für jeden Kern eines AMD-Ryzen-Prozessors den tiefsten Wert des **Curve Optimizers**, der unter Last noch fehlerfrei
rechnet. Dafür belastet es einen Kern nach dem anderen mit Prime95 oder y-cruncher, schreibt den Wert, wartet, ob ein
Rechenfehler oder ein Machine Check (WHEA) kommt, und geht Schritt für Schritt weiter. Entwickelt und geprüft wird es an einem
Ryzen 7 5800X3D (Zen 3). **Zen 4 benutzen Tester, Zen 5 ist noch nicht gesehen**; beide sind im Programm als „ungeprüft" gekennzeichnet.
[This guide in English](guide.md).

## Einrichten (einmal)

1. **Administratorrechte:** Die Prozessorregister sind nur damit erreichbar. Das Fenster fragt beim Start einmal danach (Windows zeigt die Abfrage) und läuft dann mit den Rechten weiter, ohne dass noch einmal gefragt wird. Wird abgelehnt, öffnet es ohne Rechte und bietet an, einen Helfer mit Rechten zu starten oder sich neu zu starten; mit der Umgebungsvariable `PBO_NO_ELEVATE` fragt es gar nicht. Die Befehle der Kommandozeile fragen nicht von selbst: dort das Terminal als Administrator öffnen.
   **Danach zeigt das Fenster beim ersten Start, was fehlt, und einen Knopf: *Alles einrichten*.** Der Treiber hat einen eigenen
   Installer, dort auf *Install* klicken; der Rest geht von selbst, ohne Neustart des Programms. Punkt 2 und 3 sind dasselbe auf der
   Befehlszeile.
2. **Treiber:** `pbo setup pawnio` startet den Installer des Treibers PawnIO (unverändert, geprüft gegen die Prüfsumme dieser
   Fassung; Windows fragt nach Erlaubnis).
3. **Testprogramme:** `pbo setup all` holt Prime95 und y-cruncher von der Seite des Herstellers (nur https, Prüfsumme muss
   stimmen) in den Ordner `engines` neben dem Programm. Ohne Netz: `pbo setup prime95 --from ARCHIV`. Ein anderer Ordner:
   Umgebungsvariable `PBO_ENGINES`.
   Von Hand geht es auch: die Archive der Hersteller so neben `pbo.exe` entpacken, dass es so aussieht:

   ```text
   pbo.exe
   engines\prime95\prime95.exe
   engines\ycruncher\y-cruncher v0.8.7.9547b\Binaries\...
   ```
4. **Prüfen:** `pbo ready` sagt, was für eine Nacht ohne Aufsicht noch fehlt (Anmeldeaufgabe, automatische Anmeldung, Ruhezustand,
   Speicherplatz, Temperatur). `pbo diag` schreibt `pbo-diag.txt`, hilfreich, wenn etwas nicht erkannt wird.

## Das Fenster

`pbo` ohne Befehl öffnet es. Oben die Messwerte mit ihren Grenzen; links die Kerne (Auswahl, Wert mit Pfeilen, Tiefe, was gehalten
hat und was durchgefallen ist); rechts drei Reiter.

- **Auto:** Programm starten, *Auto*, **Start**, mehr ist nicht nötig. Oben die drei Stufen *Schnell*, *Ausgewogen*, *Gründlich*
  (die Länge der Tests), jede mit der Zeit im ungünstigsten Fall und einer Zeile, was sie bedeutet. Darunter die drei Schritte
  von Auto und der Knopf. Alles andere ist **vorgewählt, passend zu deinem Prozessor**. Wer selbst eingreifen will, klickt unten
  auf **Feineinstellung**; der Knopf verschwindet, und es erscheinen fünf Zeilen (mit **Zurück** oben rechts schließt man sie wieder): **Schritt** (wie weit der Wert pro Test sinkt,
  1 bis 5 Zähler), **Sicherheit** (der Abstand, den der Kern am Ende zu dem Wert behält, der noch hielt, 1 bis 5) und **Start bei**
  (wo die Suche bei einem Kern ohne Wert beginnt: −10, −15 oder −20; ohne Wirkung, solange jeder Kern schon einen Wert hat). Dazu **Absturz** (*Warten* oder *Weitermachen*, siehe "Über Nacht") und **Am Ende** (*Nichts*, *Weiter prüfen*: der Beweis läuft Runde um Runde mit anderen Lasten weiter, bis man anhält, oder *Ausschalten*).
  Vorgewählt sind *Schnell*, Schritt 5, Sicherheit 3 und der Start des Prozessors (−20 bei X3D, sonst −15); bei *Gründlich* ist
  der Schritt 1. Die Zeiten rechnen mit deiner Wahl. Auto läuft in drei Schritten: prüfen, was die aktuellen Werte halten; jeden
  Kern absenken, bis er nachgibt; das Ergebnis unter jeder Lastart beweisen. **Während ein Kern gesucht wird, stehen die anderen auf 0:**
  ein Fehler oder Absturz kann dann nur von ihm kommen. Sie bekommen ihre Werte danach zurück, auch beim Anhalten oder Schließen. Im
  Beweis gelten alle Werte zusammen. Während des Laufs zählt eine Uhr herunter, wie lange er höchstens noch dauert. Ein Klick auf **Start** genügt: es nimmt jeden
  Schritt von selbst und sagt am Ende, ob jeder Kern den Beweis bestanden hat oder warum es vorher aufhören musste. Es geht in **beide Richtungen**: ein Kern, der auf
  einem durchgefallenen Wert steht, wird wieder hinauf gesucht. Man kann jederzeit anhalten und später an derselben Stelle
  fortsetzen.
- **Tests:** vierzehn fertige Testlisten (Empfohlen, Schnellcheck, Grenzwert, Volllast, Über Nacht, y-cruncher, Micro-Bursts …), je mit Zeit und Programm.
- **Erweitert:** was getestet wird (Programm, Befehlssatz, FFT-Bereich auch frei, Zeit auch „Auto", Runden, Threads, die
  y-cruncher-Algorithmen) und wie es läuft (Lastwechsel *Pausen*, *Schübe* oder *Spiel*, Reihenfolge der Kerne, Suche grob oder fein,
  Verhalten bei einem Fehler, Ton). Darunter steht dasselbe als Befehlszeile; *Speichern* und *Laden* sichern den Plan als Datei.

Unten: **Live anwenden** schreibt die geänderten Werte jetzt (bis zum Neustart). **Alle auf das Limit** trägt für jeden Kern die
tiefste Grenze ein und **Werte vom Start** das, was beim Öffnen galt; geschrieben wird erst mit *Live anwenden*. **BIOS-Liste** zeigt die Werte zum Eintragen im UEFI ([siehe unten](#werte-ins-bios-eintragen)); am Ende eines Laufs steht der Knopf
**Ins BIOS eintragen …** neben „Fertig" und öffnet dieselbe Liste. **Bei jedem Windows-Start** sichert die Werte, die gerade
gelten, und legt eine geplante Aufgabe an (`pbo resume`), die sie bei der Anmeldung schreibt; war ein Lauf unterbrochen, meldet
sie das und schreibt statt dessen die bewährten Werte.

**Lastwechsel *Spiel*** (Erweitert → Ablauf, oder `--transient game`) ist für Abstürze in Spielen wie League of Legends oder TFT
gedacht, die ein gleichmäßiger Test nicht findet: kurze Lastspitzen von wenigen Millisekunden im Takt eines Spiels (etwa hundert in
der Sekunde, unregelmäßig) und dazwischen ruhige Abschnitte mit einzelnen Spitzen, wie in einem Menü oder zwischen den Runden. Am
besten mit einer leichten Last (Prime95 SSE, kleinste FFTs), damit der Kern auf dem höchsten Takt bleibt. Der Sprung aus dem
Leerlauf auf den höchsten Takt ist der Moment, an dem ein zu tiefer Wert im Spiel versagt.

## Wie lange dauert Auto, und warum

Die Zahl auf den drei Kacheln ist der **ungünstigste Fall** für die gewählten Kerne und besteht aus drei Teilen:

| Phase | Was | Wie viel |
|---|---|---|
| 1 Prüfen | jeder Kern mit **zwei** Tests bei dem Wert, den er gerade hält | Kerne × 2 × Minuten (Schnell 2, Ausgewogen 3, Gründlich 6) |
| 2 Suche | nur Kerne, die noch tiefer können (mehr als der Sicherheitsabstand vom Limit entfernt) | je Kern: (Weg bis zum Limit ÷ Schritt + 1) Tests × Minuten (3, 5, 6) |
| 3 Beweis | jeder Kern mit **fünf** Lasten (Prime95 SSE, AVX, AVX2, y-cruncher, Rhythmus eines Spiels) | Kerne × 5 × Minuten (3, 6, 10) |

- **Phase 1 und 3 laufen immer ganz durch**, solange kein Kern durchfällt. Sie hängen nicht davon ab, wie tief ein Kern schon steht.
  Ein Kern auf −30 spart nur die Suche; er braucht den Beweis eher mehr, weil nichts anderes zeigt, dass er hält.
- **Phase 2 ist wirklich nur „höchstens":** gerechnet wird, dass jeder suchende Kern bis zum Limit sinkt. Ein Kern, der noch keinen Wert hält, beginnt beim gewählten Start (−20 bei X3D, sonst −15), nicht bei 0. Ein Kern, der bei −20
  durchfällt, hört dort auf. Auch ein Kern, der durchfällt, wird nicht bis nach oben zurückgesucht, sondern geht auf den letzten
  Wert, der hielt, plus Sicherheitsabstand.
- Bei **acht Kernen** und Schnell sind Phase 1 und 3 zusammen **2,5 Stunden**, bei Ausgewogen 4,8, bei Gründlich 8,3. Mehr als diese
  Zeit lässt sich mit Auto nicht sparen; ist man schon dort, bleibt nur ein anderer Test (Reiter *Tests*).
- Ändert man **Schritt** oder **Sicherheit**, rechnen die Kacheln neu.

## Der schnellste Weg zu einem guten Ergebnis

Nichts davon ist Handarbeit: **Auto starten und die Vorauswahl lassen.** Sie ist schon der schnelle Weg, passend zum Prozessor:
*Schnell*, Schritt 5, Sicherheit 3, Start bei −20 (X3D) oder −15 (alle anderen). Wer sie ändern will, öffnet die *Feineinstellung*; man muss aber nicht.

Es spart an drei Stellen:

- **Der Startwert.** Ein Kern, der noch keinen Wert hält, beginnt nicht bei 0, sondern beim gewählten Start. Die Zeitanzeige
  rechnet damit. Ein tieferer Start spart im Normalfall Tests; im ungünstigsten Fall (der Kern fällt gleich beim ersten durch und
  muss ganz hinauf) kostet er etwas mehr, deshalb zeigt die Zeit für −20 eine Spur mehr als für −15.
- **Fällt ein Kern durch, kümmert sich Auto darum.** Er geht auf den letzten Wert zurück, der hielt, plus Sicherheitsabstand;
  hat noch nichts gehalten, sucht Auto ihn Schritt für Schritt hinauf. Mit *Fortsetzen* läuft es dort weiter, wo es stand.
- **Der Schritt:** 5 statt 3 spart rund ein Fünftel der Gesamtzeit, und der Sicherheitsabstand fängt ab, dass er gröber ist.

Zeit im ungünstigsten Fall mit der Vorauswahl, acht Kerne, an denen noch nie etwas eingestellt wurde:

| | Schnell | Ausgewogen | Gründlich (Schritt 1) |
|---|---|---|---|
| X3D (Start −20) | **4,5 h** | 8,1 h | 25,0 h |
| alle anderen (Start −15) | **4,1 h** | 7,5 h | 21,0 h |

Davon sind **2,5 Stunden fest** (Phase 1 und 3 bei Schnell); die Suche in Phase 2 ist der Rest und nur der ungünstigste Fall: jeder
Kern hört an seiner Grenze auf.

**Danach:**

1. **Erst benutzen, dann festschreiben.** Ein paar Stunden bis Tage mit dem, was du wirklich tust (Spiele, Arbeit). Erst danach
   ins BIOS eintragen oder „Bei jedem Windows-Start" einschalten. *Werte vom Start* bleiben als Rückweg. Das letzte bewiesene Ergebnis
   bleibt aufgehoben: *BIOS-Liste*, *Letztes Ergebnis* setzt es wieder.
2. **Länger beweisen:** *Weiter prüfen* auf der Ergebnisseite, oder *Am Ende: Weiter prüfen*, läuft weitere Runden, zum Beispiel über Nacht.
   Nach sechs Runden war jede Größe mit jedem Befehlssatz dran.
3. **Stürzt ein Kern im Alltag ab,** sagt PboStudio es beim nächsten Öffnen: welche Kerne Windows nennt und was sie hielten. *Als instabil
   merken* vermerkt diese Werte, und Auto nimmt die Kerne wieder hoch. `pbo whea` zeigt die ganze Liste. Wer selbst suchen will, wählt
   den Kern aus und prüft ihn im Reiter *Tests* mit *Micro-Bursts* (leichte, wechselnde Last findet Kerne, die unter Volllast
   halten und im Alltag nicht). Fällt er durch, wird der Wert vermerkt, und *Fortsetzen* in Auto setzt den Kern neu. Es muss kein
   Wert von Hand geändert werden.
4. **Gründlich oder Schritt 1 nur, wenn sich die letzten ein, zwei Zähler lohnen:** es kostet ein Mehrfaches, der Gewinn je Zähler
   wird kleiner und die Absturzgefahr größer.

Was **nicht** hilft: ein kürzerer Test als 2 bis 3 Minuten (er findet instabile Kerne nicht zuverlässig) und das Weglassen der
Prüfung unter echter Last.

## Werte ins BIOS eintragen

Die Werte, die das Programm schreibt, gelten bis zum Neustart. Dauerhaft sind sie nur im UEFI (oder mit der Anmeldeaufgabe).
Öffne dazu die **BIOS-Liste** (unten) oder, am Ende eines Laufs, **Ins BIOS eintragen …**:

1. In das UEFI starten (meist mit der Taste Entf beim Hochfahren).
2. *Advanced*, *AMD Overclocking*, *Precision Boost Overdrive*, *Curve Optimizer* (die Namen sind je nach Mainboard-Hersteller
   etwas anders).
3. *Curve Optimizer* auf **Per Core** stellen.
4. Für jeden Kern **Sign: Negative** und **Magnitude** gleich der Zahl ohne Minus (−27 wird 27). Die Liste im Programm schreibt
   dazu „(Negativ, 27)".
5. Speichern und neu starten. Im Programm bei **Werte vom Start** ansehen: Es müssen dieselben Zahlen bei denselben Kernen
   stehen. **Wie die Kerne gezählt werden, kann je Mainboard anders sein**; stimmt es nicht, sind zwei Kerne vertauscht.

Das UEFI nimmt Werte nur in dem Bereich an, den der Prozessor erlaubt (bei Zen 3 bis −30).

## Über Nacht und ohne Fenster

- **`pbo auto`** macht auf der Befehlszeile dasselbe wie Auto im Fenster: prüfen, suchen, beweisen, eine Phase nach der anderen, bis
  die Kampagne fertig ist (`--intensity fast|normal|thorough`, dazu `--step`, `--guardband`, `--start`, `--cores`). Es muss
  als Administrator laufen wie alle Befehle.
- **Selbst weitermachen nach einem Absturz** ist ausgeschaltet, solange man es nicht einschaltet: im Fenster in der
  Feineinstellung *Nach Absturz: Weitermachen*, oder einmal `pbo autostart on --continue` (beides legt die Anmeldeaufgabe an).
  Dann geschieht nach einem Absturz Folgendes: der Rechner startet, bei der Anmeldung kommen die **bewährten Werte** zurück, und
  **das PboStudio-Fenster öffnet sich** (es gibt keine schwarze Konsole). Es sagt, wie lange es noch dauert (bis Windows **drei Minuten** läuft; früher könnte ein weiterer Absturz Windows in die automatische Reparatur bringen), und
  dort lässt sich mit *Nicht weitermachen* (oder mit `pbo resume --cancel`) stoppen. Danach macht Auto dort weiter, wo es stand,
  sichtbar im Fenster und **bis zum Ende der Kampagne**; ein Klick auf *Stopp* beendet das. **Höchstens dreimal hintereinander:**
  ein Kern, der den Rechner immer wieder abstürzen lässt,
  soll keine Endlosschleife auslösen; danach wartet das Programm auf dich (`pbo whea` und `pbo knowledge` zeigen, was los war).
- Damit das Ganze nachts ohne dich geht, muss der Rechner sich nach dem Neustart **selbst anmelden** und nicht schlafen gehen:
  `pbo ready` prüft das (Anmeldeaufgabe, automatische Anmeldung, Ruhezustand, Speicherplatz, Temperatur).
- ***Am Ende: Ausschalten*** schaltet den Rechner danach aus; zwei Minuten lang lässt sich das stoppen. Unter *System*, *Einstellungen*
  kann man die Adresse eines eigenen Discord-Webhooks eintragen, der dann eine Nachricht bekommt; ohne Adresse wird nichts gesendet.
  Auf der Befehlszeile: `--keep-proving`, `--shutdown`, `--webhook`.
- **Was an der Hardware gesehen ist:** ein erzwungener Neustart mitten in Auto (`shutdown /r /f`), mit der Anmeldeaufgabe: bei der Anmeldung wurde der Absturz erkannt und dem Kern angelastet, der Wert zurückgesetzt, das Fenster öffnete sich (ohne Konsole) und nach der Wartezeit ging Auto weiter. Dass das Fenster nach einem Schritt von selbst den nächsten nimmt und die Kampagne beendet, der Countdown im Fenster und das Stoppen sind ohne Neustart nachgestellt gesehen. **Nicht gesehen:** ein Absturz, bei dem der Strom wegbleibt oder der Rechner hängt; für das Programm hinterlässt er dieselben Spuren (ein Lauf, der nicht zu Ende ging, und eine andere Startzeit des Rechners), aber er war nicht dabei.
- **`pbo report`** schreibt eine Datei `pbo-report.txt` neben das Programm: Fassung, was der Prozessor hält, was das Programm sich
  gemerkt hat, die Machine Checks der letzten 90 Tage, wie Auto gestartet wurde und das Ende des Protokolls. Sie ist für
  Fehlermeldungen gedacht; sieh sie dir an, bevor du sie anhängst (sie nennt Prozessor und BIOS-Version).
- Kleinigkeiten für Tests: `--pause N` (Sekunden Ruhe zwischen zwei Kernen, damit der nächste kühl startet), `--yc-tests A,B,C`
  und `--yc-memory MB` (die Tests von y-cruncher und sein Speicher je logischem Prozessor).

## Mit einem Agenten steuern (MCP)

Ein Agent wie Claude kann PboStudio bedienen, über das Model Context Protocol. In Claude Code richtet man es einmal ein, mit dem
eigenen Pfad:

```powershell
claude mcp add pbostudio -- C:\Pfad\zu\pbo.exe mcp
```

Andere Programme nehmen dieselben zwei Angaben: den Befehl `pbo.exe` und das Argument `mcp`.

1. **PboStudio wie gewohnt öffnen** und die Frage von Windows bestätigen. Der Agent kann das nicht.
2. **Lesen geht sofort:** Werte, Messwerte, Gelerntes, Protokoll, Hardwarefehler, wie weit ein Lauf ist.
3. **Für alles andere den Schalter AGENT oben rechts umlegen.** Dann kann der Agent, was man selbst im Fenster kann: Tests und das
   ganze Auto starten und anhalten, Werte setzen, Einstellungen ändern, Testprogramme einrichten. Das Fenster zeigt, was er tut, und
   *Anhalten* geht dort jederzeit.

Der Schalter ist nach jedem Start aus, und kein Programm kann ihn umlegen. Der erlaubte Wertebereich, das Rücklesen und „ein Lauf zur
Zeit" gelten auch für den Agenten. **Ein zu tiefer Wert kann den Rechner abstürzen lassen:** vorher speichern, was offen ist.

## Was das Programm auf den Prozessor schreibt

Nur die Curve-Optimizer-Werte der Kerne, jeden mit **Rücklesen**; nie einen Wert über 0; bei Zen 3 nie tiefer als −30. Bricht man
einen Lauf ab, stellt das Programm die Werte wieder her. Vor dem ersten Lauf, der Werte ändert, macht es einen Wiederherstellungspunkt von
Windows, höchstens einen am Tag (unter *System*, *Einstellungen* abschaltbar; ist der Computerschutz aus, sagt es das und läuft trotzdem). Ein Test der gehaltenen Werte (`pbo run`) schreibt nichts.

## Nach einem Absturz

Ein Absturz mitten im Lauf ist ein erwartetes Ergebnis, kein Fehler des Programms. Bei der Anmeldung (wenn die Aufgabe angelegt ist, sonst beim
nächsten Lauf oder mit `pbo resume`) vermerkt das Programm den Wert, der lief, als durchgefallen (ein Neustart, der kein Absturz war, etwa für ein Windows-Update, belastet keinen Kern), schreibt die bewährten Werte zurück
(`pbo resume`) und nennt die Machine Checks, die Windows für den Absturz aufgezeichnet hat, mit dem Kern, den jeder nennt.
`pbo whea` listet die ganze Vorgeschichte, auch Abschalter ohne Machine Check; es sagt auch, wenn das Systemprotokoll geleert wurde.

## Dateien

Alles liegt im Ordner `runs\` neben dem Programm: `core_knowledge.json` (was je Kern gehalten hat und durchgefallen ist, mit der
BIOS-Version und dem Prozessor; nach einem BIOS-Update oder mit einem anderen Prozessor wird sie als `core_knowledge.bios-….json` beiseitegelegt, und die Kerne werden neu gemessen), `co_saved.json` (die gesicherten Werte), `settings.json` und `logs\` (ein Protokoll je Tag, der Tag endet um
06:00; **nichts wird von selbst gelöscht**). `pbo import` übernimmt, was eine 1.x-Fassung hinterlassen hat.

## Grenzen, ehrlich

- **Echte Fehler hat das Programm auf einem Ryzen 9 7950X3D gefunden** (Rechenfehler in Prime95, ein Machine Check am richtigen
  Kern, ein harter Absturz). Auf dem 5800X3D, an dem es entwickelt wird, ist noch kein Kern durchgefallen.
- **Ist der Prozessor länger an seiner Temperaturgrenze,** senkt er den Takt. Der Test läuft weiter. Protokoll und Fenster nennen den
  Kern und wie viel MHz es kostet. Das ist verschenkte Leistung: eine schnellere Lüfterkurve, mehr Luft im Gehäuse oder ein neu
  montierter Kühler mit frischer Wärmeleitpaste holen sie zurück. Auf Zen 4 und Zen 5 ist die Grenze bisher nicht lesbar.
- **Ein ganzes Auto über alle Kerne ist noch nicht auf einem Prozessor bis zum Ende gelaufen**, nur auf drei Kernen und, über alle
  Tiefen und Schrittweiten, auf simulierten.
- Ein Test, der besteht, beweist nur, dass es **in diesem Test** hielt. Ein Spiel mit leichter, wechselnder Last kann einen
  Kern anders fordern; deshalb gibt es Lastwechsel und das Sicherheitsabstand-Maß („Abstand", Voreinstellung 3 Schritte über dem,
  was gehalten hat).
- Das Programm ist **nicht signiert**. `pbo version` und `pbo hash DATEI` zeigen die Prüfsumme, mit der man ein Original von einer
  Kopie unterscheidet.
- **Windows Defender kann das Programm melden** (zum Beispiel als `Behavior:Win32/Execution.A!ml`, eine Verhaltenserkennung mit maschinellem Lernen). Das ist ein Fehlalarm, aber ein verständlicher: das Programm ist unsigniert, verlangt Administratorrechte, schreibt über einen Treiber in Prozessorregister und kann eine Anmeldeaufgabe anlegen. Bei der Entwicklung hat Defender einmal das Programm beendet, die Anmeldeaufgabe gelöscht und die Datei in Quarantäne gesteckt. Wenn das bei dir passiert: der Quelltext liegt offen vor, die Prüfsumme (`pbo version`, `SHA256SUMS.txt` der Veröffentlichung) zeigt, dass es die Datei der Veröffentlichung ist; Defender lässt sich unter *Schutzverlauf* „auf dem Gerät zulassen“, und die Datei lässt sich bei Microsoft als Fehlalarm melden (Microsoft Security Intelligence, „Submit a file“). Zuerst gemeldet wurde der Lauf über die Anmeldeaufgabe; ob sie die Ursache ist, ist nicht geklärt.
