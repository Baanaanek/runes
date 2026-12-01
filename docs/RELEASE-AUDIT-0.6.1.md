# Release-Audit 0.6.1

Stand: 1. Dezember 2026  
Geprüfter Ausgangspunkt: Runes 0.6.0 (Release `v0.6.0`, Commit `bbd2df4`)

## Ziel und Vorgehen

Der ausgelieferte Release-Build wurde als zusammenhängender Anwenderweg geprüft:
Startfenster → neues Dokument aus einem Runensatz → Rune anlegen → Rechteck
zeichnen → Knoten bearbeiten → Undo/Redo → als `.runes` speichern → Anwendung
beenden → neue Anwendungssitzung → Projekt laden → Modell vergleichen →
TTF exportieren → Export unabhängig mit `ttf-parser` öffnen und Metriken prüfen.

Die Bedienung läuft über dieselbe egui-Eingabepipeline wie im Release
(`RawInput` mit echten Pointer- und Tastaturereignissen, dieselben Widget-Hits,
dieselben Dialoge und Dateipfade). Zusätzlich wurde die gebaute
`target/release/runes.exe` gestartet und gerendert, um Startfenster, Editor und
Über-Dialog des Release-Builds visuell zu prüfen. Eine OS-weite Steuerung von
Maus und Tastatur wurde bewusst nicht verwendet; die Automatisierung ersetzt
keine echte Sichtprüfung durch einen Menschen.

## Ausgeführte Prüfungen

- `cargo test` (vollständige Suite, inklusive aller UI-Interaktionstests)
- `cargo test --release release_audit_full_journey_survives_restart_and_exports`
- `cargo build --release`
- Start der gebauten `runes.exe` mit `RUNES_SCREENSHOT` für Start-, Editor- und
  Über-Ansicht; Prüfung der erzeugten PNGs
- Export des im Test erzeugten Projekts als TTF und erneutes Parsen mit
  `ttf-parser` (Units per Em, cmap-Eintrag für `A`, Vorwärtsbreite)

## Befunde und Reparaturen

### 1. Datenverlust: Neu, Neu aus Runensätzen, Schließen und Importe

**Befund:** `Datei → Neu`, `Datei → Neu aus Runensätzen`,
`Datei → Dokument schließen` (`Strg+Umschalt+W`) sowie OpenType-/UFO-Importe
ersetzten oder schlossen ein geändertes Dokument, ohne die vorhandene
Unsaved-Abfrage zu verwenden. Nur Öffnen und Beenden waren geschützt.

**Reparatur:** Eine gemeinsame ausstehende Dokumentaktion
(`PendingAction`) schützt jetzt Öffnen, Neu, Neu aus Runensätzen, Schließen,
beide Importe und Beenden. Der Dialog benennt die ausstehende Aktion, bietet
„Speichern und fortfahren“, „Verwerfen“ und „Abbrechen“ und lässt das Dokument
bei Escape unverändert.

**Regressionstests:**

- `new_and_close_commands_guard_unsaved_changes`
- `new_from_sets_guards_unsaved_changes_before_opening_the_dialog`
- `unsaved_changes_guard_blocks_the_ui_until_a_choice_is_made` (bestehend,
  weiterhin grün)

### 2. Rundlauf: ein Bit Verlust pro Fließkommazahl

**Befund:** Nach Speichern und erneutem Laden unterschied sich eine
Knotenkoordinate um 1 ULP (`126.62007141113281` wurde zu
`126.6200714111328`). Ursache war das standardmäßige, schnelle
Fließkommaparsen von `serde_json`, nicht die Dokumentstruktur.

**Reparatur:** `serde_json` aktiviert das Feature `float_roundtrip`. Damit ist
der `.runes`-Rundlauf für alle `f64`-Koordinaten, Maße und Metriken exakt; das
Dateiformat bleibt Version 4.

**Regressionstest:**
`release_audit_full_journey_survives_restart_and_exports` vergleicht das
vollständige `Font`-Modell nach dem Neustart und exportiert anschließend ein
TTF, das unabhängig geparst wird.

### 3. Tastaturkürzel greifen in Textfelder ein

**Befund:** `Entf`, `Strg+A`, `Strg+C`, `Strg+V`, `Strg+Z` und
`Strg+Umschalt+Z` wurden global konsumiert, auch wenn ein Textfeld (etwa der
Runenname) den Fokus hatte. Dadurch konnten Texteingaben Runen löschen oder
das Dokument zurückrollen.

**Reparatur:** Bei `ctx.wants_keyboard_input()` bleiben diese Kürzel beim
Textfeld. Speichern, Öffnen, Ansichts- und Zoomkürzel funktionieren weiter.

**Regressionstest:**
`focused_text_fields_keep_editing_shortcuts_from_reaching_the_canvas`

### 4. Startfenster-Hilfetext bleibt englisch

**Befund:** Der deutsche Hilfetext im Startfenster wurde nicht gefunden, weil
der Schlüssel im UI-Quelltext das Wort „exports“ nicht mehr enthielt, die
Übersetzungstabelle aber schon. Dadurch fiel genau diese Zeile auf Englisch
zurück.

**Reparatur:** Der Text ist jetzt eine gemeinsame Konstante
(`START_HINT`), die sowohl die UI als auch der Übersetzungstest verwenden.
Der Schlüssel stimmt wieder mit der deutschen Fassung überein.

## Bestehende Abdeckung, die erneut bestätigt wurde

- vollständiger App-Rundlauf über die echten Dialoge und
  `reopened.font == font`
- Geometrie- und Metrik-Rundlauf
- TTF-/OTF-Export über die Exportdialoge
- CFF-Import
- Undo/Redo, Dirty-Tracking und Fenster-Schließen-Schutz
- Shortcut-Tests für Speichern, Öffnen, Tabs und Ansichten

## Ergebnis

Der Rundlauf verliert keine Felder und keine Fließkommapräzision mehr. Die
gefundenen Datenverlust- und Eingabefehler sind mit Regressionstests belegt und
behoben. Version 0.6.1 wird als Patch-Release mit Setup-Asset veröffentlicht;
das hochgeladene Setup wird nach dem Download per SHA-256 gegen die lokale
Datei geprüft.
