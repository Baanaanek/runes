# Funktionen im Detail

Ausführliche Beschreibung der Funktionen von Runes. Die Übersicht steht im
[README](../README.md), die Bedienung Schritt für Schritt im Handbuch der
Anwendung (Hilfe → Handbuch).


## Dokumente
- `.runes`-Dateiprojekt (JSON, versioniert, atomar gespeichert) mit Font-,
  Master-, Rune-, Ebenen- und Kerning-Daten.
- Startfenster mit Vorschau der zuletzt geöffneten Dateien.
- Neu aus Rune-Sets im Skript-Picker: Basic Latin, Latin-1, Latin Extended-A,
  Latin Extended-B, Latin Extended-C, Latin Extended-D, Latin Extended-E, IPA
  Extensions, Spacing Modifier Letters, Latin Extended Additional, das
  kuratierte Vietnamesisch-Set, Combining Diacritical Marks, Greek, Greek
  Extended, Cyrillic, Cyrillic Supplement, Punctuation, Symbols, Arrows, Math,
  Geometric Shapes und Emoji; Suche und Mehrfachauswahl über alle Skripte.
  Auf Deutsch ist Latin-1 (Umlaute, ß) zusätzlich vorausgewählt.
- „Rune → Runensätze hinzufügen…“ ergänzt eine offene Schrift um weitere
  Sets; vorhandene Zeichen werden übersprungen, alles ist ein Undo-Schritt.
- Sichern, Sichern unter, Öffnen, Zuletzt geöffnet, ungespeicherte Änderungen
  werden beim Beenden abgefragt.
- „Öffnen…“, die Befehlszeile (`runes <Datei>`) und das Ablegen auf dem
  Fenster nehmen `.runes`, `.otf`, `.ttf`, `.ttc`, `.designspace`,
  UFO-Ordner sowie `.glyphs`-Dateien und `.glyphspackage`-Ordner an. Alles außer `.runes` öffnet als ungespeicherter Import,
  Speichern überschreibt die Quelle also nie. Ein abgelegtes Bild wird in der
  Edit View zum Hintergrundbild der aktiven Ebene.
- Wiederherstellung nach einem Absturz: Bei ungespeicherten Änderungen legt
  jedes Fenster alle 30 Sekunden eine Kopie im Datenordner der Anwendung ab
  und entfernt sie beim Speichern, Schließen und Beenden. Übrig gebliebene
  Kopien bietet der nächste Start unter „Nicht gespeicherte Arbeit gefunden“
  zum Wiederherstellen oder Verwerfen an.

## Arbeitsumgebung
- Font-Ansicht mit Suche, Raster/Liste und einer Seitenleiste, die nach
  Kategorie, Unterkategorie, Sprache, Status und Tag filtert. Unterkategorien
  wie Nonspacing, Spacing, Modifier und Superscript stammen aus der
  Glyphs-Glyphdatenbank und lassen sich mit einem Sprachfilter kombinieren.
- **Runes** ist der Standard und behält den vollständigen Funktionsumfang.
  **Runes Lite** ist eine reduzierte Sicht auf dasselbe Dokument und wird unter
  Einstellungen → Arbeitsumgebung gewählt.
- Lite blendet Multiple-Master- und Variable-Fonts, Ebenen, Plug-ins/Skripte/
  Python, eigenen Feature-Code, benutzerdefinierte Font-Parameter, manuelles
  und TrueType-Hinting, Farbschriften, Smart Components und Pinsel,
  Umrissfilter, den Ebenen-Bereich, die Masterverwaltung, Kerning-Modi sowie
  UFO-/Feature-/Hinting-Import und TTF-/UFO-Export aus.
  OTF-Export, SVG-Export, Textvorschau, Schriftprüfung und alle gemeinsamen
  Zeichenfunktionen bleiben verfügbar.
- Der Wechsel löscht keine Daten: Master, Ebenen, Features, Hinweise und
  Farbebenen bleiben im Projekt und erscheinen nach dem Zurückwechseln wieder.
  Die Auswahl „Runes“ oder „Runes Lite“ ist eine Benutzerpräferenz und wird
  nicht in der `.runes`-Datei gespeichert.

  ![Runes Lite mit ausgeblendeter Masterverwaltung, Ebenenleiste und reduziertem Export](lite-v2.png)

