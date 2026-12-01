# Phase 13 — Vollständiger Icon-Durchgang

Stand: 1. Dezember 2026 · Version 0.8.0

![Icon-Prüfblatt mit allen 91 Zeichen](icons-v1.png)

## Ziel und Regeln

Jedes Symbol der Oberfläche kommt aus **einem** zentralen Set in
`src/icons.rs`. Alle Zeichen sind selbst gezeichnete Monoline-Vektoren auf
einem 24 × 24-Raster. Es wurden keine Icons, Logos, Schriften oder Assets aus
Glyphs oder einem anderen Produkt geladen oder kopiert.

Verbindliche Regeln des Sets:

- **Raster:** 24 × 24, zwei Einheiten Innenabstand an den Rändern.
- **Strich:** eine optische Stärke, `1,65 × (Größe / 24)`, mindestens 1,05 px.
  Die früher übergebenen Einzelgewichte werden bewusst ignoriert, damit kein
  Zeichen bei gleicher Größe schwerer wirkt als seine Nachbarn.
- **Enden und Ecken:** runde Kappen, runde Verbindungen, Radien 0,5–4,2.
- **Farbe:** ausschließlich die übergebene Text-/Icon-Farbe. Gefüllt werden nur
  semantische Flächen (Auge, Punkte, Kategorie-Marken, Ergebnisflächen der
  Booleschen Operatoren). Boolesche Ergebnisflächen sind zu 36 % gedeckt, damit
  die Konturen das gleiche optische Gewicht behalten.
- **Optische Größe:** Navigation 12–13 px, Menüs 16 px, Werkzeuge 17 px,
  Primäraktionen 22–30 px. `paint` zentriert jedes Zeichen in seinem Rechteck,
  auch bei nichtquadratischen Zielen.
- **Keine Platzhalter:** neun zuvor ungenutzte oder falsch belegte Zeichen
  wurden entfernt (`Eraser`, `Align`) bzw. durch passende ersetzt. Jedes der
  91 Zeichen hat mindestens eine Fundstelle in der UI.

## Inventur

Geprüfte Bereiche und Ergebnis:

| Bereich | Geprüft | Ergebnis |
| --- | --- | --- |
| Kopfleiste / Werkzeugkapsel | 12 Werkzeuge, Undo/Redo, Grid/List, Panel-Schalter, Zoom | Alle Werkzeuge haben ein eigenes Symbol; Skalieren, Drehen und Hand neu gezeichnet. |
| Linke Seitenleiste | Suche, Kategorien, Schriftsysteme, Master | Kategorie-Icons korrekt; Schriftsysteme nutzen echte Buchstaben `A`, `Ω`, `Я`, `¶`; Master mit Rautenmarke. |
| Buchstabenraster | Titel, Gruppenköpfe, Kacheln, Fußzeile | Titel-Icon folgt dem Filter; Gruppenkopf zeigt das Schriftsystem; Sperre, Farbpunkt, Zoom und Speicherzustand geprüft. |
| Master-/Schnittleiste | Master-Auswahl, Font-Info-Masterverwaltung | Eigenes Master-Symbol, Duplizieren mit Duplicate, Reihenfolge mit Chevrons. |
| Pfade & Ebenen | Abschnitt, Konturen, Ebenenzeilen, Auge, Maske | Abschnitts-Icon, Knoten-Icon pro Kontur, Ebenenart als Icon **und** Text, Auge/Maske getrennt. |
| Inspector rechts | Metriken, Auswahl, Pfadoperationen, Anker, Ebenen, Konturen, Hinting, Batch, Glyphen, Hintergrund, Metrik-Schlüssel, vertikale Metriken, Guides | Jeder Abschnitt hat ein Bedeutungssymbol; Namens-, Unicode-, Breiten-, LSB-, Kerning-, Farb- und Kategoriezeile haben kleine Feld-Icons. |
| Kontextmenüs | Runes, Datei, Bearbeiten, Ansicht, Rune, Ebene, Pfad, Fenster, Hilfe | Jeder Eintrag hat ein eigenes, passendes Symbol; Doppelbelegungen beseitigt. |
| Dialoge | Dateifehler, Export, Neues Dokument, Font Info (alle Tabs), Masterverwaltung, Variablen, Einstellungen, Handbuch, Tastenkürzel, Über, Plug-ins | Fehler nutzt Warning; Handbuch nutzt Book; Abschnitte in Font Info/Export haben Icons; Entfernen/Duplizieren konsistent. |
| Startfenster | Neues Dokument, letzte Dateien, Infoleiste | Neues Dokument Plus, Schließen Close, Infoleiste Book/Keyboard/Settings/Info. |
| Statusleiste | Speicherzustand, Auswahl, Zoom | Gespeichert Check, ungespeichert Dot, Zoom Minus/Plus, Speicherzustand not aus Rohkreisen. |
| Kerning | Zurück, Undo/Redo, Tauschen, Paar löschen, Werte | Tauschen nutzt jetzt Swap statt ReverseDirection. |

