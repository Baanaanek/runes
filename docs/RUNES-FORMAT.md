# Das `.runes`-Dateiformat

Version 4 · Stand Phase 12

Eine `.runes`-Datei speichert ein vollständiges Font-Projekt: Metadaten,
Master, Runen (Glyphen), Ebenen, Konturen, Komponenten, Anker und Kerning. Sie
ist bewusst als offenes, lesbares JSON definiert, damit Projekte versioniert,
diffbar und von Werkzeugen außerhalb von Runes gelesen werden können.

## Container

```json
{
  "format": "runes-document",
  "format_version": 4,
  "active_master": 0,
  "font": { }
}
```

- **Endung:** `.runes`
- **Encoding:** UTF-8, ohne BOM
- **Formatkennung:** `"format"` muss `"runes-document"` sein.
- **Version:** `format_version` ist eine Ganzzahl und wird erhöht, sobald sich
  die Semantik ändert. Runes öffnet Dateien mit gleicher oder älterer Version
  und verweigert neuere Versionen mit einer verständlichen Meldung.
- **Aktiver Master:** `active_master` ist der nullbasierte Index des zuletzt
  gewählten Masters. Seit Version 4 wird er mitgespeichert; fehlt das Feld in
  einer älteren Datei, gilt Master 0. Beim Laden wird ein zu großer Index auf
  den letzten vorhandenen Master begrenzt.
- **Arbeitsumgebung:** Die Auswahl „Runes“ oder „Runes Lite“ ist eine
  Benutzerpräferenz und **kein Teil dieser Datei**. Eine `.runes`-Datei enthält
  immer das vollständige Projekt, auch wenn sie in Lite gespeichert wurde;
  ausgeblendete Master, Ebenen, Features, Hints, Farbebenen und die übrigen
  Lite-Daten bleiben erhalten. Dadurch bleibt Formatversion 4 unverändert.
- **Handbuch:** Die Gebrauchsanweisung unter Hilfe → Handbuch ist reine
  UI-Dokumentation. Sie führt keinen Dokumentzustand ein und verändert weder
  die Datei noch die Formatversion.
- **Marke & App-Icon:** Logo und Fenstericon sind reine UI-Ressourcen. Sie
  werden nicht in `.runes` gespeichert und ändern weder Felder noch
  Formatversion.
- **Schreiben:** atomar über eine temporäre Datei und `rename`, damit ein
  Absturz beim Speichern keine halbe Datei hinterlässt. Schlägt Schreiben oder
  Umbenennen fehl, bleibt der bisherige Dokumentpfad und der Dirty-Status
  erhalten; die temporäre Datei wird entfernt.
- **Unbekannte Felder** werden beim Lesen ignoriert (vorwärtskompatibel),
  gehen beim erneuten Schreiben aber verloren. Erweiterungen gehören daher in
  `font.custom_parameters` oder in eine neue Formatversion.
- **Fehlerbehandlung:** Header und Version werden vor dem Font-Body gelesen.
  Dadurch meldet eine Datei mit zukünftiger Version auch dann den
  Versionskonflikt, wenn sich die Font-Struktur in dieser Version geändert hat.
  Beschädigtes JSON, fehlende Kennung, fehlende Version, fehlende Master und
  ungültige `units_per_em` werden abgewiesen, ohne das geöffnete Dokument zu
  ersetzen.

## Koordinatensystem

- Einheit: Font-Units (Integer oder Fließkomma), `units_per_em` meist 1000.
- Ursprung: Grundlinie am linken Rand des Glyphen; **y zeigt nach oben**.
- Ein Pfad mit `closed: false` ist offen; Segmente zwischen Knoten sind
  kubische Bézierkurven, sobald einer der beteiligten Griffe ungleich null ist,
  sonst Geraden.

## Font

