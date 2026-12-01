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
`docs/font-grid-v3.png`, `docs/layers-v3.png`, `docs/dialogs-about-v2.png`.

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

## Release-Asset

- Datei: `dist/Runes-Setup-0.8.0.exe`
- Größe: **5.766.731 Bytes**
- Produktversion: **0.8.0**
- Dateiversion: **0.8.0.0**
- SHA-256:
  `2d12e075139736780e6b47ae8561d39656a45eccb069c9bc713409e49d08444b`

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
