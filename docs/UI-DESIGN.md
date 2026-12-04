# Runes — UI-Designsystem v2

Status: **Phase 13 abgeschlossen. Die Icons kommen inzwischen aus Lucide (`src/icons.rs`, eingebettet als Schrift-Teilmenge).**
Grundlage ist das separat gelieferte Dokument „Runes – UI-Designsystem (v2)“.
Die dortigen Maße sind ungefähre Referenzwerte aus einem etwa 850 × 705 px
großen Testfenster; sie werden auf die tatsächliche Fenstergröße und die
13-px-Basisschrift angepasst. HTML-Code aus der Vorlage dient nur der
Visualisierung und wird nicht in die Anwendung übernommen.

## Umsetzungsstand

### Erstes Inkrement (umgesetzt)

- **Tokens:** `src/theme.rs` enthält die feste helle Palette, die
  Typografie-Skala, den Abstandsmaßstab, die Radien (8/10/18/26 px plus
  Kapsel), Fenster-/Karten-Schatten und die Layoutmaße für Kopfleiste,
  Sidebar, Inspector, Runenraster und Statusleiste. Die überarbeiteten
  Ansichten lesen diese Werte zentral statt eigene Farben oder Radien zu
  setzen.
- **Schrift:** Inter Regular, Medium und SemiBold sind als OFL-lizenzierte
  TTFs in `assets/fonts/` gebündelt. `FontFamily::Proportional` ist Inter;
  Überschriften und Buttons nutzen die Medium-/SemiBold-Schnitte. Keine
  Systemschrift mehr.
- **Icons:** Der eigene 24×24-Monoline-Satz in `src/icons.rs` wurde um
  `PanelLeft` und `PanelRight` ergänzt. Die UI verwendet weiterhin nur diese
  Vektorgrafiken, keine Emojis oder Unicode-Symbole als Icons.
- **App-Gerüst und Startfenster:** Ruhige Papierfläche mit Haarlinie statt
  grüner Menüleistenkante, Inter-Typografie, neue Radien und
  Kapsel-Buttons; das Startfenster nutzt die neue Flächenhierarchie.
- **Font View:** Kopfleiste mit Sidebar-/Inspector-Schaltern, Titel,
  Ansichtsschalter und Aktionen; Sidebar mit Suchkapsel, ruhigeren
  Sektionsüberschriften und voller grüner Auswahl; Runenraster mit
  großzügigeren Kacheln, dezenter Einzelauswahl und bestätigtem
  `#ccf0a7`-Mehrfachauswahlzustand (schwarze Rune); Statusleiste mit Zähler,
  Zoom und Speicherzustand.
- **Inspector:** Vorschaukarte mit 18-px-Radius und weichem Schatten statt
  Akzentlinie; Felder und Abschnitte verwenden die neuen Abstands- und
  Typografie-Tokens.

![Font View mit grüner Einzelauswahl](font-view-v2.png)