| Feld | Typ | Bedeutung |
|---|---|---|
| `family_name` | String | Familienname |
| `units_per_em` | Zahl | Designraster |
| `version_major`, `version_minor` | Zahl | Font-Version |
| `copyright`, `designer`, `designer_url`, `license`, `note` | String | Metadaten |
| `creation_date` | String | ISO-Datum |
| `master_order` | Zahl[] | Reihenfolge der Master (IDs) |
| `axes` | Objekt | `weight`, `width`, `custom[]` (Achsen) |
| `grid` | Objekt | `spacing`, `subdivision` |
| `custom_parameters` | Array | `{ name, value }` |
| `export_settings` | Objekt | `family_name`, `style_name`, `include_metadata`, `decimals` |
| `features` | Array | `{ tag, code }` für OpenType-Feature-Code |
| `masters` | Array | Master |
| `instances` | Array | benannte Instanzen mit Achsenkoordinaten |
| `runes` | Array | Glyphen |
| `kerning` | Array | `{ left, right, value, leftIsGroup?, rightIsGroup? }` |
| `default_kerning` | Zahl, optional | Standard-Kerning in Font-Units für Paare ohne Regel (fehlt = 0) |
| `next_id` | Zahl | nächste freie Objekt-ID |

### Font Info und Migration

`export_settings` steuert den SVG-Export: Ein leerer `family_name` verwendet
den Projektnamen, `style_name` den Schnittnamen, `decimals` die
Koordinatenpräzision (0–4) und `include_metadata` die Aufnahme von Designer,
Copyright und Lizenz. `features` speichert OpenType-Feature-Code pro Tag; die
Tag-Prüfung akzeptiert 1–4 ASCII-Buchstaben oder Ziffern. Der Export
unterstützt `sub`-Einzel- und Ligaturregeln, auch als alte bloße Regeln ohne
`feature`-Block. Positionierungsregeln sind noch nicht Teil des GSUB-Writers
und werden beim Export mit einer Meldung abgelehnt.
`custom_parameters` ist eine freie Name/Wert-Liste. Alle drei Bereiche werden
über Font Info bearbeitet.

Formatversion 2 ergänzt diese optionalen Felder. Formatversion 3 ergänzt
Master-Positionen auf eigenen Achsen, Formatversion 4 den aktiven Master.
Ältere Dateien mit `format_version: 1` werden unverändert geladen; fehlende
Exporteinstellungen und Features erhalten neutrale Defaults (Projektfamilie,
„Regular“, Metadaten an, zwei Nachkommastellen, keine Features). Beim nächsten
Speichern schreibt Runes Version 4.

### Achsen und Instanzen

```json
{
  "axes": {
    "weight": true,
    "width": true,
    "custom": [
      { "tag": "opsz", "name": "Optical size", "min": 8, "default": 12, "max": 144 }
    ]
  },
  "instances": [
    {
      "id": 42,
      "name": "Display",
      "active": true,
      "weight": 700,
      "width": 100,
      "is_bold": false,
      "is_italic": false,
      "link_style": "",
      "axes": [72]
    }
  ]
}
```

`axes.custom` beschreibt eigene Achsen mit einem Tag aus 1–4 ASCII-Buchstaben
oder Ziffern, einem Anzeigenamen und dem Bereich `min ≤ default ≤ max`.
`instances` sind benannte Positionen im Designraum. Ihre `axes`-Liste enthält
genau einen Wert pro eigener Achse in derselben Reihenfolge; Weight und Width
stehen zusätzlich als eigene Felder zur Verfügung. `active` steuert die
Aufnahme in spätere Exporte, `is_bold`/`is_italic` und `link_style` beschreiben
den Schnitt. Beim Anwenden der Font-Info werden Tags und Bereiche normalisiert,
Koordinaten in ihre Achsbereiche geklemmt und Instanz-IDs eindeutig gehalten.

Die Felder existieren seit Formatversion 2. Ältere Dateien ohne `axes` oder
`instances` laden mit der Standardachse (`weight`, `width`) und einer leeren
Instanzliste. Formatversion 3 speichert zusätzlich pro Master die Position auf
jeder eigenen Achse; fehlt `custom_axis_values` in einer v2-Datei, gilt für
alle Achsen deren Standardwert. Beim nächsten Speichern schreibt Runes
Version 4. Der variable OpenType-Export liest diese Werte direkt.