## Hilfe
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

  ![Handbuch mit getrennten Anleitungen für Runes und Runes Lite](handbook-v2.png)
- **Suche im Handbuch:** Das Suchfeld oben im Handbuch (Strg+F) findet
  Schritte in der angezeigten Sprache über Kapitel, Titel und Text, ohne auf
  Groß-/Kleinschreibung und Akzente zu achten („uberlappung“ findet
  „Überlappung“). Mehrere Wörter müssen alle vorkommen, ein Ausdruck in
  Anführungszeichen genau so. Die Treffer zeigen Kapitel, Titel und einen
  Ausschnitt mit markierten Fundstellen; ein Klick öffnet den Schritt, die
  Markierungen bleiben sichtbar. „Beide Handbücher durchsuchen“ nimmt die
  andere Anleitung dazu, Esc leert die Suche.

## Font View
- Glyphenraster mit echten Outlines (kubische Bézierkurven, Komponenten,
  Konturzähler), Unicode- und Namensbeschriftung, Farbmarkierungen, Lock-Symbol.
  Jede Rune steht mittig in ihrer Kachel; zu breite Runen werden verkleinert.

  ![Font View im neuen UI-Redesign mit grüner Einzelauswahl](font-view-v2.png)
- Filter nach Kategorie, Unterkategorie und Script, Volltextsuche über Name,
  Unicode (auch zusätzliche Unicode-Werte), weitere Namen, Tags und das
  Zeichen selbst.
- Status-Filter: Gezeichnet, Nicht gezeichnet, Master passen nicht, Nicht
  exportiert, Groß- und Kleinbuchstaben; dazu eine Liste aller vergebenen Tags.
- Grid- und Listenansicht, Zoom, Duplizieren, Löschen. Strg-Klick nimmt eine
  Rune in die Auswahl auf oder heraus, Umschalt-Klick wählt einen Bereich, ein
  Doppelklick auf Kachel oder Listenzeile öffnet die Rune. „Alles auswählen“
  nimmt nur die sichtbaren Runen.
- Runen kopieren, ausschneiden und einfügen (Strg+C/X/V) über die
  Zwischenablage des Systems, auch zwischen zwei Runes-Fenstern; eingefügte
  Runen erhalten einen eindeutigen Namen.
- Inspector: Name, Unicode, Breite, LSB, Kerning-Gruppen, Kategorie, Farbe,
  Kontur-/Punktestatistik.

## Edit View
- Metrik-Canvas mit Grundlinie, Ascender, Cap Height, x-Height, Descender,
  Seitenabständen, Raster, Hilfslinien und Zoom/Pan.
- Werkzeuge: Auswahl (Knoten, Griffe, Rahmenauswahl), Stift, Bleistift,
  Pixel, Rechteck/Ellipse, Ecken runden, Serife, Drehen, Skalieren, Anker, Messen,
  Hilfslinien, Zoom, Hand. Verwandte Werkzeuge teilen sich einen Knopf
  (Stift/Bleistift/Pixel, Rechteck/Ellipse, Ecken runden/Serife, Drehen/Skalieren,
  Messen/Hilfslinien, Zoom/Hand); der Knopf zeigt das zuletzt benutzte, ein
  Rechtsklick bietet die übrigen an, ein Eckdreieck markiert die Gruppe.
- Pixel-Werkzeug (Taste X): setzt und löscht quadratische Pixel auf dem
  Raster aus Font-Info (Rasterabstand = Pixelgröße); Beginn auf einem Pixel
  oder Alt löscht. Pixelvorschau (Monitor-Knopf): die Rune gerastert bei
  9–48 px/em, mit Graustufen nach Abdeckung.
- Serifen an Knoten (Werkzeug hinter „Ecken runden“, Taste F): Klick setzt die
  gewählte `_corner.…`-Serife an oder entfernt sie, Alt-Klick dreht sie um.
  Sie richtet sich an beiden Segmenten des Knotens aus, geht bei jeder
  Änderung mit, gilt für alle kompatiblen Master und wird kleiner, wo ein
  Segment zu kurz ist. Der Inspector listet, welche Serife wo hängt.
