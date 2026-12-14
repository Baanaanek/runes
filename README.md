# Runes

[![build](https://github.com/Baanaanek/runes/actions/workflows/build.yml/badge.svg)](https://github.com/Baanaanek/runes/actions/workflows/build.yml)
[![release](https://img.shields.io/github/v/release/Baanaanek/runes)](https://github.com/Baanaanek/runes/releases/latest)
[![license: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

**Runes is a free, open-source font editor written in Rust.** Draw glyphs
(Runes calls them *runes*), space and kern them, build masters and variable
fonts, and export TrueType, OpenType CFF, WOFF2, WOFF, UFO or SVG.

[Deutsch](README.de.md) · [Download](https://github.com/Baanaanek/runes/releases/latest) · [All features](docs/FEATURES.md)

![The font view of Runes with the sample typeface Runes Grotesk](docs/screenshots/font-view.png)

Version 1.2.0 · Windows (Linux builds, not yet officially supported) ·
Interface in German, English and Dutch

## Features

**Drawing**
- Pen, pencil, pixel, rectangle, ellipse, round corners, serif, rotate, scale,
  anchors, guides, measure, zoom and hand tools, grouped in the toolbar; a
  pixel preview for screen sizes; smooth and corner nodes, arrow-key
  nudging.
- Path operations: union, subtract, intersect, exclude, remove overlap, fit
  curve, add extremes, set start point, reverse and correct direction.
  Results keep their curves.
- Outline filters: offset, round corners, simplify, slant and stroke; plus
  position, size, rotate, flip, align and round for any selection.
- Masks, background images, a right-click context menu and a clipboard for
  outlines and whole glyphs, also between windows.

**Components**
- Create components from a selection, search and place them, decompose them;
  smart, cap and corner components that attach to anchors.
- Serifs that hang on nodes: draw one once, click the corners that get it, and
  it follows the stems in every master.
- *Build from Components* (Ctrl+Shift+D) assembles accented letters,
  ellipses, quotes and guillemets from their parts.

**Metrics & kerning**
- Drag width, sidebearings and vertical metrics right on the canvas; metric
  keys such as `=H+20`.
- Kerning window with groups, exceptions, a font-wide default value and a
  real-size preview; a ligature builder (Ctrl+L).
- Changing units per em scales the whole font.

**Masters & variable fonts**
- Add, duplicate, reorder and interpolate masters; custom axes and named
  instances.
- Intermediate and alternate (brace/bracket) layers for single glyphs.
- Export a variable TrueType font, a single style or a whole family.

**Proofing**
- Text preview (Ctrl+Shift+T) with line wrapping, kerning, ligatures, marks
  placed on their anchors, a waterfall and any location in the design space.
- *Check Font* finds open, duplicate and wrongly oriented contours, missing
  extremes, incompatible masters, broken components, feature-code errors and
  more; many issues are fixed with one click.
- Search the font view by name, other names, Unicode value or character, and
  filter by category, script, status and tag. Notes per glyph and per layer.

**Import & export**
- Feature code for `GSUB` and `GPOS`; kerning, mark anchors, ligatures and
  features from names like `a.ss01` are generated on export.
- Manual TrueType hinting, alignment zones per master (written to CFF fonts
  as `BlueValues`) and color fonts with `COLR`/`CPAL`.
- Import OpenType (including kerning and mark anchors), UFO, designspace and Glyphs sources
  (`.glyphs`, `.glyphspackage`, versions 2 and 3); Python plug-ins.

**Interface**
- Follows the light or dark mode of your system by default, or stays light
  or dark.
- **Runes Lite**: the same app with production features hidden, for everyday
  drawing and spacing.
- Built-in, searchable handbook (Help → Handbook) with separate guides for
  Runes and Runes Lite; the main dialogs open it at the matching step.
- A history window lists every step by name; click to jump back to any
  earlier state.
- Recovery of unsaved work after a crash.
- Built-in updates: *Check for Updates…* downloads and installs new releases.

## Screenshots

| | |
|---|---|
| ![Edit view with nodes, metric lines and the inspector](docs/screenshots/edit-view.png) | ![Start screen with the sample font](docs/screenshots/start.png) |
| Edit view | Start screen |
| ![Kerning pairs with a large preview](docs/screenshots/kerning.png) | ![Kerning groups built by drag and drop](docs/screenshots/kerning-groups.png) |
| Kerning pairs | Kerning groups |
| ![Ligature builder](docs/screenshots/ligatures.png) | ![Interpolating a new master between Regular and Bold](docs/screenshots/interpolation.png) |
| Ligatures | Interpolation |
| ![Axes and named instances of a variable font](docs/screenshots/variable.png) | ![The built-in, searchable handbook](docs/screenshots/handbook.png) |
| Variable fonts | Handbook |

The same font view in the light appearance:
[docs/screenshots/font-view-light.png](docs/screenshots/font-view-light.png).

## Install

### Windows

Download `Runes-Setup-<version>.exe` from the
[releases page](https://github.com/Baanaanek/runes/releases/latest). The
installer runs per user and needs no administrator rights; a newer version
updates an existing installation in place.

The interface starts in German. Switch to English or Dutch in the
preferences.

**Updates.** Runes looks for a new release when it starts and says so when
one is out. *Runes → Check for Updates…* downloads the new installer, closes
Runes (asking about unsaved changes first), updates the installation in place
and starts Runes again. The check at launch can be turned off in the
preferences. On other systems the release page opens instead.

### Build from source

You need Rust 1.82 or newer.

```
cargo build --release
```

The binary is `target/release/runes` (`runes.exe` on Windows). Run
`runes <file>` to open a project, font, UFO or Glyphs file directly; files can
also be dropped on the window. A sample project lives in
[docs/examples/specimen.runes](docs/examples/specimen.runes).

**Windows installer.** Requires [Inno Setup 6](https://jrsoftware.org/isinfo.php).
The target is given explicitly so that an ARM64 machine still builds the x64
binary the installer expects:

```
cargo build --release --target x86_64-pc-windows-msvc
"%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" installer\runes.iss
```

This writes `dist/Runes-Setup-<version>.exe`.

**Linux (Debian/Ubuntu).** Runes builds and runs on Linux, but Linux is not
yet an officially supported desktop target.

```
sudo apt install build-essential pkg-config libgtk-3-dev libxkbcommon-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev \
  libxrandr-dev libxi-dev libwayland-dev libgl1-mesa-dev
bash installer/build-debian.sh
```

This packs the binary, a `.desktop` file, the README and the licenses into
`dist/runes-<version>-linux-x86_64.tar.gz`.

## Getting started

1. Start Runes. On the start screen, *New Document* creates a font with Basic
   Latin; *New from Rune Sets…* lets you pick the characters first.
   *Getting Started* opens the handbook.
2. Double-click a glyph to open it in the edit view. Draw with the pen (P),
   move nodes with the select tool (V).
3. Change width and sidebearings in the inspector or by dragging the metric
   lines; Ctrl+K opens kerning.
4. Test your text in the text preview (Ctrl+Shift+T) and look for problems
   under Window → Check Font.
5. Save as a `.runes` project with Ctrl+S, and write a font with
   File → Export as OpenType….

The full shortcut list is under Help → Keyboard Shortcuts.

## File formats

| Format | Open / import | Export |
|---|---|---|
| `.runes` (project, JSON) | yes | save |
| OpenType `.otf` / `.ttf` | as a new document, with kerning | static (CFF or TrueType), variable (TrueType) |
| TrueType Collection `.ttc` | as a new document | – |
| WOFF2 / WOFF | – | yes |
| UFO 3 | yes | one package per master |
| `.designspace` | yes | with the UFO export of several masters |
| Glyphs `.glyphs` / `.glyphspackage` (2 and 3) | as a new document | – |
| SVG | – | single glyph |

Imported files always open as unsaved documents, so saving never overwrites
the source. The project format is documented in
[docs/RUNES-FORMAT.md](docs/RUNES-FORMAT.md).

## Project layout

```
src/model/          data model: font, master, glyph, layer, path
src/document/       open document, undo/redo, file I/O
src/designspace.rs  design space, interpolation, intermediate/alternate layers
src/check.rs        font checks and fixes
src/opentype/       OpenType export: tables, CFF, variations, features
src/fontimport.rs   OpenType import
src/ufo/            UFO and designspace exchange
src/glyphs/         import of Glyphs source files
src/ui/             start screen, font view, edit view, inspector, dialogs,
                    handbook
src/i18n/           translations (English strings are the keys)
crates/webfont/     WOFF and WOFF2 wrapping
tools/icons/        builds the embedded Lucide icon subset
```

## Contributing

Bug reports, ideas and pull requests are welcome. Please open an
[issue](https://github.com/Baanaanek/runes/issues) first for larger changes so
we can agree on the approach.

```
cargo test
```

The suite contains unit tests and interaction tests that drive the real
interface through synthetic egui input. CI (`.github/workflows/build.yml`)
runs it on Windows and Ubuntu 24.04 and builds the installer and the tarball.
Interface strings are English keys with German and Dutch translations in
`src/i18n.rs` and `src/i18n/nl.rs`; a test checks that every German text has
a Dutch one.

Further reading: [docs/FEATURES.md](docs/FEATURES.md) (every feature in
detail) and [docs/UI-DESIGN.md](docs/UI-DESIGN.md) (the interface design
system). Most project documentation is written in German.

## License

Runes is released under the [MIT License](LICENSE).

Bundled third-party material:

- [Inter](https://rsms.me/inter/) — interface font, SIL Open Font License 1.1
  ([assets/fonts/Inter-OFL.txt](assets/fonts/Inter-OFL.txt))
- [Lucide](https://lucide.dev) — icons, ISC License, partly MIT via Feather
  ([assets/fonts/Lucide-LICENSE.txt](assets/fonts/Lucide-LICENSE.txt));
  `tools/icons` builds the embedded subset `assets/fonts/Lucide-Runes.ttf`
- [Noto Emoji](https://github.com/google/fonts/tree/main/ofl/notoemoji) —
  monochrome emoji used for placeholder glyphs, SIL Open Font License 1.1
  ([assets/fonts/NotoEmoji-OFL.txt](assets/fonts/NotoEmoji-OFL.txt))
- Test fonts in `tests/data/glyphs` from
  [glyphsLib](https://github.com/googlefonts/glyphsLib), Apache License 2.0
  ([tests/data/glyphs/LICENSE-APACHE](tests/data/glyphs/LICENSE-APACHE))

Glyphs is a trademark of its respective owner. Runes is an independent
project and is not affiliated with or endorsed by the makers of Glyphs.