Der statische TrueType-Export verändert dieses Dateiformat nicht. Er liest den
gewählten Master, die Runen mit `export: true`, die Ebenen dieses Masters und
die vorhandenen `export_settings`; Familie, Schnittname und Metadaten werden in
die Namens- und `OS/2`-Tabellen der `.ttf` übernommen. Der variable Export
erzeugt `fvar` aus allen aktiven Achsen und Instanzen, `gvar` aus den
Masterpositionen und `HVAR` für die variablen Vorschubbreiten. Der
Default-Master liefert die `glyf`-Basis; jeder weitere Master wird zu einem
Peak-Tupel mit Delphis für dieselben Punkte, inklusive vier Phantom-Punkten.
Ungültige oder doppelte Achsen-Tags, Positionen außerhalb
des Bereichs, fehlende Masterebenen und inkompatible Konturzahlen werden
abgelehnt.

Der CFF-Export (`.otf`) liest dieselben Dokumentdaten und schreibt kubische
Type-2-Charstrings, eine `CFF `-Tabelle, `cmap`, Metriken, Namen, `GSUB` und
`COLR`/`CPAL`. Feature-Code und Farbschriften sind damit in beiden
Binärformaten enthalten. Vor TTF-, CFF- und UFO-Export werden sichtbare
Masken der aktiven Masterebene aufgelöst: Eine Maske beschneidet alle
Ebenen unter ihr, mehrere Masken schneiden sich, eine leere Maske blendet
aus. Die Masken bleiben im `.runes`-Dokument unverändert editierbar; nur die
exportierte Geometrie wird beschnitten.

Ein UFO-Export schreibt genau einen Master als UFO-3-Paket. Die Masterebene
wird in die Standard-Glyphenebene (`public.default`) geschrieben. Ohne Maske
bleiben Konturen und Komponenten erhalten; sobald eine sichtbare Maske
beteiligt ist, wird die beschnittene Geometrie abgeflacht. GLIF 2 enthält
Konturen, Komponenten, Unicode-Werte und Vorschübe; `groups.plist` und `kerning.plist` bewahren
Kerninggruppen und -paare. Der Import liest denselben Umfang und legt ein
neues, ungespeichertes Runes-Dokument mit einem Master an. Ein UFO ohne
`contents.plist` wird über die vorhandenen `.glif`-Dateien gelesen. Das
UFO-Format selbst speichert keine Runes-IDs, Ebenen, Farbebenen oder
Hinweise; diese Runes-spezifischen Daten bleiben ausschließlich im
`.runes`-Format erhalten.

### Master

```json
{
  "id": 1,
  "name": "Regular",
  "weight": 400,
  "width": 100,
  "ascender": 780,
  "capHeight": 700,
  "xHeight": 520,
  "descender": -220,
  "italicAngle": 0,
  "custom_axis_values": [72]
}
```

Ascender, Cap Height, x-Höhe und Descender werden pro Master gespeichert. Sie
sind im Edit View als vertikale Metriken editierbar und gelten für alle Runen
des Masters; ihre Werte werden unverändert in der Datei abgelegt.
`custom_axis_values` enthält genau einen Wert pro eigener Achse in der
Reihenfolge von `axes.custom`. Fehlt das Feld in einer v2-Datei, verwendet der
Editor für jede Achse deren `default`. Beim Export und beim Anwenden der
Font-Info werden die Werte auf den Achsbereich begrenzt.

Mehrere Master werden über Font Info verwaltet: anlegen, duplizieren,
entfernen, umsortieren und benennen. Jede Rune besitzt pro Master genau eine
Masterebene (`kind: "master"`, `master` ist der Index in `masters`). Ein neuer
Master erhält leere Ebenen für alle Runen, ein duplizierter Master kopiert
Metriken und vorhandene Ebenen. Beim Entfernen werden nur die Ebenen dieses
Masters gelöscht und alle höheren Indizes heruntergezählt; der letzte Master
kann nicht entfernt werden. `master_order` folgt der sichtbaren Reihenfolge.
Die Master-Verwaltung nutzt die bestehende Struktur und ändert die
Formatversion deshalb nicht. Auch die Interpolation erzeugt einen normalen
statischen Master mit Masterebenen für alle Runen und benötigt deshalb keine
neue Formatversion. Sie mischt zwei kompatible Master linear: Metriken, Breite,
LSB, Anker und Pfadknoten werden interpoliert. Kompatibel sind Ebenen mit
gleich vielen Formen, Pfade mit gleicher Knotenanzahl und demselben
offen/geschlossen-Zustand, Komponenten mit derselben Basis sowie Anker mit
gleicher Anzahl und gleichen Namen. Ist eine Rune nicht kompatibel, wird kein
Master angelegt. Hilfslinien werden vom ersten Quellmaster übernommen;
Hintergrundbilder und Masken werden nicht in den neuen Master kopiert.