- Ecken runden (Werkzeug in der Werkzeugleiste, Taste C): auf einen Eckpunkt
  drücken und wegziehen; die gezogene Strecke ist der Radius und wird am
  Zeiger angezeigt. Ist der Punkt ausgewählt, werden alle ausgewählten Ecken
  gleich gerundet. Jede Ecke wird zu zwei glatten Punkten mit Bogen, der Zug
  ist ein Undo-Schritt; glatte Punkte bleiben unverändert.
- Knoten- und Griffbearbeitung, glatte und eckige Knoten, Richtungspfeil,
  Anker, Nudge per Pfeiltasten (Shift ×10, Ctrl ×100).
- Ebenen: Masterebenen, Backup-Ebenen anlegen/entfernen, Ebenenwechsel.
- Zwischen- und Alternativebenen (Brace/Bracket): Ab zwei Mastern legen zwei
  Knöpfe im Ebenen-Abschnitt des Inspectors eine Zwischenebene an einem Ort
  wie `{600}` oder pro Master eine Alternativebene für einen Bereich wie
  `[wght>=600]` an; Name und Ort sind im Inspector editierbar. Textvorschau
  und variabler Export nutzen beide, Alternativebenen über das Feature `rvrn`.
- Tabs für mehrere Runen (Strg+Tab / Strg+Umschalt+Tab, Mittelklick schließt;
  bei vielen Tabs scrollt die Leiste seitlich), Undo/Redo (pro Dokument) und
  „Fenster → Verlauf“, das jeden Schritt mit Namen auflistet und per Klick zu
  jedem früheren oder rückgängig gemachten Stand springt,
  Tidy up, Pfadrichtung, Pfade schließen/umdrehen. „Pfadrichtung korrigieren“
  dreht Außenkonturen gegen und Zähler im Uhrzeigersinn; Rechteck und Ellipse
  zeichnen bereits so.
- Kontextmenü per Rechtsklick auf die Zeichenfläche: Ausschneiden, Kopieren,
  Einfügen, Duplizieren, Löschen, Startpunkt setzen, Richtung umkehren,
  Extrempunkte, Überlappungen entfernen, Komponente erstellen, Komponenten
  auflösen und Auswahl. Der Rechtsklick wählt vorher Punkt, Segment oder
  Komponente unter dem Zeiger.
- Zwischenablage: Umrisse, Komponenten und Anker wandern als Text über die
  Zwischenablage des Systems (Strg+C/X/V), auch in ein anderes Runes-Fenster;
  Strg+D dupliziert die Auswahl.
- Inspector-Abschnitt „Auswahl“: Position und Größe der Auswahl (oder der
  ganzen Zeichnung) eintippen, 90° drehen, horizontal/vertikal spiegeln, auf
  das Raster runden und sechsfach ausrichten. Gespiegelte Konturen behalten
  ihre Richtung, Zähler bleiben also Löcher; ohne Auswahl wandern die Anker
  mit, auch beim Drehen und Skalieren mit den Werkzeugen.
- Umrissfilter im Inspector: Versatz, Ecken runden, Vereinfachen, Neigen und
  Strich (mit flachen, eckigen oder runden Enden). Sie arbeiten Punkt für
  Punkt, Kurven bleiben Kurven; jeder Filter ist ein Undo-Schritt.
- Komponenten im Inspector suchen (nach Name oder Zeichen) und hinzufügen,
  dann mit X, Y, Breite, Höhe und Drehung platzieren.
- Aus Komponenten bauen (Rune-Menü, Strg+Umschalt+D): Buchstaben mit Akzenten,
  Auslassungspunkte, doppelte Anführungszeichen, Guillemets und Ǉ/ǉ/ǌ
  entstehen aus ihren Teilen. Anker bestimmen den Platz der Marken; fehlen
  sie, werden die Marken zentriert und gestapelt.
- Die Fläche einer Kontur wird exakt aus den Bézierkurven berechnet.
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

  ![Anker-Editor mit ausgewähltem Anker und Inspector](anchors.png)

