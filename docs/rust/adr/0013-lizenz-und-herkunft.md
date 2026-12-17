# ADR-0013: Lizenz und Herkunft

- **Status:** Teilweise umgesetzt, Stand 2026-12-16 ([Übersicht](README.md)) — braucht eine Bestätigung des Eigentümers
- **Datum:** 2026-11-04

## Kontext

Das Repository steht unter **GPL-3.0**. Einbezogen sind: ZenStates-Core (GPL-3.0, wird upstream von irusanov gepflegt, mit
lokalen Änderungen als `external/zenstates-local-patches.diff`), die signierten PawnIO-Module (**LGPL-2.1**, unverändert,
Release 0.2.4), Prime95 und y-cruncher (Programme Dritter, nur im Offline-Paket mitgeliefert) und künftig egui (MIT oder
Apache-2.0). Das Aussehen der anderen Programme des Eigentümers wird als Werte und Beschreibung übernommen, nicht als Quelltext.

Der Neubau übernimmt **Daten und Wissen**, nicht Quelltext, aus ZenStates-Core: Befehls-IDs, Tabellenlayouts, Kernlayout und
Kommentare.

## Entscheidung

1. **PboStudio bleibt unter GPL-3.0.**
2. **Aus ZenStates-Core abgeleitete Daten** (`pbo_core::families`) tragen **Herkunftsvermerk** (Datei, Zeile, Version) und einen
   Hinweis auf die Lizenz. Es wird kein Quelltext übersetzt, den man nicht ohnehin unter GPL-3.0 weitergeben dürfte; die Daten
   sind es ohnehin.
3. **PawnIO-Module** werden unverändert und mit Lizenztext (`COPYING`) und Quellverweis mitgeliefert. Sie sind Daten, die der
   Treiber lädt; es gibt keine Verlinkung mit dem Programm.
4. **Quelltext aus den privaten Programmen des Eigentümers kommt nicht in dieses Repository** (seine Entscheidung). Farben, Maße und Schrift sind
   Werte und stehen in `pbo-ui`; `pbo-ui` wird neu geschrieben ([ADR-0009](0009-oberflaeche.md)). Der egui-Renderer
   mit der Glättung (falls gebraucht) ist fremder Code und bekommt seinen Originaltext und einen Vermerk zur Änderung.
5. **Fremde Crates nur mit einer Lizenz, die sich mit GPL-3.0 verträgt.** Die Liste entsteht aus `cargo tree` und `cargo metadata` (Punkt 7).
6. **Prime95 und y-cruncher werden nicht mitgeliefert**, sondern von der Seite des Herstellers geholt ([ADR-0010](0010-verteilung.md)).
7. **Jedes Release bringt die Lizenztexte mit:** die eigene Lizenz mit dem Hinweis auf den Quelltext, die der PawnIO-Module und
   eine Liste der eingebundenen fremden Crates. Sie stecken in der EXE (`pbo licenses`); `rust/third-party.ps1` erzeugt die Datei
   `rust/THIRD-PARTY.txt` aus dem, was wirklich eingebunden ist.

## Alternativen

- Andere Lizenz für die Rust-Fassung. Verworfen: Ableitung aus GPL-3.0-Material.
- Die Testprogramme mitliefern. Verworfen, siehe [ADR-0010](0010-verteilung.md).

## Folgen

- Herkunft ist ein Teil der Daten, nicht eine Fußnote.

## Prüfung

Das Release enthält die Lizenztexte; `rust/release-check.ps1` prüft, dass sie da sind und zum Programm passen.