## Zuordnung Icon → Bedeutung → Fundstelle

### Navigation, Chrome und Status

| Icon | Bedeutung | Fundstelle |
| --- | --- | --- |
| `Cursor` | Auswahlwerkzeug / leere Inspector-Auswahl | Werkzeugkapsel, Inspector-Leerzustand |
| `Pen` | Stift (Bézier) | Werkzeugkapsel |
| `Pencil` | Bleistift / Edit-Ansicht | Werkzeugkapsel, Ansicht-Menü |
| `Square` | Rechteck | Werkzeugkapsel |
| `Circle` | Ellipse / Farbebene (historisch) | Werkzeugkapsel |
| `Rotate` | Drehen | Werkzeugkapsel |
| `Scale` | Skalieren (zwei Eckgriffe, Doppelpfeil) | Werkzeugkapsel |
| `Hand` | Handwerkzeug | Werkzeugkapsel |
| `Zoom` | Zoomwerkzeug | Werkzeugkapsel |
| `Ruler` | Messen / Metriken anzeigen | Werkzeugkapsel, Ansicht-Menü, Metriken |
| `Undo` | Rückgängig | Kopfleiste, Bearbeiten-Menü, Kerning |
| `Redo` | Wiederholen | Kopfleiste, Bearbeiten-Menü, Kerning |
| `Grid` | Font-Ansicht, Raster anzeigen, Glyphen | Ansicht-Menü, Rastertitel, Inspector |
| `List` | Listenansicht | Raster-Umschalter |
| `PanelLeft` | Seitenleiste umschalten | Kopfleiste, Fenster-Menü |
| `PanelRight` | Inspector umschalten | Kopfleiste, Fenster-Menü |
| `Plus` | Neu, hinzufügen, vergrößern | Datei-/Rune-/Ebenenmenü, Fußzeile, Master |
| `Minus` | Entfernen, verkleinern | Fußzeile, Ebenen-/Hinting-Zeilen |
| `ChevronDown` | Aufklappen | Sidebar |
| `ChevronRight` | Untermenü / nächste Achse | Sidebar, Importzeile |
| `ChevronLeft` | Zurück / nach links | Kerning, Masterreihenfolge |
| `Search` | Suche | Sidebar |
| `Home` | Startfenster | Fenster-Menü |
| `Settings` | Einstellungen (drei Regler) | Runes-/Fenster-Menü, Startfenster |
| `Power` | Beenden | Runes-Menü |
| `Info` | Info / Über Runes | Hilfe-Menü, Startfenster |
| `Warning` | Dateifehler | Fehlerdialog |
| `Dot` | Sonstige Kategorie / ungespeichert | Kategorie „Sonstige“, Statusleiste |
| `ArrowRight` | Weiter / Hover-Pfeil | Startfenster-Infoleiste |
| `Check` | Gespeichert / bestätigt | Statusleiste, Auswahl |
| `Close` | Schließen / entfernen | Tabs, Dialoge, Menüs |
| `Lock` | Gesperrte Rune | Rasterkachel |

### Dateien, Bearbeiten und Aktionen