- Masken: Das Maskensymbol in der Ebenenliste markiert eine sichtbare Ebene
  als Maske (Tooltip „Als Maske verwenden“, erneuter Klick hebt sie auf). Die
  Maske selbst wird nicht gezeichnet, sondern beschneidet alle Ebenen unter
  ihr – im Canvas, in der Vorschau und im SVG-Export. Eine leere Maske blendet
  alles darunter aus; auf der untersten Ebene hat sie nichts zu beschneiden.
  Masken sind Teil der Ebene, undo-fähig und überstehen Speichern und Laden.

  ![Maske beschneidet die Masterebene im Canvas](masks.png)

- Boolesche Operationen (Inspector „Pfadoperationen“ oder Path-Menü):
  Vereinigen, Subtrahieren, Schnittmenge und Ausschluss ausgewählter
  geschlossener Pfade. Der vorderste ausgewählte Pfad (der zuletzt gezeichnete)
  wirkt auf die übrigen; Konturen, die er nicht erreicht – etwa der i-Punkt –,
  behalten ihre Punkte und Kurven, Zähler bleiben Löcher. Zeigt der Mauszeiger
  auf eine Operation, erscheint ihr Ergebnis als Vorschau auf der Zeichenfläche
  und der wirkende Pfad wird gestrichelt umrandet. Das Ergebnis
  besteht aus normalen, voll ausgewählten Pfaden – eine Kontur je Ergebnisform,
  Löcher bleiben als gegenläufig gewundene Konturen erhalten – und lässt sich
  wie jeder andere Pfad bearbeiten. Das Ergebnis behält die Kurven der
  ursprünglichen Konturen: Bögen bleiben Bézierkurven mit ihren glatten
  Punkten, neue Eckpunkte entstehen nur dort, wo sich Konturen kreuzen.
  Vereinigen fasst alle ausgewählten Pfade zusammen, auch solche, die sich
  nicht berühren: überlappende werden zu einer Kontur, die übrigen bleiben, wie
  sie gezeichnet sind, und alles ist danach ausgewählt. Überlappt bei den
  anderen Operationen der vorderste Pfad nichts, bleibt
  alles unverändert und ein Hinweis nennt den Grund; Subtrahieren entfernt nur die
  tatsächliche Überlappung; ein leeres Subtraktionsergebnis wird als Toast
  gemeldet. Ohne mindestens zwei geschlossene Pfade sind die Aktionen
  deaktiviert und nennen den Grund. Undo/Redo stellt Pfadmenge und Auswahl
  exakt wieder her; das Dateiformat bleibt unverändert.

  ![Vereinigen zweier ausgewählter Pfade](boolean-union.png)

  ![Subtrahieren mit zwei Ergebnis-Konturen](boolean-subtract.png)

- Überlappungen entfernen (Inspector „Pfadoperationen“ oder Path-Menü):
  verschmilzt überlappende
  und sich selbst schneidende Konturen der Auswahl zu sauberen Umrissen. Ohne
  Auswahl wird die ganze aktive Ebene bereinigt; eine Auswahl aus
  ausschließlich offenen Pfaden lässt den Befehl deaktiviert. Gegenläufig
  gewundene Zähler bleiben Löcher, und Pfade ohne Überlappung behalten ihre
  Kurvenknoten unverändert. Undo/Redo stellt Pfade und Auswahl wieder her; das
  Dateiformat bleibt unverändert.

  ![Überlappungen entfernt: A und Rechteck sind ein Umriss, der Zähler bleibt erhalten](remove-overlap.png)

- Fit Curve (Inspector „Pfadoperationen“ oder Path-Menü): glättet die
  ausgewählten Segmente in-place zu Bézierkurven. Ein Segment ist ausgewählt,
  wenn beide Endknoten ausgewählt sind; bei geschlossenen Konturen zählt auch
  das Nahtsegment. Die Griffe werden aus den benachbarten Knoten abgeleitet,
  während Knotenpositionen, offen/geschlossen-Zustand und nicht ausgewählte
  Segmente unverändert bleiben. Ohne vollständiges Segment ist der Befehl
  deaktiviert; reine Linien, kollineare Auswahlen und Pfade mit weniger als
  drei Knoten sind ein No-op ohne Historieneintrag; Undo/Redo
  stellt Geometrie und Auswahl wieder her. Das Dateiformat bleibt unverändert.

  ![Fit Curve: links die spitze Ausgangskontur, rechts dieselben sechs Knoten mit glatten Bézier-Griffen](fit-curve.png)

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

  ![Richtung umkehren: links Ausgangsrichtung, rechts dieselbe Kontur gegenläufig; der Pfeil am Startknoten zeigt die Laufrichtung](path-direction.png)

