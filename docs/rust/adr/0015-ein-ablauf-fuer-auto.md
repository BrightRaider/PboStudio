# ADR-0015: Ein einziger Ablauf für Auto

- **Status:** Umgesetzt (noch nicht veröffentlicht)
- **Datum:** 2026-12-16

## Kontext

Auto erreichte seinen letzten Schritt nicht, und das zweimal aus verwandtem Grund ([Issue 9](https://github.com/BrightRaider/PboStudio/issues/9)):

- Die Suche sperrte die bevorzugten Kerne mit zwei Zählern mehr Abstand, die Kampagne beurteilte sie ohne. Behoben in 1.2.2.
- Die Suche kennt die Grenze eines Kerns nur auf einen Schritt genau, die Kampagne verlangte sie auf einen Zähler genau. Mit
  Schritt 5 endeten in der Simulation 60 von 99 Fällen vor dem Beweis. 1.2.2 enthielt diesen Fehler noch.

Der Test aus 1.2.2 fand das zweite nicht, weil er die Schleife nachbaute und dabei eine der Fragen ausließ, die das Programm
stellt. Befehlszeile, Fenster und Test hatten jeweils ihre eigene Schleife.

## Entscheidung

1. **`campaign::Auto` ist der einzige Ablauf.** `pbo auto`, das Fenster und die Simulation fragen `recommend` nach einem Schritt,
   `Auto::next`, ob er gelaufen werden soll, und melden `Auto::ended`. Ein weiterer Weg, Auto zu starten (Helfer, Agent),
   benutzt ihn auch.
2. **Ob ein Kern noch offen ist, steht an einer Stelle** (`campaign::is_open`), mit Abstand und Schritt der Suche. Kampagne und
   Zeitschätzung fragen dort.
3. **Auto läuft nach einem Klick durch**, Schritt für Schritt, bis zum Ende oder bis jemand anhält, und sagt am Ende, ob jeder
   Kern den Beweis bestanden hat oder warum es vorher aufhörte.
4. **Zurückgeschrieben wird nur Bewiesenes:** nach einem Absturz der tiefste Wert, der hielt, plus Abstand
   (`campaign::proven_value`), nie ein Wert dazwischen, der nie getestet wurde.

## Alternativen

- **Nur den zweiten Fehler beheben.** Verworfen: der nächste Unterschied zwischen drei Schleifen wäre der nächste Fehler.
- **Der Suche einen kleineren letzten Schritt geben**, damit die Grenze auf einen Zähler stimmt. Verworfen: kostet Tests an der
  Absturzgrenze, und der Sicherheitsabstand deckt die Ungenauigkeit ab.

## Folgen

- Ein Kern mit Schritt 5 kann bis zu vier Zähler flacher enden, als er könnte. Wer sie will, wählt einen kleineren Schritt; der
  Kern gilt dann wieder als offen.
- Die C#-Fassung 1.1.3 hat dieselbe Regel „auf einen Zähler genau" im Code. Sie ist dort nicht geändert.

## Prüfung

Die Simulation spielt über 20 000 Kampagnen bis zum Urteil „fertig": alle Tiefen und Schritte, mit Abstürzen, strengerem Beweis
und Boards, die nicht jede Tiefe annehmen. Jeder der alten Fehler, wieder eingebaut, macht einen Test rot. Vektoren:
`campaign-headroom.json`, `campaign-step.json`.