### Rune

```json
{
  "id": 12,
  "name": "A",
  "unicode": 65,
  "category": "letter",
  "script": "Latin",
  "sub_category": "",
  "export": true,
  "color": "none",
  "tags": [],
  "note": "",
  "production_name": "",
  "left_group": "",
  "right_group": "",
  "width_key": "=H",
  "lsb_key": "=H+20",
  "locked": false,
  "layers": []
}
```

- `unicode` ist optional (`null` für unkodierte Runen wie Ligaturen oder
  Varianten).
- `category`: `letter`, `number`, `separator`, `punctuation`, `symbol`, `mark`,
  `other`.
- `color`: `none`, `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `pink`,
  `gray`.
- `width_key` und `lsb_key` sind optionale Metrik-Schlüssel. Sie werden beim
  Speichern weggelassen, solange sie leer sind; alte Dateien ohne diese Felder
  laden mit leeren Schlüsseln. Die Syntax ist `=Name`, `=Name+20` oder
  `=Name-20`: Der Wert der Zielrune im selben Master wird übernommen und der
  Offset addiert. Ketten werden rekursiv aufgelöst, Zyklen und unbekannte Ziele
  verändern keinen Wert. Schlüssel werden beim Setzen, bei jeder Änderung einer
  Quellmetrik im Editor und über die Anwenden-Aktion ausgewertet; das Öffnen
  einer Datei zeigt die gespeicherten Metriken unverändert. Die Formatversion
  bleibt deshalb 1.

### Layer

```json
{
  "id": 12001,
  "name": "Regular",
  "kind": "master",
  "master": 0,
  "associatedMaster": null,
  "condition": "",
  "width": 600,
  "lsb": 0,
  "color": null,
  "shapes": [],
  "anchors": [],
  "guides": [],
  "visible": true,
  "locked": false,
  "mask": false,
  "background": null,
  "hints": []
}
```

`kind` ist `master`, `backup`, `intermediate`, `alternate`, `color` oder
`background`. Jede Rune besitzt pro Master genau eine Masterebene; Backup- und
Sonderebenen sind zusätzlich möglich. `width` ist die Laufweite, `lsb` der
linke Seitenabstand als expliziter Wert.

`mask` ist optional und standardmäßig `false`. Ist es `true`, wird die Ebene
nicht gezeichnet, sondern beschneidet alle sichtbaren Ebenen unter ihr, also
alle früheren Einträge in `layers` (die JSON-Liste läuft von unten nach oben;
der Inspector zeigt die oberste Ebene zuerst). Eine
leere Maske blendet alles darunter aus; eine Maske auf der untersten Ebene hat
nichts zu beschneiden. Das Feld wurde ohne Versionswechsel ergänzt: ältere
Dateien ohne `mask` laden unverändert als `false`; die aktuelle
Formatversion ist 3.

`hints` ist optional und enthält manuelle TrueType-Hinweise:

```json
{ "axis": "vertical", "position": 50, "width": 82 }
```

`axis` ist `horizontal` (waagerechte Kante, y-Position) oder `vertical`
(senkrechte Kante, x-Position). Beim TTF-Export wird die nächstgelegene
Outline-Kante an `position` und `position + width` per `MDAP` auf das
Pixerraster gezogen. Ältere Dateien ohne `hints` laden mit einer leeren Liste.

Farbebenen (`kind: "color"`) tragen in `color` einen `#RRGGBB`-Wert. Runes
schreibt sichtbare Farbebenen und Rune-Farben als `COLR`/`CPAL`; die übrigen
Ebenenarten werden nicht in die Farbtabelle aufgenommen.

#### Hintergrundbild

`background` ist optional und beschreibt ein Referenzbild, das hinter den
Konturen dieser Ebene gezeichnet wird:

```json
{
  "path": "C:/scans/a-reference.png",
  "x": -87,
  "y": 828,
  "scale": 1.2,
  "opacity": 0.5,
  "visible": true
}
```