| Icon | Bedeutung | Fundstelle |
| --- | --- | --- |
| `Folder` | Öffnen / Ordner | Datei-Menü |
| `Document` | Dokument / Notiz | Datei-Menü, Notiz-Abschnitt |
| `FontFile` | Font-Info, OpenType-/UFO-Import, Outline-Format | Datei-/Rune-Menü, Import-Untermenü, Exportdialog |
| `Save` | Speichern / Speichern unter | Datei-Menü |
| `Import` | Importieren (Pfeil in Ablage) | Datei-Menü, Importkopf |
| `Export` | Exportieren (Pfeil aus Ablage) | Datei-Menü, Exportdialog |
| `RuneSet` | Neu aus Runensätzen | Datei-Menü |
| `Duplicate` | Duplizieren (Rune, Master, Instanz, Sicherungsebene) | Bearbeiten-/Rune-/Ebenen-Menü, Werkzeugleiste, Font-Info |
| `SelectAll` | Alles auswählen | Bearbeiten-Menü |
| `Deselect` | Auswahl aufheben | Bearbeiten-Menü |
| `Cut` | Ausschneiden | Bearbeiten-Menü |
| `Copy` | Kopieren | Bearbeiten-Menü |
| `Paste` | Einfügen | Bearbeiten-Menü |
| `Trash` | Löschen | Menüs, Tabellen, Kerning |
| `ZoomIn` | Vergrößern (Lupe mit Plus) | Ansicht-Menü |
| `ZoomOut` | Verkleinern (Lupe mit Minus) | Ansicht-Menü |
| `Fit` | Auf Fenster einpassen (Eckklammern) | Ansicht-Menü |
| `Swap` | Glyphen tauschen | Kerning |

### Pfade, Formen und Ebenen

| Icon | Bedeutung | Fundstelle |
| --- | --- | --- |
| `Node` | Knoten / Kontur / Pfadoperationen | Werkzeugkapsel, Inspector, Pfad-Menü |
| `Anchor` | Anker | Werkzeugkapsel, Anker-Abschnitt |
| `Guides` | Hilfslinien | Werkzeugkapsel, Guides-Abschnitt |
| `Mask` | Maske | Ebenenzeile, Ebenenmenü |
| `Layers` | Ebenen / Pfade & Ebenen | Inspector, Ebenenabschnitt |
| `Eye` | Sichtbar | Ebenenzeile, Vorschau |
| `EyeOff` | Unsichtbar | Ebenenzeile |
| `BooleanUnion` | Vereinigen | Pfad-Menü, Inspector |
| `BooleanSubtract` | Subtrahieren | Pfad-Menü, Inspector |
| `BooleanIntersect` | Schnittmenge | Pfad-Menü, Inspector |
| `BooleanExclude` | Ausschluss | Pfad-Menü, Inspector |
| `RemoveOverlap` | Überlappungen entfernen | Pfad-Menü, Inspector |
| `FitCurve` | Kurve anpassen / Pfade aufräumen | Pfad-Menü, Inspector |
| `ReverseDirection` | Richtung umkehren | Pfad-Menü |
| `CorrectDirection` | Pfadrichtung korrigieren (Pfad + Haken) | Pfad-Menü |
| `ClosePath` | Offene Pfade schließen | Pfad-Menü |
| `StartNode` | Knoten an den Anfang | Pfad-Menü |
| `Decompose` | Komponenten auflösen | Pfad-Menü |
| `Component` | Komponente aus Auswahl / Alternativ-Ebene / Komponentenzähler | Rune-Menü, Ebenenart, Inspector |
| `Interpolate` | Zwischenebene / Achsen | Ebenenart, Font-Info |
| `Master` | Master / Designraum | Sidebar, Ebenenart, Font-Info |
| `Hinting` | Hinting | Inspector |
| `MetricKey` | Metrik-Schlüssel | Inspector |
| `VerticalMetrics` | Vertikale Metriken | Inspector |
| `Width` | Breite | Inspector (Feld und Batch) |
| `Sidebearing` | LSB / Seitenabstand | Inspector |
| `Kerning` | Kerning (zwei Stämme mit Doppelpfeil) | Kopfleiste, Inspector, Kerning-Ansicht |
| `Tag` | Kategorie, benannte Instanz | Inspector, Font-Info |
| `Image` | Hintergrundbild / Hintergrund-Ebene | Inspector, Ebenenart |
| `Palette` | Farbe / Füllung / Farbschicht | Inspector, Ebenenmenü, Ebenenart |

### Text, Kategorien und Schriftsysteme

