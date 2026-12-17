# ADR-0014: Eigenständig zuerst, zusätzlich als Baustein einbindbar

- **Status:** Umgesetzt (Wunsch des Eigentümers). Gekürzt 2026-12-16; die frühere Fassung steht in der Git-Historie
- **Datum:** 2026-11-05

## Kontext

PboStudio soll sich mit wenig Arbeit als nachladbares Modul in ein anderes Programm einbinden lassen und **muss ohne eines
vollständig funktionieren**. Im Weg stehen sonst zwei Dinge: Der Zugriff auf den Prozessor braucht Administratorrechte, ein
Gastgeber läuft oft ohne. Und der Hardwareteil ist aus GPL-3.0-Quellen abgeleitet.

**Dieses Repository kennt keinen bestimmten Gastgeber.** Es enthält keine Namen, Nachrichten oder Pfade eines solchen Programms.

## Entscheidung

1. **`pbo.exe` ist das Produkt**, eine Datei mit zwei Betriebsarten und demselben Code: **(A)** ein Prozess mit Rechten, der
   Normalfall; **(B)** Oberfläche ohne Rechte und ein Helfer mit Rechten (`pbo helper`), verbunden über eine Pipe.
2. **Der Helfer besitzt den Lauf.** Er läuft weiter, wenn die Oberfläche verschwindet, und nimmt mehrere Fronten zugleich an. Die
   Pipe steht nur demselben Benutzer offen, nimmt nur bekannte Nachrichten mit begrenzten Werten an und keine Pfade.
3. **`pbo-app` ist einbindbar:** Plan als flache Schlüssel und Werte mit `schema_version`, Statuszeile und Fortschritt als Werte,
   Texte nach Schlüssel. Keine Globals, kein `process::exit`, keine eigene Protokollierung; Threads nur hinter einem Handle, das
   aufräumt.
4. **`examples/embed` zeigt den Weg**: ein kleines `cdylib` mit eigener Funktionstabelle und JSON-Nachrichten. Kein Speicher und
   kein Panic überquert die Grenze. Neue Fähigkeiten sind neue Nachrichten, keine neuen Strukturen.
5. **Der Gast liefert keinen Hardwarecode mit.** Er spricht mit dem Helfer eines installierten PboStudio.
6. **Dieselbe Pipe trägt auch die Steuerung durch Agenten** ([ADR-0017](0017-steuerung-durch-agenten.md)).

## Alternativen

- **Eine eigene Gastschnittstelle in PboStudio.** Verworfen: Ein Gastgeber hat schon eine, eine zweite wäre eine zweite Wahrheit.
- **Hardware in der Gast-DLL.** Verworfen: braucht Rechte im Gastgeber und zieht den GPL-Teil ins Modul.
- **Rust-Typen über die DLL-Grenze.** Verworfen: keine stabile ABI.

## Folgen

- Zwei Betriebsarten müssen geprüft werden, nicht eine.
- **Lizenz, vor einer Einbindung zu klären:** Eigener Code gehört dem Eigentümer, der abgeleitete Hardwareteil nicht; er liegt nur
  im Helfer. Ob die Trennung über die Pipe im Einzelfall trägt, ist eine Rechtsfrage. Beiträge Dritter in `pbo-core` und `pbo-app`
  würden die Möglichkeiten einschränken.
- **Anti-Cheat** ist nicht systematisch untersucht. Auf dem Rechner des Eigentümers liefen Spiele mit geladenem Treiber ohne
  Beanstandung (2026-11-05); das ist eine Beobachtung und kein Versprechen. Der Abschnitt „Sicherheit und Verträglichkeit" in
  `rust/README.md` sagt, was geprüft ist und was nicht: einmal und klar, ohne wiederkehrende Warnung.

## Prüfung

- Die CI baut und testet ohne jeden Gast und sucht in `pbo-core` und `pbo-app` nach Globals und `process::exit`.
- Ein Testprogramm lädt `examples/embed`: Nachrichten laufen, Zerstören beendet alle Threads, ein Panic wirft den Lader nicht um.
- Vor jedem Commit sucht eine Prüfung beim Eigentümer nach Namen, die auf ein bestimmtes anderes Programm hindeuten. Ihre Liste
  liegt nicht im Repository.