![Mehrfachauswahl im bestätigten hellen Grün #ccf0a7](font-view-multi-v2.png)

![Buchstabenraster mit Geisterglyphen und kompakter Fußzeile](font-grid-v3.png)

![Ebenenbereich mit Sichtbarkeitsschalter](layers-v3.png)

![Startfenster mit Inter und neuen Kapsel-Aktionen](screenshot-start.png)

![Lucide-Icon-Satz in der Icon-Prüfung](icons-v3.png)

### Zweites Inkrement (umgesetzt)

- **Edit View:** Die Werkzeugleiste ist eine Kapsel auf Papier, der Titel
  zeigt Rune und Runenname, der Inspector-Schalter sitzt in der Kopfleiste,
  und aktive Tabs sind grün gefüllt. Canvas, Lineale, Metriken, Griffe,
  Guides, Anker, Knoten und die Metrik-Labels lesen Farben, Radien, Abstände
  und Typografie aus `theme.rs`. Metrik-Labels werden nicht mehr am
  Artboard-Rand abgeschnitten.
- **Kerning:** Papier-Kopfleiste und Statusleiste, ein 30-px-Zurückbutton,
  grün gefüllte aktive Paare, Theme-Maße für Paarliste und Inspector sowie
  eine Vorschaukarte ohne Akzentlinie. Paar-, Gruppen- und
  Ausnahmezustände bleiben unverändert bedienbar.
- **Dialoge:** Neues Dokument, Font Info, Export, Einstellungen, Plug-ins,
  Über Runes und Tastenkürzel nutzen den rahmenlosen Papier-Hintergrund mit
  18-px-Radius und zentralem Dialog-Schatten. Abschnittsüberschriften sind
  ruhige Labels ohne grüne Balken; primäre Aktionen sind grün, sekundäre
  grau. Die Runenauswahl im Dialog „Neues Dokument“ nutzt das bestätigte
  `#ccf0a7` mit schwarzer Probe.
- **Menüs und Popover:** Eigene Menüzeilen mit Monoline-Icon links, Text
  und Kürzel rechts, grauem Hover-Chip, Theme-Breite und Vektor-Chevron für
  Untermenüs. Der Unicode-Pfeil der Standard-egui-Untermenüs ist damit
  ersetzt; die Popover behalten Papierfläche, Radius und Schatten.
- **Font-View-Kopfleiste:** Der Master-Umschalter ist als ComboBox mit
  `fv-master-switch` verdrahtet und setzt weiterhin `doc.active_master`.
  Die kontextsensitive Werkzeug-Kapsel sitzt in der Edit-View-Kopfleiste.
- **Runenliste:** Das alternative Listenlayout nutzt dieselben Tokens,
  zeigt die Unicode-Spalte ohne doppeltes Zeichen und behält die grüne
  Auswahl.

![Edit View mit Werkzeug-Kapsel, grünem Tab und Metrik-Chips](edit-view-v2.png)

![Kerning mit grünem aktivem Paar und ruhiger Vorschau](kerning-v2.png)

![Neues Dokument mit #ccf0a7-Mehrfachauswahl](dialogs-new-document-v2.png)

![OpenType-Export im rahmenlosen Dialog](dialogs-export-v2.png)

![Einstellungen ohne Akzentbalken](dialogs-preferences-v2.png)

![Datei-Menü mit Monoline-Icons und Kürzeln rechts](file-menu-v2.png)

![Dateifehler im gestalteten Dialog mit Pfad, Detail und OK](file-error-v2.png)

![Font Info mit grünem aktivem Tab](dialogs-font-info-v2.png)

![Plug-in-Manager im neuen Dialogstil](dialogs-plugins-v2.png)

![Über Runes mit Phase 13](dialogs-about-v2.png)

![Tastenkürzel-Übersicht](dialogs-shortcuts-v2.png)

![Runenliste mit Unicode-Spalte](list-view-v2.png)

### Zustände (umgesetzt)

- **Hover, Fokus und gedrückt:** Gemeinsame Buttons, Icon-Buttons, Checkboxen,
  Segmente, Chips, Farbfelder, Menüzeilen, Tabs, Sidebar-/Listen-/Rasterzeilen,
  Inspector-Zeilen und Startkarten nutzen `surface::hover()`,
  `surface::selected()` und `ink::text_strong()`. Fokus ist damit sichtbar,
  ohne eine neue Farbe einzuführen.
- **Deaktiviert:** Primäre Buttons wechseln auf `surface::field()` mit
  `ink::faint()`; deaktivierte Menüzeilen bleiben laid out, reagieren aber
  weder auf Hover noch auf Klick und zeigen keinen Zeiger-Cursor.
- **Drag und Auswahl:** Die bestehenden Canvas-, Knoten-, Metrik- und
  Guide-Drag-Tests bleiben unverändert grün; Ziehen verändert weiterhin nur
  den beabsichtigten Zustand.
- **Leerzustände:** Startfenster, Font View, Kerning, Edit-Canvas und
  Inspector registrieren eigene Hits (`start.empty`, `fontview.empty`,
  `kerning.empty`, `editview.empty`, `inspector.empty`) und werden im
  Interaktionstest erreicht.
- **Menürichtlinien:** Alle Menüs verwenden `theme::menu_width()`, die
  zentrale Zeilenhöhe, Monoline-Icons, Kürzel rechts, `Radius::SM` für
  Hover/Fokus und die Popover-Token `menu_corner_radius` (`Radius::MD`) sowie
  `shadow::popup()`. Der Theme-Test prüft diese Werte zentral.
- **Tests:** Zwei neue UI-Interaktionstests decken Hover/Disabled in Menüs und
  alle Leerzustände ab; ein Design-Test prüft die gemeinsamen
  Hover-/Fokus-/Pressed-Pfade. Insgesamt laufen 217 Tests, davon 58
  UI-Interaktionstests.

### Projektdatei und Fehlerdialog (Phase 7, umgesetzt)

- **Format:** `.runes` ist ein UTF-8-JSON-Container mit `format`,
  `format_version: 4`, `active_master` und dem vollständigen Font-Body. Der
  aktive Master wird seit Version 4 mitgespeichert; ältere Dateien defaulten
  auf Master 0. Details stehen in [RUNES-FORMAT.md](RUNES-FORMAT.md).
- **Dateifehler:** Ein eigener Dialog nutzt dieselbe `window_frame()`-Fläche,
  `Radius::LG`, den zentralen Dialog-Schatten, `space`-Abstände und die
  Monoline-`Info`-Ikone. Der Pfad und die technische Detailmeldung stehen
  sekundär unter der verständlichen Erklärung; „OK“ ist die einzige primäre
  Aktion. Es gibt keine neue Warnfarbe – die Hierarchie entsteht über
  `ink::text`, `ink::muted` und `ink::faint`.
- **Ungespeicherte Änderungen:** Der bestehende Abbrechen-Dialog wird auch
  beim Öffnen eines anderen Projekts verwendet; Titel, Erklärung und
  Primäraktion nennen dann „Speichern und öffnen“. Verwerfen öffnet erst nach
  der Entscheidung, Abbrechen lässt das aktuelle Projekt unangetastet.
- **Sichtbarkeit:** Der Fenstertitel trägt bei Änderungen den dezenten Punkt
  `•`; die Statusleiste nennt zusätzlich „Ungespeicherte Änderungen“
  beziehungsweise „Alle Änderungen gespeichert“.
- **Tests:** Der praktische App-Roundtrip schreibt und liest eine echte Datei
  inklusive aktivem Master, Metadaten, Features, Achsen, Runen-Tags,
  Metrik-Schlüsseln, Hinweisen, Guides, Ankern, Hintergrund, Farbebene und
  Kerning. Fehlerfall-Tests decken beschädigte, abgeschnittene, falsch
  gekennzeichnete, zukünftige sowie fehlende Dateien und Schreibfehler ab.
  Phase 6 und Phase 7 sind abgeschlossen.

### Runes Lite (Phase 8, umgesetzt)

- **Umschalter:** Die Kopfleiste trägt links vom Dokumenttitel einen ruhigen
  Segmentumschalter „Runes | Runes Lite“; dieselbe Wahl steht unter
  Einstellungen → Arbeitsumgebung mit einer kurzen Erklärung. Beide Wege
  nutzen die bestehenden Kapsel-, Fokus-, Hover- und Auswahl-Tokens, keine neue
  Farbe und keinen neuen Stil.
- **Standard:** „Runes“ bleibt vorausgewählt und vollständig. Die Auswahl ist
  eine Benutzerpräferenz im Profil und wird nicht in der `.runes`-Datei
  gespeichert.
- **Lite-Sicht:** Master-Umschalter und Masters-Sidebar, Ebenen-Bereich,
  Ebenen-Menü und Ebenen-Inspektor, Hinting-Bedienelemente, Kerning-Gruppen
  und -Modi, Plug-ins, UFO-/Feature-/Hinting-Import, TTF-/UFO-Export sowie die
  Tabs für Master, Interpolation, Variable, Features und Parameter entfallen.
  Der Exportdialog erzwingt statisches CFF-OTF; OTF-Export verwendet eine
  reduzierte Dokumentkopie mit einem Master und ohne Features, eigene
  Parameter, Hints oder Gruppen-Kerning. Runen-Tags bleiben reine
  Farbmarkierungen, OTF-Export und alle gemeinsamen Zeichenfunktionen
  bleiben verfügbar.
- **Daten:** Der Wechsel löscht nichts. Master, Ebenen, Features, Hinweise,
  Farbschichten und Kerning bleiben im Dokument; beim Wechsel nach Lite wird
  der aktive Master auf 0 gesetzt und geöffnete Editor-Tabs zeigen die
  Master-Ebene. Zurück in Runes erscheinen alle Bereiche wieder.
- **Tests:** Ein UI-Interaktionstest schaltet über die echten Chips um, prüft
  ausgeblendete Menüs, Tabs, Ebenen- und Hinting-Hits, den erzwungenen
  OTF-Export und die Wiederherstellung in Runes. Ein Modelltest prüft die
  reduzierte Exportkopie, ein Store-Test die Präferenz und den alten Default;
  ein echter `.runes`-Roundtrip in Lite erhält alle ausgeblendeten Daten.

![Runes Lite in der Font View](lite-v2.png)

![Runes Lite in der Edit View ohne Ebenen- und Hinting-Bereich](lite-edit-v2.png)

### Handbuch (Phase 9, umgesetzt)

- **Einstieg:** Hilfe → Handbuch öffnet ein zentriertes Fenster mit derselben
  `window_frame()`-Fläche, `Radius::LG`, dem zentralen Dialog-Schatten und den
  `space`-Abständen wie die übrigen Dialoge. Das Menü nutzt die vorhandene
  Monoline-`Document`-Ikone.
- **Zwei Anleitungen:** Die Chips „Runes“ und „Runes Lite“ trennen die beiden
  Guides; beim Öffnen ist der zur aktuellen Arbeitsumgebung passende Guide
  gewählt. Die Chips verwenden `widgets::chip()` mit denselben Hover-, Fokus-
  und Auswahlzuständen wie Font Info.
- **Aufbau:** Eine ruhige Kopfkarte erklärt den Umfang des Guides. Darunter
  stehen nummerierte Schritte mit Titel, kurzem Fließtext und optionalem
  Tastenkürzel; Haarlinien trennen die Schritte. Die Nummern sitzen in
  dezenten grauen Kreisen, die Schrift folgt der zentralen Typografie-Skala.
  Der Scrollbereich zeigt die sieben Runes- beziehungsweise sechs Lite-Schritte
  und endet mit einer klaren „Schließen“-Aktion.
- **Inhalt:** Ausschließlich reale Abläufe – Projekt anlegen/öffnen, Zeichnen,
  Metriken und Kerning, Font Info, Export, Arbeitsumgebungswechsel, die
  Lite-Grenzen und der Rückweg zu Runes. Keine erfundenen Funktionen und keine
  Bezeichnung „Runes (fortgeschritten)“.
- **Suche:** Ein Suchfeld mit `widgets::search_input()` steht ganz oben,
  daneben „Beide Handbücher durchsuchen“ als gemeinsame Checkbox. Während
  der Suche weicht die Kopfkarte der Trefferliste; jede Zeile zeigt Kapitel,
  Titel und Ausschnitt mit Hover-Fläche `surface::hover()`. Fundstellen
  liegen auf dem bestätigten Treffergrün `ink::multi_select()`, auch im
  geöffneten Schritt, dessen Nummernkreis dasselbe Grün trägt. Strg+F fokussiert
  die Suche, Esc leert sie, ein zweites Esc schließt das Fenster.
- **Zustand:** Das Handbuch führt keinen Dokument- oder Projektzustand ein und
  wird nicht in `.runes` gespeichert. Die Auswahl der Anleitung ist nur für
  die geöffnete Sitzung gültig.
- **Tests:** Ein UI-Interaktionstest öffnet das Handbuch über Hilfe, prüft
  beide getrennten Schrittlisten, den Tabwechsel, den Kontextstart in Lite,
  Schließen per Schaltfläche und Escape. Ein zweiter Test öffnet es ohne
  Dokument; die Schrittmodelle werden auf nichtleere, unterschiedliche Texte
  geprüft. Ein Sprachtest verlangt für jeden Titel, Text und jedes Kürzel eine
  deutsche Fassung.

![Handbuch für Runes](handbook-v2.png)

![Handbuch für Runes Lite](handbook-lite-v2.png)

### Marke und App-Icon (Phase 10, umgesetzt)

- **Logo:** Das gelieferte Logo wird transparent beschnitten (663 × 703 px)
  und über eine zwischengespeicherte egui-Textur im Startfenster und im
  Dialog „Über Runes“ gezeichnet. Das Seitenverhältnis bleibt erhalten; es
  gibt keinen Rahmen und keine zusätzliche Akzentfläche.
- **App-Icon:** Das gelieferte Icon wird auf 1024 × 1024 px beschnitten und
  für Fenster und Taskleiste auf 64 × 64 px skaliert. Die transparenten
  Außenecken bleiben erhalten. `assets/runes.ico` enthält neun Größen von 16
  bis 256 px und ist das Setup- und Verknüpfungssymbol. Über `build.rs` liegt
  das Icon außerdem als EXE-Ressource in `runes.exe`.
- **Quellen:** `assets/brand/runes-logo.svg` und `runes-icon.svg` bewahren die
  gelieferten Rastermotive als SVG; die PNGs daneben sind die von der App
  geladenen, beschnittenen Fassungen.
- **Tests:** Ein Test prüft, dass alle vier Außenkanten beider Marken sichtbare
  Pixel enthalten; ein zweiter prüft das transparente 64-px-Fenstericon.

![Runes-Logo](../assets/brand/runes-logo.png)

![Runes-App-Icon](../assets/brand/runes-icon.png)

### Release-Audit und Datenverlustschutz (Phase 11, umgesetzt)

- **Ungespeicherte Änderungen:** Neu, Neu aus Runensätzen, Dokument
  schließen und beide Importpfade fragen jetzt vor dem Verwerfen. Der Dialog
  nennt die ausstehende Aktion und bietet Speichern und fortfahren, Verwerfen
  und Abbrechen; Escape lässt das Dokument unverändert.
- **Exakter Rundlauf:** `.runes` parst Fließkommazahlen mit
  `serde_json/float_roundtrip`. Ein UI-Test zeichnet in einem neuen Projekt,
  bearbeitet, macht Undo/Redo, speichert, startet eine zweite App-Sitzung,
  lädt, vergleicht das vollständige Font-Modell und exportiert TTF; `ttf-parser`
  prüft Units per Em und die A-Advance unabhängig.
- **Tastaturfokus:** Solange ein Textfeld den Fokus hat, erreichen `Entf`,
  `Strg+A`, `Strg+C`, `Strg+V`, `Strg+Z` und `Strg+Umschalt+Z` nicht mehr die
  Zeichenfläche oder das Dokument. Der Regressionstest prüft dies am
  Runennamen-Feld.
- **Prüfprotokoll:** `docs/RELEASE-AUDIT-0.6.1.md` hält ausgeführte Schritte,
  Befunde und die Grenzen der Automatisierung fest.
- **Lokalisierung:** Der Startfenster-Hilfetext nutzt denselben Schlüssel wie
  die deutsche Übersetzung; ein veralteter Schlüssel ließ ihn zuvor englisch
  erscheinen.

**Abgeschlossen:** Phase 13. **Aktuell:** Phase 14. Alle Phasen 1–13 sind
abgeschlossen; die verbleibenden Produktionslücken stehen in
`docs/PHASE-14-PLAN.md`. Version 1.0.0 ist die erste öffentliche Version und
erscheint als Windows-Release mit Installer.

## Leitentscheidungen

- Die bestehende feste helle Palette bleibt die Farbquelle: Akzent `#1ab84e`,
  Papier `#faf7ef`, Text `#010101`, Seitenleisten `#f6f6f6`, Felder und
  Icon-Unterlagen `#e2e2e2`, Highlights `#dedede`, Sektionsüberschriften
  `#828280`, Sekundär-Icons `#9b9b9b`, aktive Icons `#eae9e7`/`#60ce80`.
- Eine Akzentfarbe, kein Dark Mode, keine zweite Akzentfarbe. Für
  Mehrfachauswahl und Treffer kommt ausschließlich der bestätigte helle
  Grünton `#ccf0a7` hinzu; Runen bleiben darauf schwarz.
- Keine neuen Bedienabläufe und keine Funktionsänderung: Das Redesign ordnet
  dieselben Aktionen, Zustände und Tastenkürzel neu.
- UI-Schrift: Inter oder Geist (lizenzsicher), nicht SF Pro. Basisschrift
  13 px, Referenzmaße entsprechend ×1,1 skalieren.
- Icons sind ausschließlich eigene Monoline-Vektorgrafiken. Keine Emojis und
  keine Unicode-Zeichen als Icon-Ersatz.

## Sieben Stilregeln

1. Grau plus genau eine Akzentfarbe; Grün bedeutet aktiv, ausgewählt oder
   bestätigend.
2. Alles ist weich gerundet: Buttons, Suche und Segmente als Kapseln, Felder
   und Zeilen mit 8–10 px, Panels und Dialoge mit 18–26 px Radius.
3. Flächen statt Linien: Gruppen entstehen durch Hintergrundtöne und Abstand.
   Trennlinien sind selten und hauchdünn.
4. Aktiv heißt gefüllt: niemals nur Unterstreichung, Rahmen oder Fettschrift.
5. Die Runen sind der Inhalt: groß und schwarz; die Oberfläche bleibt klein,
   grau und zurückhaltend.
6. Monoline-Icons mit einer optischen Strichstärke; Füllung nur für
   semantische Flächen (Auge, Punkte, Marken, gedeckte Boolesche Ergebnisse),
   nie Verläufe. Farbe nur im aktiven Zustand.
7. Dicht, aber luftig gruppiert: enge Zeilen innerhalb einer Gruppe,
   großzügige Abstände zwischen Gruppen.

## Ansichten und Komponenten

- **Startfenster:** Dokumentraster mit „Neues Dokument“, zuletzt geöffneten
  Dateien und Infopanel; Schließen-Aktion und Startoption bleiben erhalten.
- **Kopfleiste:** Sidebar-/Inspector-Schalter, Master-Umschalter (nur in
  Runes), Arbeitsumgebungs-Chips „Runes | Runes Lite“, Titel,
  kontextsensitive Werkzeug-Kapsel und Ansichtsschalter.
- **Sidebar:** Suche, Kategorien und Sprachen als zweistufige Gliederung; der
  Masters-Bereich erscheint nur in Runes. Jede Zeile trägt Chevron,
  Monoline-Kategoriezeichen, Namen und Zähler; ein Chevron öffnet die jeweils
  andere Achse (Kategorie → Schriftsysteme, Sprache → Kategorien). Auswahl als
  volle grüne Fläche, offene Zeilen mit ruhigem Chevron.
- **Runenraster:** Kacheln mit 10-px-Radius und sehr hellem Grau; gezeichnete
  Runen schwarz, ungezeichnete als Geisterbuchstaben der gebündelten
  serifenlosen Inter. Darunter der Runenname in 10,5 px, oben die Unicode-
  Kennung. Auswahl grün, Mehrfachauswahl hellgrün, Hover eine Spur dunkler.
- **Inspector:** ausklappbare Sektionen für Maße, Pfade, Ebenen,
  Transformationen, Anker und Metriken; Zahlenfelder als weiche Flächen. Jede
  scrollende Spalte reserviert 14 px für die Scrollleiste, damit rechts
  stehende Zähler nie angeschnitten werden. Ebenenzeilen zeigen Auge, Name und
  Maskenschalter; das Auge schaltet die Sichtbarkeit undo-fähig.
- **Edit View:** Lineal, Metriken, Knoten, Griffe, Anker und Guides folgen
  derselben Radien-, Farb- und Icon-Sprache.
- **Kerning und Gruppen:** schwebende Kopfkapseln, weiße Gruppenfläche,
  unzugeordnete Runen, grüne Auswahl und klar erkennbare Ablagezone.
- **Dialoge:** Export, Neues Dokument, Font Info, Einstellungen, Handbuch und
  Plug-ins mit ruhiger Fläche, klaren Abschnitten, grünen Primäraktionen und
  unaufdringlichen Sekundäraktionen.
- **Menüs und Popover:** heller Container mit weichem Schatten, Monoline-Icon
  links, Text und Kürzel rechts, grauer Hover-Chip und grüne Auswahl.

## Zustände und Prüfung

Hover, Fokus, Drag, gedrückt, deaktiviert und leer sind für die umgestellten
Ansichten definiert und über die zentralen Tokens verdrahtet. Die Ansichten
des ersten und zweiten Inkrements sind neu fotografiert und gegen diese Regeln
sowie die feste Palette geprüft. Die Zustandsmatrix, der Projektdatei-Fehler-
dialog, die Markenassets und die UI-Interaktionstests sind umgesetzt; alle
Phasen 1–12 sind abgeschlossen. Es gibt keinen weiteren offenen Roadmap-Punkt.

## Phase 12 — Glyphs-4-Anmutung

Die Referenzbilder lieferten Struktur und Gewohnheit, keine Assets. Übernommen
wurden die zweistufige Sidebar, das Buchstabenraster mit Geisterglyphen, die
Zeile „Auge · Name · Schalter“ im Ebenenbereich und die kompakte Raster-Fußzeile
mit Auswahl, Glyphenzahl und Zoomregler. Nicht übernommen wurden Logos,
Schriftarten, textexakte Kopien oder geschützte Icons; alle Zeichen sind eigene
Monoline-Vektoren, die Geisterglyphen stammen aus der bereits gebündelten
Inter. Schriftsysteme bleiben auf das beschränkt, was Runes wirklich schreiben
kann: Latein, Griechisch, Kyrillisch und gemeinsame Zeichen.

## Phase 13 — Vollständiger Icon-Durchgang

![Vollständiges Icon-Prüfblatt](icons-v1.png)

Alle 91 Symbole stammen aus `src/icons.rs` und teilen ein 24 × 24-Raster,
runde Kappen und eine optische Strichstärke von 1,65 Einheiten (mindestens
1,05 px), unabhängig von der Größe. Die früheren Einzelgewichte der
Aufrufstellen werden ignoriert; dadurch sitzt kein Symbol mehr schwerer neben
seinen Nachbarn. Das Set wird bei 9, 13, 22, 30 und 48 px gerendert und auf
Clipping geprüft.

- **Menüs:** jede Aktion hat ein eigenes, bedeutungsgleiches Symbol. Save und
  FontFile trennen Speichern und Import, Font Info nutzt FontFile statt Info,
  ZoomIn/ZoomOut/Fit ersetzen die geteilte Lupe, Duplicate ersetzt Plus,
  SelectAll/Deselect ersetzen Check/X, CorrectDirection trennt die
  Richtungskorrektur vom Umkehren.
- **Inspector:** Abschnitts-Icons für Metriken, Auswahl, Pfadoperationen,
  Anker, Ebenen, Konturen, Hinting, Batch-Breite, Glyphen, Hintergrund,
  Metrik-Schlüssel, vertikale Metriken und Guides. Name, Unicode, Breite, LSB,
  Kerning, Farbe, Füllung und Kategorie tragen kleine Feld-Icons; der
  Komponentenzähler nutzt das Component-Symbol.
- **Ebenen:** Ebenenart als eigenes Icon (Master, Sicherung, Zwischenebene,
  Alternative, Farbe, Hintergrund) plus Text; „Sicherungsebene hinzufügen“
  nutzt Duplicate, Auge und Maske bleiben getrennt bedienbar.
- **Start, Status, Dialoge:** Book/Keyboard/Settings/Info in der Infoleiste,
  Check/Dot für gespeichert/ungespeichert, Warning für Dateifehler, Book für
  das Handbuch und Duplicate in der Masterverwaltung.
- **Semantische Füllung:** Nur Auge, Punkte, Kategorie-Marken und die
  Ergebnisflächen der Booleschen Operatoren sind gefüllt; letztere zu 36 %,
  damit die Konturen das gleiche Gewicht behalten.
- **Tests:** Enum/`Icon::ALL` müssen 91 eindeutige Einträge haben, jedes Icon
  muss in fünf Größen rendern, Werkzeug-, Ebenen-, Kategorie- und
  Inspector-Zuordnungen sind abgesichert, und die tatsächlichen Menü-/
  Werkzeugleisten-Aufrufe werden geprüft.

Die vollständige Zuordnung Icon → Bedeutung → Fundstelle, die Referenzabdeckung
und die offenen Fragen stehen in
[docs/PHASE-13-ICONS.md](PHASE-13-ICONS.md).

## Begriff „Rune“ und „Glyph“

Die sichtbare Entität der Anwendung heißt weiterhin **Rune**; der App-Name,
das Projektformat und die Bedienoberfläche verwenden diesen Begriff. **Glyph**
bleibt der technische Begriff für OpenType-Glyphen, Glyph-Namen und
Binärformat-Tabellen. Der Terminologie-Audit hat keine dadurch falsch
implementierte Funktion ergeben; eine globale Umbenennung würde nur
Bedeutungsebenen vermischen und ist nicht Teil dieser Phase.
