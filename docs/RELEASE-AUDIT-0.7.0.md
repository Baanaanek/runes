# Release-Audit 0.7.0

Stand: 1. Dezember 2026
Geprüfter Ausgangspunkt: Runes 0.6.1 (Release `v0.6.1`, Commit `9713a663`)

## Ziel

Phase 12 sollte die Oberfläche an die Anmutung von Glyphs 4 annähern und dabei
die gemeldeten Fehler beseitigen:

- linke Seitenleiste mit Kategorien, Schriftsystemen und Chevrons,
- Buchstabenraster mit hellgrauen Geisterbuchstaben,
- Ebenenbereich wie in der Referenz,
- keine angeschnittenen Zähler an der Scrollleiste,
- korrekte Texte im Startfenster,
- vollständige, korrekt verteilte Kategorie-Icons,
- bessere Dreh- und Hand-Icons,
- mehr Abstand und Icons im rechten Inspector.

## Prüfschritte

- `cargo check --all-targets` (nach jeder größeren Änderung)
- `cargo test` — 224 Lib-Tests, 1 Beispieltest, 4 UI-Design-Tests, 0 Fehler,
  0 Warnungen
- `cargo build --release` — 0 Fehler, 0 Warnungen
- Start der Release-EXE mit `RUNES_SCREENSHOT` für:
  - Startfenster (`RUNES_VIEW=start`)
  - Font View mit leerem Basis-Latein (`RUNES_VIEW=empty-font`)
  - Font View mit gezeichneten Runen (`RUNES_VIEW=font`)
  - Edit View (`RUNES_VIEW=edit`)
  - Ebenen-/Hinting-Bereich (`RUNES_VIEW=hints`)
  - Über-Dialog (`RUNES_VIEW=about`)
- Sichtprüfung der erzeugten PNGs: Abstände, Chevrons, Zähler, Geisterglyphen,
  Zoomregler, Ebenenzeile, Scrollleisten.

Eine OS-weite Maus-/Tastatursteuerung wurde nicht verwendet. Geklickt wurde
über die echte egui-Eingabepipeline der Interaktionstests; die Release-Bilder
wurden visuell geprüft, aber nicht Klick für Klick durchgespielt.

## Befunde und Reparaturen während der Phase

### 1. Scrollleiste schnitt Zähler in „Pfade & Ebenen“ an

**Befund:** Die rechte Spalte malte ihre Werte bis an den Rand; die immer
sichtbare Scrollleiste lag darüber.

**Reparatur:** `fontview::content_width` reserviert 14 px; Font-Inspector,
Edit-Inspector und Mehrfachauswahl setzen diese Breite. Zusätzlich wuchs der
Inspector auf 304/312 px. Regression:
`scrolling_content_keeps_clear_of_the_bar`.

### 2. Kategorie-Icons waren falsch verteilt oder fehlten

**Befund:** Buchstaben, Zahlen, Trenner und Satzzeichen teilten sich
Platzhalter (Text, Punkt, Minus); Marken und Sonstige hatten kein eigenes
Zeichen.

**Reparatur:** Sechs eigene Monoline-Zeichen (`CategoryLetter`,
`CategoryFigures`, `CategorySeparator`, `CategoryPunctuation`,
`CategorySymbol`, `CategoryMark`). Regression:
`every_category_uses_a_distinct_row_icon`.

### 3. Ebenen-Auge war unsichtbar

**Befund:** Das Auge wurde vor der Zeilenfüllung gezeichnet und von der
Auswahlfläche überdeckt; ein Klick auf das Auge schaltete nichts.

**Reparatur:** Das Auge wird nach der Fläche gezeichnet; der Klick wird über
die Augenfläche ausgewertet. `Document::set_layer_visible` legt einen
Undo-Schritt an. Regression:
`layer_eye_toggles_visibility_and_is_undoable`.

### 4. Standard-Zoomregler wirkte wie ein großes Eingabefeld

**Befund:** egui zeichnete im Raster-Fuß eine breite weiße Fläche mit großem
Knopf; das passte nicht zur ruhigen Fußzeile.

**Reparatur:** Eigener Regler mit 3-px-Spur, grünem Fortschritt und 13-px-Knopf.

### 5. Startfenster-Texte standen an falscher Stelle

**Befund:** Der Leerhinweis war über die gesamte Breite zentriert und der
Dateihinweis weit darunter; der englische Satz aus 0.6.0 war bereits durch
`START_HINT` ersetzt, die Position blieb jedoch unruhig.

**Reparatur:** Beide Hinweise stehen jetzt linksbündig direkt unter dem
Dokumentraster; der Leerhinweis ist lokalisiert
(`No recently used documents`).

### 6. Seitenleisten-Chevrons und Zähler waren zu eng

**Befund:** Chevron, Kategoriezeichen und Text überlappten; der Zähler der
aktiven Zeile war grün auf grün.

**Reparatur:** Feste Spalten (Chevron 9, Zeichen 29, Text 41), Zähler nur bei
inaktiven Zeilen, Kinderzeilen eingerückt. Die Sidebar hat jetzt die
Abschnittsfolge Kategorien → Alle Runen/Kategorien → Sprachen → Master.

## Tests, die diese Phase absichern

- `filter_titles_name_both_axes`
- `ghost_glyphs_prefer_the_encoded_character`
- `scrolling_content_keeps_clear_of_the_bar`
- `every_category_uses_a_distinct_row_icon`
- `sidebar_outline_nests_categories_and_scripts`
- `layer_eye_toggles_visibility_and_is_undoable`
- `font_view_selects_filters_switches_views_and_zooms`
- bestehende Rundlauf-, Undo-, Speicher- und Exporttests unverändert grün

## Grenzen

- **Schriftsysteme:** Latein, Griechisch, Kyrillisch und Gemeinsam sind
  vorhanden. Arabisch, Chinesisch und Devanagari sind nicht implementiert und
  werden nicht als leere Filter vorgetäuscht.
- **Geisterglyphen:** Die Abdeckung entspricht der gebündelten Inter. Für
  Zeichen außerhalb dieser Abdeckung erscheint der erste Namensbuchstabe.
- **Icons:** Der vollständige Icon-Durchgang bleibt einem eigenen Turn
  vorbehalten; ersetzt wurden nur Kategoriezeichen, Auge, Drehen und Hand.
- **Visuelle Prüfung:** erfolgt über gerenderte Release-PNGs, nicht über einen
  manuellen Klicktest aller Zustände.
- **`.runes`:** Format bleibt Version 4; die Sidebar-Aufklappzustände sind
  Sitzungszustand und werden nicht gespeichert.

## Release

- Version 0.7.0 in `Cargo.toml` und `installer/runes.iss`
- `dist/Runes-Setup-0.7.0.exe`
- Tag `v0.7.0`, GitHub-Release mit Setup-Asset
- Asset nach dem Upload erneut heruntergeladen, SHA-256 verglichen und die
  Dateiversion geprüft
