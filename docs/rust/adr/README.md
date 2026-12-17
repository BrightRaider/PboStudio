# Entscheidungen (ADR)

Ein ADR hält **eine** Entscheidung fest: warum sie nötig war, was gilt, was verworfen wurde, welche Folgen sie hat. Der Code
zeigt, *was* ist; hier steht, *warum*.

## Regeln

1. **Wann:** bei allem, was später jemand fragen oder aus Versehen rückgängig machen würde: Verhalten gegenüber der Hardware,
   Sicherheit und Rechte, Dateiformate, Schnittstellen, Abhängigkeiten, Ablauf der Veröffentlichung, neue große Funktionen.
   Nicht für Fehlerkorrekturen, die nur herstellen, was schon entschieden ist, und nicht für Kleinigkeiten der Oberfläche.
2. **Zuerst das ADR, dann der Code.** Für eine neue Funktion steht das ADR auf *Angenommen*, bevor sie gebaut wird.
3. **Der Eigentümer nimmt an.** Wer schreibt, schlägt vor. *Angenommen* steht nur da, wenn der Eigentümer zugestimmt hat.
4. **Der Status sagt die Wahrheit.** Weicht der Code ab, steht das hier, mit dem Punkt, der abweicht.
5. **Ein ADR beschreibt, was gilt.** Ändert der Eigentümer eine Entscheidung, wird sie hier geändert, mit Datum im Status; die alte
   Fassung steht in der Git-Historie. Fällt sie ganz weg, bleibt die Datei mit dem Vermerk *Abgelöst durch*.
6. **Im Review** wird der Code auch gegen die ADR gelesen, und vor einer Veröffentlichung wird diese Tabelle durchgesehen
   ([ADR-0016](0016-wann-etwas-fertig-ist.md)).

**Status:** *Vorgeschlagen* · *Angenommen* (noch nicht oder nicht ganz gebaut) · *Umgesetzt* · *Teilweise umgesetzt* ·
*Abgelöst durch ADR-…*

## Übersicht (Stand 2026-12-16)

| ADR | Entscheidung | Status | Was fehlt |
|---|---|---|---|
| [0001](0001-neubau-in-rust.md) | Neubau in Rust; C# endet mit 1.1.3 | Umgesetzt | |
| [0002](0002-spezifikation-zuerst.md) | Spezifikation als Testvektoren | Umgesetzt | |
| [0003](0003-workspace-und-abhaengigkeiten.md) | Workspace und Abhängigkeiten | Umgesetzt | |
| [0004](0004-zuerst-ohne-fenster.md) | Zustandsmaschine im Kern | Umgesetzt | |
| [0005](0005-smu-zugriff.md) | Prozessor direkt über den Treiber | Umgesetzt | Ergänzung zu Punkt 3 (Issue 11, Zen-4-Messwerte) gebaut, Zustimmung offen |
| [0006](0006-prozesssteuerung.md) | Prozesssteuerung, immer zurücksetzen | Umgesetzt | |
| [0007](0007-fehlererkennung.md) | Fehlererkennung | Umgesetzt | Hinweis an der Temperaturgrenze noch nicht veröffentlicht |
| [0008](0008-persistenz-und-wiederaufnahme.md) | Dateien und Wiederaufnahme | Umgesetzt | `core_knowledge.json` ohne `schema_version` |
| [0009](0009-oberflaeche.md) | Oberfläche | Umgesetzt | |
| [0010](0010-verteilung.md) | Eine EXE, geprüfte Module | Teilweise umgesetzt | Beschreibung in der Anmeldeaufgabe; Update zeigt nur an |
| [0011](0011-texte-und-sprachen.md) | Texte und Sprachen | Umgesetzt | |
| [0012](0012-pruefstrategie.md) | Prüfstrategie | Abgelöst durch 0016 | |
| [0013](0013-lizenz-und-herkunft.md) | Lizenz und Herkunft | Umgesetzt | Bestätigung des Eigentümers; Lizenztexte noch nicht veröffentlicht |
| [0014](0014-einbettbar.md) | Eigenständig, aber einbindbar | Umgesetzt | |
| [0015](0015-ein-ablauf-fuer-auto.md) | Ein einziger Ablauf für Auto | Umgesetzt | noch nicht veröffentlicht |
| [0016](0016-wann-etwas-fertig-ist.md) | Wie geprüft wird, wann etwas fertig ist | Angenommen | ganzer Lauf über alle Kerne |
| [0017](0017-steuerung-durch-agenten.md) | Steuerung durch Agenten (MCP) | Umgesetzt | ganzes Auto über den Agenten noch nicht gesehen; noch nicht veröffentlicht |
| [0018](0018-was-die-rust-fassung-koennen-muss.md) | Was die Rust-Fassung können muss | Umgesetzt | Einrichten auf einem Rechner ohne Treiber nicht gesehen; noch nicht veröffentlicht |

## Vorlage

```markdown
# ADR-NNNN: Titel, der die Entscheidung nennt

- **Status:** Vorgeschlagen
- **Datum:** JJJJ-MM-TT

## Kontext
Was ist los, was zwingt zu einer Entscheidung? Belege statt Vermutungen.

## Entscheidung
Nummerierte Punkte, jeder prüfbar.

## Alternativen
Was verworfen wurde und warum.

## Folgen
Was es kostet, was dadurch schwerer wird.

## Prüfung
Woran man sieht, dass es gilt.
```
