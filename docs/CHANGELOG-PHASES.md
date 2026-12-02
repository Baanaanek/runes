# Entwicklungsphasen und Testabdeckung

Protokoll der bisherigen Entwicklungsphasen und der automatisierten
Interaktionstests, wie es bis Version 0.9.0 im README stand. Es beschreibt
den Stand der jeweiligen Phase; spätere Änderungen stehen in den
Phasenplänen und in [FEATURES.md](FEATURES.md).

## Phasen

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
   [UI-Designsystem v2](UI-DESIGN.md). **Umgesetzt:** zentrale Tokens für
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
   [docs/RUNES-FORMAT.md](RUNES-FORMAT.md).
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
    [docs/PHASE-12-GLYPHS-UI.md](PHASE-12-GLYPHS-UI.md); die
    Prüfungen in [docs/RELEASE-AUDIT-0.7.0.md](RELEASE-AUDIT-0.7.0.md).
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
    [docs/PHASE-13-ICONS.md](PHASE-13-ICONS.md); die Prüfungen in
    [docs/RELEASE-AUDIT-0.8.0.md](RELEASE-AUDIT-0.8.0.md). Das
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
    Smart-, Cap- und Corner-Components sind umgesetzt und getestet. Seitdem
    kamen unter anderem Bracket-/Brace-Ebenen, Umrissfilter, Status- und
    Tag-Filter, automatische Features, WOFF/WOFF2, Textvorschau,
    Schriftprüfung, Wiederherstellung und ein dunkler Modus dazu; welche
    Punkte noch offen sind, steht in
    [PHASE-14-PLAN.md](PHASE-14-PLAN.md).
    Das `.runes`-Format bleibt bei Version 4. Version 0.9.0 ist als
    Windows-Release mit Installer veröffentlicht; die Prüfungen stehen in
    [docs/RELEASE-AUDIT-0.9.0.md](RELEASE-AUDIT-0.9.0.md).

**Phasen 1–13 sind abgeschlossen; Phase 14 ist der aktuelle offene Punkt.**

## Automatisierte Interaktionstests

`cargo test` fährt die **echte Oberfläche** über synthetische egui-Eingaben
(`RawInput` mit `PointerMoved`, `PointerButton`, `Key`, `Text`) durch
`egui::Context::run` – derselbe Event-Pfad wie im Fenster. Die Tests klicken
die tatsächlich gezeichneten Widgets (deren Rechtecke die UI pro Frame
registriert), statt Anwendungsfunktionen direkt aufzurufen. Die betroffenen
Ansichten sind als [CFF-Exportdialog](cff-export.png),
[Datei-Menü mit Import-Untermenü](file-menu-import.png) und
[UFO-Exportstatus](ufo-export.png) dokumentiert.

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
