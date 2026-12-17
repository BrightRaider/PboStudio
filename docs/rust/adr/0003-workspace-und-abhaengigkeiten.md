# ADR-0003: Workspace und Abhängigkeitsregel

- **Status:** Umgesetzt. Geändert 2026-12-16 mit Zustimmung des Eigentümers; die frühere Fassung steht in der Git-Historie
- **Datum:** 2026-11-04

## Kontext

In C# liegen Entscheidungslogik, Zustand und Oberfläche in `MainWindow`. Ein Beispiel für die Folge: Die Tiefe, bis zu der
gesucht wird, wurde an zehn Stellen als Konstante gelesen und hing später plötzlich von Hardware und Nutzer ab. Und ein
Start, der abgebrochen wurde, wurde als Lauf verbucht, weil das nur im Fenster sichtbar war.

## Entscheidung

Ein Cargo-Workspace mit einer **Abhängigkeitsregel**: Pfeile zeigen nur nach unten.

```
pbo   (das Programm: Fenster, Befehlszeile, Helfer, Testprogramme, Dateien)
 ├─► pbo-ui    (Aussehen: Farben, Bausteine; kennt weder Prozessor noch Plan)
 ├─► pbo-app   (Plan, Texte, flache Nachrichten)  ──►  pbo-core
 ├─► pbo-smu   (Prozessor über den Treiber)       ──►  pbo-core, pbo-os
 ├─► pbo-os    (Windows: Prozesse, Job, Pipe)
 └─► pbo-core  (rein: kein Betriebssystem, keine Dateien, keine Uhr, kein Zufall)
```

1. **`pbo-core` hat keine Abhängigkeit** außer der Standardbibliothek. Zeit und Zufall kommen als Parameter.
2. **Was entscheidet, gehört in `pbo-core`.** Fenster, Befehlszeile und Helfer rufen es auf und entscheiden nichts selbst.
3. **`pbo-app` hängt nur von `pbo-core` ab** und enthält nichts, was aus GPL-Quellen abgeleitet ist ([ADR-0014](0014-einbettbar.md)).
4. **Ein Trait nur, wo es zwei Seiten gibt**, zum Beispiel `search::Rig` (Prozessor und Simulation). Keine auf Vorrat.
5. **Ein neues Crate nur bei einer echten Grenze**, die der Compiler bewachen soll. Testprogramme, Dateien und Befehlszeile
   bleiben Module von `pbo`.

## Alternativen

- Ein einziges Crate mit Modulen. Verworfen: Die Regel wird nicht vom Compiler durchgesetzt.
- Viele kleine Crates. Verworfen: Aufwand ohne Gewinn; die obige Aufteilung folgt den echten Grenzen.

## Folgen

- Der Compiler setzt durch, was in C# Disziplin war: kein Betriebssystemaufruf im Kern.
- Was in `pbo` liegt und Hardware braucht, ist schwer zu testen. Deshalb wandert Logik von dort in den Kern, sobald sie mehr als
  eine Verzweigung hat.

## Prüfung

`cargo tree -p pbo-core` zeigt keine anderen Abhängigkeiten als `std`. Eine Prüfung im CI schlägt fehl, wenn es anders ist.
