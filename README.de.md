# Runes

[English](README.md)

Runes ist ein Font-Editor für Windows, geschrieben in Rust: Runen (Glyphen)
zeichnen, sperren und kernen, Master und variable Schriften aufbauen und als
TrueType, OpenType CFF, WOFF2, WOFF, UFO oder SVG exportieren.

![Font-Ansicht von Runes mit der Beispielschrift Runes Grotesk](docs/screenshot-font-view.png)

Version 1.2.0 · MIT-Lizenz · Oberfläche auf Deutsch, Englisch und Niederländisch

## Funktionen

**Zeichnen**
- Stift, Bleistift, Pixel, Rechteck, Ellipse, Ecken runden, Serife, Drehen, Skalieren, Anker,
  Hilfslinien, Messen, Zoom und Hand, in der Werkzeugleiste gruppiert; Pixelvorschau
  für Bildschirmgrößen; glatte und eckige Knoten, Nudge per Pfeiltasten.
- Pfadoperationen: Vereinigen, Subtrahieren, Schnittmenge, Ausschluss,
  Überlappungen entfernen, Kurve anpassen, Extrempunkte, Startpunkt setzen,
  Richtung umkehren und korrigieren. Die Ergebnisse behalten ihre Kurven,
  neue Eckpunkte entstehen nur an Schnittstellen; Vereinigen fasst auch Pfade
  zusammen, die sich nicht berühren.
- Umrissfilter im Inspector: Versatz, Ecken runden, Vereinfachen, Neigen und
  Strich. Dazu Position, Größe, Drehen, Spiegeln, Ausrichten und Runden der
  Auswahl.
- Masken, Hintergrundbilder, Kontextmenü per Rechtsklick und eine
  Zwischenablage für Umrisse und ganze Runen, auch zwischen zwei Fenstern.

**Komponenten**
- Komponenten aus einer Auswahl anlegen, im Inspector suchen und platzieren,
  auflösen; Smart-, Kappen- und Ecken-Komponenten, die an Ankern hängen.
- Serifen direkt an Knoten: einmal zeichnen, die Ecken anklicken, und sie
  folgen den Stämmen in jedem Master.
- „Aus Komponenten bauen“ (Strg+Umschalt+D) setzt Buchstaben mit Akzenten,
  Auslassungspunkte, Anführungszeichen und Guillemets aus ihren Teilen
  zusammen.

**Metriken & Kerning**
- Breite, Seitenabstände und vertikale Metriken direkt auf der Zeichenfläche
  ziehen; Metrik-Schlüssel wie `=H+20`.
- Kerning-Fenster mit Gruppen, Ausnahmen und Vorschau in echter Größe.
- Einheiten pro Em ändern skaliert die ganze Schrift mit.

**Master & variable Schriften**
- Master anlegen, duplizieren, sortieren und interpolieren; eigene Achsen und
  benannte Instanzen.
- Zwischen- und Alternativebenen (Brace/Bracket) für einzelne Runen.
- Export als variable TrueType-Schrift, als einzelner Schnitt oder als ganze
  Familie.

**Prüfen & Vorschau**
- Textvorschau (Strg+Umschalt+T) mit Umbruch, Kerning, Marken an ihren
  Ankern und jeder Stelle im Designraum.
- „Schrift prüfen“ findet offene, doppelte und falsch laufende Konturen,
  fehlende Extrempunkte, unpassende Master, kaputte Komponenten, Fehler im
  Feature-Code und mehr; vieles lässt sich mit einem Klick beheben.
- Font-Ansicht mit Suche nach Name, weiteren Namen, Unicode oder Zeichen und
  Filtern nach Kategorie, Schriftsystem, Status und Tag. Notizen pro Rune und
  pro Ebene.

**Import & Export**
- Feature-Code für `GSUB` und `GPOS`; Kerning, Marken-Anker, Ligaturen und
  Features aus Namen wie `a.ss01` erzeugt der Export selbst.
- Manuelles TrueType-Hinting, Ausrichtungszonen pro Master (im CFF als
  `BlueValues`) und Farbschriften mit `COLR`/`CPAL`.
- Import von OpenType (samt Kerning und Marken-Ankern), UFO, Designspace und Glyphs-Quelldateien
  (`.glyphs`, `.glyphspackage`, Glyphs 2 und 3); Python-Plug-ins.

**Oberfläche**
- „Wie das System“ (Standard), helle oder dunkle Darstellung; Deutsch, Englisch und Niederländisch.
- **Runes Lite**: dieselbe Anwendung mit ausgeblendeten Produktionsfunktionen,
  für den täglichen Zeichen- und Metrik-Ablauf.
