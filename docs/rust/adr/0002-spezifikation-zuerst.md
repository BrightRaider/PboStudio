# ADR-0002: Spezifikation zuerst — als ausführbare Testvektoren

- **Status:** Umgesetzt. Geändert 2026-12-16 mit Zustimmung des Eigentümers; die frühere Fassung steht in der Git-Historie
- **Datum:** 2026-11-04

## Kontext

Die Frage war: „nur die Funktionen aufschreiben und bei Rust von vorn beginnen?" Funktionen aufzuschreiben ist der
leichte Teil. Was beim Neuschreiben verloren geht, ist das Wissen darüber, was schiefgehen kann. Die Durchsicht von
1.1.2 fand es dort, wo keine Funktion steht: ein abgelehnter Wert, der als „bestanden" verbucht wird; eine Fehlerzeile
über der Lesegrenze; Kerne, die nach einem Abbruch auf 0 bleiben; ein 24-Stunden-Umbruch. Heute steht dieses Wissen in
453 Testfällen und in Kommentaren.

## Entscheidung

1. **Testvektoren statt Prosa.** Für jeden Baustein mit reiner Logik gibt es eine JSON-Datei mit Eingaben und erwarteten
   Ausgaben unter `spec/vectors/`. Der Rust-Kern muss alle bestehen.
2. **Ein Vektor beschreibt, was gelten soll.** Ändert sich das Verhalten, ändert sich zuerst der Vektor, dann der Code.
3. **`parity` und `new`** bleiben als Vermerk, woher ein Vektor stammt: `parity` galt schon in C#, `new` kam mit Rust. Neue
   Vektoren sind immer `new`. Die C#-Linie ist beendet ([ADR-0001](0001-neubau-in-rust.md)); sie muss nichts mehr bestehen.
4. **Vektoren prüfen Bausteine, nicht Abläufe.** Dass die Teile zusammen ans Ziel kommen, prüft die Simulation
   ([ADR-0015](0015-ein-ablauf-fuer-auto.md)).
5. **Die Produktspezifikation** steht in `spec/ux.md`.

## Alternativen

- **Nur Text.** Verworfen: nicht prüfbar, veraltet, wird beim Bauen nicht gelesen.
- **Nur die C#-Tests nach Rust abschreiben.** Verworfen: doppelte Pflege, Auseinanderlaufen. Gemeinsame Vektoren
  zwingen beide Seiten auf dieselbe Wahrheit.

## Folgen

- Vektoren decken nur reine Logik. Hardwareverhalten braucht die Hardwareprobe ([ADR-0016](0016-wann-etwas-fertig-ist.md)).
- Solange der C#-Code im Repository liegt, laufen die `parity`-Vektoren in der CI auch dort. Stört das eine Änderung, entfällt der
  C#-Teil, nicht die Änderung.

## Prüfung

`cargo test` führt jeden Vektor aus; ein Vektor ohne Gegenstück im Code ist ein Fehler.