| Icon | Bedeutung | Fundstelle |
| --- | --- | --- |
| `Text` | Runenname | Inspector-Feld „Name“ |
| `Hash` | Unicode | Inspector-Feld „Unicode“ |
| `CategoryLetter` | Kategorie Buchstabe | Sidebar, Filtertitel |
| `CategoryFigures` | Kategorie Zahl | Sidebar, Filtertitel |
| `CategorySeparator` | Kategorie Trenner | Sidebar, Filtertitel |
| `CategoryPunctuation` | Kategorie Satzzeichen | Sidebar, Filtertitel |
| `CategorySymbol` | Kategorie Symbol | Sidebar, Filtertitel |
| `CategoryMark` | Kategorie Marke | Sidebar, Filtertitel |
| `Book` | Handbuch | Hilfe-Menü, Handbuchkarte |
| `Keyboard` | Tastenkürzel | Hilfe-Menü, Startfenster |
| `Sparkle` | Plug-ins | Fenster-Menü |

Schriftsysteme tragen bewusst **keine** Icon-Symbole, sondern echte
Vertreterbuchstaben: `A` (Latein), `Ω` (Griechisch), `Я` (Kyrillisch),
`¶` (Gemeinsam). Sie sind typografische Etiketten, keine Zeichen des
Icon-Sets; ein Ersatz durch abstrakte Symbole würde die Bedeutung verschlechtern.

## Zuordnung der Referenzbilder

Für Phase 13 gab es keine neuen Referenzbilder. Die Icon-Familien beziehen sich
auf die bereits dokumentierten Ausschnitte aus Phase 12:

| Referenz | Abgedeckte Icon-Familie |
| --- | --- |
| Bild 1 (Sidebar mit Kategorien/Sprachen) | Kategorie-Icons, Chevrons, Such-/Panel-Icons, Mastermarke |
| Bild 2 (Raster mit Fußzeile) | Grid/List, Zoom, Minus/Plus, Speicherzustand, Sperre |
| Bild 3 (Ebenenbereich) | Eye/EyeOff, Maske, Ebenenart, Ebenen-Kopf |
| Fehlerbild 4 (angeschnittene Leiste) | keine neuen Icons; Inspector-Reserve bleibt |
| Fehlerbild 5 (Startfenster) | Book/Keyboard/Settings/Info in der Infoleiste |
| Fehlerbild 6 (falsche Kategorie-Icons) | sechs Kategorie-Icons, korrigiert |
| Fehlerbild 7 (rechte Liste) | Abschnitts- und Feld-Icons, Kontur-/Ebenenzeilen |

## Entfernte Doppelbelegungen und korrigierte Stellen

- **Speichern/OpenType/UFO** teilten sich `Document` → jetzt `Save` und
  `FontFile`; der Importkopf nutzt `Import`.
- **Zoom In/Out** teilten sich `Zoom` → jetzt `ZoomIn`/`ZoomOut`; „Einpassen“
  nutzt `Fit` statt `Scale`.
- **Duplizieren** nutzte `Plus`/`Layers` → jetzt überall `Duplicate`.
- **Alles auswählen** nutzte `Check` → jetzt `SelectAll`; Aufheben nutzt
  `Deselect`.
- **Pfadrichtung korrigieren** teilte sich `ReverseDirection` → jetzt
  `CorrectDirection`.
- **Komponenten auflösen** nutzte `BooleanUnion` → jetzt `Decompose`.
- **Offene Pfade schließen** nutzte `Circle` → jetzt `ClosePath`.
- **Knoten an den Anfang** nutzte `Anchor` → jetzt `StartNode`.
- **Startfenster** nutzte `PanelLeft` → jetzt `Home`.
- **Handbuch** nutzte `Document` → jetzt `Book`.
- **Tastenkürzel** nutzte `Info` → jetzt `Keyboard`.
- **Beenden** nutzte `Close` → jetzt `Power`.
- **Farbebene** nutzte `Circle` → jetzt `Palette`.
- **Kerning-Tausch** nutzte `ReverseDirection` → jetzt `Swap`.
- **Dateifehler** nutzte `Info` → jetzt `Warning`.
- **Master duplizieren** nutzte `Layers` → jetzt `Duplicate`.
- **Ausschneiden** führte fälschlich „Kopieren“ aus → eigener `Action::Cut`
  mit Kopieren und anschließendem Löschen, nur bei aktiver Rasterauswahl.

## Regressionstests

Neu bzw. erweitert:

- `icons::tests::enum_and_audit_sheet_list_each_icon_exactly_once` — liest die
  Enum-Deklaration, prüft 91 eindeutige Namen und dass `Icon::ALL` jeden
  Varianten genau einmal enthält.
