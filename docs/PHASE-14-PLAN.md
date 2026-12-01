# Phase 14 — Handbuch, Zeichenabdeckung und Produktionslücken

Stand: 1. Dezember 2026 · Version 0.8.0

Diese Phase sammelt die Befunde aus dem Vergleich mit dem
[Glyphs-Handbuch](https://handbook.glyphsapp.com/en/Glyphs%20Handbook.pdf). Sie
dient als Anhaltspunkt für Erklärweise und Funktionsumfang; es wurde kein Text,
kein Asset und kein Icon übernommen.

## In dieser Phase bereits umgesetzt

### Handbuch

- Zwei getrennte, kapitelweise gegliederte Anleitungen: **Runes** mit 51
  Schritten in acht Kapiteln und **Runes Lite** mit 13 Schritten in sechs
  Kapiteln (zusammen 64 Schritte).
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
- **Alternative Werkzeuge:** Rechtsklick auf ein Werkzeug der Kapsel öffnet
  verwandte Werkzeuge (Stift ↔ Bleistift, Rechteck ↔ Ellipse, Drehen ↔
  Skalieren, Anker ↔ Hilfslinien, Zoom ↔ Hand, Auswahl ↔ Messen).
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

## Offene Zeichenabdeckung

Die eingebauten Rune-Sets decken derzeit Basic Latin, Latin-1, Latin
Extended-A, Griechisch, Kyrillisch und einige gemeinsame Zeichen ab. Für viele
lateinisch geschriebene Sprachen fehlen damit Buchstaben, Akzente und
kombinierende Zeichen. Diese Sets müssen ergänzt werden, jeweils mit
Unicode-Namen, Kategorie und Schriftsystem:

| Set | Bereich | Beispiele / Zweck |
| --- | --- | --- |
| Latin Extended-B | U+0180–U+024F | Ɓ Ƈ Ɗ Ǝ Ƒ Ɠ Ɨ Ƙ Ɵ Ƥ Ʀ Ƨ Ƭ Ʈ Ʊ Ʋ Ƴ Ƶ, Afrika- und Sonderbuchstaben |
| Latin Extended Additional | U+1E00–U+1EFF | Vietnamesisch (Ạ ả ấ ầ ẩ ẫ ậ ắ ằ …), zusätzliche Punkt- und Zirkumflexformen |
| Latin Extended-C | U+2C60–U+2C7F | Ⱡ ⱡ Ɫ Ᵽ Ɽ ⱥ ⱦ, Lautschrift-Ergänzungen |
| Latin Extended-D | U+A720–U+A7FF | ẞ? (U+1E9E liegt in Extended Additional), Ꜣ ꜣ, mittelalterliche und afrikanische Zeichen |
| Latin Extended-E | U+AB30–U+AB6F | ꭐ ꭑ, deutsche Dialekt- und Lautschriftzeichen |
| IPA Extensions | U+0250–U+02AF | ɑ ɓ ɔ ə ɛ ɜ ɡ ɪ ʃ ʊ ʌ ʒ |
| Spacing Modifier Letters | U+02B0–U+02FF | ʰ ʲ ʳ ʷ, Lautschrift und Hochstellung |
| Combining Diacritical Marks | U+0300–U+036F | Kombinierende Akzente, Hatschek, Zirkumflex, Tilde, Punkt, Zungen- und Nasalzeichen |
| Greek Extended | U+1F00–U+1FFF | Polytonisches Griechisch (ἀ ἁ ἂ ἃ …) |
| Cyrillic Supplement | U+0500–U+052F | Ergänzende kyrillische Buchstaben |
| Vietnamese | Zusammenstellung | Alle sechs Töne auf Vokalträgern, nicht nur Einzelakzente |

Zusätzlich nötig:

- **Kategorie „Mark“** muss kombinierende Zeichen aus den Latin-Sets aufnehmen
  und im Raster als Marke filtern, statt sie als Letter zu führen.
- **Automatische Zuordnung** von Kategorie und Schriftsystem anhand des
  Unicode-Bereichs beim Import und beim Anlegen neuer Runen.
- **Unterkategorien** nach Glyphs-Vorbild: Ligatur, Small Cap, Oldstyle
  Figure, Tabular Figure, Fraction, Superior/Inferior, Alternate, Ornament,
  Swash und ähnliche. Das Modell kennt derzeit nur die sieben Hauptkategorien.
- **Weitere Filter:** Fall (uppercase/lowercase), Exportstatus, Tag,
  Masterebenen-Status und „nur gezeichnete Runen“.
- **Mehrere Unicode-Werte** pro Rune sowie alternative Namen.

## Funktionslücken gegenüber dem Glyphs-Handbuch

Die folgende Liste ist bewusst als Roadmap organisiert, nicht als Behauptung,
dass diese Funktionen bereits existieren. Priorität A bedeutet „für
professionelle Produktion früh nötig“, B „wichtig, aber nachrangig“, C
„Komfort“.

### A — Zeichnen und Komponenten

1. **Smart Components** (intelligente Komponenten): Komponenten, die ihre Form
   an den Kontext anpassen, etwa ein Akzent, der über unterschiedlich breiten
   Buchstaben sitzt.
2. **Corner Components und Cap Components**: wiederverwendbare Eck- und
   Kappenformen, die an Pfadenden und Ecken eingesetzt werden.
3. **Bracket Layers**: Alternativformen pro Rune für bestimmte
   Achsenbereiche, automatisch beim Variablen-Export ausgewählt.
4. **Brace Layers**: Zwischenebenen für die Interpolation, die nur an einer
   bestimmten Position im Designraum wirken.
5. **Kompatibilitätsansicht**: Master nebeneinander legen und inkompatible
   Knoten, Komponenten und Anker markieren, bevor die Interpolation abbricht.
6. **Filter**: Versatz, Ecken abrunden, Transformieren, Pfade vereinfachen und
   weitere nicht-destruktive Filter mit Vorschau.
7. **Pixel-Vorschau/Pixel-Werkzeug**: Rastervorschau für Bildschirmschriften
   und ein Werkzeug zum Setzen von Pixeln.

### A — Metriken und OpenType

8. **Ausrichtungszonen** (Alignment Zones) für Ober-, Versal-, x- und
   Unterlänge sowie **Stem-Ausrichtungszonen** zusätzlich zum manuellen
   TrueType-Hinting.
9. **Automatische Feature-Erzeugung**: `kern`, `liga`, `calt`, `mark`,
   `mkmk`, `ss01` usw. aus Glyphen-, Anker- und Kerning-Daten generieren,
   statt nur handgeschriebenen Code zu übernehmen.
10. **Anker-Ausrichtung** beim Rendern und Export: Marken automatisch an die
    passende BasisRune setzen, mit Grund- und Mark-Ankern.
11. **Erweiterte Kerning-Modi**: links/rechts, Ausnahmen pro Master,
    Import/Export von Kerning aus UFO und `.glyphs`.
12. **Instanz-Export**: benannte Instanzen direkt als statische Schriften
    exportieren, inklusive `STAT`- und `avar`-Tabelle.

### B — Schriftproduktion

13. **WOFF- und WOFF2-Export** (im README früher fälschlich als vorhanden
    beschrieben; im Code gibt es keinen WOFF-Schreiber). EOT bleibt außen vor.
14. **`STAT`-Tabelle** und vollständige Achsen-Metadaten für variable
    Schriften.
15. **Mehrere Farbpaletten** und eine Palette-Bearbeitung im Inspector, statt
    acht fester Farben.
16. **`COLR`-v1-Unterstützung** mit Farbschichten und Malgruppen.
17. **`GSUB`-Positionierung** (`GPOS`) für Kerning im Export, statt Kerning
    nur im Projekt und in UFO zu speichern.
18. **Weitere Importformate**: `.glyphs`, DesignSpace, SVG-Fonts; aktuell
    werden OpenType, TTC und UFO gelesen.

### B — Dokument und Oberfläche

19. **Glyphen-Notizen und Glyphen-Tags** zusätzlich zu den reinen
    Farbmarkierungen; Notizen pro Rune und pro Ebene.
20. **Export-Flags pro Rune** (nicht exportieren, nur als Komponente
    verwenden) und eine Produktionsnamen-Spalte.
21. **Historie als Liste** mit benannten Schritten und Sprung zu einem Stand,
    statt nur Undo/Redo.
22. **Textvorschau/Proofing**: Beispieltexte, Wortabstände und
    Wasserfall-Ansicht direkt im Font View.
23. **Durchsuchbares Handbuch** mit Stichwortsuche und Direktsprung aus einem
    Dialog in das passende Kapitel.
24. **Lokalisierte Anzeigenamen im Raster:** freundliche Namen wie
    „Leerzeichen“ oder „Umlaut A“ neben dem technischen Glyphennamen. Der
    technische Name bleibt unverändert, weil er in die Schrift geschrieben
    wird; heute zeigt das Raster ausschließlich diesen technischen Namen.
25. **Sprachvorauswahl im Neuen Dokument:** Für Deutsch könnte Latin-1
    automatisch mitgewählt werden, damit ß, Umlaute und Akzente nicht fehlen.
26. **Dunkler Modus** auf Basis derselben Design-Tokens; die Palette ist
    derzeit bewusst fest hell.
27. **Automatische Speicherung/Wiederherstellung** nach einem Absturz.

### C — Komfort

28. **Favoriten und zuletzt verwendete Werkzeuge** in der Werkzeugkapsel.
29. **Anpassbare Tastenkürzel** und Belegungsschemata.
30. **Mehrsprachige Oberfläche** über Deutsch/Englisch hinaus.
31. **Plug-in-API mit UI-Erweiterungen** statt nur Datei-Ein-/Ausgabe.
32. **Linux-Desktop-Unterstützung** (Debian-Paket existiert, ist aber nicht
    als unterstütztes Ziel getestet).

## Vorgeschlagene Reihenfolge

1. **14.1 Zeichenabdeckung:** die oben genannten Latin-/IPA-/Greek-/Cyrillic-
   Sets, Kategorie „Mark“, automatische Skript-/Kategorie-Zuordnung und
   Unterkategorien. Das ist die Voraussetzung dafür, dass Runes tatsächlich
   mehrere lateinisch geschriebene Sprachen vollständig abbilden kann.
2. **14.2 Kompatibilität und Komponenten:** Kompatibilitätsansicht, Anker-
   Ausrichtung, Smart/Cap/Corner Components.
3. **14.3 OpenType-Produktion:** GPOS-Kerning, automatische Feature-Erzeugung,
   Ausrichtungszonen, `STAT`/`avar`, WOFF/WOFF2.
4. **14.4 Oberfläche und Komfort:** Proofing, Historienliste, Glyphen-Notizen,
   dunkler Modus, durchsuchbares Handbuch.

Jeder Schritt bleibt einzeln testbar und erhält Regressionstests über die
echte egui-Eingabe, wie in den Phasen 1–13. Das `.runes`-Format bleibt bei
Version 4, solange keine neuen persistierten Felder nötig sind; neue Felder
werden mit Defaults migrationssicher ergänzt.