- `path` ist ein absoluter Pfad. Die Bilddatei bleibt außerhalb des Dokuments;
  Runes liest sie beim Zeichnen und lädt sie neu, sobald sich die Datei ändert.
  Fehlt die Datei, bleibt der Eintrag erhalten und der Inspector zeigt eine
  Warnung, statt das Bild zu entfernen.
- `x` und `y` sind die Position der linken oberen Bildecke in
  Fontkoordinaten; `y` wird nach oben positiv gemessen.
- `scale` ist die Anzahl Font-Einheiten pro Bildpixel. `opacity` liegt
  zwischen 0 und 1, `visible` schaltet nur die Anzeige um.
- Unterstützt werden PNG, JPEG, BMP und WebP.
- Das Feld wurde ohne Versionswechsel ergänzt: ältere Dateien ohne
  `background` laden als `null`, und ältere Runes-Versionen ignorieren das
  zusätzliche Feld. Die aktuelle Formatversion ist 2.

### Anchors

Jede Ebene kann Anker für Komponenten-Ausrichtung und spätere Mark-Syntax
tragen. Ein Anker ist ein benannter Punkt in Fontkoordinaten:

```json
{ "name": "top", "pos": { "x": 300, "y": 700 } }
```

- `name` ist frei wählbar und darf leer sein; die Oberfläche zeigt dann eine
  fortlaufende Bezeichnung an.
- `pos` verwendet dasselbe Koordinatensystem wie Pfadknoten (y nach oben,
  Ursprung auf der Grundlinie).
- Anker sind Teil der Ebene und werden mit ihr gespeichert, kopiert und
  versioniert; die aktuelle Formatversion ist 2.

### Shapes

Eine Ebene enthält eine geordnete Liste von Formen. Die Reihenfolge bestimmt
die Schichtung und später die Interpolationskompatibilität.

Pfad:

```json
{
  "kind": "path",
  "path": {
    "closed": true,
    "nodes": [
      { "pos": { "x": 50, "y": 0 }, "hin": { "x": 0, "y": 0 },
        "hout": { "x": 0, "y": 40 }, "smooth": false }
    ]
  }
}
```

- `pos` ist die Position des Knotens.
- `hin`/`hout` sind **relative** Griffvektoren zum Knoten; `{0,0}` bedeutet
  „kein Griff“.
- `smooth` markiert glatte Knoten, deren Griffe kollinear bleiben.
- `serif` (optional) hängt eine Serife an den Knoten:
  `{ "base": "_corner.serif", "mirrored": true, "scale": 0.8 }`. `base` nennt
  die Rune, deren erste offene Kontur die Serife zeichnet, um den Ursprung wie
  unten links an einem Stamm. `mirrored` (Standard `false`) legt den Fuß an
  das ankommende statt an das abgehende Segment, `scale` (Standard `1`) ist
  die Größe in diesem Master. Die Koordinaten des Pfads bleiben die ohne
  Serife; eingerechnet wird sie erst beim Zeichnen und Exportieren.
- Konturen, deren Fläche sich überlappt, werden nach der Non-Zero-Regel
  vereinigt; Zähler (Löcher) entstehen durch entgegengesetzte Laufrichtung.
- Boolesche Operationen erzeugen ausschließlich gewöhnliche Pfade dieses
  Schemas: eine Kontur pro Ergebnisform, Löcher als eigene, gegenläufig
  gewundene Pfade. Es gibt keine zusätzlichen Felder; ältere Dateien bleiben
  unverändert lesbar; die aktuelle Formatversion ist 2.

Komponente:

```json
{
  "kind": "component",
  "component": {
    "base": "A",
    "transform": { "a": 1, "b": 0, "c": 0, "d": 1, "tx": 0, "ty": 0 }
  }
}
```

`base` referenziert den Namen einer anderen Rune. `transform` ist eine affine
Matrix (`x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`). Komponenten dürfen
verschachtelt sein; Runes löst sie rekursiv bis Tiefe 6 auf.

### Anker und Hilfslinien

```json
{ "name": "top", "pos": { "x": 300, "y": 700 } }
```

```json
{ "pos": { "x": 0, "y": 500 }, "angle": 0, "axis": "horizontal",
  "name": "", "global": false, "locked": false }
```