- `icons::tests::every_icon_paints_at_every_ui_size` — rendert alle 91 Icons
  über einen echten egui-Kontext bei 9, 13, 22, 30 und 48 px.
- `icons::tests::semantically_different_actions_do_not_share_an_icon` —
  schützt die wichtigsten Bedeutungspaare.
- `icons::tests::tools_use_their_own_tool_icons` — zwölf Werkzeuge, zwölf
  verschiedene Icons, inklusive Cursor/Hand/Ruler-Zuordnung.
- `icons::tests::menu_and_toolbar_sources_use_the_semantic_icons` — prüft die
  tatsächlichen Menü- und Werkzeugleisten-Aufrufe.
- `fontview::tests::every_category_uses_a_distinct_row_icon` und
  `every_script_has_a_distinct_real_letter_mark`.
- `inspector::tests::every_layer_kind_has_a_distinct_icon` und
  `inspector_sections_pair_their_labels_with_icons`.
- `interaction_tests::edit_menu_cut_copies_then_removes_the_selected_rune`.

Gesamtstand: **233 Lib-Tests + 1 Beispiel + 4 UI-Design = 238 Tests**, alle
grün; `cargo build --release` ohne Warnungen.

## Sichtprüfung der Release-EXE

Gerendert und angesehen wurden: leeres Raster, Raster mit gezeichneten Runen,
Edit View, Pfade & Ebenen, Inspector, Startfenster, Dateimenü, Bearbeiten-,
Ansicht-, Rune-, Ebene-, Pfad-, Fenster- und Hilfe-Menü, Font Info (Schrift,
Master, Features), Neues Dokument, Dateifehler, Einstellungen, Tastenkürzel,
Handbuch, Über Runes, Farbebene und Hinting. Alle 91 Icons wurden zusätzlich
als vollständiges Blatt bei 28 px geprüft.

Dabei gefunden und behoben: zu kleine Plus/Minus-Symbole in der Lupe,
Scale ohne lesbare Pfeile, Settings als Sonne, Master als Kettenglied,
fehlende Ebenen-Beschriftung, zu schwere Boolesche Flächen, Warn-Icon am
falschen Dialog, Duplicate-Icon in der Masterverwaltung. In der abschließenden
Sichtprüfung kamen sechs weitere Korrekturen hinzu: Kerning war bei
Menügröße als `|x|` lesbar, das Kategorie-Feld nutzte das Raster-Symbol,
der Komponentenzähler nutzte das Vereinigen-Symbol, „Füllung“ hatte kein
Feld-Icon, Font Info teilte das Info-Symbol mit „Über Runes“, und die
Sicherungsebene nutzte im Ebenen-Menü das mehrdeutige Ebenen-Symbol statt
Duplicate.

## Offene Fragen an den Nutzer

1. **Master-Symbol:** Für die Rautenmarke gibt es kein eindeutig zuordenbares
   Vorbild. Sie ist jetzt ein Diamant mit Mittelpunkt; falls die Referenz ein
   anderes Master-Zeichen zeigt, wird nur dieses eine Symbol ersetzt.
2. **Satzzeichen-Kategorie:** Das Icon ist ein gezeichnetes Fragezeichen, weil
   es die Kategorie am schnellsten lesbar macht. Falls stattdessen Komma/Punkt
   gewünscht ist, wird nur dieses Zeichen getauscht.
3. **Farbschicht:** Die Palette steht für Farbe; ein Farbtropfen wäre die
   Alternative. Beide sind funktional gleich, die Referenz war nicht eindeutig.
4. **Textaktionen ohne Icon:** „Öffnen…“ im Startfenster und reine Textbuttons
   (z. B. „Rune bearbeiten“) bleiben bewusst ohne Icon. Falls auch diese
   Aktionen ein Symbol tragen sollen, wird das in einem eigenen kleinen
   Durchgang ergänzt.

## Grenzen

- Die automatischen Tests prüfen Struktur, Zuordnung und dass jedes Icon in
  allen fünf Größen ohne Panik rendert; sie prüfen keine Pixel-Perfektion bei
  jeder Windows-DPI-Stufe.
- Die Sichtprüfung erfolgte an gerenderten Release-Screenshots, nicht durch
  manuelles Durchklicken jedes Hover-/Fokus-Zustands.
- Das `.runes`-Format bleibt bei Version 4; Phase 13 ändert nur Darstellung.
