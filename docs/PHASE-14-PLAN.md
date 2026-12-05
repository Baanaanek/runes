# Phase 14 — Handbuch, Zeichenabdeckung und Produktionslücken

Stand: 5. Dezember 2026 · Version 1.0.1

Diese Phase sammelt die Befunde aus dem Vergleich mit dem
[Glyphs-Handbuch](https://handbook.glyphsapp.com/en/Glyphs%20Handbook.pdf). Sie
dient als Anhaltspunkt für Erklärweise und Funktionsumfang; es wurde kein Text,
kein Asset und kein Icon übernommen.

## In dieser Phase bereits umgesetzt

### Handbuch

- Zwei getrennte, kapitelweise gegliederte Anleitungen: **Runes** mit 69
  Schritten in acht Kapiteln und **Runes Lite** mit 13 Schritten in sechs
  Kapiteln (zusammen 82 Schritte). Die dreizehn neueren Runes-Schritte
  erklären die unten als umgesetzt markierten Funktionen.
- Kapitel: Erste Schritte, Zeichnen, Pfade und Formen, Ebenen und Master,
  Metriken und Kerning, Font-Info, Produktion, Nachschlagen.
- Neue Nutzer werden vom Startfenster über die Oberfläche, die Filter, das
  Zeichnen und die Metriken bis zum Export geführt. Ein Nachschlagekapitel
  enthält Tastenkürzel, deaktivierte Befehle, Fehlerbehebung und Grenzen.
- Eigener Abschnitt „Wie du das Schriftsystem änderst“: Sprachen-Liste,
  aufklappbare Kategorien, Rastertitel und das Aufheben des Filters.
- Der Lite-Abschnitt nennt alle ausgeblendeten Funktionen und den Rückweg über
  die Einstellungen.
- Das Fenster ist größer, in der Größe veränderbar und scrollt durch die
  Kapitel; jede Überschrift, jeder Text und jeder Abschnittsname besitzt eine
  deutsche Fassung (durch den Sprachtest abgesichert).

### Bedienung und Darstellung

- Der **Runes-/Runes-Lite-Schalter** wurde aus der Kopfleiste entfernt; die
  Wahl liegt ausschließlich unter Einstellungen → Arbeitsumgebung.
- **Werkzeuggruppen — Status: korrigiert und getestet (5. Dezember).** Die
  erste Fassung bot im Rechtsklickmenü nur Werkzeuge an, die ohnehin einen
  eigenen Knopf hatten. Jetzt teilen sich verwandte Werkzeuge einen Knopf:
  Stift/Bleistift/Pixel, Rechteck/Ellipse, Drehen/Skalieren,
  Messen/Hilfslinien, Zoom/Hand; Auswahl, Ecken runden und Anker stehen
  allein. Der Knopf zeigt das zuletzt benutzte Mitglied, ein Eckdreieck
  markiert Gruppen, der Rechtsklick bietet nur die verborgenen Mitglieder an,
  Tastenkürzel stellen den Knopf mit um. Abgesichert durch Logiktests
  (jedes Werkzeug in genau einer Gruppe, Alternativen nur aus der eigenen
  Gruppe) und den egui-Rechtsklicktest.
- **Raster: Abstand und Unterteilung — Status: umgesetzt (5. Dezember).**
  Font Info → Schrift bietet „Grid spacing“ und „parts“ (Unterteilung). Die
  Zeichenfläche zeichnet die feineren Unterteilungslinien, sobald sie sichtbar
  sind; das Pixel-Werkzeug verwendet denselben Rasterabstand. Eigenständig in
  der Art von Glyphs 4 umgesetzt, ohne Code oder Assets zu übernehmen.
- **Symbol-Icon:** Das unklare Paragraphenzeichen wurde durch einen klar
  lesbaren sechsstrahligen Asterisk ersetzt.
- **Marken-Icon:** Über dem Punktekreis sitzt jetzt der fehlende Akzent.
- **Zahlen-Icon:** Der Schweif der Neun ist länger und offener.
- **Kategorien:** Icons werden mit 15 px und Strichstärke 1,9 gezeichnet,
  Zeilentitel fett; die Auswahl bleibt gut lesbar.
- **Highlighter:** Der Auswahlton ist jetzt `#0ba04a`; Primärknöpfe behalten
  den dunkleren Ton für ausreichenden Textkontrast.
- **Ungespeichert-Dialog:** Die Schaltflächen haben feste Abstände und kleben
  nicht mehr aneinander.
- **Metrik-Schlüssel:** Der winzige Schlüssel-Knopf ist durch die beschriftete
  Aktion „Angleichen“ ersetzt; das Schlüssel-Icon selbst wurde kräftiger
  gezeichnet.
- **Bleistift:** Knoten und Verbindungslinie werden schon während des Ziehens
  gezeichnet, nicht erst beim Loslassen.
- **Anker löschen:** Entf, Backspace und Strg+X entfernen den ausgewählten
  Anker; dieselben Tasten entfernen ohne Ankerauswahl die ausgewählten
  Konturknoten.

### Komponenten

- **Smart-, Cap- und Corner-Components — Status: umgesetzt und getestet.**
  Jede Komponente trägt eine Semantik (`Normal`, `Smart`, `Kappe`, `Ecke`),
  einen optionalen Basis-Anker und einen optionalen Ziel-Anker. Die Felder
  werden im `.runes`-Format als `semantic`, `anchor` und `parentAnchor`
  gespeichert; fehlende Felder in älteren Projekten werden als `Normal` mit
  leeren Ankern geladen. Ein Roundtrip- und ein Altdatei-Test sichern das ab.
- **Auflösung:** Smart-Komponenten richten ihren Basis-Anker am gleichnamigen
  Anker der Zielebene aus; Kappen und Ecken behalten ihre Form und bleiben am
  Anker befestigt. Für diese drei Semantiken entfernt die Auflösung Scherung
  und nichtuniforme Skalierung (Rotation, Spiegelung und uniformer Maßstab
  bleiben erhalten), damit Strichstärken und Ecken nicht verzerren. Rendering,
  Canvas, Decompose und die SVG-/OpenType-Exporte nutzen dieselbe zentrale
  Auflösung; Unit-Tests decken Plain-Erhalt, Rigidität, Ankerposition,
  Smart-Ausrichtung, fehlende Basen und degenerierte Skalierung ab.
- **UI:** Der Edit-Inspektor zeigt pro Komponente eine Rollenwahl, die
  Ankerfelder und einen farbigen Status-Badge; die Zeichenfläche markiert den
  aufgelösten Cap-/Corner-/Smart-Anker mit Ring und Beschriftung. Der
  egui-Interaktionstest setzt Rolle und beide Anker über echte Klicks und
  Tastatureingaben und prüft anschließend das Dokument.
- **Bracket-/Brace-Ebenen — Status: umgesetzt.** Zwischenebenen (`{600}`)
  und Alternativebenen (`[wght>=600]`) interpolieren in `src/designspace.rs`;
  der variable Export (`src/opentype/glyphs.rs`) schreibt Alternativebenen
  als eigene Glyphen, die `rvrn` einsetzt. Der Ebenen-Abschnitt des
  Inspectors legt beide Arten an und bearbeitet Name und Ort.
- **Weiterhin offen:** die Kompatibilitätsansicht (siehe unten).

### Zeichenabdeckung

Die eingebauten Rune-Sets folgen dem Aufbau des Glyphs-Startfensters: Das
Neue-Dokument-Fenster zeigt links die Skripte und rechts deren Sets. Jedes Set
bringt echte Unicode-Namen, Kategorie und Schriftsystem mit; die Daten wurden
gegen die Glyphs-Glyphdatenbank abgeglichen.

- **Latin Extended-B** (208 Zeichen), **IPA Extensions** (96) und **Latin
  Extended Additional** (256, inklusive Vietnamesisch) erweitern die
  lateinische Abdeckung.
- **Combining Diacritical Marks** (112) liegen in der Kategorie Mark. Wie in
  Glyphs sind die meisten Akzente skriptlos; nur die ausdrücklich lateinischen
  bzw. griechischen Kombinationen tragen ein Skript.
- **Greek Extended** (233, davon 218 Buchstaben und 15 Mark-Zeichen) und
  **Cyrillic Supplement** (48) schließen die beiden Alphabetsysteme ab.
- **Automatische Zuordnung:** `glyph_info` liest Kategorie, Unterkategorie und
  Skript aus dem Unicode-Wert. Sie greift beim Anwenden von Sets, beim Anlegen
  einer Rune, beim Ändern des Unicode-Werts im Inspector und beim Import einer
  OpenType-Schrift. Ziffern, Satzzeichen, Symbole und geteilte Marken bleiben
  ohne Skript, entsprechend der Glyphs-Konvention.
- Regressionstests prüfen Set-Größen, Namen, Mark-Kategorie,
  Unterkategorien, Skriptverteilung und die Zuordnung über alle vier Wege.

## Zeichenabdeckung (abgeschlossen)

Die zuletzt offenen Sets sind ergänzt. Alle Einträge stammen aus derselben
Glyphs-Glyphdatenbank wie die übrigen generierten Sets; fehlende Codepoints
wurden nicht mit geratenen Namen aufgefüllt.

| Set | Bereich | Einträge | Inhalt |
| --- | --- | --- | --- |
| Latin Extended-C | U+2C60–U+2C7F | 32 | Ⱡ ⱡ Ɫ Ᵽ Ɽ ⱥ ⱦ, Lautschrift-Ergänzungen |
| Latin Extended-D | U+A720–U+A7FF | 198 | Ꜣ ꜣ, mittelalterliche, epigraphische und afrikanische Zeichen; 26 Codepoints sind in Glyphs nicht belegt |
| Latin Extended-E | U+AB30–U+AB6F | 60 | ꭐ ꭑ, deutsche Dialekt- und Lautschriftzeichen; 4 Codepoints sind in Glyphs nicht belegt |
| Spacing Modifier Letters | U+02B0–U+02FF | 80 | ʰ ʲ ʳ ʷ, Lautschrift und Hochstellung |
| Vietnamese | U+1EA0–U+1EF9 | 90 | Alle sechs Töne auf Vokalträgern, als Teilmenge von Latin Extended Additional |

- **Lateinische Blöcke:** Latin Extended-C ist vollständig lateinisch. In
  Latin Extended-D tragen 176 Zeichen das Skript Latein, 20 sind geteilt und
  zwei gotisch. Latin Extended-E enthält 55 lateinische, vier Black-Letter-
  und ein griechisches Zeichen.
- **Spacing Modifier Letters:** 12 Buchstaben, 29 Mark-Zeichen und 39 Symbole.
  Wie in Glyphs bleiben 67 davon skriptlos; nur 13 ausdrücklich lateinische
  Modifier tragen ein Skript. Das Set ist im Picker unter „Gemeinsam“
  einsortiert, weil die Mehrheit geteilt ist.
- **Vietnamesisch:** Das Set ist eine kuratierte Teilmenge von Latin Extended
  Additional. Es ändert dessen Größe nicht (weiterhin 256); beim gemeinsamen
  Anwenden werden die 90 Überschneidungen dedupliziert.
- **Unterkategorien:** Glyphs weist den generierten Zeichen echte
  Unterkategorien zu, darunter Nonspacing, Spacing, Modifier, Superscript,
  Ligature, Fraction und Small. Die Tabellen übernehmen diese Werte, und
  `apply_sets` sowie `assign_unicode_info` speichern sie auf der Rune. Wie in
  der Glyphs-Seitenleiste klappt die Kategorie ihre Unterkategorien mit Anzahl
  auf; ein Klick filtert, ein zweiter Klick hebt die Unterkategorie wieder auf.
  Unterkategorie und Sprachfilter lassen sich in beiden Reihenfolgen
  kombinieren. Ein manueller Kategoriewechsel im Inspector verwirft eine
  Unterkategorie, die zur alten Kategorie gehörte. Eine zusätzliche Struktur
  wurde nicht erfunden.

- **Weitere Filter — Status: umgesetzt.** Die Seitenleiste filtert unter
  „Status“ nach Gezeichnet, Nicht gezeichnet, Master passen nicht, Nicht
  exportiert, Groß- und Kleinbuchstaben und unter „Tags“ nach jedem
  vergebenen Tag.

Weiterhin offen:

- **Mehrere Unicode-Werte** pro Rune sowie alternative Namen. Mehrere
  Unicode-Werte sind umgesetzt (`extra_unicodes`, im Inspector editierbar);
  alternative Namen fehlen.

## Funktionslücken gegenüber dem Glyphs-Handbuch

Die folgende Liste ist bewusst als Roadmap organisiert, nicht als Behauptung,
dass diese Funktionen bereits existieren. Priorität A bedeutet „für
professionelle Produktion früh nötig“, B „wichtig, aber nachrangig“, C
„Komfort“.

### A — Zeichnen und Komponenten

1. **Bracket Layers**: Alternativformen pro Rune für bestimmte
   Achsenbereiche, automatisch beim Variablen-Export ausgewählt.
   **Umgesetzt** als Alternativebenen, im Export über `rvrn`.
2. **Brace Layers**: Zwischenebenen für die Interpolation, die nur an einer
   bestimmten Position im Designraum wirken. **Umgesetzt** als
   Zwischenebenen.
3. **Kompatibilitätsansicht**: Master nebeneinander legen und inkompatible
   Knoten, Komponenten und Anker markieren, bevor die Interpolation abbricht.
   **Teilweise:** „Schrift prüfen“ listet Runen, deren Master nicht
   zusammenpassen, mit dem Grund, und die Font-Ansicht filtert sie unter
   „Master passen nicht“. Eine Ansicht, die Master nebeneinanderlegt und
   einzelne Knoten markiert, fehlt noch.
4. **Filter**: Versatz, Ecken abrunden, Transformieren, Pfade vereinfachen und
   weitere nicht-destruktive Filter mit Vorschau. **Umgesetzt** als
   destruktive Filter im Inspector: Versatz, Ecken runden, Vereinfachen,
   Neigen und Strich; Drehen, Spiegeln, Ausrichten und Runden im Abschnitt
   „Auswahl“. Nicht-destruktive Filter mit Vorschau bleiben offen.
5. **Pixel-Vorschau/Pixel-Werkzeug**: Rastervorschau für Bildschirmschriften
   und ein Werkzeug zum Setzen von Pixeln. **Umgesetzt** (`src/pixels.rs`):
   Das Pixel-Werkzeug (X, hinter dem Stift-Knopf) setzt und löscht
   quadratische Pfade auf dem Raster aus Font-Info (Rasterabstand = Pixel-
   größe, jetzt in Font-Info → Schrift einstellbar); ein Zug ist ein
   Undo-Schritt und lässt auch bei schnellem Ziehen keine Lücken. Die
   Pixelvorschau (Monitor-Knopf rechts in der Werkzeugleiste) rastert die
   Rune mit 4 × 4 Abtastpunkten pro Pixel bei 9–48 px/em.

Smart-, Cap- und Corner-Components sind umgesetzt und getestet; sie stehen
weiter oben unter „In dieser Phase bereits umgesetzt“.

### A — Metriken und OpenType

8. **Ausrichtungszonen** (Alignment Zones) für Ober-, Versal-, x- und
   Unterlänge sowie **Stem-Ausrichtungszonen** zusätzlich zum manuellen
   TrueType-Hinting.
9. **Automatische Feature-Erzeugung**: `kern`, `liga`, `calt`, `mark`,
   `mkmk`, `ss01` usw. aus Glyphen-, Anker- und Kerning-Daten generieren,
   statt nur handgeschriebenen Code zu übernehmen. **Umgesetzt**
   (`src/opentype/automatic.rs`): Kerning, `mark`/`mkmk` über Anker,
   Ligaturen aus Namen wie `f_i` und Features aus Endungen wie `.ss01`.
10. **Anker-Ausrichtung** beim Rendern und Export: Marken automatisch an die
    passende BasisRune setzen, mit Grund- und Mark-Ankern. **Teilweise:**
    Der Export schreibt `mark`/`mkmk` aus den Ankern; die Textvorschau setzt
    Marken aber noch nicht an die Anker der Basis.
11. **Erweiterte Kerning-Modi**: links/rechts, Ausnahmen pro Master,
    Import/Export von Kerning aus UFO und `.glyphs`. **Teilweise:** Der
    OpenType-Import liest jetzt das Kerning aus `GPOS` oder der
    `kern`-Tabelle; Klassenpaare werden Kerning-Gruppen. Der
    `.glyphs`-Import übernimmt Gruppen und Ausnahmen, wegen des einen
    Kerning-Satzes pro Schrift aber nur vom ersten Master.
12. **Instanz-Export**: benannte Instanzen direkt als statische Schriften
    exportieren, inklusive `STAT`- und `avar`-Tabelle. **Teilweise:** Der
    Exportdialog schreibt einzelne Instanzen und ganze Familien; `STAT`
    entsteht im variablen Export, `avar` fehlt noch.

### B — Schriftproduktion

13. **WOFF- und WOFF2-Export.** EOT bleibt außen vor. **Umgesetzt:** Der
    Exportdialog bietet als Dateityp Desktop, WOFF2 und WOFF.
14. **`STAT`-Tabelle** und vollständige Achsen-Metadaten für variable
    Schriften. **Teilweise:** `STAT` wird geschrieben.
15. **Mehrere Farbpaletten** und eine Palette-Bearbeitung im Inspector, statt
    acht fester Farben.
16. **`COLR`-v1-Unterstützung** mit Farbschichten und Malgruppen.
17. **`GSUB`-Positionierung** (`GPOS`) für Kerning im Export, statt Kerning
    nur im Projekt und in UFO zu speichern. **Umgesetzt.**
18. **Weitere Importformate**: `.glyphs`, DesignSpace, SVG-Fonts.
    **Teilweise:** Neben OpenType, TTC, UFO und DesignSpace liest Runes
    jetzt Quelldateien aus Glyphs 2 und 3 (`.glyphs`, `.glyphspackage`)
    mit Mastern, Achsen, Zwischen- und Alternativebenen, Komponenten,
    Ankern, Kerning, Features und Instanzen (`src/glyphs/`). Ein Test
    vergleicht dieselbe Schrift aus beiden Glyphs-Formaten. SVG-Fonts
    fehlen noch.

### B — Dokument und Oberfläche

19. **Glyphen-Notizen und Glyphen-Tags** zusätzlich zu den reinen
    Farbmarkierungen; Notizen pro Rune und pro Ebene. **Teilweise:** Tags
    und eine Notiz pro Rune (Inspector) sind da, Tags sind filterbar;
    Notizen pro Ebene fehlen.
20. **Export-Flags pro Rune** (nicht exportieren, nur als Komponente
    verwenden) und eine Produktionsnamen-Spalte. **Umgesetzt:** Export-Flag
    und Produktionsname pro Rune; die Seitenleiste filtert „Nicht
    exportiert“.
21. **Historie als Liste** mit benannten Schritten und Sprung zu einem Stand,
    statt nur Undo/Redo. **Umgesetzt** als Fenster „Verlauf“: jeder Schritt
    trägt einen Namen, ein Klick springt über denselben Weg wie Strg+Z zu
    seinem Stand.
22. **Textvorschau/Proofing**: Beispieltexte, Wortabstände und
    Wasserfall-Ansicht direkt im Font View. **Umgesetzt** als eigenes Fenster
    „Textvorschau“ (Strg+Umschalt+T) mit Beispieltexten, Umbruch, Kerning,
    Runen nach Name und jeder Stelle im Designraum, inklusive
    Wasserfall-Ansicht.
23. **Durchsuchbares Handbuch** mit Stichwortsuche und Direktsprung aus einem
    Dialog in das passende Kapitel. **Umgesetzt** als Suchfeld im Handbuch
    (Strg+F) mit Wörtern, Ausdrücken in Anführungszeichen, markierten
    Fundstellen und Sprung zum Schritt; ein Direktsprung aus anderen Dialogen
    fehlt noch.
24. **Lokalisierte Anzeigenamen im Raster:** freundliche Namen wie
    „Leerzeichen“ oder „Umlaut A“ neben dem technischen Glyphennamen. Der
    technische Name bleibt unverändert, weil er in die Schrift geschrieben
    wird. **Umgesetzt:** Bei deutscher und niederländischer Oberfläche zeigen
    Raster und Liste lesbare Namen; Einstellungen → „Runennamen übersetzt
    anzeigen“ schaltet zurück, die Suche findet beide.
25. **Sprachvorauswahl im Neuen Dokument:** Für Deutsch könnte Latin-1
    automatisch mitgewählt werden, damit ß, Umlaute und Akzente nicht fehlen.
    **Umgesetzt:** Die deutsche Oberfläche wählt Latin-1 mit aus.
26. **Dunkler Modus** auf Basis derselben Design-Tokens. **Umgesetzt:**
    Einstellungen → Darstellung bietet Hell, Dunkel und Wie das System.
27. **Automatische Speicherung/Wiederherstellung** nach einem Absturz.
    **Umgesetzt:** Kopien alle 30 Sekunden, beim nächsten Start angeboten.

### C — Komfort

28. **Favoriten und zuletzt verwendete Werkzeuge** in der Werkzeugkapsel.
29. **Anpassbare Tastenkürzel** und Belegungsschemata.
30. **Mehrsprachige Oberfläche** über Deutsch/Englisch hinaus.
31. **Plug-in-API mit UI-Erweiterungen** statt nur Datei-Ein-/Ausgabe.
32. **Linux-Desktop-Unterstützung** (Debian-Paket existiert, ist aber nicht
    als unterstütztes Ziel getestet).

### Weitere bestätigte Lücken (Stand 1.0.1)

Die folgenden Funktionen wurden beim Abgleich mit Glyphs 4 geprüft und sind in
Runes 1.0.1 noch nicht vorhanden. Sie ergänzen die Nummern 1–32; die Reihenfolge
ist keine Priorisierung. Die Formulierungen beschreiben eigenständige
Umsetzungen in der Art von Glyphs 4, nicht die Übernahme von Code oder Assets.

- **Variable Strichstärke (Pen Points):** Striche mit über die Kontur
  veränderlicher Breite; der vorhandene Strich-Filter nutzt eine feste Breite.
- **Drehgriff an der Auswahlbox; Fit Curve mit Griffausgleich und
  Tunnification:** Die Auswahlbox selbst hat keinen Drehgriff; Drehen geht nur
  über das Werkzeug. „Fit Curve“ setzt glatte Griffe, gleicht sie aber nicht
  aus und bietet keine Tunnification.
- **CFF2 für variable Schriften:** Der variable Export schreibt derzeit nur
  TrueType-`glyf`/`gvar`; CFF2 fehlt.
- **Icon-Sets (`.glyphsicons`) und PNG-/PDF-Bildexport:** Runes exportiert
  einzelne Runen als SVG, aber keine Icon-Sets und keine PNG-/PDF-Bilder.
- **SVG-Farbfonts und `sbix`:** Neben COLRv0/CPAL fehlen SVG-Farbfonts und
  Bitmap-Farbfonts über `sbix`.
- **Smart Components mit eigenen Glyphenachsen:** Smart Components nutzen
  Anker und Semantik, aber keine pro Komponente definierten Achsen.
- **Achsen-Partikel:** Partikel als eigene Ebene für Achsenvarianten fehlen.
- **Schriftweite vertikale Metriken:** Ascender, Descender, Cap-Height und
  x-Height liegen pro Master; eine schriftweite Einstellung fehlt.
- **Python-IDE:** Plug-ins laufen über Datei-Ein-/Ausgabe; Breakpoints,
  Autocomplete und Ruff-/Pyright-Prüfungen fehlen.
- **`.glyphs`-Export:** Der Import aus Glyphs 2/3 ist vorhanden, der Export
  nicht.
- **Designspace-Regeln (`<rules>`):** Achsen, Master und Instanzen werden
  geschrieben, bedingte Regeln nicht.
- **SF-Symbols-Export:** Ein Export in das SF-Symbols-Format fehlt.
- **Textvorschau: erweiterte Satzoptionen:** Die vorhandene Vorschau deckt
  Beispieltext, Kerning, Ligaturen, Wasserfall und Designraum-Positionen ab;
  Spationierung, Zeilenhöhe, Ausrichtung und Feature-Schalter fehlen.

### D — Marke, Icons und Oberflächenpolitur

Die folgenden Punkte sind Feinschliff, keine neue Fachfunktion. Sie werden in
dieser Reihenfolge abgearbeitet, damit die Farb- und Markenentscheidungen vor
den Icon-Korrekturen feststehen. Bei Überschneidungen mit Änderungen des
künftigen Mitarbeiters gilt dessen Stand; die Pakete werden dann nur auf die
verbliebenen Mängel angewendet, ohne seine menüspezifischen Lösungen zu
überschreiben.

33. **Akzentfarben-Audit und Ersatz des dunklen Grüns — Status: offen.**
    Alle sichtbaren Buttonflächen prüfen, insbesondere normale Primärbuttons
    (`accent_dark`), Hover-, Fokus- und Pressed-Zustände, deaktivierte
    Buttons, Chips sowie Buttons in Dialogen, Einstellungen und Menüs. Harte
    Grüntöne außerhalb von `src/theme.rs` auffinden und durch Tokens ersetzen.
    Den Ersatzton einmal im Theme festlegen und auf Kontrast zu Text und Icon
    prüfen; keine Farbe nur an einer Fundstelle überschreiben.
    Abnahme: keine festen Grünwerte mehr in Button- und Auswahlflächen;
    Primär-, Hover- und Pressed-Zustand verwenden den neuen Token;
    Sichtprüfung bei 100 %, 125 % und 150 % Skalierung.
34. **Markenassets und verlorene Effekte.** `assets/brand/runes-icon.svg`,
    `assets/brand/runes-logo.svg`, die PNG-Exporte und `assets/runes.ico`
    vergleichen. Wichtig: Beide SVGs enthalten derzeit keine Vektorzeichen,
    sondern nur ein eingebettetes Base64-PNG; deshalb zuerst klären, ob
    Schatten, Glanz, Kantenlicht oder andere Effekte im eingebetteten Raster
    liegen oder beim früheren Export verloren gingen. Danach eine eindeutige
    Quelle festlegen und PNG sowie
    ICO daraus reproduzierbar neu erzeugen, statt die Formate getrennt zu
    pflegen.
    Abnahme: SVG, PNG und ICO zeigen dieselbe Marke; Transparenz, Rand und
    kleine Größen (Taskleiste, Installer, Fenstericon) sind geprüft; ein
    kurzer Pixel-/Alpha-Vergleich dokumentiert die Unterschiede.
35. **Icon-Inventur und Geometriekorrektur.** Zuerst die genannten
    Werkzeug- und Raster-Icons gemeinsam prüfen: Kerning und seine Nachbarn,
    Duplicate, Master, „Komponente aus Auswahl erstellen“ sowie das
    Font-Info-Icon. Danach die Regeln aus `docs/PHASE-13-ICONS.md` einzeln
    nachmessen: 24 × 24, zwei Einheiten Rand, Strichstärke
    `1,65 × (Größe / 24)` mit mindestens
    1,05 px, runde Enden und Verbindungen sowie optische Größe. Kerning darf
    lesbar größer werden, ohne die Nachbarn zu erschlagen; die Nachbaricons
    werden auf dieselbe optische Größe angehoben. Duplicate erhält eine
    klarere Metapher als zwei überlappende Rechtecke mit hineinragendem
    Plus; die Formen brauchen sichtbaren Abstand und dürfen sich nicht
    selbst überdecken.
    Abnahme: die Icons wirken bei 16, 17 und 22 px gleich schwer, sind ohne
    Kontext unterscheidbar und halten alle Ränder ein.
36. **Master-Symbol und Referenzabgleich.** Die offene Frage 1 aus Phase 13
    wird hier abgeschlossen: Prüfen, ob die Vorlage für Master überhaupt ein
    eigenes Icon vorsieht. Wenn nein, wird das Icon an dieser Stelle entfernt
    oder durch die vorhandene Textbeschriftung ersetzt; wenn ja, wird die
    Rautenmarke gegen die Referenz neu gezeichnet. Keine Beibehaltung nur aus
    Gewohnheit.
    Abnahme: Master-Auswahl, Masterverwaltung und Font Info verwenden
    dieselbe belegte Darstellung; keine unklare Raute ohne Referenz.
37. **Menü- und Einstellungs-Mängel synchron beheben.** Alle Fundstellen der
    betroffenen Icons in Kontextmenüs, Einstellungen, Font Info und Dialogen
    erfassen. Fehler zuerst im gemeinsamen `src/icons.rs` beheben; wo Menüs
    bewusst andere Größen oder Varianten nutzen (16 px Menüs gegenüber
    22–30 px Primäraktionen), nur die Variante anpassen und die
    menüspezifische Lösung nicht überschreiben. Icons nicht doppelt
    definieren, nur weil sie an zwei Stellen erscheinen.
    Abnahme: dieselbe Aktion sieht in Menü und Einstellungen konsistent aus;
    jede menüspezifische Abweichung ist begründet und bleibt erhalten.
38. **Suchfeld optisch zentrieren — Status: offen.** Im Suchfeld
    „Runen suchen“ Text und Lupe auf dieselbe optische Mitte bringen. Die
    Lupe nicht nur geometrisch auf
    `rect.center().y` setzen, sondern gegen die tatsächliche Texthöhe und den
    asymmetrischen Innenabstand ausrichten; dasselbe für weitere Suchfelder
    prüfen.
    Abnahme: Text und Lupe sitzen bei allen DPI-Stufen auf einer Linie, ohne
    das Feld höher zu machen oder die Trefferfläche zu verschieben.
39. **Abschließende Sichtprüfung und Regression.** Ein Kontaktblatt der
    geänderten Icons bei 12, 16, 17, 22 und 30 px auf allen verwendeten
    Flächen (Papier, Panel, Feld, ausgewählt, Primärbutton) rendern.
    Zusätzlich die betroffenen Dialoge und Menüs sowie das Suchfeld ansehen.
    Danach die bestehenden UI-/Interaktionstests und den Release-Build
    ausführen.
    Abnahme: keine abgeschnittenen oder überlappenden Formen, keine
    kontrastarmen Zustände, alle Tests grün, Release-Build ohne Warnungen.

**Status 14.5:** Noch nicht bearbeitet; alle Schritte 33–39 sind offen und
werden von der übernehmenden Person von 0 begonnen. Die Bracket-/Brace-Arbeit
im Arbeitsbaum bleibt unangetastet.

## Vorgeschlagene Reihenfolge

1. **14.1 Zeichenabdeckung:** Latin Extended-B/C/D/E, IPA, Spacing Modifier
   Letters, Latin Extended Additional mit kuratiertem Vietnamesisch-Set,
   kombinierende Zeichen, Greek Extended und Cyrillic Supplement sind
   umgesetzt. Die aus Glyphs übernommenen Unterkategorien sind in der
   Seitenleiste sichtbar und filterbar.
2. **14.2 Kompatibilität und Komponenten:** Smart/Cap/Corner Components,
   Bracket-/Brace-Ebenen, Umrissfilter und das Bauen aus Komponenten sind
   umgesetzt; offen bleibt die Kompatibilitätsansicht.
3. **14.3 OpenType-Produktion:** GPOS-Kerning, automatische Feature-Erzeugung,
   `STAT` und WOFF/WOFF2 sind umgesetzt; offen bleiben Ausrichtungszonen und
   `avar`.
4. **14.4 Oberfläche und Komfort:** Textvorschau, Schriftprüfung, dunkler
   Modus, Wiederherstellung, die Historienliste und das durchsuchbare
   Handbuch sind umgesetzt; offen bleiben die Glyphen-Notizen.

Jeder Schritt bleibt einzeln testbar und erhält Regressionstests über die
echte egui-Eingabe, wie in den Phasen 1–13. Das `.runes`-Format bleibt bei
Version 4, solange keine neuen persistierten Felder nötig sind; neue Felder
werden mit Defaults migrationssicher ergänzt.
