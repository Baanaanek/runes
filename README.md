# Runes

Runes ist ein Font-Editor für Windows, geschrieben in Rust. Er ist als
langfristig plattformübergreifendes Projekt angelegt: Windows-spezifisch sind
nur Plattformpfade und die native Dateiauswahl; Grafik, Layout, Geometrie und
die gebündelte UI-Schrift Inter sind plattformneutral.

> **Status: Phasen 1–13 abgeschlossen; Phase 14 begonnen.**
> Runes schreibt statische TrueType- und CFF-OpenType-Schriften, löst Masken in
> Binärformaten auf und liest/schreibt UFO-3-Pakete sowie bestehende
> OpenType-Schriften ein. Dazu kommen `GSUB`-Substitutionen, manuelle
> TrueType-Hints, `COLR`/`CPAL`-Farbglyphen und der lokale Python-Plugin-Manager.
> Das UI-Redesign hat Design-Tokens, gebündeltes Inter, den Monoline-Icon-Satz,
> Startfenster und Font View sowie Edit View, Kerning, Dialoge und Menüs
> umgestellt. Hover-, Fokus-, Drag-, Disabled- und Leerzustände sind über die
> zentralen Tokens vereinheitlicht und durch UI-Interaktionstests abgedeckt.
> Runes Lite (Phase 8) ist als umschaltbare, reduzierte Arbeitsumgebung
> umgesetzt; die vollständigen Projektdaten bleiben dabei erhalten. Das
> Handbuch (Phase 9) ist als Hilfe-Dialog mit getrennten Anleitungen für Runes
> und Runes Lite verfügbar. Das gelieferte Runes-Logo und App-Icon sind als
> beschnittene Marken, Fenstericon und Installer-Icon eingebunden. Phase 11
> hat den Release-Build im vollständigen Anwenderweg auditiert und vier
> Datenverlust-/Rundlaufdefekte behoben. Phase 12 gleicht die Oberfläche an die
> vertraute Anmutung von Glyphs 4 an: verschachtelte Kategorien und
> Schriftsysteme in der Seitenleiste, ein Buchstabenraster mit Geisterglyphen,
> ein Ebenenbereich mit Sichtbarkeitsschalter und ein ruhigerer Inspector.
> Phase 13 vereinheitlicht den vollständigen Icon-Satz: 91 selbst gezeichnete
> Monoline-Zeichen mit einer Strichstärke, eigenen Symbolen für Menüs,
> Inspector-Abschnitte, Ebenenarten, Dialoge und Statusleiste sowie
> Regressionstests für Vollständigkeit und Zuordnung.
> Phase 14 hat das Handbuch zu einem gegliederten Nachschlagewerk ausgebaut,
> die Werkzeugleiste um Alternativwerkzeuge per Rechtsklick ergänzt und die
> gemeldeten Icon-, Auswahl-, Lösch- und Zeichenfehler behoben. Die
> Zeichenabdeckung umfasst jetzt Latin Extended-B/C/D/E, IPA, Spacing Modifier
> Letters, Latin Extended Additional mit einem eigenen kuratierten
> Vietnamesisch-Set, kombinierende Zeichen, polytonisches Griechisch und
> Kyrillisch-Ergänzungen; Kategorie, Unterkategorie und Schriftsystem werden
> aus dem Unicode-Wert abgeleitet. Die noch
> fehlenden Produktionsfunktionen stehen als offene Punkte in
> [docs/PHASE-14-PLAN.md](docs/PHASE-14-PLAN.md).
> Siehe [Roadmap](#roadmap) und
> [docs/PHASE-13-ICONS.md](docs/PHASE-13-ICONS.md).

![Startfenster im neuen UI-Redesign](docs/screenshot-start.png)

## Starten

```bash
cargo run            # startet Runes
cargo test           # vollständige Suite inklusive UI-Interaktionstests
cargo build --release
```

Voraussetzung ist eine Rust-Toolchain (stable). Das Projekt baut auf Windows
mit dem GNU- wie mit dem MSVC-Host und unter Debian/Ubuntu mit den
GTK-/X11-/Wayland-Entwicklungspaketen aus dem Debian-Abschnitt. Die
gebündelte UI-Schrift Inter steht unter der SIL Open Font License 1.1
(`assets/fonts/Inter-OFL.txt`).

## Installation (Windows)

Fertige Installationsdateien liegen unter
[Releases](https://github.com/Baanaanek/runes/releases). Der Installer richtet
Runes pro Benutzer ein; eine neuere Version aktualisiert eine bestehende
Installation an derselben Stelle. Zum Selbstbauen:

```bat
cargo build --release
"%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" installer\runes.iss
```

Das erzeugt `dist/Runes-Setup-<Version>.exe`.

## Installation (Debian/Ubuntu)

```bash
sudo apt install build-essential pkg-config libgtk-3-dev libxkbcommon-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev \
  libxrandr-dev libxi-dev libwayland-dev libgl1-mesa-dev
bash installer/build-debian.sh
```

Das Skript baut `target/release/runes` und packt Binärdatei,
`installer/runes.desktop`, README und Lizenz als
`dist/runes-<Version>-linux-x86_64.tar.gz`. Die Desktop-Datei kann nach
`~/.local/share/applications/` kopiert werden; die Binärdatei gehört nach
`~/.local/bin/` oder `/usr/local/bin/`. Die CI baut denselben Tarball auf
Ubuntu 24.04 und führt dort die Tests aus.

Beim ersten Start zeigt Runes das Startfenster mit leerem Verlauf; neue
Dokumente entstehen über „New Document“, bestehende `.runes`-Dateien über
„Open…“. Ein kleines vollständiges Beispielprojekt mit Konturen, Löchern,
Komponenten, Ankern, einer Sicherungsebene und Kerning liegt unter
[`docs/examples/specimen.runes`](docs/examples/specimen.runes).

## Funktionen

**Dokumente**
- `.runes`-Dateiprojekt (JSON, versioniert, atomar gespeichert) mit Font-,
  Master-, Rune-, Ebenen- und Kerning-Daten.
- Startfenster mit Vorschau der zuletzt geöffneten Dateien.
- Neu aus Rune-Sets im Skript-Picker: Basic Latin, Latin-1, Latin Extended-A,
  Latin Extended-B, Latin Extended-C, Latin Extended-D, Latin Extended-E, IPA
  Extensions, Spacing Modifier Letters, Latin Extended Additional, das
  kuratierte Vietnamesisch-Set, Combining Diacritical Marks, Greek, Greek
  Extended, Cyrillic, Cyrillic Supplement, Punctuation, Symbols, Arrows, Math,
  Geometric Shapes und Emoji; Suche und Mehrfachauswahl über alle Skripte.
- Sichern, Sichern unter, Öffnen, Zuletzt geöffnet, ungespeicherte Änderungen
  werden beim Beenden abgefragt.

**Arbeitsumgebung**
- Font-Ansicht mit Suche, Raster/Liste und einer Seitenleiste, die nach
  Kategorie, Unterkategorie und Sprache filtert. Unterkategorien wie
  Nonspacing, Spacing, Modifier und Superscript stammen aus der
  Glyphs-Glyphdatenbank und lassen sich mit einem Sprachfilter kombinieren.
- **Runes** ist der Standard und behält den vollständigen Funktionsumfang.
  **Runes Lite** ist eine reduzierte Sicht auf dasselbe Dokument und wird über
  den Umschalter in der Kopfleiste oder unter Einstellungen → Arbeitsumgebung
  gewählt.
- Lite blendet Multiple-Master- und Variable-Fonts, Ebenen, Plug-ins/Skripte/
  Python, eigenen Feature-Code, benutzerdefinierte Font-Parameter, manuelles
  und TrueType-Hinting, Farbschriften, Smart Components und Pinsel, den
  Ebenen-Bereich, die Masterverwaltung, Kerning-Modi sowie UFO-/Feature-/
  Hinting-Import und TTF-/UFO-Export aus.
  OTF-Export, SVG-Export und alle gemeinsamen Zeichenfunktionen bleiben
  verfügbar; Runen-Tags bleiben reine Farbmarkierungen.
- Der Wechsel löscht keine Daten: Master, Ebenen, Features, Hinweise und
  Farbebenen bleiben im Projekt und erscheinen nach dem Zurückwechseln wieder.
  Die Auswahl „Runes“ oder „Runes Lite“ ist eine Benutzerpräferenz und wird
  nicht in der `.runes`-Datei gespeichert.

  ![Runes Lite mit ausgeblendeter Masterverwaltung, Ebenenleiste und reduziertem Export](docs/lite-v2.png)

**Hilfe**
- **Hilfe → Handbuch** öffnet ein ausführliches, kapitelweise gegliedertes
  Handbuch mit zwei getrennten Anleitungen für **Runes** und **Runes Lite**.
  Beim Öffnen ist die Anleitung der aktuellen Arbeitsumgebung ausgewählt; die
  Chips wechseln jederzeit zwischen beiden.
- Die Anleitungen beschreiben nur vorhandene Bedienabläufe, erklären aber
  Zusammenhänge: Projektaufbau, Startfenster, Font- und Edit-Ansicht, Filter
  und Schriftsysteme, Undo, Zeichenwerkzeuge, Pfadoperationen, Ebenen, Master,
  Interpolation, Variablen, Metriken, Kerning, Font Info, Hinting, Farbe,
  Plug-ins und alle Exportwege. Ein eigenes Kapitel „Erste Schritte“ führt neue
  Nutzer vom leeren Startfenster bis zum ersten Export; „Nachschlagen“ enthält
  Tastenkürzel, Fehlerbehebung und bekannte Grenzen. Die Lite-Anleitung nennt
  zusätzlich alles, was Lite ausblendet, und den Rückweg über die
  Einstellungen.

  ![Handbuch mit getrennten Anleitungen für Runes und Runes Lite](docs/handbook-v2.png)

**Font View**
- Glyphenraster mit echten Outlines (kubische Bézierkurven, Komponenten,
  Konturzähler), Unicode- und Namensbeschriftung, Farbmarkierungen, Lock-Symbol.

  ![Font View im neuen UI-Redesign mit grüner Einzelauswahl](docs/font-view-v2.png)
- Filter nach Kategorie, Unterkategorie und Script, Volltextsuche über Name, Unicode und Tags.
- Grid- und Listenansicht, Zoom, Mehrfachauswahl, Duplizieren, Löschen.
- Inspector: Name, Unicode, Breite, LSB, Kerning-Gruppen, Kategorie, Farbe,
  Kontur-/Punktestatistik.

**Edit View**
- Metrik-Canvas mit Grundlinie, Ascender, Cap Height, x-Height, Descender,
  Seitenabständen, Raster, Hilfslinien und Zoom/Pan.
- Werkzeuge: Auswahl (Knoten, Griffe, Rahmenauswahl), Stift, Bleistift,
  Rechteck/Ellipse, Drehen, Skalieren, Messen, Zoom, Hand. Ein Rechtsklick
  auf ein Werkzeug öffnet verwandte Alternativen (Stift ↔ Bleistift,
  Rechteck ↔ Ellipse, Auswahl ↔ Messen, Drehen ↔ Skalieren, Zoom ↔ Hand);
  die Auswahl wird gegen das angeklickte Werkzeug geprüft.
- Knoten- und Griffbearbeitung, glatte und eckige Knoten, Richtungspfeil,
  Anker, Nudge per Pfeiltasten (Shift ×10, Ctrl ×100).
- Ebenen: Masterebenen, Backup-Ebenen anlegen/entfernen, Ebenenwechsel.
- Tabs für mehrere Runen, Undo/Redo (pro Dokument), Tidy up, Pfadrichtung,
  Pfade schließen/umdrehen.
- Extrempunkte einfügen (Path → Add Extremes): teilt jede kubische Kurve an
  ihren waagerechten und senkrechten Extremstellen, ohne die Form zu verändern.
  Segmente mit einem Kontrollpolygon unter 0,2 % der Em-Größe werden dabei
  ausgelassen; **Alt-Klick auf den Eintrag** („Force Extremes“) teilt auch
  diese. Auf die Auswahl begrenzt oder – ohne Auswahl – auf alle Pfade der
  aktiven Ebene; mit Undo und Dirty-Flag verbunden.
- Startpunkt einer geschlossenen Kontur setzen (Path → Make Node First): der
  ausgewählte Knoten wird zum ersten Knoten, die Auswahl folgt ihm, und die
  Konturrichtung bleibt erhalten. Bei offenen Pfaden ist der Befehl deaktiviert.
- Komponenten auflösen (Path → Decompose Components): ersetzt alle Komponenten
  der aktiven Masterebene durch die transformierten Pfade ihrer BasisRunen,
  inklusive verschachtelter Komponenten. Fehlende Basen und Zyklen bleiben
  unverändert. Smart-, Cap- und Corner-Komponenten werden über denselben
  aufgelösten, starren Transform wie beim Rendern eingebaut; normale
  Komponenten behalten ihren affine Transform.
- Komponenten anlegen (Rune → Create Component from Selection): verschiebt die
  ausgewählten Pfade der aktiven Ebene in eine neue, nicht exportierte
  BasisRune `<Rune>.part` und ersetzt sie an der Position des ersten Pfades
  durch eine Komponente. Alle ausgewählten Pfade landen in einer Komponente;
  nur die aktive Masterebene wird verändert.
- Komponenten-Semantik im Edit-Inspektor: pro Komponente Normal, Smart, Kappe
  oder Ecke wählen, Basis-Anker und Ziel-Anker eintragen. Smart richtet den
  Basis-Anker am gleichnamigen Anker der Zielebene aus; Kappe und Ecke bleiben
  starr am Anker. Die Zeichenfläche markiert den aufgelösten Anker farbig.
  Die Felder roundtrippen im `.runes`-Format; ältere Projekte laden ohne
  Semantik als Normal.
- Anker-Editor (Werkzeug „Anker“, Taste A): Klick auf die Zeichenfläche legt
  einen Anker mit ganzzahligen Koordinaten an, Klick auf einen vorhandenen
  Anker wählt ihn aus, Ziehen verschiebt ihn, Entf löscht ihn. Der Inspector
  listet alle Anker, hebt den ausgewählten hervor und erlaubt Umbenennen sowie
  exakte X/Y-Eingabe; jede Änderung ist rückgängig zu machen.

  ![Anker-Editor mit ausgewähltem Anker und Inspector](docs/anchors.png)

- Masken: Das Maskensymbol in der Ebenenliste markiert eine sichtbare Ebene
  als Maske (Tooltip „Als Maske verwenden“, erneuter Klick hebt sie auf). Die
  Maske selbst wird nicht gezeichnet, sondern beschneidet alle Ebenen unter
  ihr – im Canvas, in der Vorschau und im SVG-Export. Eine leere Maske blendet
  alles darunter aus; auf der untersten Ebene hat sie nichts zu beschneiden.
  Masken sind Teil der Ebene, undo-fähig und überstehen Speichern und Laden.

  ![Maske beschneidet die Masterebene im Canvas](docs/masks.png)

- Boolesche Operationen (Inspector „Pfadoperationen“ oder Path-Menü):
  Vereinigen, Subtrahieren, Schnittmenge und Ausschluss ausgewählter
  geschlossener Pfade; der zuerst ausgewählte Pfad ist die Basis. Das Ergebnis
  besteht aus normalen, voll ausgewählten Pfaden – eine Kontur je Ergebnisform,
  Löcher bleiben als gegenläufig gewundene Konturen erhalten – und lässt sich
  wie jeder andere Pfad bearbeiten. Bei nicht überlappenden Eingaben bleibt
  Vereinigen eine Vereinigung getrennter Formen, Subtrahieren entfernt nur die
  tatsächliche Überlappung; ein leeres Subtraktionsergebnis wird als Toast
  gemeldet. Ohne mindestens zwei geschlossene Pfade sind die Aktionen
  deaktiviert und nennen den Grund. Undo/Redo stellt Pfadmenge und Auswahl
  exakt wieder her; das Dateiformat bleibt unverändert.

  ![Vereinigen zweier ausgewählter Pfade](docs/boolean-union.png)

  ![Subtrahieren mit zwei Ergebnis-Konturen](docs/boolean-subtract.png)

- Überlappungen entfernen (Inspector „Pfadoperationen“ oder Path-Menü):
  verschmilzt überlappende
  und sich selbst schneidende Konturen der Auswahl zu sauberen Umrissen. Ohne
  Auswahl wird die ganze aktive Ebene bereinigt; eine Auswahl aus
  ausschließlich offenen Pfaden lässt den Befehl deaktiviert. Gegenläufig
  gewundene Zähler bleiben Löcher, und Pfade ohne Überlappung behalten ihre
  Kurvenknoten unverändert. Undo/Redo stellt Pfade und Auswahl wieder her; das
  Dateiformat bleibt unverändert.

  ![Überlappungen entfernt: A und Rechteck sind ein Umriss, der Zähler bleibt erhalten](docs/remove-overlap.png)

- Fit Curve (Inspector „Pfadoperationen“ oder Path-Menü): glättet die
  ausgewählten Segmente in-place zu Bézierkurven. Ein Segment ist ausgewählt,
  wenn beide Endknoten ausgewählt sind; bei geschlossenen Konturen zählt auch
  das Nahtsegment. Die Griffe werden aus den benachbarten Knoten abgeleitet,
  während Knotenpositionen, offen/geschlossen-Zustand und nicht ausgewählte
  Segmente unverändert bleiben. Ohne vollständiges Segment ist der Befehl
  deaktiviert; reine Linien, kollineare Auswahlen und Pfade mit weniger als
  drei Knoten sind ein No-op ohne Historieneintrag; Undo/Redo
  stellt Geometrie und Auswahl wieder her. Das Dateiformat bleibt unverändert.

  ![Fit Curve: links die spitze Ausgangskontur, rechts dieselben sechs Knoten mit glatten Bézier-Griffen](docs/fit-curve.png)

- Richtung umkehren (Inspector „Pfadoperationen“ oder Path-Menü): kehrt die
  Laufrichtung der ausgewählten Konturen um. Knotenpositionen und Kurvenform
  bleiben unverändert; geschlossene Konturen behalten ihren Startknoten,
  offene Pfade tauschen nur die Endpunkte. Die Auswahl bleibt an denselben
  Knoten (ihre Indizes werden gespiegelt), und die Hinweiszeile nennt die
  aktuelle Outline-Orientierung (Uhrzeigersinn, Gegenuhrzeigersinn oder
  gemischt). Werden Außenkontur und Zähler gemeinsam ausgewählt, bleiben ihre
  relativen Richtungen und damit die Non-Zero-Füllung erhalten. Ohne
  ausreichende Auswahl ist der Befehl deaktiviert; zu kurze Konturen sind ein
  No-op ohne Historieneintrag. Undo/Redo stellt Reihenfolge, Griffe und
  Auswahl exakt wieder her, das Dateiformat bleibt unverändert.

  ![Richtung umkehren: links Ausgangsrichtung, rechts dieselbe Kontur gegenläufig; der Pfeil am Startknoten zeigt die Laufrichtung](docs/path-direction.png)

- Live-Vorschau im Inspector.
- Hintergrundbilder: Jede Ebene kann ein Referenzbild hinter ihren Konturen
  tragen. Das Bild wird im Inspector geladen (PNG, JPEG, BMP, WebP) und lässt
  sich dort ausblenden, in der Deckkraft regeln, skalieren, verschieben und
  aufs Geviert einpassen. Laden, Ersetzen und Entfernen sind je ein
  Undo-Schritt. Pfad und Platzierung stehen im `.runes`-Dokument, die
  Bilddatei bleibt extern; fehlt sie, bleibt das Bild erhalten und der
  Inspector warnt.

  ![Ein Referenzscan hinter der A-Kontur, mit Deckkraft, Skalierung und Position im Inspector](docs/background-image.png)
- Messhilfslinien: Das Hilfslinien-Werkzeug (G) legt per Klick eine waagerechte
  und per Umschalt-Klick eine senkrechte Linie an; bestehende Linien lassen
  sich ziehen. Der Inspector listet sie mit Koordinate, erlaubt das Eintragen
  einer exakten Position, das Löschen und das Anlegen über den Inspector.
  Anlegen,
  Ziehen und Löschen sind Undo-Schritte, die ausgewählte Linie zeigt ihren Wert
  direkt auf der Zeichenfläche, und alle Linien passen sich der Akzentfarbe an.

  ![Messhilfslinien auf der A-Kontur, ausgewählt mit Wert-Chip und Inspector-Liste](docs/guides.png)
- Kerning-Fenster (Strg+K, Toolbar-Symbol in der Font-Ansicht): zwei Glyphen
  wählen, das Paar in echter Größe mit Kerning-Vorschau sehen und den Wert
  direkt ändern. Glyph-Paare sind **Ausnahmen** und überschreiben
  Gruppenpaare; im Gruppenmodus werden Paare aus den Kerning-Gruppen der
  Glyphen bearbeitet. Gruppen lassen sich im Fenster zuweisen, alle Einträge
  stehen durchsuchbar in einer Liste, und Anlegen, Ändern, Gruppenzuweisung
  und Löschen sind Undo-Schritte.

  ![Kerning-Fenster mit Ausnahme T/o, Gruppenpaar und Vorschau](docs/kerning.png)
- Metrik-Schlüssel: Im Inspector koppeln `=H`, `=H+20` und `=H-20` Breite oder
  LSB einer Rune an eine andere Rune desselben Masters. Ketten werden rekursiv
  aufgelöst, Änderungen sofort angewendet; der Schlüssel-Button gleicht nach
  einer Quelländerung erneut an. Unbekannte, fehlerhafte und zyklische
  Schlüssel bleiben sichtbar gespeichert, verändern aber keine Werte. Setzen,
  Angleichen und Undo/Redo fassen jeweils genau einen Schritt zusammen.

  ![Metrik-Schlüssel für die A: Breite und LSB folgen der H](docs/metric-keys.png)
- Automatische Metrik-Ausrichtung: Ändert sich eine Quellmetrik – im Inspector
  oder durch Ziehen der Metrik-Kante –, folgen alle über Schlüssel gebundenen
  Runen sofort. Beim Ziehen liegen Quell- und Folgewert im selben Undo-Schritt.
  Gebundene Breiten und LSB-Felder sind gesperrt und tragen ein Schlüsselsymbol
  statt eines Ziehpunkts; zum direkten Bearbeiten wird der Schlüssel entfernt.

  ![Gebundene Metriken mit Automatik-Kennzeichnung und gesperrten Feldern](docs/auto-alignment.png)
- Vertikale Metriken: Ascender, Cap Height, x-Höhe und Descender des aktiven
  Masters stehen im Inspector als Zahlenfelder und auf der Zeichenfläche als
  beschriftete Metrik-Chips. Ein Zug an einer Beschriftung ändert den Wert
  direkt; alle vier Werte bleiben pro Master gespeichert und werden beim
  Wiederöffnen übernommen. Jeder Inspector-Commit und jeder Zug ist genau ein
  Undo-Schritt.

  ![Vertikale Metriken als ziehbare Chips auf der A und als Inspector-Felder](docs/vertical-metrics.png)

**Font Info**
- Font Info (Strg+I) ist transaktional: Änderungen bleiben zunächst im Dialog
  und werden mit „Fertig“ als genau ein Undo-Schritt übernommen; „Abbrechen“
  verwirft sie. Das gilt auch für die Tabs Schrift, Master, Interpolation,
  Variable und Notizen.
- Exporte: Export-Familie (leer = Projektfamilie), Schnittname,
  Koordinatengenauigkeit und SVG-Metadaten (Designer, Copyright, Lizenz).
  Diese Einstellungen wirken direkt auf den SVG-Export.
- Features: OpenType-Feature-Code wird pro Tag (`liga`, `ss01`, …) gepflegt,
  mit Tag-Prüfung, Code-Editor und Hinzufügen/Entfernen. Der Code ist Teil des
  Projekts und übersteht Speichern und Wiederöffnen.
- Master: Master anlegen, duplizieren, entfernen und nach links oder rechts
  sortieren. Jeder neue Master erhält für jede Rune eine eigene Masterebene;
  beim Duplizieren werden Metriken und vorhandene Ebenen mitkopiert, beim
  Entfernen verschwinden nur die Ebenen dieses Masters. Der letzte Master
  bleibt geschützt. Namen, vertikale Metriken, Gewicht, Breite und Kursivwinkel
  werden im selben transaktionalen Schritt übernommen.
- Interpolation: Zwei Master werden an einer Position zwischen 0 und 100 %
  linear verschmolzen. Die Vorschau zeigt eine echte Rune aus der aktuellen
  Mischung; „Interpolierten Master erstellen“ legt daraus einen normalen
  statischen Master mit Masterebenen für alle Runen an. Geometrie, Breite,
  LSB, Anker und die Metriken des Masters werden interpoliert; unvereinbare
  Knoten-, Komponenten- oder Ankerlisten brechen den Vorgang ab, ohne das
  Dokument zu verändern. Der neue Master wird mit „Fertig“ als ein
  Undo-Schritt übernommen und im bestehenden Formatversion-4-Format gespeichert.
- Variable: Die Gewichts- und Breitenachse lassen sich aktivieren; eigene
  Achsen erhalten Tag, Name, Min, Standard und Max, und jeder Master erhält
  seine Position auf diesen Achsen. Benannte Instanzen tragen Koordinaten für
  Weight, Width und alle eigenen Achsen sowie Aktiv-, Fett-, Kursiv- und
  Stil-Verknüpfungsstatus. Tag- und Bereichsfehler werden beim Übernehmen
  repariert, Koordinaten an die Achsbereiche geklemmt und Instanz-IDs eindeutig
  gehalten. Alles liegt im Formatversion-4-Format; `fvar`/`gvar` werden daraus
  direkt exportiert.
- Parameter: frei benennbare Wertepaare mit Hinzufügen, Bearbeiten und
  Entfernen; sie werden im `.runes`-Dokument gespeichert.

  ![Font Info, Tab Exporte mit SVG-Einstellungen und Vorschau](docs/font-info-exports.png)

  ![Font Info, Tab Features mit liga-Code](docs/font-info-features.png)

  ![Master-Verwaltung mit Regular und Bold, Ebenen und Metriken](docs/master-management.png)

  ![Interpolation mit Quell-Mastern, Positionsregler und echter Rune in der Vorschau](docs/interpolation.png)

  ![Variable-Ansicht mit Gewichts-/Breitenachse, eigener Achse und benannter Instanz](docs/variable-fonts.png)

  ![OpenType-Export mit Designraum-Auswahl, Achsen, Instanzen und TTF-Aktion](docs/opentype-export.png)

**Feature-Code, Hinting und Farbe**
- Der OpenType-Feature-Editor prüft den Code beim Tippen und schreibt
  `sub`-Regeln als echte `GSUB`-Tabelle: Einzel- und Ligatur-Substitutionen,
  `feature`-Blöcke und alte, bloße `sub`-Zeilen. Unbekannte Glyphen, doppelte
  Substitutionen, fehlende Semikolons und nicht unterstützte Positionierungs-
  regeln erscheinen als konkreter Fehler im Dialog, statt still zu verschwinden.
- Manuelles Hinting: pro Ebene lassen sich waagerechte und senkrechte Stems
  mit Position und Breite anlegen, bearbeiten und löschen. Jede Änderung ist
  Undo-fähig; der TrueType-Export schreibt dafür echte `MDAP`-Instruktionen
  und trägt die maximale Instruktionslänge in `maxp` ein.
- Farbschriften: Rune-Farben und eigene Farbebenen werden als `COLR`/`CPAL`
  exportiert. Farbebenen lassen sich wie normale Ebenen zeichnen, mit acht
  Palettenfarben füllen und im Canvas in ihrer Farbe prüfen.

  ![Manuelle Stems im Inspector und der daraus erzeugte Hinting-Code](docs/hints.png)

  ![Rote Farbebene auf der H mit Palettenauswahl im Inspector](docs/color-layer.png)

- Python-Plug-ins: Der Manager liest `.py`-Dateien aus `<App-Daten>/plugins`,
  zeigt sie alphabetisch, erlaubt Reload und führt das ausgewählte Skript mit
  Eingabe- und Ausgabepfad aus. Skripte erhalten dieselbe versionierte
  Dokumentstruktur wie `.runes`; Rückgabe, Standardausgabe und Fehler landen
  im Dialog. Nach dem Lauf wird der Font als ein Undo-Schritt übernommen.

  ![Plugin-Manager mit Skriptliste, Python-Befehl und Reload](docs/plugins.png)

  Ein minimales Skript erhält die Pfade als Argumente und über `RUNES_INPUT` /
  `RUNES_OUTPUT`:

  ```python
  import json, sys
  source, target = sys.argv[1], sys.argv[2]
  document = json.load(open(source, encoding="utf-8"))
  document["font"]["note"] = "Checked by a Runes plug-in"
  json.dump(document, open(target, "w", encoding="utf-8"))
  ```

**Darstellung**
- Eine feste, helle Farbpalette ohne Umschalter. Der Akzent ist **#1ab84e**,
  Papier und Karten sind **#faf7ef**, Text und Konturen **#010101**,
  Seitenleisten **#f6f6f6**, Eingabefelder und ruhige Icon-Unterlagen
  **#e2e2e2**, Auswahlflächen und Ebenen-Highlights **#dedede**,
  Sektionsüberschriften **#828280** und sekundäre Icons **#9b9b9b**.
- Aktive Icon-Knöpfe liegen auf dem Akzentton; ihre Symbole wechseln zu
  **#eae9e7** beziehungsweise **#60ce80**. Auge, Schloss und ähnliche
  Zustands-Icons bleiben im Ruhezustand bewusst ruhig und ohne Untergrund.
- Die Palette gilt für Startfenster, Font View, Edit View, Kerning, Dialoge,
  Canvas und App-Icon. Ein dunkler Modus ist noch nicht Teil der Anwendung;
  seine Farben müssen später separat definiert werden.

**Export**
- Glyphen als SVG mit echter Kurvengeometrie (`fill-rule="evenodd"`).
- Statische TrueType-Schrift (`.ttf`) für den in Font Info gewählten Master:
  Umrisse als `glyf`-Konturen (Kubiken werden mit zwei Quadratiken pro Segment
  angenähert), aufgelöste Komponenten sowie `cmap`, `hmtx`, `hhea`, `head`,
  `maxp`, `OS/2`, `name` und `post`. Familie und Schnittname kommen aus den
  Exporteinstellungen; Designer, Copyright und Lizenz werden nur bei aktiver
  Metadatenoption aufgenommen. Feature-Code ergänzt `GSUB`, manuelle Hints
  ergänzen Glyph-Instruktionen, und Farbrunen beziehungsweise Farbebenen
  ergänzen `COLR`/`CPAL`. Masken werden vor dem Schreiben geometrisch
  aufgelöst: Jede sichtbare Maske beschneidet die Ebenen unter ihr, mehrere
  Masken schneiden sich, und eine leere Maske blendet die betroffenen Ebenen
  aus. Der Export ist schreibgeschützt und erzeugt keinen Undo-Schritt.
- CFF-OpenType-Schrift (`.otf`) für einen Master: kubische Originalumrisse
  als Type-2-Charstrings, `CFF `, `cmap`, `hmtx`, `hhea`, `head`, `maxp`,
  `OS/2`, `name` und `post`. Feature-Code und Farbglyphen werden wie beim
  TrueType-Export mitgeschrieben; `head.indexToLocFormat` ist für CFF korrekt
  auf kurze Offsets gesetzt. Der Dialog bietet dafür „OpenType CFF“ neben
  „TrueType“ an.

  ![CFF-Export im OpenType-Dialog](docs/cff-export.png)

- UFO-3-Paket für einen Master: `metainfo.plist`, `fontinfo.plist`,
  `layercontents.plist`, `glyphs/contents.plist`, GLIF-2-Dateien mit
  Konturen, Komponenten, Unicode und Vorschub, `lib.plist` mit Glyphenordnung,
  `groups.plist` und `kerning.plist`. Beim Export werden sichtbare
  Masterebenen inklusive aufgelöster Masken in die Standard-Glyphenebene
  geschrieben; Kerninggruppen und -paare bleiben erhalten. Der Zielordner
  muss leer oder neu sein.
- OpenType-Import: `.otf`, `.ttf` und `.ttc` werden über den echten
  Dateidialog als neues, ungespeichertes Dokument geöffnet. CFF-, CFF2- und
  TrueType-Umrisse, zusammengesetzte Glyphen, Unicode-Zuordnung, horizontale
  Vorschübe sowie Name-/Metrikdaten werden übernommen. UFO-Import liest
  GLIF-Konturen, Komponenten, Gruppen und Kerning aus dem Standard-Layer.
- Variable TrueType-Schrift (`.ttf`) aus dem Designraum: `fvar` mit allen
  aktiven Achsen (Tag, Min/Default/Max, Namen) und allen benannten Instanzen
  (Koordinaten und Namen), dazu `gvar` mit je einem Peak-Tupel und Delphis pro
  nicht-default Master für alle `glyf`-Punkte inklusive der vier Phantom-Punkte
  und `HVAR` für die interpolierten Vorschubbreiten. Der Default-Master liefert
  `glyf`, `head`, `hmtx` und
  `OS/2`; der Dialog bietet im Designraum-Modus direkt „Export variable TTF…“
  an. Achsen-Tags müssen eindeutig und 1–4 ASCII-Buchstaben/Ziffern sein;
  fehlerhafte Positionen, inkompatible Knoten zwischen Mastern oder fehlende
  Masterebenen brechen den Export mit einer klaren Meldung ab. Der statische
  Export bleibt über „Single master“ weiterhin erreichbar. Masken werden pro
  Master aufgelöst; Farbebenen werden nur für Master exportiert, in denen sie
  tatsächlich vorhanden sind. Ein variabler Farbexport braucht deshalb pro
  Master eine passende Farbebene.

**Bedienung**
- Menüleiste, kontextsensitive Aktionen, Tastenkürzel (Windows: Ctrl statt Cmd),
  Tooltips, eigene Vektor-Icons und ein ruhiges, reduziertes Erscheinungsbild
  mit einer festen hellen Farbpalette.
- „Datei → Importieren“ öffnet OpenType-Schriften oder UFO-Pakete als neues,
  ungespeichertes Dokument. „Datei → Als OpenType exportieren…“ bietet im
  Dialog TrueType oder CFF; „Datei → Als UFO exportieren…“ schreibt den
  aktiven Master in einen leeren Zielordner.

  ![Datei-Menü mit Import-Untermenü und UFO-Export](docs/file-menu-import.png)

  ![Statusmeldung nach einem UFO-Export](docs/ufo-export.png)

## Tastenkürzel (Auswahl)

| Aktion | Kürzel |
|---|---|
| Neu / Öffnen / Sichern / Sichern unter | Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+Shift+S |
| Undo / Redo | Ctrl+Z / Ctrl+Shift+Z |
| Alles auswählen / Löschen | Ctrl+A / Entf |
| Font View | Ctrl+1 |
| Nächster Tab / Tab schließen | Ctrl+Tab / Ctrl+W |
| Zoom | Ctrl++ / Ctrl+- / Ctrl+0 |
| Werkzeuge | V · P · B · R · O · T · S · A · M · Z · H |
| Knoten verschieben | Pfeiltasten (Shift ×10, Ctrl ×100) |

## Projektstruktur

```
src/model.rs      Datenmodell (Font, Master, Rune, Layer, Path, Affine)
src/document.rs   Dokument, Undo/Redo, Datei-I/O, Rune-Operationen
src/glyphsets.rs  Eingebaute Rune-Sets und Unicode-Namen
src/render.rs     Flattening, Konturzähler, Non-Zero-Scanline-Füllung
src/boolean.rs    Boolesche Pfadoperationen (i_overlay, Non-Zero)
src/cff.rs        CFF-1-Tabelle und Type-2-Charstrings für OTF
src/export.rs     SVG-Export
src/fontimport.rs OpenType-Import für CFF-, CFF2- und glyf-Umrisse
src/opentype.rs   TrueType-/variable-/CFF-Export (Masken, Tabellen, Metriken)
src/ufo.rs        UFO-3-Import/-Export (GLIF, Plists, Gruppen, Kerning)
src/theme.rs      Design-Tokens: Farben, Typografie, Abstände, Radien, Schatten, Inter
src/icons.rs      Vektor-Icons (24×24-Designraster)
src/ui/           Startfenster, Font View, Edit View, Inspector, Dialoge
docs/             Dateiformat- und UI-Spezifikation
```

## Automatisierte Interaktionstests

`cargo test` fährt die **echte Oberfläche** über synthetische egui-Eingaben
(`RawInput` mit `PointerMoved`, `PointerButton`, `Key`, `Text`) durch
`egui::Context::run` – derselbe Event-Pfad wie im Fenster. Die Tests klicken
die tatsächlich gezeichneten Widgets (deren Rechtecke die UI pro Frame
registriert), statt Anwendungsfunktionen direkt aufzurufen. Die betroffenen
Ansichten sind als [CFF-Exportdialog](docs/cff-export.png),
[Datei-Menü mit Import-Untermenü](docs/file-menu-import.png) und
[UFO-Exportstatus](docs/ufo-export.png) dokumentiert.

Abgedeckt sind:

- Startfenster: neues Dokument aus gewählten Rune-Sets anlegen, bestehende
  `.runes`-Datei über den Öffnen-Dialog laden.
- Font-View-Filter: Kategorie mit ihren Unterkategorien aufklappen,
  Unterkategorie mit Anzahl filtern, in beiden Reihenfolgen mit einer Sprache
  kombinieren, nur die Unterkategorie wieder löschen und alle Filter
  zurücksetzen. Ein Kategoriewechsel im Inspector entfernt eine veraltete
  Unterkategorie.
- Werkzeugleiste: Rechtsklick auf Stift und Ellipse öffnet die passenden
  Alternativen; die gewählte Alternative wird aktiv, unabhängig davon, welches
  Werkzeug vorher aktiv war.
- Font View: Glyphe anklicken, Mehrfachauswahl mit Shift, Suchfeld tippen und
  filtern, Grid/Liste umschalten, Zoom-Buttons.
- Edit View: Werkzeug per Toolbar und per Buchstabenkürzel wählen, Stift zeichnet
  mit mehreren Klicks eine geschlossene Kontur, Knoten per Maus ziehen,
  Rahmenauswahl, Metrik-Handles für Laufweite und LSB ziehen.
- Zoom und Pan: Mausrad ohne Modifikator verschiebt die Ansicht, Strg+Mausrad
  zoomt um den Zeiger; danach trifft ein Klick auf die neue Bildschirmposition
  weiterhin denselben Knoten. Mittlere Maustaste verschiebt das Bild, und ein
  anschließender Stift-Klick landet an der erwarteten Dokumentkoordinate
  (nicht an der Bildschirmkoordinate).
- Doppelklick auf eine Glyphenkachel öffnet den Editor für genau diese Glyphe.
- Undo/Redo per Tastenkürzel stellt exakt den vorherigen Font-Zustand her
  (Vergleich der serialisierten Geometrie).
- Speichern und neu laden: Geometrie und Metriken bleiben erhalten.
- Path → Add Extremes über das echte Menü: fügt Knoten an den Extremstellen
  ein, Undo/Redo stellt den Zustand exakt wieder her, und nach Speichern und
  erneutem Öffnen sind die zusätzlichen Knoten noch vorhanden.
- Force Extremes per Alt-Klick: ein sehr kurzes Segment, das regulär
  übersprungen wird, erhält den Extrempunkt; ohne Änderung bleibt das Dokument
  sauber, mit Änderung greifen Undo/Redo und der Speichern-Neuladen-Round-Trip.
- Path → Make Node First: der angeklickte Knoten wird zum Startpunkt, die
  Auswahl wandert mit, Undo/Redo stellt die Reihenfolge wieder her, und nach
  Speichern und erneutem Öffnen ist der neue Startpunkt erhalten.
- Path → Decompose Components: die beiden Komponenten der Demo-Rune „colon“
  werden zu Pfaden an den erwarteten Positionen, Undo stellt die Komponenten
  wieder her, Redo die Pfade, und der Speichern-Neuladen-Round-Trip erhält sie.
- Rune → Create Component from Selection: ein ausgewählter Pfad wird zur
  Komponente mit neuer BasisRune, Auswahl und Undo/Redo verhalten sich korrekt,
  und BasisRune plus Komponente überstehen Speichern und Neuladen.
- Anker-Editor: das Werkzeug legt per Canvas-Klick einen gerundeten Anker an,
  ein zweiter Klick wählt ihn statt einen neuen zu erzeugen, Ziehen verschiebt
  ihn, Undo stellt Position und Löschung wieder her, und Name plus Position
  überstehen Speichern und erneutes Öffnen.
- Masken: das Ebenen-Symbol setzt und entfernt die Maske, Undo und Redo
  stellen den Zustand wieder her, die Auswahl der bearbeiteten Ebene bleibt
  unverändert, und der Export wandelt die Maske in einen `clipPath` um. Der
  Persistenz-Round-Trip prüft zusätzlich, dass eine alte Datei ohne
  `mask`-Feld weiterhin lädt und sich erneut speichern lässt.
- Boolesche Operationen: alle vier Operationen über die Inspector-Buttons auf
  zwei ausgewählten Pfaden, Auswahl und Pfadmenge des Ergebnisses, Undo/Redo
  inklusive Auswahl, deaktivierte Buttons ohne bzw. mit nur einem Pfad und ein
  ziehbarer Knoten des Ergebnisses; ein leerer Subtraktionsfall lässt sich
  samt Auswahl rückgängig machen. Der SVG-Export wird für ein Ergebnis mit
  Loch geprüft. Konturzeilen im Inspector sind anklickbar und wählen den
  jeweiligen Pfad aus.
- Remove Overlap: der Inspector-Button verschmilzt zwei überlappende
  Konturen, wählt das Ergebnis aus und lässt sich per Undo samt vorheriger
  Auswahl zurücknehmen. Auf Dokumentebene bleiben nicht überlappende Pfade
  knotengenau unverändert, ein Zähler bleibt als Loch erhalten, und ohne
  Überlappung entsteht kein Historieneintrag.
- Fit Curve: der Inspector-Button glättet ein ausgewähltes Segment der
  Demo-Kontur, lässt die Knotenpositionen unverändert und setzt echte
  Bézier-Griffe; Undo stellt Font und Segmentauswahl exakt wieder her. Ein
  einzelner Knoten deaktiviert den Befehl. Unit- und Dokumenttests decken
  offene und geschlossene Pfade, das Nahtsegment, Endpunkte, kollineare
  No-ops ohne Historieneintrag sowie Undo und Auswahl ab.
- Richtung umkehren: der Inspector-Button dreht die Laufrichtung einer
  ausgewählten Demo-Kontur um, lässt Startknoten, Geometrie und die Auswahl
  an denselben Knoten und macht genau einen Undo-Schritt; Undo stellt Font
  und Auswahl wieder her. Ein leerer oder zu kurzer Pfad deaktiviert den
  Befehl, ein Klick darauf ändert nichts. Dokumenttests prüfen Außenkontur
  plus Zähler, offene/geschlossene Pfade, Richtungssignatur, Auswahl-Mapping
  und No-op ohne Historie.
- Feste Light-Palette und Design-Tokens: Unit-Tests prüfen die exakten
  Farbwerte für Akzent, Papier, Seitenleisten, Eingabefelder, Auswahl,
  Mehrfachauswahl (`#ccf0a7`), Sektionsüberschriften und Icons sowie
  Textkontrast auf Papier, Feld und Auswahl. Weitere Tests sichern die
  zentralen Typografie-, Abstands- und Radienwerte sowie die beiden neuen
  Panel-Icons. Ein UI-Test stellt sicher, dass die Palette vor dem ersten Frame
  installiert ist; alte Einstellungsdateien mit Palettenfeldern laden weiterhin
  und ignorieren diese Felder.
- Kerning-Fenster: Ein Paar wird aus der Liste geladen, der Wert über die
  Plus-/Minus-Schaltflächen geändert und mit einem Undo zurückgesetzt; im
  Gruppenmodus entsteht ein Gruppenpaar und die Glyph-Ausnahme gewinnt weiter.
  Gruppennamen lassen sich im Feld bearbeiten (mit Undo), das Löschen der
  Ausnahme fällt auf die Gruppe zurück, und nach Speichern und Wiederöffnen
  stehen Ausnahme, Gruppenpaar und Gruppenzuordnung unverändert im Dokument.
- Metrik-Schlüssel: Breiten- und LSB-Schlüssel werden über die Inspector-Felder
  getippt und mit Tab übernommen; die Werte folgen sofort, beide Commits lassen
  sich einzeln rückgängig machen und wiederherstellen. Der Anwenden-Button
  übernimmt eine geänderte Quelle als einen Undo-Schritt, und nach Speichern
  und Wiederöffnen stehen Schlüssel und aufgelöste Metriken im Dokument.
- Automatische Metrik-Ausrichtung: Das Ziehen der Quellkante ändert die Quelle
  und alle gebundenen Runen in einem Schritt; Undo und Redo stellen beide Werte
  gemeinsam wieder her. Eine gebundene Metrik-Kante lässt sich nicht ziehen,
  und ein direkter Inspector-Wert bleibt unverändert.
- Vertikale Metriken: Die Beschriftung der Oberlänge wird auf der Zeichenfläche
  gezogen, der Masterwert folgt, die übrigen drei Werte bleiben unverändert,
  Undo und Redo stellen den Zug wieder her, und nach Speichern und Wiederöffnen
  steht der neue Wert in der Datei. Ein Unit-Test deckt alle vier Metrikfelder
  und ihre Serialisierung ab.
- Font Info: Features und Parameter werden über die echten Tabs angelegt und
  getippt, mit „Fertig“ als ein Schritt übernommen, per Undo/Redo
  zurückgenommen und wiederhergestellt und nach Speichern/Wiederöffnen
  unverändert geladen. Export-Metadaten werden über die Checkbox geschaltet;
  Unit-Tests prüfen Formatversion 4, die Migration alter v1-/v2-/v3-Dateien sowie
  SVG-Metadaten und Koordinatengenauigkeit.
- Master-Verwaltung: Ein neuer Master wird über den echten Font-Info-Tab
  angelegt und benannt; jede Rune erhält eine eigene Masterebene. „Fertig“
  übernimmt den gesamten Vorgang als einen Undo-Schritt, Undo und Redo stellen
  Masterliste und Ebenen wieder her, und nach Speichern/Wiederöffnen stehen
  beide Master samt Ebenen in der Datei. Unit-Tests decken zusätzlich
  Duplizieren mit kopierter Geometrie, Entfernen mit Index-Remapping,
  Umsortieren, den Schutz des letzten Masters und den Datei-Roundtrip ab.
- Interpolation: Der echte Font-Info-Tab dupliziert zunächst einen Master,
  verändert dessen Geometrie und Metriken, interpoliert ihn mit dem
  Ausgangsmaster und übernimmt das Ergebnis mit „Fertig“. Der Test prüft
  Masterzahl, Metriken, Breite und Knotenposition der Mischung, danach Undo,
  Redo und Speichern/Wiederöffnen. Unit-Tests decken 50-%-Geometrie, Anker,
  Metriken, den Roundtrip und den unveränderten Zustand bei inkompatiblen
  Ebenen ab.
- Variablen-Designraum: Über den echten Font-Info-Tab werden eine Instanz und
  eine eigene Achse angelegt, benannt und mit einer Koordinate versehen.
  „Fertig“ übernimmt beides als einen Undo-Schritt; Undo, Redo und
  Speichern/Wiederöffnen prüfen Achse, Instanzname und Koordinate. Unit-Tests
  decken Tag- und Bereichsnormalisierung, Koordinaten-Clamping, ID-Vergabe,
  den Datei-Roundtrip sowie v1-Dateien ohne `axes`/`instances` ab.
- Statischer TrueType-Export: Der echte OpenType-Dialog wählt den Master,
  exportiert die `.ttf` über den geskripteten Speicherdialog und prüft den
  TrueType-Header sowie `head`, `glyf`, `loca`, `cmap` und `name`. Die
  GUI-Sitzung schaltet davor die Export-Metadaten über Font Info, führt Undo
  und Redo aus und speichert das Dokument, bevor sie es wieder öffnet. Unit-
  Tests validieren Tabellen, Prüfsumme, Glyph- und Komponentenzerlegung,
  Quadratik-Konvertierung und die Metadaten-Namenseinträge.
- CFF-OpenType und Import: Ein UI-Test schaltet im echten Exportdialog auf
  „OpenType CFF“, schreibt die `.otf` mit `OTTO`-Header und `CFF ` ohne
  `glyf`, importiert dieselbe Datei über den OpenType-Import und prüft
  ungespeicherten Zustand, Rune „A“ und Konturen. Unit-Tests parsen die
  erzeugte Datei mit ttf-parser, prüfen CFF-Charstrings, Unicode, die
  A-Konturgrenzen (100/0/480/700) und dass der CFF-Importer alle Glyphen samt
  Vorschub und Umriss übernimmt. FontTools liest die Datei zusätzlich als
  gültige CFF-Schrift.
- UFO: Ein UI-Test exportiert das Demo-Projekt über den geskripteten
  Ordnerdialog als UFO-Paket, prüft `metainfo.plist` und
  `glyphs/contents.plist` und importiert das Paket wieder als ungespeichertes
  Dokument. Unit-Tests prüfen GLIF-Round-Trip für Konturen, Vorschub, Unicode,
  Gruppen und Kerning, die Ablehnung eines nicht leeren Zielordners, die
  Maskenauflösung beim UFO-Export sowie das Einlesen eines älteren UFO ohne
  `contents.plist`.
- Dokument-Round-Trip nach Exporten: Ein UI-Test legt eine Maske an, exportiert
  dieselbe Sitzung als CFF-`.otf` und UFO, prüft unverändertes Font-Modell und
  Dirty-Zustand und speichert anschließend die `.runes`-Datei. Das erneute
  Öffnen liefert exakt dasselbe JSON inklusive Maske. Ein weiterer Test öffnet
  eine abgeschnittene Datei, erwartet eine Fehlermeldung ohne Verlust des
  offenen Dokuments, und lädt danach eine Version-1-Datei ohne
  `axes`/`instances`/`custom_axis_values` mit den dokumentierten Defaults.
- Projektdatei und Fehlerfälle: Unit- und UI-Tests schreiben eine echte
  `.runes`-Datei über die App-Logik, öffnen sie wieder und vergleichen Font,
  aktiven Master, Pfad und Dirty-Status vollständig. Weitere Tests decken
  abgeschnittenes JSON, falsche/fehlende Kennung, fehlende Version,
  zukünftige Version 99, fehlende Master, ungültige `units_per_em`, fehlende
  Dateien, unlesbare Dateien (Unix) und fehlgeschlagenes Schreiben ab. In der
  Oberfläche bleiben Dokument und Pfad bei jedem Fehler erhalten; der
  Fehlerdialog nennt Grund, Pfad und Detail und bietet „OK“. Beim Öffnen eines
  anderen Projekts mit ungespeicherten Änderungen erscheint die bestehende
  Speichern/Verwerfen/Abbrechen-Abfrage; „Speichern“ schreibt ohne erneute
  Pfadwahl in die gehaltene Datei.
- Masken im Binär-Export: Unit-Tests bauen eine Rune mit Maske, prüfen die
  aufgelösten Pfadgrenzen und parsen sowohl TTF als auch OTF; eine leere Maske
  entfernt den Umriss in beiden Formaten vollständig. Der UI-Test schaltet die
  Maske über den Inspector, prüft Undo und Redo per Tastatur, das Dirty-Flag
  und den erhaltenen `clipPath` nach Speichern und Wiederöffnen. Der bestehende
  SVG-`clipPath`-Test bleibt unverändert.
- Variabler TrueType-Export: Der echte OpenType-Dialog öffnet im Designraum
  standardmäßig den Variablen-Modus, exportiert die `.ttf` und prüft `fvar`
  (drei Achsen inkl. eigener Achse, Instanzkoordinaten) sowie die
  `gvar`-Tupel und Punktzahlen gegen `glyf` sowie `HVAR` gegen die
  Phantom-Vorschübe. Der GUI-Test legt Master, Achse
  und Instanz über Font Info an, bestätigt Undo/Redo und Speichern/
  Wiederöffnen und kontrolliert, dass der Export das Dokument nicht verändert.
  Die Tests decken `fvar`/`gvar`/`HVAR`-Kodierung, Achsenvalidierung und die
  Phantom-Delta-Berechnung ab; fontTools/varLib parst und interpoliert die
  erzeugte Schrift unabhängig. Zusätzlich lädt freetype-py dieselbe über den
  Dialog erzeugte Datei und bestätigt geänderte Konturgrenzen und Vorschübe
  bei Default-, Zwischen- und Maximalwerten.
- Messhilfslinien: Das Werkzeug legt per Klick eine waagerechte und per
  Umschalt-Klick eine senkrechte Linie an, Ziehen verschiebt sie mit genau
  einem Undo-Schritt, der Inspector wählt und löscht sie, und nach Speichern
  und Wiederöffnen stehen Achse und Position unverändert im Dokument.
- Hintergrundbilder: Ein erzeugtes PNG wird über den Inspector geladen,
  landet im Texturcache, lässt sich ausblenden, übersteht Speichern und
  erneutes Öffnen mit Pfad und Platzierung, und Entfernen wird mit genau
  einem Undo-Schritt rückgängig gemacht.
- Beispielprojekt: `docs/examples/specimen.runes` wird über den echten
  Lade-/Speicherpfad geöffnet, in eine temporäre Kopie gespeichert und erneut
  geöffnet. Der Font-Zustand inklusive IDs, Ebenen, Konturen und Ankern bleibt
  exakt gleich; Öffnen und Auswählen verändern die gebündelte Datei nicht.
- Dirty-Flag und Speicherstand: Zeichnen markiert das Dokument als geändert,
  Undo bis zum geladenen/gespeicherten Stand räumt die Markierung wieder ab
  (der Font wird dafür mit dem Stand der letzten Speicherung verglichen), und
  nach Speichern + Undo erscheint die Unsaved-Abfrage, nach Redo auf den
  gespeicherten Stand nicht mehr. Die Abfrage blockiert Klicks auf die
  Oberfläche dahinter und lässt sich mit „Discard“ bestätigen.
- Hinting und Farbe: Der Inspector legt waagerechte und senkrechte Stems an,
  löscht sie über den echten Minus-Knopf, Undo stellt den vorherigen Satz
  wieder her und ein Speichern-/Neuladen-Round-Trip behält die Hinweise. Eine
  neue Farbebene über das Ebenen-Menü lässt sich über die acht Palettekreise
  füllen; die Farbe bleibt nach dem Speichern erhalten. Unit-Tests prüfen
  ungültige Positionen/Breiten, Undo/Redo für Hints und Farbe sowie das
  sichere Ersetzen eines Plugin-Fonts.
- OpenType-Feature und FontTools: Unit-Tests kompilieren Einzel- und
  Ligatur-Substitutionen, prüfen `GSUB`-Header, Lookup-Anzahl, unbekannte
  Glyphen, fehlende Semikolons und alte bloße `sub`-Regeln. Bei der Abnahme
  wurde der erzeugte Demo-Font zusätzlich mit fontTools geladen und auf
  `COLR`/`CPAL`, `GSUB`, `maxp.maxSizeOfInstructions` und Glyph-Instruktionen
  geprüft.
  Der reale Export-Dialog bleibt durch die bestehenden TTF-Interaktionstests
  abgedeckt.
- Python-Plug-ins: Unit-Tests laden eingebettete und bloße Font-JSON-Ausgaben,
  lehnen ungültige Ausgaben ab und prüfen die Skript-Erkennung samt
  Sortierung. Ein UI-Test öffnet den Manager und prüft Reload-/Run-Steuerelemente;
  der externe Python-Prozess selbst wird nicht in der CI gestartet.
- Debian: `.github/workflows/build.yml` testet auf Windows und Ubuntu 24.04
  und baut mit `installer/build-debian.sh` ein portables Tarball. Der
  Debian-Job kann nur in der CI laufen, weil auf dem Entwicklungsrechner kein
  Linux-Desktop verfügbar ist.

Dateidialoge laufen in den Tests über `fileio::FileDialogs::Scripted`; die
Anwendung selbst nutzt weiterhin den nativen Windows-Dialog.

Nur manuell im echten Fenster prüfbar bleiben: die nativen Datei- und
Ordnerdialoge selbst, Fensterdekoration/Taskbar-Icon und DPI-Skalierung,
IME-/Tastaturlayout-Eingaben sowie das Verhalten auf anderen
Bildschirmgrößen.

## Das `.runes`-Format

Eine `.runes`-Datei ist ein UTF-8-JSON-Dokument mit fester Wurzel:

```json
{
  "format": "runes-document",
  "format_version": 4,
  "active_master": 0,
  "font": { "...": "..." }
}
```

Details, inklusive Koordinatensystem, Knotenmodell und Migrationsregeln, stehen
in [docs/RUNES-FORMAT.md](docs/RUNES-FORMAT.md).

## Roadmap

Die Planung ist umfangreich; Runes wächst bewusst in kleinen, getesteten
Schritten.

1. **Phase 1 — Fundament** (fertig): Dokumentformat, Font View, Edit View,
   Zeichnen, Ebenen, Undo, SVG.
2. **Phase 2 — Professionelles Zeichnen:** Komponenten anlegen und auflösen,
   Anker-Editor, Masken, Boolesche Operationen, Remove Overlap, Fit Curve,
   Pfadrichtungs-Assistent. **Fertig:
   Extrempunkte inklusive Force Extremes (Path → Add Extremes, Alt-Klick)**,
   **Make Node First für geschlossene Konturen**, **Decompose Components**,
   **Create Component from Selection**, der **Anker-Editor**, **Masken** und
   **Boolesche Operationen** – Anker werden pro Ebene gespeichert, per Werkzeug
   platziert/verschoben/gelöscht und im Inspector verwaltet. Masken beschneiden
   die Ebenen unter ihnen in Canvas, Vorschau und Export und bleiben im
   Ebenen-Bereich umschaltbar; Komponenten entstehen ausschließlich aus
   ausgewählten Pfaden, und weder Anlegen noch Auflösen wendet eine
   Anker-Ausrichtung an. Vereinigen, Subtrahieren, Schnittmenge und Ausschluss
   liefern normale, editierbare Pfade inklusive Löchern und getrennten
   Konturen; Auswahl, Undo/Redo und Dirty-Flag verhalten sich wie bei jeder
   anderen Pfadbearbeitung. **Remove Overlap** verschmilzt überlappende und
   selbst schneidende Konturen der Auswahl oder der ganzen Ebene, erhält
   Zähler als Löcher und lässt nicht betroffene Pfade unangetastet.
   **Fit Curve** glättet ausgewählte Segmente in-place, behält Endpunkte und
   den offen/geschlossen-Zustand bei und schreibt ausschließlich normale
   Bézier-Griffe. Der **Pfadrichtungs-Assistent** kehrt ausgewählte Konturen
   in-place um, erhält Startknoten, Geometrie und Auswahlidentität, zeigt die
   Outline-Orientierung im Inspector und fasst die Änderung in genau einen
   Undo-Schritt. **Hintergrundbilder** legen ein externes Referenzbild (PNG,
   JPEG, BMP, WebP) hinter die Konturen einer Ebene; Laden, Ersetzen und
   Entfernen sind Undo-Schritte, Deckkraft, Skalierung, Position und Einpassen
   wirken live, und das Dokument speichert Pfad und Platzierung.
   **Messhilfslinien** werden pro Ebene gespeichert, per Werkzeug (G) mit
   Klick/Umschalt-Klick angelegt, auf der Zeichenfläche gezogen und im
   Inspector mit exakter Position verwaltet; Anlegen, Ziehen und Löschen sind
   Undo-Schritte. **Phase 2 ist damit vollständig.**
3. **Phase 3 — Metriken & Kerning:** Kerning-Fenster mit Gruppen und Ausnahmen,
   Metrik-Schlüssel, automatische Ausrichtung, vertikale Metriken. **Fertig:
   Kerning-Fenster** – Paarliste mit Suche, Glyphenauswahl, Vorschau in echter
   Größe, Ausnahmen und Gruppenpaare mit Nachvollziehen der Priorität sowie
   bearbeitbaren Gruppen; jede Änderung ist Undo-fähig. **Fertig:
   Metrik-Schlüssel** – Breite und LSB folgen optional einer anderen Rune
   (`=H`, `=H+20`, `=H-20`), Ketten werden rekursiv aufgelöst, Fehler und
   Zyklen bleiben ohne Wertänderung sichtbar, und Setzen wie erneutes
   Angleichen sind je ein Undo-Schritt. **Fertig: Automatische Ausrichtung** –
   Änderungen an Quellmetriken aktualisieren alle gebundenen Runen sofort,
   Canvas-Züge bleiben ein Undo-Schritt, und gebundene Metrik-Kanten sind
   gesperrt. **Fertig: Vertikale Metriken** – Ascender, Cap Height, x-Höhe und
   Descender sind pro Master im Inspector und über ziehbare Canvas-Chips
   editierbar; jede Änderung ist Undo-fähig und wird im Dokument gespeichert.
   **Phase 3 ist damit vollständig.**
4. **Phase 4 — Fonts:** Font Info (Exports, Features, Custom Parameters),
   Master-Verwaltung, Interpolation und Variable Fonts, OpenType-Export
   (CFF/TTF), UFO-Import/-Export. **Fertig: Font Info** – transaktionaler
   Dialog mit Exporteinstellungen für SVG, OpenType-Feature-Code und
   benutzerdefinierten Parametern; Formatversion 4 lädt v1-/v2-/v3-Dateien mit
   Defaults. **Fertig: Master-Verwaltung** – Master anlegen, duplizieren,
   entfernen, umsortieren und bearbeiten; jede Rune führt pro Master eine
   eigene Ebene, Index- und Ebenenverweise bleiben konsistent, der letzte
   Master ist geschützt. **Fertig: Interpolation** – zwei kompatible Master
   werden an einer frei wählbaren Position zu einem neuen statischen Master
   verschmolzen;
   Vorschau, Undo/Redo und Speicherung nutzen die bestehende
   Master-/Ebenenstruktur. **Fertig: Variablen-Designraum** – Weight- und
   Width-Achse sowie eigene Achsen und benannte Instanzen sind editierbar,
   werden validiert, normalisiert und im bestehenden Format gespeichert.
   **Fertig: statischer TrueType-Export** – der aktive Master wird als
   installierbare `.ttf` mit `glyf`-Umrissen, `cmap`, Metriken und Namen
   geschrieben; Komponenten werden aufgelöst und Export-Metadaten respektiert.
   **Fertig: variabler TrueType-Export** – `fvar` mit Achsen und Instanzen,
   `gvar` mit Delphis je Designraum-Master und `HVAR` für variable
   Vorschubbreiten; der statische Export bleibt
   getrennt nutzbar. Feature-Code wird inzwischen als `GSUB` exportiert.
   **Fertig: CFF-OpenType-Export** – kubische Type-2-Charstrings, Private
   DICT, Charset, `OTTO`-Header und dieselben Metrik-/Namens-/Feature-Tabellen
   wie der TrueType-Export. **Fertig: Maskenauflösung** – sichtbare Masken
   beschneiden die Ebenen unter ihnen vor jedem TTF-/CFF-/UFO-Export;
   verschachtelte Masken schneiden sich, leere Masken blenden aus.
   **Fertig: UFO-Import/-Export** – UFO 3 mit GLIF-2-Konturen, Komponenten,
   Unicode, Vorschüben, Gruppen und Kerning; der Import akzeptiert auch ältere
   Pakete ohne `contents.plist`, der Export verlangt einen leeren Zielordner.
   **Fertig: OpenType-Import** – `.otf`/`.ttf`/`.ttc` mit CFF-, CFF2- oder
   glyf-Umrissen werden als neues Dokument geöffnet. **Phase 4 ist damit
   vollständig.**
5. **Phase 5 — Erweitert:** **Umgesetzt.** Der OpenType-Feature-Editor
   validiert `sub`-Regeln und schreibt Einzel- plus Ligatur-Substitutionen als
   `GSUB`; Fehler erscheinen direkt im Features-Tab. Manuelles Hinting speichert
   Stems pro Ebene, zeigt sie im Inspector und schreibt `MDAP`-Instruktionen in
   die exportierte TrueType-Schrift. Rune-Farben und Farbebenen werden als
   `COLR`/`CPAL` exportiert und im Canvas farbig dargestellt. Der
   Plugin-Manager lädt lokale Python-Skripte, tauscht das Dokument als JSON aus
   und übernimmt das Ergebnis als Undo-Schritt. Unter Debian bauen ein
   Build-Skript und eine CI-Matrix ein portables Tarball mit Desktop-Datei.
6. **Phase 6 — UI-Redesign (v2): Umgesetzt und abgeschlossen.**
   Eigene, zusammenhängende Phase nach dem vollständigen Funktionsumfang und
   ausdrücklich **vor** Lite und Handbuch. Grundlage ist das
   [UI-Designsystem v2](docs/UI-DESIGN.md). **Umgesetzt:** zentrale Tokens für
   Farben, Typografie, Abstände, Radien und Schatten in `theme.rs`; gebündeltes
   Inter (Regular/Medium/SemiBold) statt Systemschrift; eigene Monoline-Icons
   inklusive Sidebar-/Inspector-Schaltern; überarbeitetes App-Gerüst,
   Startfenster, Font-View-Kopfleiste mit Master-Umschalter, Sidebar mit grüner
   Auswahl, Runenraster mit grüner Einzel- und `#ccf0a7`-Mehrfachauswahl,
   Inspector-Vorschaukarte und Statusleiste. Dazu kommen Edit View mit
   Werkzeug-Kapsel und grünen Tabs, Kerning mit grünen Paaren und ruhiger
   Vorschau, alle Dialoge mit rahmenloser Papierfläche, Menüs mit Monoline-Icons
   und Kürzeln rechts sowie die neu fotografierte Runenliste. **Zustände:**
   Hover, Fokus, Drag, gedrückt, deaktiviert und leer sind über die zentralen
   Tokens vereinheitlicht; Menüzeilen, Tabs, Listen, Raster, Inspector-Zeilen
   und Startkarten zeigen Fokus mit `surface::selected()`. Die UI-
   Interaktionstests decken Menü-Hover/Disabled und alle Leerzustände ab; ein
   Theme-Test prüft Menüradius, Popup-Schatten und Abstände zentral. Alle
   Funktionen, Tastenkürzel und Bedienabläufe bleiben unverändert.
7. **Phase 7 — Projektformat & Dateisicherheit: Umgesetzt und abgeschlossen.**
   Das `.runes`-Format ist auf Version 4 erweitert und über einen echten
   Datei-Roundtrip abgesichert: Magic `"runes-document"`, `format_version`,
   `active_master` und der vollständige Font-Body. Der aktive Master, alle
   Font-/Rune-/Ebenen-/Inspector-/Kerning-Daten und die übrigen persistierten
   Modellfelder kommen beim Wiederöffnen identisch zurück. Header und Version
   werden vor dem Font-Body geprüft; beschädigtes/abgeschnittenes JSON, falsche
   oder fehlende Kennung, zukünftige Versionen, fehlende Master, fehlende
   Dateien sowie Lese-/Schreibfehler führen zu einem gestalteten Fehlerdialog,
   ohne das aktuell geöffnete Projekt zu ersetzen. Öffnen fragt bei
   ungespeicherten Änderungen nach; Speichern schreibt in den gehaltenen Pfad,
   Speichern unter wählt einen neuen. Fenstertitel und Statusleiste zeigen
   ungespeicherte Änderungen. Die Formatbeschreibung steht in
   [docs/RUNES-FORMAT.md](docs/RUNES-FORMAT.md).
8. **Phase 8 — Runes Lite: Umgesetzt und abgeschlossen.** Die umschaltbare,
   einfachere Arbeitsumgebung ist Teil derselben Anwendung, kein separater
   Download. **„Runes“ ist der Standard und behält immer den vollständigen
   Funktionsumfang.** In den Einstellungen und im Umschalter heißen die beiden
   Modi ausschließlich „Runes“ und „Runes Lite“. Der Umschalter sitzt in der
   Kopfleiste; die Einstellungen bieten denselben Wechsel mit einer kurzen
   Erklärung. Lite blendet Multiple-Master- und Variable-Fonts, Ebenen,
   Plug-ins/Skripte/Python, eigenen Feature-Code und benutzerdefinierte
   Font-Parameter, manuelles und TrueType-Hinting, Farbschriften, Smart
   Components und Pinsel, den Ebenen-Bereich, die Masterverwaltung,
   Kerning-Modi sowie UFO-/Feature-/Hinting-Import und TTF-/UFO-Export aus;
   Runen-Tags bleiben als reine Farbmarkierungen. Alle gemeinsamen Funktionen –
  darunter die Zeichen- und Pfadwerkzeuge, Anker, Masken, Hilfslinien,
  Hintergrundbilder, Metriken, Metrik-Schlüssel und der OTF-Export – bleiben
  unverändert. OTF-Export nutzt in Lite eine reduzierte Kopie mit einem Master,
  ausschließlich Master-Ebenen und ohne Features, eigene Parameter, Hints oder
  Gruppen-Kerning. Der Moduswechsel setzt den aktiven Master auf
   0 und stellt geöffnete Editor-Tabs auf die Master-Ebene zurück; alle
   übrigen Daten bleiben im Dokument erhalten. Die Auswahl ist eine
   Benutzerpräferenz und wird nicht in `.runes` gespeichert. Getestet sind
   Umschalter, ausgeblendete Menüs, Tabs, Ebenen- und Hinting-Bedienelemente, der
   erzwungene OTF-Export, der Datenerhalt beim Zurückwechseln sowie ein echter
   Speichern-/Öffnen-Roundtrip in Lite.
9. **Phase 9 — Gebrauchsanweisung: Umgesetzt und abgeschlossen.** Hilfe →
   Handbuch öffnet einen Dialog mit zwei getrennten, knappen Anleitungen für
   Runes und Runes Lite. Die Auswahl startet passend zur aktiven
   Arbeitsumgebung und lässt sich über die Chips wechseln. Jede Anleitung
   gliedert sich in nummerierte Schritte mit kurzen Tastenkürzeln: Projekt
   anlegen/öffnen, Zeichnen und Bearbeiten, Metriken und Kerning, Font Info und
   Export; für Lite zusätzlich Grenzen und der Rückweg zu Runes. Die Texte
   beschreiben ausschließlich vorhandene Bedienabläufe und Einschränkungen;
   die Bezeichnung „Runes (fortgeschritten)“ kommt nicht vor. Ein
   UI-Interaktionstest prüft den Hilfe-Menüpunkt, beide Anleitungen, den
   Kontextstart in Lite, den Tabwechsel und das Schließen per Schaltfläche und
   Escape; ein zweiter Test öffnet das Handbuch ohne Dokument. Ein
   Sprachtest stellt sicher, dass jede Schrittüberschrift, jeder Text und jedes
   Kürzel eine deutsche Fassung besitzt. Das Handbuch führt keinen
   Dokumentzustand ein, daher bleibt das `.runes`-Format bei Version 4.
10. **Phase 10 — Marke & App-Icon: Umgesetzt und abgeschlossen.** Das
    gelieferte Runes-Logo und App-Icon ersetzen die bisher im Code gezeichnete
    Marke. Beide SVGs enthielten eingebettete Rasterbilder; diese wurden
    extrahiert, anhand ihres Alphakanals auf sichtbare Pixel beschnitten und
    verlustarm neu gespeichert. Das Logo liegt als 663 × 703 px großes PNG und
    SVG in `assets/brand/`, das quadratische App-Icon als 1024 × 1024 px großes
    PNG und SVG. Aus dem Icon entstand ein ICO mit neun Größen von 16 bis
    256 px. Das Logo erscheint im Startfenster und im Dialog „Über Runes“,
    ohne verzogene Ränder und mit erhaltem Seitenverhältnis; das Icon wird als
    Fenster-/Taskleisten-Icon genutzt, in die EXE eingebettet und als Setup-
    und Verknüpfungssymbol verwendet.
    Der Test „brand_assets_are_trimmed_to_visible_pixels“ prüft, dass alle vier
    Außenkanten sichtbare Pixel enthalten; ein zweiter Test prüft das
    transparente 64-px-Fenstericon. Phase 10 führt keinen Dokumentzustand ein.
    Die Windows-Version 0.6.1 ist als Release mit Installer veröffentlicht.

11. **Phase 11 — Release-Audit & Datenverlustschutz: Umgesetzt und abgeschlossen.** Der ausgelieferte Release-Build wurde im vollständigen Anwenderweg geprüft: neues Projekt aus dem Startfenster, Rune anlegen, Rechteck zeichnen, Knoten bearbeiten, Undo/Redo, Speichern als `.runes`, zweite App-Sitzung, Laden, Modellvergleich und TTF-Export. Der Test `release_audit_full_journey_survives_restart_and_exports` prüft den Rundlauf inklusive unabhängigem Parsen mit `ttf-parser`. Vier Defekte wurden dabei behoben: Neu/Neu aus Runensätzen/Schließen/Importe verwarfen geänderte Dokumente ohne Rückfrage; `serde_json` verlor beim Laden ein Bit pro Koordinate (jetzt `float_roundtrip`); und `Entf`/`Strg+A/C/V/Z` griffen in fokussierte Textfelder ein; der Startfenster-Hilfetext fiel wegen eines veralteten Übersetzungsschlüssels auf Englisch zurück. Die Befunde und Prüfschritte stehen in `docs/RELEASE-AUDIT-0.6.1.md`; die Regressionstests laufen über echte egui-Eingabeereignisse.

12. **Phase 12 — Glyphs-4-Anmutung: Umgesetzt und abgeschlossen.** Die
    Referenzbilder wurden in Struktur, nicht in Assets übernommen. Die linke
    Seitenleiste hat jetzt die vertraute zweistufige Gliederung: Suche,
    Kategorien mit eigenen Monoline-Zeichen und aufklappbaren Schriftsystemen,
    darunter Sprachen mit aufklappbaren Kategorien und Zählern. Jede Zeile
    filtert das Raster; die Auswahl bleibt grün. Das Buchstabenraster zeigt
    ungezeichnete Runen als helle Geisterbuchstaben der gebündelten
    serifenlosen Inter (Latein, Griechisch, Kyrillisch), zeichnet gezeichnete
    Runen schwarz auf ruhigen Kacheln und schließt mit einer kompakten
    Fußzeile aus Auswahl, Glyphenzahl und eigenem Zoomregler. Der
    Inspector reserviert Platz für seine Scrollleiste, sodass Zähler und
    Beschriftungen nicht mehr angeschnitten werden; der Ebenenbereich zeigt
    Auge, Name und Maskenschalter auf einer Zeile, und Sichtbarkeit ist
    undo-fähig. Kategorie-Icons, Dreh- und Hand-Werkzeug wurden neu gezeichnet.
    Das Startfenster rückt Leerhinweis und Dateihinweis an ihren Platz.
    Details und die Zuordnung der Referenzbilder stehen in
    [docs/PHASE-12-GLYPHS-UI.md](docs/PHASE-12-GLYPHS-UI.md); die
    Prüfungen in [docs/RELEASE-AUDIT-0.7.0.md](docs/RELEASE-AUDIT-0.7.0.md).
    Das `.runes`-Format bleibt bei Version 4.

13. **Phase 13 — Vollständiger Icon-Durchgang: Umgesetzt und abgeschlossen.**
    Der Icon-Satz liegt zentral in `src/icons.rs` und umfasst 91 eigene
    Monoline-Zeichen auf einem 24 × 24-Raster. Alle Zeichen teilen sich eine
    optische Strichstärke (1,65 Einheiten, mindestens 1,05 px) und runde
    Kappen; die früheren Einzelgewichte werden ignoriert. Die Inventur hat
    Doppelbelegungen beseitigt: Speichern/OpenType trennen sich in Save und
    FontFile, Zoom In/Out und Einpassen haben eigene Lupen, Duplizieren nutzt
    Duplicate statt Plus, Auswählen/Aufheben nutzen SelectAll/Deselect,
    Richtungskorrektur nutzt CorrectDirection, Decompose, ClosePath,
    StartNode, Home, Book, Keyboard, Power, Palette, Swap und Warning ersetzen
    unpassende Altzeichen. Der Inspector zeigt Abschnitts- und Feld-Icons,
    Ebenenzeilen zeigen Ebenenart als Icon und Text, das Startfenster hat eine
    Icon-Infoleiste, und der Status trennt gespeichert/ungespeichert mit
    Check/Dot. Zusätzlich wurde der falsche Cut-Menüeintrag (er kopierte nur)
    zu einem echten Ausschneiden korrigiert. Die abschließende Sichtprüfung
    schärfte Kerning, das Kategorie-Feld, den Komponentenzähler, die
    Füllungszeile, Font Info und die Sicherungsebene nach. Die Release-EXE
    wurde in allen betroffenen Ansichten gerendert und geprüft; Details, Zuordnung
    Icon → Bedeutung → Fundstelle und offene Fragen stehen in
    [docs/PHASE-13-ICONS.md](docs/PHASE-13-ICONS.md); die Prüfungen in
    [docs/RELEASE-AUDIT-0.8.0.md](docs/RELEASE-AUDIT-0.8.0.md). Das
    `.runes`-Format bleibt bei Version 4.

14. **Phase 14 — Handbuch, Zeichenabdeckung und Produktionslücken: In Arbeit.**
    Das Handbuch ist von sieben Schritten auf ein gegliedertes Nachschlagewerk
    mit 51 Schritten in acht Kapiteln gewachsen (Runes); Lite deckt 13 Schritte
    in sechs Kapiteln ab. Es erklärt jetzt auch das Auffinden der Schriftsystem-Filter,
    die Arbeitsumgebung in den Einstellungen und die Fehlerbehebung. Der
    Lite-Schalter wurde aus der Kopfleiste entfernt und lebt nur noch in den
    Einstellungen; der Kopfbereich zeigt stattdessen den Dokumenttitel.
    Werkzeuge bieten per Rechtsklick verwandte Alternativen (Status:
    umgesetzt und getestet; der Kategorie-Baum hat kein Kontextmenü). Behoben wurden
    das unklare Symbol-Icon (jetzt Asterisk), der fehlende Akzent über der
    Marken-Ringmarke, der zu kurze Neuner-Schweif, der zu dunkle
    Auswahl-Highlighter (#0ba04a statt #0d7530), der zu enge Abstand der
    Buttons im Ungespeichert-Dialog, die fehlende Live-Vorschau des Bleistifts,
    das Löschen einzelner Anker per Entf/Backspace und Strg+X sowie der zu
    kleine Metrik-Anwenden-Knopf (jetzt beschriftete Aktion). Kategorien zeigen
    größere, kräftigere Icons und fette Zeilentitel.
    Die Zeichenabdeckung wurde um Latin Extended-B/C/D/E, IPA Extensions,
    Spacing Modifier Letters, Latin Extended Additional und ein eigenes
    kuratiertes Vietnamesisch-Set, Combining Diacritical Marks, Greek Extended
    und Cyrillic Supplement erweitert. Das Neue-Dokument-Fenster gruppiert die
    Sets wie das Glyphs-Startfenster nach Skript; kombinierende Zeichen liegen
    in der Kategorie Mark, und Unicode-Werte ordnen Kategorie, Unterkategorie
    und Schriftsystem beim Anlegen, Bearbeiten und Import automatisch zu.
    Geteilte Zeichen wie Ziffern, Satzzeichen, Spacing-Modifier und die meisten
    Akzente bleiben bewusst skriptlos. Die Unterkategorien der generierten
    Sets (Nonspacing, Spacing, Modifier, Superscript) stammen direkt aus der
    Glyphs-Datenbank; die Seitenleiste zeigt sie unter ihrer Kategorie mit
    Anzahl und filtert darin, auch kombiniert mit einer Sprache.
    **Offen in Phase 14:** weitere Filter, sowie die in
    [docs/PHASE-14-PLAN.md](docs/PHASE-14-PLAN.md) gesammelten
    Produktionsfunktionen aus dem Glyphs-Handbuch (Bracket-/Brace-Ebenen,
    Ausrichtungszonen, Filter, Feature-Generierung, Kompatibilitätsansicht,
    WOFF/WOFF2 und mehr). Smart-, Cap- und Corner-Components sind umgesetzt
    und getestet.
    Das `.runes`-Format bleibt bei Version 4. Version 0.9.0 ist als
    Windows-Release mit Installer veröffentlicht; die Prüfungen stehen in
    [docs/RELEASE-AUDIT-0.9.0.md](docs/RELEASE-AUDIT-0.9.0.md).

**Phasen 1–13 sind abgeschlossen; Phase 14 ist der aktuelle offene Punkt.**

## Lizenz

MIT — siehe [LICENSE](LICENSE).
