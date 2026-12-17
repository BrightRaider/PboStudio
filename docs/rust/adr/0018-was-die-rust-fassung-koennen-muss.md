# ADR-0018: Was die Rust-Fassung können muss

- **Status:** Umgesetzt (an der Hardware gesehen: Punkt 2 und 8, [Beleg](../evidence/e7-5800x3d-other-cores-at-0.txt), dazu Ausschalten und Zurückrufen, ein echter Absturz in der Erkennung und die Nachricht an einen Empfänger auf demselben Rechner; nicht gesehen: Punkt 1 ohne Treiber; veröffentlicht als Vorabversion 1.3.0 am 2026-12-18)
- **Datum:** 2026-12-16

## Kontext

Das Ziel des Eigentümers: **besser und einfacher als CoreCycler.** Der Vergleich mit CoreCycler 0.11.0.3 und mit der eigenen
C#-Fassung 1.1.3 am 2026-12-16 ergab, dass die Rust-Fassung es an mehreren Stellen verfehlt:

1. **Erster Start.** Ohne PawnIO zeigt das Fenster „Administratorrechte nötig" und einen rohen Treiberfehler, ohne Knopf, der hilft.
2. **Falscher Kern.** Während ein Kern getestet wird, behalten die anderen ihren Undervolt. Stürzt einer von ihnen ab, wird es dem
   getesteten angelastet. C# konnte die anderen auf 0 setzen, Rust nicht.
3. **Schwacher Beweis.** 64 von 67 protokollierten Tests kamen nie durch ihre Arbeitsliste, und jeder begann wieder vorn. Kern 4
   bestand bei -28 und -30 und ging im Spiel unter.
4. **Absturz im Alltag.** C# fand den Absturz, den Windows einem Kern zuschreibt, und bot an, ihn zu merken. In Rust fehlte das.
5. **Nach einem Absturz** ging Auto nach einer Minute weiter. Zwei Abstürze kurz nach dem Start bringen Windows in die
   automatische Reparatur.
6. Weggefallen waren auch: Wiederherstellungspunkt, Ausschalten nach dem Lauf, Nachricht aufs Telefon, Prüfung von RAM-Takt und
   BIOS-Alter, der Bericht als Seite und die Pause zwischen den Kernen im Fenster.

## Entscheidung

1. **Ein Knopf richtet alles ein:** Treiber und beide Testprogramme, nacheinander. Danach öffnet das Fenster den Prozessor selbst,
   ohne Neustart des Programms.
2. **Beim Suchen und Prüfen stehen die anderen Kerne auf 0**, beim Beweis gelten alle Werte zusammen. Auf jedem Weg hinaus (Ende,
   Abbruch, Fehler, geschlossenes Fenster) bekommt jeder Kern seinen Wert zurück. Nach einem Absturz tut das die
   Wiederaufnahme. Ein eigener Test lässt die anderen Kerne in Ruhe, außer man wählt es.
3. **Ein Absturz trifft den Kern, den Windows nennt**, wenn er einen Undervolt hielt und der getestete nicht genannt ist; sonst den
   getesteten.
4. **Der Beweis hat fünf Lasten** (`pbo_core::proof`): Prime95 mit SSE, AVX und AVX2, y-cruncher und der Rhythmus eines Spiels. Jede
   Runde nimmt andere Teile des FFT-Bereichs, auch über Neustarts hinweg. Nach sechs Runden ist alles gelaufen.
5. **Weiter beweisen:** Nach dem Ende von Auto, oder von Anfang an gewählt, läuft der Beweis Runde um Runde, bis jemand anhält oder
   ein Kern versagt. Das Ergebnis sagt, wie viele Runden die Werte hielten.
6. **Abstürze im Alltag** werden beim Öffnen des Fensters gesucht und mit dem Wert von damals angezeigt. Gemerkt werden sie nur,
   wenn der Mensch es sagt. Ist der Wert von damals nicht bekannt, steht das da.
7. **Nach einem Absturz** geht Auto frühestens weiter, wenn Windows drei Minuten läuft.
8. **Vor dem ersten Lauf, der Werte ändert,** macht das Programm einen Wiederherstellungspunkt, höchstens einen am Tag, abschaltbar.
   Geht es nicht, sagt es das und fängt trotzdem an. Es benutzt die Funktion von Windows und startet keine PowerShell.
9. **Am Ende von Auto:** nichts tun oder ausschalten (zwei Minuten Frist, zurückrufbar). Das Ergebnis wird behalten und kann nach
   einem Neustart wieder gesetzt werden. Werden die Werte bei jedem Start gesetzt, gelten ab dann die bewiesenen.
10. **Nachricht** an eine eigene Adresse (Discord oder gleichwertig), nur https, nur wenn eine eingetragen ist. Sonst geht nichts
    hinaus.
11. **RAM-Takt und BIOS-Alter** werden gezeigt, wenn sie auffallen. Was sich nicht lesen lässt, wird nicht beurteilt.

**Bewusst nicht übernommen:**

| Was | Warum |
|---|---|
| Ruhezustand nach dem Lauf | der Prozessor verliert dabei die Werte; Ausschalten ist ehrlicher |
| Ein Thread abwechselnd auf beiden Seiten eines Kerns | beide Threads zugleich gibt es und ist strenger |
| Reihenfolge von Hand, y-cruncher-Programm von Hand, Priorität | brachte keinen Fehler zutage, den die anderen Einstellungen nicht finden |
| Tiefster Wert von Hand | er kommt aus der Prozessorfamilie; zwei Grenzen in Suche und Kampagne ließen Auto hängen ([ADR-0015](0015-ein-ablauf-fuer-auto.md)) |
| „WHEA-Warnung ist kein Fehler" | eine korrigierte Prüfmeldung des Kerns ist das erste Zeichen eines zu tiefen Werts |
| Intel, Linpack, Aida64 | kein Ziel des Programms |

## Alternativen

- **Isolation nur auf Wunsch** (wie in C#, dort aus). Verworfen: wer sie nicht kennt, bekommt den falschen Kern genannt.
- **Den Beweis nur länger machen.** Verworfen: dieselben paar FFT-Größen länger zu rechnen findet nichts Neues.
- **Abstürze im Alltag ohne Frage merken.** Verworfen: ob der Wert damals galt, weiß nur der Mensch sicher.

## Folgen

- Der Beweis wird je Kern um eine Last länger.
- Die Suche schreibt mehr Werte. Jeder Weg hinaus muss sie zurückgeben.
- „Besser als CoreCycler" wird öffentlich erst behauptet, wenn es am selben Kern gemessen ist.

## Prüfung

Tests: `proof.rs` (sechs Runden sehen jeden Teil mit jedem Befehlssatz), `interrupted.rs` (wem ein Absturz angelastet wird),
`parking.rs`, `daily.rs`, `around.rs`, `platform.rs`, Simulation in `search.rs`. An der Hardware: Werte vor und nach einem Lauf mit
geparkten Kernen, auch nach einem Abbruch. Ein ganzer Lauf über alle Kerne steht aus ([ADR-0016](0016-wann-etwas-fertig-ist.md)).