- Live-Vorschau im Inspector.
- Hintergrundbilder: Jede Ebene kann ein Referenzbild hinter ihren Konturen
  tragen. Das Bild wird im Inspector geladen (PNG, JPEG, BMP, WebP) und lässt
  sich dort ausblenden, in der Deckkraft regeln, skalieren, verschieben und
  aufs Geviert einpassen. Laden, Ersetzen und Entfernen sind je ein
  Undo-Schritt. Pfad und Platzierung stehen im `.runes`-Dokument, die
  Bilddatei bleibt extern; fehlt sie, bleibt das Bild erhalten und der
  Inspector warnt.

  ![Ein Referenzscan hinter der A-Kontur, mit Deckkraft, Skalierung und Position im Inspector](background-image.png)
- Messhilfslinien: Das Hilfslinien-Werkzeug (G) legt per Klick eine waagerechte
  und per Umschalt-Klick eine senkrechte Linie an; bestehende Linien lassen
  sich ziehen. Der Inspector listet sie mit Koordinate, erlaubt das Eintragen
  einer exakten Position, das Löschen und das Anlegen über den Inspector.
  Anlegen,
  Ziehen und Löschen sind Undo-Schritte, die ausgewählte Linie zeigt ihren Wert
  direkt auf der Zeichenfläche, und alle Linien passen sich der Akzentfarbe an.

  ![Messhilfslinien auf der A-Kontur, ausgewählt mit Wert-Chip und Inspector-Liste](guides.png)
- Kerning-Fenster (Strg+K, Toolbar-Symbol in der Font-Ansicht): zwei Glyphen
  wählen, das Paar in echter Größe mit Kerning-Vorschau sehen und den Wert
  direkt ändern. Glyph-Paare sind **Ausnahmen** und überschreiben
  Gruppenpaare; im Gruppenmodus werden Paare aus den Kerning-Gruppen der
  Glyphen bearbeitet. Gruppen lassen sich im Fenster zuweisen, alle Einträge
  stehen durchsuchbar in einer Liste, und Anlegen, Ändern, Gruppenzuweisung
  und Löschen sind Undo-Schritte.

  ![Kerning-Fenster mit Ausnahme T/o, Gruppenpaar und Vorschau](kerning.png)
- Metrik-Schlüssel: Im Inspector koppeln `=H`, `=H+20` und `=H-20` Breite oder
  LSB einer Rune an eine andere Rune desselben Masters. Ketten werden rekursiv
  aufgelöst, Änderungen sofort angewendet; „Angleichen“ gleicht nach
  einer Quelländerung erneut an. Unbekannte, fehlerhafte und zyklische
  Schlüssel bleiben sichtbar gespeichert, verändern aber keine Werte. Setzen,
  Angleichen und Undo/Redo fassen jeweils genau einen Schritt zusammen.

  ![Metrik-Schlüssel für die A: Breite und LSB folgen der H](metric-keys.png)
- Automatische Metrik-Ausrichtung: Ändert sich eine Quellmetrik – im Inspector
  oder durch Ziehen der Metrik-Kante –, folgen alle über Schlüssel gebundenen
  Runen sofort. Beim Ziehen liegen Quell- und Folgewert im selben Undo-Schritt.
  Gebundene Breiten und LSB-Felder sind gesperrt und tragen ein Schlüsselsymbol
  statt eines Ziehpunkts; zum direkten Bearbeiten wird der Schlüssel entfernt.

  ![Gebundene Metriken mit Automatik-Kennzeichnung und gesperrten Feldern](auto-alignment.png)
- Vertikale Metriken: Ascender, Cap Height, x-Höhe und Descender des aktiven
  Masters stehen im Inspector als Zahlenfelder und auf der Zeichenfläche als
  beschriftete Metrik-Chips. Ein Zug an einer Beschriftung ändert den Wert
  direkt; alle vier Werte bleiben pro Master gespeichert und werden beim
  Wiederöffnen übernommen. Jeder Inspector-Commit und jeder Zug ist genau ein
  Undo-Schritt.

  ![Vertikale Metriken als ziehbare Chips auf der A und als Inspector-Felder](vertical-metrics.png)

