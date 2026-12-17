# ADR-0007: Fehlererkennung — ein Kern besteht nur, wenn er getestet wurde

- **Status:** Umgesetzt (noch nicht veröffentlicht). Geändert 2026-12-16 mit Zustimmung des Eigentümers; die frühere Fassung steht in der Git-Historie
- **Datum:** 2026-11-04

## Kontext

Vier unabhängige Signale entscheiden über „durchgefallen": Meldung der Engine, Prozess verschwunden, Machine Check
(WHEA), Kern ohne Last. Die Durchsicht von 1.1.2 fand in dreien davon einen Fehler, bei dem ein Kern **bestand, ohne
getestet worden zu sein**: Fehlerzeilen wurden über die Lesegrenze hinaus als gelesen markiert; ein abgelehnter Tiefwert
wurde als bestanden gebucht; ein Machine Check wurde über eine ungemessene Annahme (APIC-Id = Prozessornummer) einem
anderen Kern zugeschrieben.

## Entscheidung

1. **Logdateien nur zeilenweise vollständig** (`LogTail`): Nichts hinter dem letzten Zeilenumbruch wird gelesen, bevor dahinter
   ein Umbruch steht. (I2)
2. **Getestet und verbucht wird nur der Wert, den der Prozessor wirklich hält** (Rücklesen). Behält er nach zwei Versuchen einen
   weniger tiefen, ist das seine Grenze: der wird getestet, und tiefer wird nicht mehr verlangt. Hat noch kein Schreibzugriff
   gewirkt oder hält der Kern etwas Tieferes, endet die Suche dieses Kerns ohne Ergebnis. (I1)
3. **Machine Checks über die gemessene APIC-Tabelle.** Nennt ein Machine Check keinen Prozessor, zählt er gegen den getesteten
   Kern: ein zu Unrecht belasteter Kern kostet einen Durchlauf, ein zu Unrecht freigesprochener kostet Vertrauen. (I4)
4. **Schwere WHEA-Fehler (Ereignis 18) werden gezielt abgefragt**, nicht aus den letzten Einträgen gefiltert.
5. **Absturz heißt:** der Rechner ist nach dem letzten Stand neu gestartet, und Windows hat davor kein sauberes Herunterfahren
   vermerkt (Ereignis 6006 vor jedem Kernel-Power 41). Ein geschlossenes Programm und ein Windows-Update belasten keinen Kern.
   Ohne Beleg für ein sauberes Herunterfahren gilt es als Absturz. (I9)
6. **An der Temperaturgrenze läuft der Test weiter.** Der Prozessor ist dafür gebaut und schützt sich selbst; ein Abbruch würde nur
   Rechner mit schwächerer Kühlung ausschließen. Er senkt dort aber den Takt, und daran kann der
   Nutzer etwas ändern. Nach 30 Sekunden ohne Pause an der Grenze, die der Prozessor selbst meldet, steht es einmal je Kern im
   Protokoll, mit dem gemessenen Taktverlust. Das Fenster sagt es während des Laufs und beim Ergebnis, zusammen mit dem, was mehr
   Leistung bringt: bessere Kühlung. (I6) *Entschieden vom Eigentümer, 2026-12-16; ein Abbruch war vorgeschlagen und verworfen.*
7. **Ein Testprogramm, das gar nicht erst startet, zählt nicht gegen den Kern.** Ein Rechenfehler, ein Absturz des Testprogramms
   und ein Machine Check zählen immer.

## Alternativen

- Zeilen wie bisher bis zum Dateiende lesen. Verworfen: Fehlalarm unmöglich, Fehlbestehen möglich.
- Unklare WHEA-Zuordnung verwerfen (heutiges Verhalten). Verworfen, siehe Punkt 3.

## Folgen

- Mehr Durchläufe wiederholen, wenn die APIC-Tabelle nicht lesbar ist. Das ist gewollt.
- Der Engine-Adapter (Prime95, y-cruncher) bleibt klein: er liefert Zeilen, `pbo-core` entscheidet.

## Prüfung

`LogTailTests`, `RunnerSafetyTests`, `ApicTopologyTests`, `InterruptedRunTests` werden Vektoren. Jeder Vektor muss gegen eine
absichtlich kaputte Implementierung scheitern ([ADR-0016](0016-wann-etwas-fertig-ist.md)).
