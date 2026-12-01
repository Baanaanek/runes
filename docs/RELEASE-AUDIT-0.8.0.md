# Release-Audit 0.8.0 — Phase 13

Stand: 1. Dezember 2026

## Umfang

Release-Prüfung des vollständigen Icon-Durchgangs: zentrales Set, alle
UI-Fundstellen, Regressionstests, gerenderte Release-EXE und Windows-Setup.

## Automatische Prüfungen

| Prüfung | Ergebnis |
| --- | --- |
| `cargo test` | **233 Lib-Tests + 1 Beispiel + 4 UI-Design = 238 Tests**, 0 fehlgeschlagen, 0 Warnungen |
| `cargo build --release` | erfolgreich, 0 Warnungen |
| `cargo test --release release_audit_full_journey_survives_restart_and_exports` | 1 bestanden, 0 fehlgeschlagen |
| Icon-Enum/`Icon::ALL` | 91 Einträge, jeder genau einmal, keine doppelten Namen |
| Icon-Rendering | alle 91 Icons bei 9, 13, 22, 30 und 48 px ohne Panik gerendert |
| Semantik | Werkzeuge, Kategorien, Schriftsystem-Marken, Ebenenarten und Inspector-Abschnitte auf Eindeutigkeit geprüft |
| Aufrufstellen | Save/FontFile, ZoomIn/Out/Fit, Duplicate, SelectAll/Deselect, Home, Book, Keyboard, Component, StartNode, Decompose, ClosePath, Palette und die Werkzeugleiste in den Quellen geprüft |
| Ausschneiden | Menü „Ausschneiden“ füllt die Zwischenablage und entfernt die Auswahl |

## Gerenderte Ansichten

Mit `RUNES_VIEW` aus der Release-EXE gerendert und angesehen:

- Startfenster (`start`)
- leeres Raster (`empty-font`) und Raster mit gezeichneten Runen (`font`)
- Edit View (`edit`) mit Werkzeugkapsel
- Pfade & Ebenen, Inspector und Hinting (`hints`)
- Farbschicht (`color-layer`)
- Datei-, Bearbeiten-, Ansicht-, Rune-, Ebene-, Pfad-, Fenster- und
  Hilfe-Menü (`file-menu` bzw. `RUNES_MENU=…`)
- Font Info (Schrift, Master, Features), Neues Dokument, Export
- Dateifehler (`file-error`), Einstellungen, Tastenkürzel, Handbuch,
  Über Runes, Plug-ins
- vollständiges Icon-Prüfblatt (`icons`), 91 Zeichen bei 30 px

Dokumentationsbilder: `docs/icons-v1.png`, `docs/screenshot-start.png`,
`docs/font-grid-v3.png`, `docs/layers-v3.png`, `docs/color-layer.png`,
`docs/file-menu-v2.png`, `docs/dialogs-about-v2.png`. Nach den sechs
Korrekturen wurden Icon-Blatt, Raster, Farbschicht, Datei-Menü, Ansicht-Menü,
Ebenen-Menü und Edit View erneut aus der Release-EXE gerendert und angesehen.

## Befunde und Behebungen

1. **Zu kleine Plus/Minus-Zeichen in der Lupe** — ZoomIn/ZoomOut waren bei
   Menügröße nicht unterscheidbar. Symbole vergrößert.
2. **Scale ohne lesbare Richtung** — zwei überlappende Quadrate wirkten wie
   Duplicate. Jetzt zwei Eckklammern mit diagonalem Doppelpfeil.
3. **Settings wirkte wie eine Sonne** — durch drei Regler ersetzt.
4. **Master wirkte wie ein Kettenglied** — durch eine Rautenmarke mit
   Mittelpunkt ersetzt; Ebenenzeile trägt zusätzlich wieder den Text
   „Master“/„Sicherung“/„Farbe“ usw.
5. **Boolesche Icons zu schwer und zu ähnlich** — Konturen bleiben monolin,
   Ergebnisflächen sind nur noch zu 36 % gedeckt; Union/Subtract/Exclude
   tragen zusätzlich Plus/Minus/X, Intersect die gedeckte Linse.
6. **Falsches Warn-Icon** — der Dateifehlerdialog nutzte Info; jetzt Warning.
7. **Doppelte Duplicate-Belegung** — Masterverwaltung und
   Instanzverwaltung nutzen jetzt Duplicate statt Layers.
8. **Ausschneiden kopierte nur** — eigener `Action::Cut` ergänzt; nur bei
   aktiver Rasterauswahl aktiv.
9. **Neun ungenutzte/falsche Zeichen** — `Eraser` und `Align` entfernt,
   `Text`, `Hash`, `Sidebearing` und `Palette` an die Inspector-Felder
   verdrahtet, übrige durch passende Aktionen ersetzt.
10. **Kerning bei Menügröße unlesbar** — die beiden nach innen zeigenden
    Winkel trafen sich in der Mitte und wirkten wie `|x|`. Ersetzt durch zwei
    Stämme mit einem klaren Doppelpfeil dazwischen.
11. **Kategorie-Feld mit Raster-Symbol** — das Feld neben „Kategorie“ nutzte
    `Grid`, obwohl Grid für Raster/Glyphen steht. Jetzt `Tag`, passend zur
    Kategorie als Einordnung.
12. **Komponentenzähler mit Vereinigen-Symbol** — die Zeile „Komponenten“
    nutzte `BooleanUnion`. Jetzt `Component`, das auch das Rune-Menü und die
    Alternativ-Ebene verwenden.
13. **Füllung ohne Feld-Icon** — die Farbebene zeigte „Füllung“ als reinen
    Text. Jetzt mit `Palette`, wie die Farbzeile der Rune.
14. **Font Info teilte Info mit Über Runes** — beide Menüeinträge nutzten
    `Info`. Font Info nutzt jetzt `FontFile`; `Info` bleibt für „Über Runes“
    und die Startfenster-Infoleiste.
15. **Sicherungsebene wirkte wie ein Funke** — das Ebenen-Symbol ist bei
    20 px mehrdeutig. „Sicherungsebene hinzufügen“ nutzt jetzt `Duplicate`,
    weil die Aktion die aktuelle Ebene dupliziert.

## Release-Asset

- Datei: `dist/Runes-Setup-0.8.0.exe`
- Größe: **5.766.689 Bytes**
- Produktversion: **0.8.0**
- Dateiversion: **0.8.0.0**
- SHA-256:
  `b3fc4fa29271d59e2d89437fb8a00f66cec50bd17bdba464cd371bff029d945e`

Der Hash wird nach dem GitHub-Upload erneut aus dem heruntergeladenen Asset
gebildet und muss identisch sein.

## Grenzen

- Automatische Tests prüfen Struktur, Zuordnung und panikfreies Rendern in
  fünf Größen; sie ersetzen keine Pixelprüfung jeder Windows-DPI-Stufe.
- Die Sichtprüfung erfolgte an gerenderten Release-Screenshots, nicht an
  manuell durchgeklickten Hover-/Fokus-Zuständen.
- Das `.runes`-Format bleibt bei Version 4; Phase 13 ändert nur Darstellung.
- Offene Fragen zu Master-, Satzzeichen- und Farbebenen-Symbol sowie zu
  Textaktionen ohne Icon stehen in `docs/PHASE-13-ICONS.md`.