## Font Info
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
- Ausrichtungszonen: Jeder Master hat automatische Zonen an Unterlänge,
  Grundlinie, x-Höhe, Versalhöhe und Oberlänge oder von Hand gesetzte
  (Master → „Ausrichtungszonen“). Der CFF-Export schreibt sie als
  `BlueValues`/`OtherBlues`, UFO als `postscriptBlueValues`.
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
- Einheiten pro Em: Ein neuer Wert im Tab Schrift skaliert mit der Option
  „Zeichnungen mitskalieren“ (standardmäßig an) Umrisse, Metriken, Kerning,
  Anker, Hints, Hilfslinien, Hintergrundbilder, Metrik-Schlüssel und in
  Font-Einheiten gemessene Parameter mit; Zahlen im Feature-Code bleiben,
  wie sie sind.

  ![Font Info, Tab Exporte mit SVG-Einstellungen und Vorschau](font-info-exports.png)

  ![Font Info, Tab Features mit liga-Code](font-info-features.png)

  ![Master-Verwaltung mit Regular und Bold, Ebenen und Metriken](master-management.png)

  ![Interpolation mit Quell-Mastern, Positionsregler und echter Rune in der Vorschau](interpolation.png)

  ![Variable-Ansicht mit Gewichts-/Breitenachse, eigener Achse und benannter Instanz](variable-fonts.png)

  ![OpenType-Export mit Designraum-Auswahl, Achsen, Instanzen und TTF-Aktion](opentype-export.png)

## Feature-Code, Hinting und Farbe
- Der OpenType-Feature-Editor prüft den Code beim Tippen und schreibt
  `sub`-Regeln als `GSUB`, `pos`-Regeln als `GPOS`. Unbekannte Glyphen,
  doppelte Substitutionen, fehlende Semikolons und andere Fehler erscheinen
  mit Zeilenangabe als konkreter Fehler im Dialog, statt still zu verschwinden.
- Manuelles Hinting: pro Ebene lassen sich waagerechte und senkrechte Stems
  mit Position und Breite anlegen, bearbeiten und löschen. Jede Änderung ist
  Undo-fähig; der TrueType-Export schreibt dafür echte `MDAP`-Instruktionen
  und trägt die maximale Instruktionslänge in `maxp` ein.
- Farbschriften: Rune-Farben und eigene Farbebenen werden als `COLR`/`CPAL`
  exportiert. Farbebenen lassen sich wie normale Ebenen zeichnen, mit acht
  Palettenfarben füllen und im Canvas in ihrer Farbe prüfen.

  ![Manuelle Stems im Inspector und der daraus erzeugte Hinting-Code](hints.png)

  ![Rote Farbebene auf der H mit Palettenauswahl im Inspector](color-layer.png)

- Python-Plug-ins: Der Manager liest `.py`-Dateien aus `<App-Daten>/plugins`,
  zeigt sie alphabetisch, erlaubt Reload und führt das ausgewählte Skript mit
  Eingabe- und Ausgabepfad aus. Skripte erhalten dieselbe versionierte
  Dokumentstruktur wie `.runes`; Rückgabe, Standardausgabe und Fehler landen
  im Dialog. Nach dem Lauf wird der Font als ein Undo-Schritt übernommen.

  ![Plugin-Manager mit Skriptliste, Python-Befehl und Reload](plugins.png)

  Ein minimales Skript erhält die Pfade als Argumente und über `RUNES_INPUT` /
  `RUNES_OUTPUT`:

  ```python
  import json, sys
  source, target = sys.argv[1], sys.argv[2]
  document = json.load(open(source, encoding="utf-8"))
  document["font"]["note"] = "Checked by a Runes plug-in"
  json.dump(document, open(target, "w", encoding="utf-8"))
  ```

## Textvorschau und Schriftprüfung
- „Fenster → Textvorschau“ (Strg+Umschalt+T) setzt Text mit Zeilenumbruch,
  optionalem Kerning und Runen nach Name (`/A.alt`) und bleibt neben der
  Zeichnung offen. Marken sitzen an den Ankern ihrer Basis (`_top` auf
  `top`), auch gestapelt und auf Ligaturen. Bei mehreren Mastern zeigen Achsenregler und Chips für
  Master und Instanzen jede Stelle im Designraum.
