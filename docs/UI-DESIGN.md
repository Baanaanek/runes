# Runes — UI-Designsystem v2

Status: **in Umsetzung — erstes Inkrement im laufenden Programm sichtbar.**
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

![Startfenster mit Inter und neuen Kapsel-Aktionen](screenshot-start.png)

![Monoline-Icon-Satz inklusive PanelLeft/PanelRight](icons-v2.png)

### Verbleibend

- Edit View, Kerning-/Gruppenfenster, Dialoge sowie Menüs/Popover vollständig
  auf die Tokens umstellen; dort bestehen noch einzelne hartkodierte
  Schriftgrößen und Abstände.
- Leer-, Hover-, Fokus-, Drag-, Disabled- und Auswahlzustände aller
  Komponenten systematisch prüfen und die übrigen Ansichten neu fotografieren.
- Den Master-Umschalter und die kontextsensitive Werkzeug-Kapsel der
  Font-View-Kopfleiste in das neue System übernehmen.
- Restliche Unicode-/Symbolzeichen, die als Ersatz für Icons dienen, durch
  Monoline-Icons ersetzen; beschreibende Satzzeichen bleiben Text.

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
6. Monoline-Icons ohne Füllung und Verlauf; Farbe nur im aktiven Zustand.
7. Dicht, aber luftig gruppiert: enge Zeilen innerhalb einer Gruppe,
   großzügige Abstände zwischen Gruppen.

## Ansichten und Komponenten

- **Startfenster:** Dokumentraster mit „Neues Dokument“, zuletzt geöffneten
  Dateien und Infopanel; Schließen-Aktion und Startoption bleiben erhalten.
- **Kopfleiste:** Sidebar-/Inspector-Schalter, Master-Umschalter, Titel,
  kontextsensitive Werkzeug-Kapsel und Ansichtsschalter.
- **Sidebar:** Suche, Kategorien, Sprachen, Filter und Runendaten. Zeilen mit
  Chevron, Monoline-Icon, Name und Zähler; Auswahl als volle grüne Fläche.
- **Runenraster:** große Runen, dezente Namen, klare Auswahl, heller
  Mehrfachauswahl-Zustand, leere Platzhalter und ruhige Statusmarken.
- **Inspector:** ausklappbare Sektionen für Maße, Pfade, Ebenen,
  Transformationen, Anker und Metriken; Zahlenfelder als weiche Flächen.
- **Edit View:** Lineal, Metriken, Knoten, Griffe, Anker und Guides folgen
  derselben Radien-, Farb- und Icon-Sprache.
- **Kerning und Gruppen:** schwebende Kopfkapseln, weiße Gruppenfläche,
  unzugeordnete Runen, grüne Auswahl und klar erkennbare Ablagezone.
- **Dialoge:** Export, Neues Dokument, Font Info, Einstellungen und Plug-ins
  mit ruhiger Fläche, klaren Abschnitten, grünen Primäraktionen und
  unaufdringlichen Sekundäraktionen.
- **Menüs und Popover:** heller Container mit weichem Schatten, Monoline-Icon
  links, Text und Kürzel rechts, grauer Hover-Chip und grüne Auswahl.

## Zustände und Prüfung

Hover, Fokus, Drag, gedrückt, deaktiviert und leer werden für jede Komponente
definiert und sichtbar geprüft. Vor dem Abschluss der Redesign-Phase werden
alle betroffenen Ansichten neu fotografiert, gegen diese Regeln und die feste
Palette geprüft und die UI-Interaktionstests aktualisiert.

## Begriff „Rune“ und „Glyph“

Die sichtbare Entität der Anwendung heißt weiterhin **Rune**; der App-Name,
das Projektformat und die Bedienoberfläche verwenden diesen Begriff. **Glyph**
bleibt der technische Begriff für OpenType-Glyphen, Glyph-Namen und
Binärformat-Tabellen. Der Terminologie-Audit hat keine dadurch falsch
implementierte Funktion ergeben; eine globale Umbenennung würde nur
Bedeutungsebenen vermischen und ist nicht Teil dieser Phase.
