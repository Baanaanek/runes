# Phase 12 — Glyphs-4-Anmutung

Stand: 1. Dezember 2026 · Version 0.7.0

## Ziel

Die Oberfläche soll sich anfühlen wie ein vertrauter Profi-Font-Editor, ohne
Glyphs zu kopieren. Übernommen werden Layout, Hierarchie, Formen und
Interaktionsgewohnheiten; alle Icons, Flächen und Texte sind Eigenarbeit.
Keine Assets, Logos, Schriften oder Icon-Dateien aus der Referenz.

## Zuordnung der Referenzbilder

| Bild | Inhalt | Behandlung |
| --- | --- | --- |
| 1 | Linke Seitenleiste mit Suche, Kategorien, Chevrons, Sprachen und grüner Auswahl | Als Struktur übernommen: gleiche Reihenfolge, gleiche Zeilenform, eigene Monoline-Zeichen statt der Referenzglyphen. |
| 2 | Buchstabenraster mit hellgrauen Geisterbuchstaben und Fußzeile | Übernommen: Kacheln, Geisterglyphen, kleine Namen, Auswahl, Zähler und Zoomregler. Geister kommen aus der gebündelten Inter. |
| 3 | Ebenenbereich mit Auge, Namenszeile, Werkzeugleiste und ruhigen Feldern | Als Zeilenform übernommen: Auge links, Name, Maskenschalter rechts, Plus/Minus im Kopf. Keine erfundenen Filterfunktionen. |
| 4 | Fehlerbild: „Pfade & Ebenen“, Zähler von der Scrollleiste angeschnitten | Repariert: scrollende Spalten reservieren 14 px für die Leiste. |
| 5 | Fehlerbild: Startfenster, Texte verschoben, englischer Hinweis | Repariert: Leerhinweis und Dateihinweis sitzen direkt unter dem Raster, der Hinweis ist übersetzt. |
| 6 | Fehlerbild: Kategoriezeile mit falschem/fehlendem Icon | Repariert: eigene Zeichen für Buchstaben, Zahlen, Trenner, Satzzeichen, Symbole und Marken. |
| 7 | Fehlerbild: Inspector, Text und Icons zu nah am Rand, teils ohne Icon | Repariert: breiterer Inspector, 14-px-Reserve, Icons für Konturen/Punkte/Komponenten/Ebenen. |

## Umsetzung

### Seitenleiste

- Suche als Kapsel mit Lupe und Löschknopf.
- Abschnitt **Kategorien** mit „Alle Runen“ und je einer Zeile pro Kategorie.
- Jede Zeile: Chevron, Kategoriezeichen, lokalisierter Name, Zähler.
- Chevron öffnet die Schriftsysteme dieser Kategorie; ein Klick auf die Zeile
  filtert.
- Abschnitt **Sprachen** mit einem Vertreterzeichen je Schriftsystem
  (`A`, `Ω`, `Я`, `¶`) und Zähler; Chevron öffnet die Kategorien dieses
  Schriftsystems.
- **Master** bleibt ausschließlich in Runes sichtbar; die Zeile schaltet den
  aktiven Schnitt.
- Offene Zeilen liegen in `FontViewState::expanded`, sind also an die Sitzung
  gebunden und werden nicht in `.runes` geschrieben.

### Buchstabenraster

- Jede Rune erhält eine Kachel (`grid_tile`) mit 10-px-Radius.
- Gezeichnete Runen werden schwarz gezeichnet, ungezeichnete als hellgraue
  Geisterbuchstaben. Die Geistergröße folgt der Kachel, nicht dem Em.
- Zeichenquelle ist `Rune::unicode`; ohne Unicode dient der erste Buchstabe des
  Namens. Die Darstellung nutzt die gebündelte Inter (Latein, Griechisch,
  Kyrillisch) — keine Systemschrift, keine Lizenzfrage.
- Kopfzeile nennt den Filter („Buchstaben, Lateinisch“) und die Anzahl.
- Fußzeile: Minus/Plus, „N ausgewählt · X von Y Glyphen“, eigener kompakter
  Zoomregler (3 px Spur, 13 px Knopf), Speicherzustand rechts.
- Die Spalte reserviert Platz für die immer sichtbare Scrollleiste.

### Inspector und Ebenen

- Inspectorbreite 304 px (Font View) bzw. 312 px (Edit View).
- Jede scrollende Spalte setzt `set_max_width(available - 14)`; damit enden
  Zähler und Schalter vor der Leiste.
- „Pfade & Ebenen“ zeigt Icons vor Konturen, Punkten, Komponenten und Ebenen.
- Ebenenzeile: Auge (Sichtbarkeit, undo-fähig), Name, Maskenschalter rechts.
  Der aktive Schnitt ist eine graue Zeile, nicht grün — Grün bleibt der
  Auswahl vorbehalten.
- Sichtbarkeit ist ein Dokumentmerkmal: `Document::set_layer_visible` legt einen
  Undo-Schritt an und markiert das Dokument als geändert.

### Icons

- Neue Monoline-Zeichen `CategoryLetter`, `CategoryFigures`,
  `CategorySeparator`, `CategoryPunctuation`, `CategorySymbol`,
  `CategoryMark`; `CategoryOther` nutzt den Punkt.
- `EyeOff` für ausgeblendete Ebenen.
- `Rotate` neu gezeichnet: längerer Bogen, sauberer Pfeilkopf, Mittelpunkt.
- `Hand` neu gezeichnet: klare Handfläche, vier Finger, Daumen.

## Schriftsysteme, Kategorien und Schnitte

- **Kategorien:** Buchstabe, Zahl, Trenner, Satzzeichen, Symbol, Marke,
  Sonstige — vollständig im Modell, im Inspector wählbar und in der Sidebar
  filterbar.
- **Schriftsysteme:** Latein, Griechisch, Kyrillisch und Gemeinsam. Sie kommen
  über die Runensätze (Basic Latin, Latin-1, Latin Extended-A, Greek,
  Cyrillic, Punctuation, Symbols, Arrows, Math, Geometric, Emoji) ins Dokument.
  Arabisch, Chinesisch und Devanagari sind **nicht** implementiert und werden
  deshalb auch nicht als leere Filter angeboten.
- **Schnitte:** Master sind vollständig vorhanden (Font Info → Master,
  Duplizieren, Reihenfolge, Interpolation, variable Achsen). Die Sidebar zeigt
  sie als Master-Liste.

## Tests

- `filter_titles_name_both_axes`
- `ghost_glyphs_prefer_the_encoded_character`
- `scrolling_content_keeps_clear_of_the_bar`
- `every_category_uses_a_distinct_row_icon`
- `sidebar_outline_nests_categories_and_scripts`
- `layer_eye_toggles_visibility_and_is_undoable`
- `font_view_selects_filters_switches_views_and_zooms` (an die neuen
  Sidebar-Schlüssel angepasst)

## Grenzen

- Die Geisterglyphen decken die Zeichen ab, die Inter mitbringt. Für Runen
  außerhalb dieser Abdeckung erscheint der erste Namensbuchstabe.
- Die Sidebar listet nur vorhandene Schriftsysteme. Weitere Skripte brauchen
  zuerst Runensätze und eine passende Geisterschrift.
- Der große Icon-Durchgang bleibt, wie gewünscht, einem eigenen Turn
  vorbehalten; in dieser Phase wurden nur die genannten Zeichen ersetzt.