`axis` ist `horizontal`, `vertical` oder `angled`. Bei waagerechten Linien
bestimmt `pos.y` die gemessene Höhe (`pos.x` wird ignoriert), bei senkrechten
`pos.x` die Position (`pos.y` wird ignoriert). `locked` verhindert das Ziehen
auf der Zeichenfläche, nicht das Eintragen einer Zahl im Inspector. `global`
ist als masterweite Linie vorgesehen und wird warm eingefärbt; der Editor legt
in dieser Version ebene-lokale Linien an und zeigt jede Linie auf der Ebene,
in der sie gespeichert ist. `angled` wird gespeichert, aber noch nicht
schräg gezeichnet – die Bedienung erzeugt ausschließlich waagerechte und
senkrechte Linien. Hilfslinien gehören bereits zum Format; die aktuelle
Formatversion ist 2.

## Kerning

```json
{ "left": "A", "right": "V", "value": -80 }
```

```json
{ "left": "Round", "right": "Round", "value": -40,
  "leftIsGroup": true, "rightIsGroup": true }
```

Paare werden pro Schreibrichtung in Font-Units gespeichert. `leftIsGroup` und
`rightIsGroup` sind optional und standardmäßig `false`; sie markieren, dass
der jeweilige Name eine Kerning-Gruppe statt eines Glyphen meint. Ältere
Dateien ohne diese Felder laden unverändert; die aktuelle Formatversion ist 4.

Die Gruppen eines Glyphen stehen in `leftGroup` und `rightGroup` der Rune.
Beim Auflösen gilt: ein Glyph-Paar (`false`/`false`) ist eine Ausnahme und
gewinnt immer; danach folgen Glyph/Gruppe, Gruppe/Glyph und zuletzt
Gruppe/Gruppe. Ein Wert von `0` bedeutet keinen Eintrag – das Kerning-Fenster
entfernt den Eintrag dann aus der Liste, es sei denn, er überschreibt einen
Gruppenwert oder das Standard-Kerning.

`default_kerning` gilt schriftweit für jedes Glyphenpaar, für das weder ein
Glyph- noch ein Gruppenpaar existiert (Rangfolge: Paar > Gruppe > Standard).
Markierungen (Kategorie `Mark`), Trenner wie das Leerzeichen (Kategorie
`Separator`) und Glyphen ohne Breite im ersten Master bekommen ihn nie. Ist
ein Standard gesetzt, bleibt jeder Eintrag mit `0` erhalten, weil er den
Standard für genau dieses Paar abschaltet. Das Feld wird nur geschrieben,
wenn es von `0` abweicht; ältere Dateien laden mit `0`. Wie die Paare gilt
der Wert für alle Master gleich. Der OpenType-Export hängt an die
Kerning-Lookup eine letzte PairPos-Untertabelle (Format 2) an, deren Klasse 0
den Standard trägt; die Klassen-Untertabellen davor füllen leere Zellen
ebenfalls mit ihm. Der UFO-Export legt ihn als `com.runes.defaultKerning` in
`lib.plist` ab, der UFO-Import liest ihn von dort. Glyphs-Dateien und der
OpenType-Import kennen keinen Standardwert und lassen ihn bei `0`.

## Validierung beim Laden

1. UTF-8-JSON lesen; beschädigtes oder abgeschnittenes JSON abweisen.
2. `format` prüfen, `format_version` gegen die unterstützte Version abgleichen.
   Eine zukünftige Version wird vor dem Font-Body abgewiesen.
3. Mindestens einen Master und ein positives, endliches `units_per_em`
   verlangen; `active_master` auf den gültigen Bereich begrenzen.
4. Fehlende Masterebenen ergänzen, Ebenen entfernter Master verwerfen
   (`Font::repair_layers`).
5. Unbekannte Kategorien auf `other` abbilden (Serde-Default).
6. Fehlerhafte Dateien werden nicht überschrieben; die Oberfläche nennt Grund,
   Pfad und – falls vorhanden – die technische Detailmeldung. Das aktuell
   geöffnete Dokument bleibt dabei unverändert.

## Beispiele

Ein vollständiges Beispielprojekt liegt unter
[`examples/specimen.runes`](examples/specimen.runes). Es enthält Konturen mit
Löchern, Komponenten, Anker, eine Sicherungsebene, Kerning und Metadaten im
hier beschriebenen Format. Neue Dokumente legt die Anwendung über „New
Document“ an und speichert sie als UTF-8-JSON nach demselben Schema.