- „Fenster → Schrift prüfen“ findet unter anderem offene, doppelte und falsch
  laufende Konturen, fehlende Extrempunkte, unpassende Master, doppelte Namen
  und Unicodes, kaputte Komponenten und Metrik-Schlüssel, Fehler im
  Feature-Code und Kerning für fehlende Runen. Ein Klick auf einen Fund öffnet
  die Rune mit der betroffenen Kontur; „Beheben“ repariert Richtungen,
  doppelte und leere Konturen, aufeinanderliegende Punkte, Extrempunkte und
  verwaistes Kerning in einem Undo-Schritt.

## Darstellung
- Einstellungen → Darstellung bietet „Hell“, „Dunkel“ und „Wie das System“.
  Die dunkle Palette belegt dieselben Rollen wie die helle; Tests sichern
  Kontraste von mindestens 7:1 für Text und 4,5:1 für Nebentext und
  Akzentschrift.
- Helle Palette: Der Akzent ist **#1ab84e**,
  Papier und Karten sind **#faf7ef**, Text und Konturen **#010101**,
  Seitenleisten **#f6f6f6**, Eingabefelder und ruhige Icon-Unterlagen
  **#e2e2e2**, Auswahlflächen und Ebenen-Highlights **#dedede**,
  Sektionsüberschriften **#828280** und sekundäre Icons **#9b9b9b**.
- Aktive Icon-Knöpfe liegen auf dem Akzentton; ihre Symbole wechseln zu
  **#eae9e7** beziehungsweise **#60ce80**. Auge, Schloss und ähnliche
  Zustands-Icons bleiben im Ruhezustand bewusst ruhig und ohne Untergrund.
- Dunkle Palette: Akzent **#2cc963**, Papier **#1d1e1d**, Text **#edece8**;
  Schatten und Schleier bleiben in beiden Paletten schwarz.
- Die Paletten gelten für Startfenster, Font View, Edit View, Kerning, Dialoge
  und Canvas.

## Export
- Der Dialog „Datei → Als OpenType exportieren…“ bietet „Einzelner Schnitt“
  (ein Master oder eine benannte Instanz), „Ganze Familie“ (eine Datei pro
  aktiver Instanz, ohne Instanzen pro Master, in einen Ordner) und
  „Designraum“ (variable TrueType mit `fvar`, `gvar`, `HVAR` und `STAT`),
  dazu TrueType oder OpenType CFF und als Dateityp Desktop, WOFF2 oder WOFF.
  Kerning, das Anfügen von Marken über Anker sowie Ligaturen und Features aus
  Namen wie `f_i` oder `a.ss01` erzeugt der Export selbst.
- Glyphen als SVG mit echter Kurvengeometrie (`fill-rule="evenodd"`).
- Statische TrueType-Schrift (`.ttf`) für einen Master oder eine Instanz:
  Umrisse als `glyf`-Konturen (Kubiken werden mit zwei Quadratiken pro Segment
  angenähert), aufgelöste Komponenten sowie `cmap`, `hmtx`, `hhea`, `head`,
  `maxp`, `OS/2`, `name` und `post`. Familie und Schnittname kommen aus den
  Exporteinstellungen; Designer, Copyright und Lizenz werden nur bei aktiver
  Metadatenoption aufgenommen. Feature-Code und die automatisch erzeugten
  Features ergänzen `GSUB` und `GPOS`, manuelle Hints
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

  ![CFF-Export im OpenType-Dialog](cff-export.png)

- UFO-3-Pakete: `metainfo.plist`, `fontinfo.plist`, `layercontents.plist`,
  `glyphs/contents.plist`, GLIF-Dateien mit Konturen, Komponenten, Ankern,
  Hilfslinien, Unicode und Vorschub, `lib.plist` mit Glyphenordnung,
  `groups.plist`, `kerning.plist` und `features.fea`. Beim Export werden
  sichtbare Masterebenen inklusive aufgelöster Masken in die
  Standard-Glyphenebene geschrieben; Kerninggruppen und -paare bleiben
  erhalten. Eine Schrift mit mehreren Mastern erhält ein Paket pro Master und
  eine `.designspace`-Datei. Vorhandene Pakete werden nie überschrieben.
