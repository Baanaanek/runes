# Runes

Runes ist ein Font-Editor für Windows, geschrieben in Rust. Er ist als
langfristig plattformübergreifendes Projekt angelegt: Die einzige
Windows-spezifische Stelle ist das Laden der UI-Schrift und die native
Dateiauswahl; Grafik, Layout und Geometrie sind plattformneutral.

> **Status: Phase 1.** Der Kern (Dokumentformat, Font View, Edit View,
> Zeichenwerkzeuge, Ebenen, Undo, SVG-Export) ist implementiert und getestet.
> Der Funktionsumfang der Projektplanung wird schrittweise ergänzt — siehe
> [Roadmap](#roadmap).

![Font View](docs/screenshot-font.png)
![Edit View](docs/screenshot-edit.png)

## Starten

```bash
cargo run            # startet Runes
cargo test           # 33 Unit-Tests
cargo build --release
```

Voraussetzung ist eine Rust-Toolchain (stable). Das Projekt baut auf Windows
mit dem GNU- wie mit dem MSVC-Host; unter Debian genügen die üblichen
`libx11`/`libxkbcommon`-Pakete, sobald die Plattform freigeschaltet wird.

Beim ersten Start legt Runes eine Beispieldatei `Runes Sans.runes` im
Benutzerprofil an und zeigt sie im Startfenster.

## Funktionen (Phase 1)

**Dokumente**
- `.runes`-Dateiprojekt (JSON, versioniert, atomar gespeichert) mit Font-,
  Master-, Rune-, Ebenen- und Kerning-Daten.
- Startfenster mit Vorschau der zuletzt geöffneten Dateien.
- Neu aus Rune-Sets (Basic Latin, Latin-1, Latin Extended-A, Greek, Cyrillic,
  Punctuation, Symbols, Arrows, Math, Geometric Shapes, Emoji), Suche und
  Mehrfachauswahl.
- Sichern, Sichern unter, Öffnen, Zuletzt geöffnet, ungespeicherte Änderungen
  werden beim Beenden abgefragt.

**Font View**
- Glyphenraster mit echten Outlines (kubische Bézierkurven, Komponenten,
  Konturzähler), Unicode- und Namensbeschriftung, Farbmarkierungen, Lock-Symbol.
- Filter nach Kategorie und Script, Volltextsuche über Name, Unicode und Tags.
- Grid- und Listenansicht, Zoom, Mehrfachauswahl, Duplizieren, Löschen.
- Inspector: Name, Unicode, Breite, LSB, Kerning-Gruppen, Kategorie, Farbe,
  Kontur-/Punktestatistik.

**Edit View**
- Metrik-Canvas mit Grundlinie, Ascender, Cap Height, x-Height, Descender,
  Seitenabständen, Raster, Hilfslinien und Zoom/Pan.
- Werkzeuge: Auswahl (Knoten, Griffe, Rahmenauswahl), Stift, Bleistift,
  Rechteck/Ellipse, Drehen, Skalieren, Messen, Zoom, Hand.
- Knoten- und Griffbearbeitung, glatte und eckige Knoten, Richtungspfeil,
  Anker, Nudge per Pfeiltasten (Shift ×10, Ctrl ×100).
- Ebenen: Masterebenen, Backup-Ebenen anlegen/entfernen, Ebenenwechsel.
- Tabs für mehrere Runen, Undo/Redo (pro Dokument), Tidy up, Pfadrichtung,
  Pfade schließen/umdrehen.
- Live-Vorschau im Inspector.

**Export**
- Glyphen als SVG mit echter Kurvengeometrie (`fill-rule="evenodd"`).

**Bedienung**
- Menüleiste, kontextsensitive Aktionen, Tastenkürzel (Windows: Ctrl statt Cmd),
  Tooltips, eigene Vektor-Icons und ein warmes, reduziertes Erscheinungsbild.

## Tastenkürzel (Auswahl)

| Aktion | Kürzel |
|---|---|
| Neu / Öffnen / Sichern / Sichern unter | Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+Shift+S |
| Undo / Redo | Ctrl+Z / Ctrl+Shift+Z |
| Alles auswählen / Löschen | Ctrl+A / Entf |
| Font View | Ctrl+1 |
| Nächster Tab / Tab schließen | Ctrl+Tab / Ctrl+W |
| Zoom | Ctrl++ / Ctrl+- / Ctrl+0 |
| Werkzeuge | V · P · B · R · O · T · S · M · Z · H |
| Knoten verschieben | Pfeiltasten (Shift ×10, Ctrl ×100) |

## Projektstruktur

```
src/model.rs      Datenmodell (Font, Master, Rune, Layer, Path, Affine)
src/document.rs   Dokument, Undo/Redo, Datei-I/O, Rune-Operationen
src/glyphsets.rs  Eingebaute Rune-Sets und Unicode-Namen
src/render.rs     Flattening, Konturzähler, Non-Zero-Scanline-Füllung
src/export.rs     SVG-Export
src/theme.rs      Farben, Typografie, Icons-Grundlage, App-Icon
src/icons.rs      Vektor-Icons (24×24-Designraster)
src/ui/           Startfenster, Font View, Edit View, Inspector, Dialoge
docs/             Dateiformat-Spezifikation
```

## Das `.runes`-Format

Eine `.runes`-Datei ist ein UTF-8-JSON-Dokument mit fester Wurzel:

```json
{
  "format": "runes-document",
  "formatVersion": 1,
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
2. **Phase 2 — Professionelles Zeichnen:** Anker-Editor, Komponenten anlegen
   und auflösen, Masken, Boolesche Operationen, Remove Overlap, Extrempunkte,
   Fit Curve, Pfadrichtungs-Assistent, Hintergrundbilder, Messhilfslinien.
3. **Phase 3 — Metriken & Kerning:** Kerning-Fenster mit Gruppen und Ausnahmen,
   Metrik-Schlüssel, automatische Ausrichtung, vertikale Metriken.
4. **Phase 4 — Fonts:** Font Info (Exports, Features, Custom Parameters),
   Master-Verwaltung, Interpolation und Variable Fonts, OpenType-Export
   (CFF/TTF), UFO-Import/-Export.
5. **Phase 5 — Erweitert:** OpenType-Feature-Editor, Hinting, Farbschriften,
   Python-Skripte, Plugin-Manager, Debian-Build.

## Lizenz

MIT — siehe [LICENSE](LICENSE).
