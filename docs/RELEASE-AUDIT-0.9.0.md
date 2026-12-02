# Release-Audit 0.9.0 — Unterkategorien-Filter

Stand: 2. Dezember 2026

## Umfang

Release-Prüfung des Unterkategorien-Filters in der Font-Ansicht, der
Kombination mit dem Sprachfilter, der Kategorie-Invalidierung im Inspector
und des Windows-Setups. Zusätzlich wurde der bereits vorhandene
Rechtsklick auf Werkzeuge gegen Code, Test und Dokumentation geprüft.

## Automatische Prüfungen

| Prüfung | Ergebnis |
| --- | --- |
| `cargo test` (Debug) | **250 Lib-Tests + 1 Beispiel + 4 UI-Design = 255 Tests**, 0 fehlgeschlagen |
| `cargo test --release` | **255 Tests**, 0 fehlgeschlagen, 0 Warnungen |
| `cargo build --release` | erfolgreich, 0 Warnungen |
| GitHub Actions, Lauf `46820842617` | Windows und Debian erfolgreich; Windows-Tests, Release-Build und Inno-Setup erfolgreich |
| Installer-Metadaten | Produktversion **0.9.0**, Dateiversion **0.9.0.0** |
| Installer-Hash | nach dem CI-Download lokal erneut gebildet |

## Befunde und Behebungen

1. **Sprachfilter ging beim Unterkategorie-Klick verloren.** Ein Klick auf
   eine Unterkategorie setzte `script = None`. Jetzt bleiben Sprache und
   Unterkategorie in beiden Klickreihenfolgen kombiniert.
2. **Veraltete Unterkategorie nach manueller Kategorieänderung.** Eine Rune
   konnte im Inspector die Kategorie wechseln und ihre alte Unterkategorie
   behalten. `Rune::set_category` leert die Unterkategorie bei einem echten
   Kategoriewechsel; ein Modelltest sichert das.
3. **Sprachzeile ließ sich nicht wie dokumentiert aufheben.** Handbuch und
   README versprachen, dass ein zweiter Klick auf eine Sprache den Filter
   löscht; der Code setzte sie nur erneut. Sprachzeilen toggeln jetzt, und ein
   Sprachklick innerhalb einer Kategorie verwirft die aktive Unterkategorie
   nicht mehr. Der Interaktionstest prüft beide Reihenfolgen und das Aufheben.

## Rechtsklick-Alternativwerkzeuge

Die Funktion war bereits in `src/ui/editview.rs` implementiert
(`tool_alternatives`, `response.context_menu`), durch
`right_click_on_a_tool_opens_and_applies_its_alternatives` abgesichert und in
`docs/PHASE-14-PLAN.md` dokumentiert. In diesem Durchgang wurde sie nicht neu
gebaut; die README-Funktionsliste nennt sie jetzt ausdrücklich, damit sie
nicht nur in der Roadmap auffindbar ist.

## Release-Asset

- Datei: `dist/Runes-Setup-0.9.0.exe`
- Größe: **5.497.911 Bytes**
- Produktversion: **0.9.0**
- Dateiversion: **0.9.0.0**
- SHA-256:
  `d7933b38203f4118cbdcf6f534ae0d63da1f6574aecb1c25a6b80311263094c5`

Der Installer wurde in der Windows-CI aus dem finalen Commit `4d2eb77`
gebaut. Der lokale Inno-Setup-Compiler liegt außerhalb des Projektordners und
wird von der Ausführungsumgebung blockiert; deshalb ist der CI-Lauf die
maßgebliche Installer-Quelle. Der Hash wurde nach dem Download des Artefakts
lokal gebildet.

## Grenzen

- Die Prüfungen laufen headless über egui; es gab keine manuelle
  Durchklick- oder Pixelprüfung jeder Windows-DPI-Stufe.
- Der Installer wurde nicht still in ein temporäres Verzeichnis installiert,
  um keine Registry- und Deinstallationsspuren auf dem Arbeitsrechner zu
  hinterlassen. Geprüft wurden Build, Datei- und Produktversion sowie Hash.
- Das `.runes`-Format bleibt bei Version 4; dieser Durchgang ändert nur
  Filterzustand, UI-Verhalten und Release-Metadaten.