- OpenType-Import: `.otf`, `.ttf` und `.ttc` werden über den echten
  Dateidialog als neues, ungespeichertes Dokument geöffnet. CFF-, CFF2- und
  TrueType-Umrisse, zusammengesetzte Glyphen, Unicode-Zuordnung, horizontale
  Vorschübe sowie Name-/Metrikdaten werden übernommen, dazu das Kerning aus
  den Paar-Lookups der Features `kern` und `dist` in `GPOS`, ersatzweise aus
  der alten `kern`-Tabelle; Klassenpaare werden zu Kerning-Gruppen, auch
  gegen Klasse 0. Anker aus `mark`, `mkmk` und Ligatur-Lookups werden
  übernommen. UFO-Import liest GLIF-Konturen, Komponenten, Gruppen und
  Kerning aus dem Standard-Layer; doppelte Glyphennamen brechen mit einer
  Meldung ab, Glyphen in mehreren Kerning-Gruppen ergeben eine Warnung.
- Glyphs-Import: Quelldateien aus Glyphs 2 und 3 (`.glyphs`,
  `.glyphspackage`) öffnen als neues, ungespeichertes Dokument mit Schriftinfo,
  Achsen samt „Axis Location“, Mastern und ihren Metriken, Zwischen- und
  Alternativebenen (Brace/Bracket), Pfaden einschließlich quadratischer
  Segmente, Komponenten, Ankern, Kerning-Gruppen und Ausnahmen, Feature-Code
  mit Klassen und Präfixen sowie Instanzen. Runes kennt ein Kerning für alle
  Master und übernimmt deshalb das des ersten Masters; Features, die Glyphs
  automatisch erzeugt, entfallen, weil Runes sie selbst erzeugt. Ein Test
  liest dieselbe Schrift im Format beider Glyphs-Versionen und verlangt ein
  identisches Ergebnis.
- Variable TrueType-Schrift (`.ttf`) aus dem Designraum: `fvar` mit allen
  aktiven Achsen (Tag, Min/Default/Max, Namen) und allen benannten Instanzen
  (Koordinaten und Namen), dazu `gvar` mit Deltas für alle `glyf`-Punkte
  inklusive der vier Phantom-Punkte, `HVAR` für die interpolierten
  Vorschubbreiten und `STAT`. Zwischen- und Alternativebenen kommen mit,
  Alternativebenen über das Feature `rvrn`. Der Default-Master liefert
  `glyf`, `head`, `hmtx` und `OS/2`; der Dialog bietet im Modus „Designraum“
  direkt „Variable Schrift exportieren…“ an. Achsen-Tags müssen eindeutig und 1–4 ASCII-Buchstaben/Ziffern sein;
  fehlerhafte Positionen, inkompatible Knoten zwischen Mastern oder fehlende
  Masterebenen brechen den Export mit einer klaren Meldung ab. Der statische
  Export bleibt über „Einzelner Schnitt“ weiterhin erreichbar. Masken werden pro
  Master aufgelöst; Farbebenen werden nur für Master exportiert, in denen sie
  tatsächlich vorhanden sind. Ein variabler Farbexport braucht deshalb pro
  Master eine passende Farbebene.

## Bedienung
- Menüleiste, kontextsensitive Aktionen, Tastenkürzel (Windows: Ctrl statt Cmd),
  Tooltips, eigene Vektor-Icons und ein ruhiges, reduziertes Erscheinungsbild
  in heller oder dunkler Palette.
- „Datei → Importieren“ öffnet OpenType-Schriften, UFO-Pakete oder Glyphs-Dateien als neues,
  ungespeichertes Dokument. „Datei → Als OpenType exportieren…“ bietet im
  Dialog TrueType oder CFF; „Datei → Als UFO exportieren…“ schreibt ein
  UFO-Paket pro Master in den gewählten Ordner.

  ![Datei-Menü mit Import-Untermenü und UFO-Export](file-menu-import.png)

  ![Statusmeldung nach einem UFO-Export](ufo-export.png)
