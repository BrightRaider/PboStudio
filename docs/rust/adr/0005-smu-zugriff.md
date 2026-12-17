# ADR-0005: SMU-Zugriff — direkt am Treiber, datengetriebene Familientabellen

- **Status:** Umgesetzt. Geändert 2026-12-16 mit Zustimmung des Eigentümers; die frühere Fassung steht in der Git-Historie.
  Ergänzung zu Punkt 3 am 2026-12-18 vorgeschlagen (Issue 11) und schon gebaut, Zustimmung des Eigentümers offen
- **Datum:** 2026-11-04

## Kontext

Die C#-Bibliothek ZenStates-Core (21 000 Zeilen, GPL-3.0) spricht den PawnIO-Treiber **direkt** an: `CreateFile` auf
das Gerät, dann `DeviceIoControl` mit zwei Codes (`0x821 << 2` lädt ein Modul, `0x841 << 2` führt eine Funktion aus,
jeweils mit dem Gerätetyp verknüpft). Es gibt keine zwischengeschaltete DLL. Die Module (`RyzenSMU.bin`,
`AMDFamily17.bin`) sind signierte Binärdateien aus dem offiziellen PawnIO.Modules-Release 0.2.4 (LGPL-2.1).

Gebraucht wird davon nur ein Teil (etwa 3 500 Zeilen in `Cpu.cs`, `RyzenSmu.cs`, `PawnIo.cs`, `SMU.cs`,
`PowerTable.cs`): Prozessorfamilie erkennen, **CO lesen und schreiben**, PM-Tabelle (Version, Inhalt), Topologie aus den
Fuses (`ccdEnableMap`, `coreDisableMap`), PBO-Skalar und Takt.

**Das Wissen steckt in der Bibliothek, auch in ihren Kommentaren.** Ein Beispiel, das ich in der Durchsicht von 1.1.2 erst
beim Lesen des Befehls `SetPsmMarginSingleCore` fand: *„CO margin range from -30 to 30 before Zen 4, and from -50 to 50 on
Zen 4 and newer"*. Das ist keine AMD-Dokumentation, aber die beste verfügbare Quelle, und sie widerspricht dem
ursprünglichen 1.1.0-Stand ebenso wie dem Standardwert für Zen 4 in 1.1.2. Ein Neubau muss solche Stellen **systematisch
einsammeln**, nicht zufällig.

## Entscheidung

1. **Rust spricht den Treiber direkt an** (`windows-sys`, `DeviceIoControl`). Die signierten Module (Release 0.2.4) werden
   unverändert eingebettet.
2. **Die Prozessorfamilien stehen an einer Stelle im Code**, `pbo_core::families`, mit Tests und Vektoren: Generation, Befehle für
   CO lesen und schreiben, Startwert und größte Tiefe, Spannungsquelle, **geprüft oder nicht**. Eine Familie ohne CO-Befehl
   bekommt nichts geschrieben.
3. **„Ungeprüft" ist sichtbar**, im Fenster, im Protokoll und in `pbo diag`. Still falsch ist nicht erlaubt: eine unbekannte
   Tabelle ergibt keinen Messwert statt eines geratenen.
   *Ergänzung, vorgeschlagen 2026-12-18:* Bekannt ist eine Tabelle auch, wenn die Offset-Tabelle der Bibliothek
   (`PowerTable.cs`) zeigt, dass vor den gelesenen Einträgen nichts eingefügt wurde: die Raphael-Versionen 0x5400xx und
   0x5401xx wie 0x540004, nicht 0x540208. Die Temperatur kommt aus dem THM-Register (SMN 0x59800, wie `GetCpuTemperature`
   der Bibliothek), wo die Tabelle nicht auf der Hardware geprüft ist. Das Register haben alle Zen-Generationen, es braucht
   keine Tabelle. Der Kopf des Protokolls nennt die Tabellenversion und ob das Register antwortet.
4. **Auf einer ungeprüften Familie beweist sich der Schreibweg zuerst:** den eigenen Wert jedes Kerns schreiben und zurücklesen.
5. **Jeder Schreibzugriff wird zurückgelesen**, und die Kernadressierung kommt aus der Fuse-Maske. Geht sie nicht auf, wird nichts
   geschrieben. Eine leere Antwort ist ein Fehler und keine 0.

## Alternativen

- **Eine `PawnIOLib.dll` mitliefern und laden.** Zusätzliche Datei, zusätzlicher Angriffsweg, kein Gewinn.
- **Die C#-Bibliothek über FFI aufrufen.** Hebt den Zweck des Wechsels auf (Laufzeit, Größe).
- **Weiter upstream folgen.** Nicht möglich ohne .NET.
- **Familien als Datei `families.toml`** und **aufgezeichnete Gespräche mit dem Prozessor** (frühere Fassung). Verworfen: die Tabelle im
  Code prüft der Compiler, eine zweite Quelle wäre eine Fehlerquelle mehr; eine Aufzeichnung prüft nur, ob sich nichts geändert
  hat, und das sieht man am echten Gerät.

## Folgen

- Wir pflegen Zen 4 und Zen 5 selbst. Das geht nur mit Rückmeldungen von Testern; `pbo diag` und `pbo report` sind dafür da.
- Eine neue Familie ist ein Eintrag in `families.rs` mit Herkunft, zunächst ungeprüft.

## Prüfung

`pbo selftest` auf jeder Familie, die als geprüft gilt; `pbo diag` eines Testers, bevor eine Familie den Vermerk bekommt. Bisher
trägt ihn nur Zen 3 (Vermeer).