- Eingebautes Handbuch (Hilfe → Handbuch) mit getrennten Anleitungen für
  Runes und Runes Lite; die wichtigsten Dialoge öffnen es beim passenden
  Schritt.
- „Fenster → Verlauf“ listet jeden Schritt mit Namen; ein Klick springt zu
  jedem früheren Stand.
- Wiederherstellung ungespeicherter Arbeit nach einem Absturz.
- Eingebaute Updates: „Runes → Nach Updates suchen…“ lädt eine neue Version
  herunter, schließt Runes (nach Rückfrage bei ungespeicherten Änderungen),
  installiert sie und startet Runes neu. Die Suche beim Start lässt sich in
  den Einstellungen abschalten.

![Edit-Ansicht in dunkler Darstellung mit Knoten, Metriken und Inspector](docs/screenshot-edit-view-dark.png)

Alle Funktionen im Detail: [docs/FEATURES.md](docs/FEATURES.md).

## Installation

### Windows

Installationsdateien liegen unter
[Releases](https://github.com/Baanaanek/runes/releases). Der Installer
`Runes-Setup-<Version>.exe` richtet Runes pro Benutzer ein; eine neuere
Version aktualisiert eine bestehende Installation an derselben Stelle.

### Aus dem Quelltext bauen

Voraussetzung ist Rust 1.82 oder neuer (`rust-version` in `Cargo.toml`).

```bash
cargo build --release   # target/release/runes(.exe)
```

Der Windows-Installer ist für x64 und entsteht mit Inno Setup 6. Das Ziel
steht ausdrücklich dabei, damit auch ein ARM64-Rechner eine x64-Datei baut:

```bat
cargo build --release --target x86_64-pc-windows-msvc
"%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" installer\runes.iss
```

Das erzeugt `dist/Runes-Setup-<Version>.exe`.

### Debian/Ubuntu

Runes baut unter Linux, Linux ist aber noch kein offiziell unterstütztes
Desktop-Ziel.

```bash
sudo apt install build-essential pkg-config libgtk-3-dev libxkbcommon-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev \
  libxrandr-dev libxi-dev libwayland-dev libgl1-mesa-dev
bash installer/build-debian.sh
```

Das Skript packt Binärdatei, `installer/runes.desktop`, README und Lizenz als
`dist/runes-<Version>-linux-x86_64.tar.gz`.

## Erste Schritte

1. Runes starten. Im Startfenster legt „Neues Dokument“ eine Schrift mit
   Basic Latin an; „Neu aus Runensätzen…“ lässt die Zeichen vorher wählen.
   „Erste Schritte“ öffnet das Handbuch.
2. Ein Doppelklick auf eine Rune öffnet sie in der Edit-Ansicht. Mit dem
   Stift (P) zeichnen, mit der Auswahl (V) Knoten verschieben.
3. Breite und Seitenabstände im Inspector oder an den Metrikkanten ändern;
   Strg+K öffnet das Kerning.
4. Text in der Textvorschau (Strg+Umschalt+T) prüfen und unter „Fenster →
   Schrift prüfen“ nach Problemen suchen.
5. Mit Strg+S als `.runes`-Projekt speichern, mit „Datei → Als OpenType
   exportieren…“ eine Schrift schreiben.

`runes <Datei>` öffnet ein Projekt, eine Schrift, ein UFO oder eine
Glyphs-Datei direkt beim Start; Dateien lassen sich auch auf das Fenster ziehen. Ein Beispielprojekt
liegt unter [docs/examples/specimen.runes](docs/examples/specimen.runes).

## Tastenkürzel

| Aktion | Kürzel |
|---|---|
| Neu / Öffnen / Speichern / Speichern unter | Strg+N / Strg+O / Strg+S / Strg+Umschalt+S |
| Rückgängig / Wiederholen | Strg+Z / Strg+Umschalt+Z oder Strg+Y |
| Ausschneiden / Kopieren / Einfügen / Duplizieren | Strg+X / Strg+C / Strg+V / Strg+D |
| Alles auswählen / Löschen | Strg+A / Entf |
| Aus Komponenten bauen | Strg+Umschalt+D |
| Font-Info / Kerning / Textvorschau | Strg+I / Strg+K / Strg+Umschalt+T |
| Font-Ansicht / nächster Tab / Tab schließen | Strg+1 / Strg+Tab / Strg+W |
| Zoom / Einpassen | Strg++ / Strg+- / Strg+0 |
| Werkzeuge | V · P · B · R · O · T · S · A · G · M · Z · H |
| Knoten verschieben | Pfeiltasten (Umschalt ×10, Strg ×100) |

Die vollständige Liste steht unter Hilfe → Tastenkürzel.

## Dateiformate

| Format | Öffnen / Import | Export |
|---|---|---|
| `.runes` (Projekt, JSON) | ja | Speichern |
| OpenType `.otf` / `.ttf` | als neues Dokument, samt Kerning | statisch (CFF oder TrueType), variabel (TrueType) |
| TrueType Collection `.ttc` | als neues Dokument | – |
| WOFF2 / WOFF | – | ja |
| UFO 3 | ja | ein Paket pro Master |
| `.designspace` | ja | mit dem UFO-Export mehrerer Master |
| Glyphs `.glyphs` / `.glyphspackage` (2 und 3) | als neues Dokument | – |
| SVG | – | einzelne Rune |

Runes Lite exportiert OpenType CFF und blendet UFO und den Glyphs-Import aus.
Das Projektformat beschreibt [docs/RUNES-FORMAT.md](docs/RUNES-FORMAT.md).

## Projektstruktur

```
src/model.rs        Datenmodell: Schrift, Master, Rune, Ebene, Pfad
src/document.rs     Offenes Dokument, Rückgängig/Wiederholen, Datei-I/O
src/designspace.rs  Designraum, Interpolation, Zwischen- und Alternativebenen
src/edits.rs        Bearbeitungen des Inspectors
src/filters.rs      Umrissfilter
src/check.rs        Schriftprüfung und Reparaturen
src/opentype/       OpenType-Export: Tabellen, CFF, Variationen, Features
src/fontimport.rs   OpenType-Import
src/ufo/            UFO- und Designspace-Austausch
src/glyphs/         Import von Glyphs-Quelldateien
src/ui/             Startfenster, Font-Ansicht, Edit-Ansicht, Inspector,
                    Dialoge, Handbuch
src/i18n.rs         Übersetzungen (Deutsch ist Standard)
crates/webfont/     WOFF- und WOFF2-Verpackung
```

## Mitwirken und Tests

```bash
cargo test
```

Die Suite enthält Unit-Tests und Interaktionstests, die die echte
Oberfläche über synthetische egui-Eingaben bedienen. Die CI
(`.github/workflows/build.yml`) testet auf Windows und Ubuntu 24.04 und baut
dort Installer und Tarball. Was die Tests im Einzelnen abdecken, steht in
[docs/CHANGELOG-PHASES.md](docs/CHANGELOG-PHASES.md#automatisierte-interaktionstests).

## Dokumentation

- [docs/FEATURES.md](docs/FEATURES.md) – alle Funktionen im Detail
- [docs/RUNES-FORMAT.md](docs/RUNES-FORMAT.md) – das `.runes`-Dateiformat
- [docs/UI-DESIGN.md](docs/UI-DESIGN.md) – Designsystem der Oberfläche
- [docs/PHASE-14-PLAN.md](docs/PHASE-14-PLAN.md) – aktuelle Phase und offene Punkte
- [docs/CHANGELOG-PHASES.md](docs/CHANGELOG-PHASES.md) – bisherige Phasen und Testabdeckung
- [docs/PHASE-12-GLYPHS-UI.md](docs/PHASE-12-GLYPHS-UI.md),
  [docs/PHASE-13-ICONS.md](docs/PHASE-13-ICONS.md) – frühere Phasenpläne
- Release-Audits:
  [0.6.1](docs/RELEASE-AUDIT-0.6.1.md),
  [0.7.0](docs/RELEASE-AUDIT-0.7.0.md),
  [0.8.0](docs/RELEASE-AUDIT-0.8.0.md),
  [0.9.0](docs/RELEASE-AUDIT-0.9.0.md)

## Lizenz

MIT – siehe [LICENSE](LICENSE). Die gebündelte UI-Schrift Inter steht unter
der SIL Open Font License 1.1 (`assets/fonts/Inter-OFL.txt`).
Die Icons stammen aus [Lucide](https://lucide.dev) (ISC-Lizenz,
`assets/fonts/Lucide-LICENSE.txt`); `tools/icons` baut daraus die
eingebettete Teilmenge `assets/fonts/Lucide-Runes.ttf`.
Die Geisterbuchstaben der Emoji zeichnet die monochrome Schrift
[Noto Emoji](https://github.com/google/fonts/tree/main/ofl/notoemoji)
(SIL Open Font License 1.1, `assets/fonts/NotoEmoji-OFL.txt`).
Die Testschriften in `tests/data/glyphs` stammen aus
[glyphsLib](https://github.com/googlefonts/glyphsLib) (Apache License 2.0,
`tests/data/glyphs/LICENSE-APACHE`).
