# ADR-0016: Wie geprüft wird und wann etwas fertig ist

- **Status:** Angenommen vom Eigentümer (2026-12-16). Teilweise umgesetzt: Prüfskript und Simulation vorhanden, ein ganzer Lauf
  über alle Kerne steht aus. Löst [ADR-0012](0012-pruefstrategie.md) ab
- **Datum:** 2026-12-16

## Kontext

1.2.0 wurde als fertig veröffentlicht. Prime95 ließ sich bei niemandem über das Programm installieren, und Auto kam auf vielen
Prozessoren nicht ans Ende, auch noch in 1.2.2. Die Teile waren getestet, der Weg eines Nutzers nicht: leerer Ordner,
Einrichtung, Auto bis zum Schluss. Dass ein ganzer Lauf über alle Kerne nie stattgefunden hatte, stand nur als Restpunkt da.

Dazu kommt: Das Programm urteilt über Hardware, aber zur Verfügung steht ein Gerät. Annahmen, die dort zufällig stimmen, waren
anderswo schon falsch.

## Entscheidung

**Vier Ebenen, von billig nach teuer:**

1. **Einheitentests und Testvektoren** für den Kern ([ADR-0002](0002-spezifikation-zuerst.md)).
2. **Simulation ganzer Abläufe** mit dem Code, der ausgeliefert wird ([ADR-0015](0015-ein-ablauf-fuer-auto.md)).
3. **`rust/release-check.ps1`:** Format, Lints, alle Tests, jede Download-Adresse gegen ihre Prüfsumme, das Programm allein in
   einem leeren Ordner richtet sich ein, jede Last von Auto läuft mit den frisch installierten Programmen.
4. **Lauf an einem echten Prozessor**, im Fenster, bis zum Ergebnis.

**Zwei Regeln für Tests:**

- Ein Test baut nie nach, was er prüfen soll. Er ruft den ausgelieferten Code auf.
- Ein Test für einen behobenen Fehler muss rot werden, wenn man den Fehler wieder einbaut. Das wird einmal ausprobiert.

**Fertig und zu veröffentlichen ist eine Fassung, wenn Ebene 1 bis 3 grün sind und Ebene 4 gelaufen ist:**

| Was sich geändert hat | Lauf an der Hardware |
|---|---|
| Auto, Suche, Fehlererkennung, Teststart oder Schreibweg | ganzes Auto über **alle Kerne** (zwei bis vier Stunden) |
| anderes Verhalten im Fenster oder rund um einen Lauf | ganzes Auto auf **einem Kern** (etwa 26 Minuten) |
| nur Texte, Doku, Einrichtung | keiner |

**Ehrlichkeit:** Was nicht geprüft ist, erfährt der Eigentümer vor der Veröffentlichung als Erstes, nicht als Restpunkt. Die
Release Notes nennen nur, was geprüft ist.

## Alternativen

- **Nur die CI.** Verworfen: sie hat keinen Ryzen und keine Rechte am Prozessor.
- **Alle Kerne bei jeder Fassung.** Verworfen: mehrere Stunden Lauf für eine Textänderung.
- **Aufgezeichnete Gespräche mit dem Prozessor und automatischer Bildvergleich** (ADR-0012). Verworfen, siehe
  [ADR-0005](0005-smu-zugriff.md) und [ADR-0009](0009-oberflaeche.md).

## Folgen

- Läufe an der Hardware brauchen die Zustimmung des Eigentümers und finden tagsüber statt.
- Eine dringende Korrektur kann schneller nötig sein. Dann entscheidet der Eigentümer, und die Release Notes sagen, dass der Lauf
  aussteht.
- Andere Prozessorfamilien prüfen Tester; `pbo diag` und `pbo report` liefern, was dafür gebraucht wird.

## Prüfung

Das Protokoll des Laufs kommt nach `docs/rust/evidence`.
