# ADR-0017: Steuerung durch Agenten (MCP), mit einem Schalter von Hand

- **Status:** Angenommen vom Eigentümer. Gebaut 2026-12-16, am 5800X3D ausprobiert (lesen, Schalter, Test starten und anhalten, Wert setzen und zurück; ein ganzes Auto noch nicht), noch nicht veröffentlicht
- **Datum:** 2026-12-16

## Kontext

Ein Agent soll PboStudio direkt bedienen können: Werte lesen, Tests und Auto starten, Ergebnisse auswerten. Das Model Context
Protocol (MCP) ist dafür der übliche Weg. Das Programm ändert Spannungskurven; ein falscher Wert kann den Rechner abstürzen
lassen. Es gibt schon einen Helfer mit Rechten, der über eine Pipe flache JSON-Nachrichten annimmt ([ADR-0014](0014-einbettbar.md)).

## Entscheidung

1. **Schalter aus: der Agent darf alles lesen** (Kernwerte, Messwerte, Gelerntes, Protokoll, Machine Checks, Restzeit,
   Fortschritt) und nichts ändern oder starten.
2. **Schalter an: der Agent darf alles**, was ein Mensch im Fenster darf.
3. **Es gibt genau diesen einen Schalter**, und ein Mensch legt ihn von Hand um. Keine weiteren Stufen.
4. **Der Schalter lebt nur im Speicher des Fensters mit Rechten.** Er steht in keiner Datei, und keine Nachricht legt ihn um: ein
   Agent läuft unter demselben Benutzer und könnte beides schreiben. Nach jedem Start ist er aus.
5. **`pbo mcp`** ist ein Befehl derselben EXE, ohne Rechte, der zwischen MCP (Standard-Ein- und Ausgabe) und der Pipe übersetzt.
   Ob etwas erlaubt ist, entscheidet die Seite mit den Rechten, nicht der Übersetzer. Keine neue Abhängigkeit.
6. **Das Fenster zeigt, dass ein Agent steuert**, und Anhalten geht dort jederzeit.
7. **Die festen Grenzen gelten auch mit Schalter:** erlaubter Wertebereich, Rücklesen, ein Lauf zur Zeit. Auto läuft über
   `campaign::Auto` ([ADR-0015](0015-ein-ablauf-fuer-auto.md)). Die Abfrage von Windows nach Rechten bestätigt ein Mensch.

## Alternativen

- **Nur lesen.** Verworfen vom Eigentümer: der Agent soll alles können.
- **Mehrere Stufen** (testen, Werte setzen, Aufgaben anlegen einzeln). Verworfen vom Eigentümer: ein Schalter.
- **Der MCP-Server läuft selbst mit Rechten.** Verworfen: dann entschiede der Prozess, den der Agent startet, über sich selbst.

## Folgen

- Ohne laufendes Fenster mit Rechten kann der Agent nur lesen, was ohne Rechte lesbar ist: Gelerntes, Protokoll, Hardwarefehler.
- **Nicht abgedeckt ist die Betriebsart mit Helfer** ([ADR-0014](0014-einbettbar.md)): der Helfer nimmt Befehle jedes Programms desselben
  Benutzers an, wie bisher, und kennt den Schalter nicht. Das Fenster mit Rechten ist der Normalfall.
- Nach einem Absturz ist der Schalter aus. Ein Auto, das weitermachen soll, tut das über die Anmeldeaufgabe, nicht über den Agenten.
- Den Treiber zu installieren gehört zu „alles": das Fenster hat schon Rechte, Windows fragt dann nicht noch einmal.

## Prüfung

Mit Schalter aus wird jede ändernde Nachricht abgelehnt, auch direkt an die Pipe geschickt. Keine Nachricht und keine Datei legt
den Schalter um. Ein Lauf, den der Agent gestartet hat, ist im Fenster sichtbar und dort anzuhalten.
