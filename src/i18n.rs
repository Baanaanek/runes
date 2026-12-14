//! Small localization layer. English phrases are the stable resource keys;
//! German is the default and the table below provides the display text.
//! Dutch has its own tables in `nl` and `handbook_nl`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    De,
    En,
    Nl,
}

impl Lang {
    /// Every interface language, in the order the preferences offer them.
    pub const ALL: [Lang; 3] = [Lang::De, Lang::En, Lang::Nl];

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::De => "Deutsch",
            Lang::En => "English",
            Lang::Nl => "Nederlands",
        }
    }

    /// German and Dutch need the accented letters of Latin-1 (ä, ß, é, ë, ï …)
    /// in a new font.
    pub fn wants_latin1(self) -> bool {
        matches!(self, Lang::De | Lang::Nl)
    }
}

#[cfg(not(test))]
static LANG: AtomicU8 = AtomicU8::new(0);

// Tests run side by side, so each one has its own language.
#[cfg(test)]
thread_local!(static LANG: AtomicU8 = const { AtomicU8::new(0) });

#[cfg(not(test))]
fn with_lang<R>(read: impl FnOnce(&AtomicU8) -> R) -> R {
    read(&LANG)
}

#[cfg(test)]
fn with_lang<R>(read: impl FnOnce(&AtomicU8) -> R) -> R {
    LANG.with(read)
}

pub fn lang() -> Lang {
    match with_lang(|lang| lang.load(Ordering::Relaxed)) {
        0 => Lang::De,
        2 => Lang::Nl,
        _ => Lang::En,
    }
}

pub fn set_lang(lang: Lang) {
    let value = match lang {
        Lang::De => 0,
        Lang::En => 1,
        Lang::Nl => 2,
    };
    with_lang(|lang| lang.store(value, Ordering::Relaxed));
}

mod handbook_de;
mod handbook_nl;
mod nl;
mod rune_names;

pub use rune_names::localized_rune_name;

#[cfg(not(test))]
static RUNE_NAMES: AtomicU8 = AtomicU8::new(1);

#[cfg(test)]
thread_local!(static RUNE_NAMES: AtomicU8 = const { AtomicU8::new(1) });

fn with_rune_names<R>(read: impl FnOnce(&AtomicU8) -> R) -> R {
    #[cfg(not(test))]
    return read(&RUNE_NAMES);
    #[cfg(test)]
    return RUNE_NAMES.with(read);
}

/// Whether the Font View shows rune names in the interface language.
pub fn set_localized_rune_names(on: bool) {
    with_rune_names(|flag| flag.store(on as u8, Ordering::Relaxed));
}

pub fn localized_rune_names() -> bool {
    with_rune_names(|flag| flag.load(Ordering::Relaxed)) != 0
}

/// The label of a rune in the Font View: a readable name such as "a Trema"
/// in German or Dutch, otherwise the real glyph name.
pub fn rune_label(name: &str) -> std::borrow::Cow<'_, str> {
    if !localized_rune_names() {
        return name.into();
    }
    match localized_rune_name(name, lang()) {
        Some(label) => label.into(),
        None => name.into(),
    }
}

/// Returns the display text for a stable English key.
pub fn t(key: &'static str) -> &'static str {
    type Table = HashMap<&'static str, &'static str>;
    // Every label of every frame comes through here.
    static GERMAN: OnceLock<Table> = OnceLock::new();
    static DUTCH: OnceLock<Table> = OnceLock::new();
    // The first entry of a key counts.
    let table = match lang() {
        Lang::En => return key,
        Lang::De => GERMAN.get_or_init(|| {
            handbook_de::DE
                .iter()
                .rev()
                .chain(DE.iter().rev())
                .copied()
                .collect()
        }),
        Lang::Nl => DUTCH.get_or_init(|| {
            handbook_nl::NL
                .iter()
                .rev()
                .chain(nl::NL.iter().rev())
                .copied()
                .collect()
        }),
    };
    table.get(key).copied().unwrap_or(key)
}

/// Whether the table has a German text for `key`; some are spelled alike.
#[cfg(test)]
pub(crate) fn has_german(key: &str) -> bool {
    DE.iter().any(|(english, _)| *english == key)
}

/// Whether the tables have a Dutch text for `key`.
#[cfg(test)]
pub(crate) fn has_dutch(key: &str) -> bool {
    nl::NL
        .iter()
        .chain(handbook_nl::NL)
        .any(|(english, _)| *english == key)
}

/// Singular/plural helper for short nouns.
pub fn tn(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 {
        t(one)
    } else {
        t(many)
    }
}

/// Display name for a Runes script. Unknown scripts pass through unchanged.
pub fn script_label(script: &str) -> String {
    let key = match script {
        "Latin" => "Latin",
        "Greek" => "Greek",
        "Cyrillic" => "Cyrillic",
        "Common" => "Common",
        "Gothic" => "Gothic",
        "Black Letter" => "Black Letter",
        other => return other.to_string(),
    };
    t(key).to_string()
}

/// Display name for a Glyphs subcategory. Unknown values pass through
/// unchanged so new reference data never disappears from the sidebar.
pub fn sub_category_label(sub_category: &str) -> String {
    let label = match (lang(), sub_category) {
        (Lang::En, _) => return sub_category.to_string(),
        (Lang::De, "Nonspacing") => "Nicht raumgreifend",
        (Lang::De, "Spacing") => "Mit Vorbreite",
        (Lang::De, "Modifier") => "Modifikator",
        (Lang::De, "Superscript") => "Hochgestellt",
        (Lang::De, "Spacing Combining") => "Kombinierend mit Vorbreite",
        (Lang::De, "Decimal Digit") => "Dezimalziffer",
        (Lang::De, "Currency") => "Währung",
        (Lang::De, "Math") => "Mathematisch",
        (Lang::De, "Arrow") => "Pfeil",
        (Lang::De, "Parenthesis") => "Klammer",
        (Lang::De, "Dash") => "Strich",
        (Lang::De, "Quote") => "Anführungszeichen",
        (Lang::De, "Space") => "Leerraum",
        (Lang::De, "Format") => "Formatzeichen",
        (Lang::De, "Geometry") => "Geometrisch",
        (Lang::De, "Enclosing") => "Umschließend",
        (Lang::De, "Fraction") => "Bruch",
        (Lang::De, "Ligature") => "Ligatur",
        (Lang::De, "Small") => "Klein",
        (Lang::De, "Syllable") => "Silbe",
        (Lang::De, "Halfform") => "Halbform",
        (Lang::Nl, "Nonspacing") => "Zonder breedte",
        (Lang::Nl, "Spacing") => "Met breedte",
        (Lang::Nl, "Modifier") => "Modificator",
        (Lang::Nl, "Superscript") => "Superscript",
        (Lang::Nl, "Spacing Combining") => "Combinerend met breedte",
        (Lang::Nl, "Decimal Digit") => "Decimaal cijfer",
        (Lang::Nl, "Currency") => "Valuta",
        (Lang::Nl, "Math") => "Wiskundig",
        (Lang::Nl, "Arrow") => "Pijl",
        (Lang::Nl, "Parenthesis") => "Haakje",
        (Lang::Nl, "Dash") => "Streepje",
        (Lang::Nl, "Quote") => "Aanhalingsteken",
        (Lang::Nl, "Space") => "Spatie",
        (Lang::Nl, "Format") => "Opmaakteken",
        (Lang::Nl, "Geometry") => "Geometrisch",
        (Lang::Nl, "Enclosing") => "Omsluitend",
        (Lang::Nl, "Fraction") => "Breuk",
        (Lang::Nl, "Ligature") => "Ligatuur",
        (Lang::Nl, "Small") => "Klein",
        (Lang::Nl, "Syllable") => "Lettergreep",
        (Lang::Nl, "Halfform") => "Halve vorm",
        (_, other) => return other.to_string(),
    };
    label.to_string()
}

/// Fills a translated template with positional `{}` arguments.
pub fn tf(key: &'static str, args: &[String]) -> String {
    let mut out = String::new();
    let mut rest = t(key);
    for arg in args {
        match rest.find("{}") {
            Some(pos) => {
                out.push_str(&rest[..pos]);
                out.push_str(arg);
                rest = &rest[pos + 2..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// Localized `format!` for templates with positional arguments.
#[macro_export]
macro_rules! tr {
    ($key:expr $(, $arg:expr)* $(,)?) => {
        $crate::i18n::tf($key, &[$($arg.to_string()),*])
    };
}

const DE: &[(&str, &str)] = &[
    // Shell and menus
    ("Runes", "Runes"),
    ("Runes Lite", "Runes Lite"),
    ("Workspace", "Arbeitsumgebung"),
    (
        "A simpler drawing workspace. Advanced font production is hidden.",
        "Eine einfachere Zeichenumgebung. Fortgeschrittene Font-Produktion ist ausgeblendet.",
    ),
    (
        "The complete editor with masters, layers, plug-ins and font production.",
        "Der vollständige Editor mit Mastern, Ebenen, Plug-ins und Font-Produktion.",
    ),
    (
        "Runes Lite hides advanced font production while keeping every project intact.",
        "Runes Lite blendet fortgeschrittene Font-Produktion aus und lässt jedes Projekt unverändert.",
    ),
    (
        "Runes is the complete editor with masters, layers, plug-ins and font production.",
        "Runes ist der vollständige Editor mit Mastern, Ebenen, Plug-ins und Font-Produktion.",
    ),
    (
        "Switching workspaces never removes data. Hidden masters, layers, features and hints return when you switch back.",
        "Der Wechsel der Arbeitsumgebung löscht keine Daten. Ausgeblendete Master, Ebenen, Features und Hinweise erscheinen beim Zurückwechseln wieder.",
    ),
    ("Switched to Runes Lite", "Zu Runes Lite gewechselt"),
    ("Switched to Runes", "Zu Runes gewechselt"),
    ("Layers are available in Runes.", "Ebenen sind in Runes verfügbar."),
    (
        "TrueType export is available in Runes.",
        "Der TrueType-Export ist in Runes verfügbar.",
    ),
    ("UFO import is available in Runes.", "Der UFO-Import ist in Runes verfügbar."),
    ("UFO export is available in Runes.", "Der UFO-Export ist in Runes verfügbar."),
    (
        "Variable fonts are available in Runes.",
        "Variable Fonts sind in Runes verfügbar.",
    ),
    ("Plug-ins are available in Runes.", "Plug-ins sind in Runes verfügbar."),
    ("File", "Datei"),
    ("Edit", "Bearbeiten"),
    ("View", "Ansicht"),
    ("Rune", "Rune"),
    ("Layer", "Ebene"),
    ("Path", "Pfad"),
    ("Window", "Fenster"),
    ("Help", "Hilfe"),
    ("Handbook", "Handbuch"),
    ("The complete editor", "Der vollständige Editor"),
    (
        "Masters, layers, features, hinting, color and plug-ins. Everything stays in one project.",
        "Master, Ebenen, Features, Hinting, Farbe und Plug-ins. Alles bleibt in einem Projekt.",
    ),
    ("The focused workspace", "Die reduzierte Arbeitsumgebung"),
    (
        "One master, the same drawing tools, and only the controls needed to finish a static font.",
        "Ein Master, dieselben Zeichenwerkzeuge und nur die Bedienelemente für eine statische Schrift.",
    ),
    ("{} steps", "{} Schritte"),
    ("Search the handbook…", "Handbuch durchsuchen…"),
    ("Search both handbooks", "Beide Handbücher durchsuchen"),
    ("Back to results", "Zurück zu den Treffern"),
    ("1 result", "1 Treffer"),
    ("No step matches your search.", "Kein Schritt passt zu deiner Suche."),
    (
        "Try fewer or shorter words, or check the spelling.",
        "Versuche es mit weniger oder kürzeren Wörtern oder prüfe die Schreibweise.",
    ),
    (
        "Try fewer or shorter words, check the spelling, or search both handbooks.",
        "Versuche es mit weniger oder kürzeren Wörtern, prüfe die Schreibweise oder durchsuche beide Handbücher.",
    ),
    ("Open or create a project", "Projekt anlegen oder öffnen"),
    (
        "Use New, New from Rune Sets…, or Open. Projects are saved as .runes files. Ctrl+S saves to the current path; Ctrl+Shift+S chooses a new one.",
        "Nutze Neu, Neu aus Runensätzen… oder Öffnen. Projekte werden als .runes-Dateien gespeichert. Strg+S speichert in den aktuellen Pfad; Strg+Umschalt+S wählt einen neuen.",
    ),
    ("Draw and edit runes", "Runen zeichnen und bearbeiten"),
    (
        "The Font View sidebar groups runes by category and writing system. Open a chevron to narrow the grid; undrawn runes appear as light ghost letters. Double-click a rune to open it in Edit View, where the tool capsule holds Select, Pen, Pencil, Rectangle, Ellipse, Rotate, Scale, Anchor, Guides, Measure, Zoom and Hand. Every tool, layer kind and Inspector section now has its own monoline icon.",
        "Die Seitenleiste der Font-Ansicht gruppiert Runen nach Kategorie und Schriftsystem. Öffne einen Pfeil, um das Raster einzugrenzen; ungezeichnete Runen erscheinen als helle Geisterbuchstaben. Doppelklicke eine Rune, um sie in der Edit-Ansicht zu öffnen; die Werkzeugkapsel enthält Auswahl, Stift, Bleistift, Rechteck, Ellipse, Drehen, Skalieren, Anker, Hilfslinien, Messen, Zoom und Hand. Jedes Werkzeug, jede Ebenenart und jeder Inspector-Abschnitt trägt sein eigenes Monoline-Symbol.",
    ),
    ("Work with masters and layers", "Mit Mastern und Ebenen arbeiten"),
    (
        "Font Info → Masters creates, duplicates, reorders and edits masters. Layer adds backup and color layers; the Inspector switches the active layer. Switching never changes outlines in the other layers.",
        "Font-Info → Master legt Master an, dupliziert, sortiert und bearbeitet sie. Ebene fügt Sicherungs- und Farbschichten hinzu; der Inspector wechselt die aktive Ebene. Beim Wechsel bleiben die Konturen der anderen Ebenen unverändert.",
    ),
    ("Set metrics and kerning", "Metriken und Kerning einstellen"),
    (
        "Edit width, LSB and metric keys in the Inspector. Ctrl+K opens Kerning with pair and group kerning plus exceptions. The preview uses the active master, and every change can be undone.",
        "Bearbeite Breite, LSB und Metrik-Schlüssel im Inspector. Strg+K öffnet das Kerning mit Paar- und Gruppenkerning sowie Ausnahmen. Die Vorschau nutzt den aktiven Master; jede Änderung lässt sich rückgängig machen.",
    ),
    ("Finish features and variants", "Features und Varianten fertigstellen"),
    (
        "In Font Info, Features edits GSUB code, Interpolation blends two masters, Variable defines axes and named instances, and Parameters stores custom values. Font Info applies the draft only when you press Done.",
        "In der Font-Info bearbeitet Features den GSUB-Code, Interpolation verschmilzt zwei Master, Variable definiert Achsen und benannte Instanzen, und Parameter speichert eigene Werte. Die Font-Info übernimmt den Entwurf erst mit Fertig.",
    ),
    ("Export the font", "Schrift exportieren"),
    (
        "File → Export as OpenType… writes one master as TrueType or CFF, or the variable design space as TrueType. Export as SVG… and Export UFO… cover vector and interchange output. Save the .runes project separately.",
        "Datei → Als OpenType exportieren… schreibt einen Master als TrueType oder CFF oder den variablen Designraum als TrueType. Als SVG exportieren… und Als UFO exportieren… decken Vektor- und Austauschformate ab. Speichere das .runes-Projekt separat.",
    ),
    ("Choose the workspace", "Arbeitsumgebung wählen"),
    (
        "The Runes | Runes Lite switch in the title bar changes the visible tools. Both workspaces open the same project; switching back to Runes restores masters, layers, features, hints and color layers.",
        "Der Umschalter Runes | Runes Lite in der Kopfleiste ändert die sichtbaren Werkzeuge. Beide Arbeitsumgebungen öffnen dasselbe Projekt; zurück in Runes erscheinen Master, Ebenen, Features, Hinweise und Farbschichten wieder.",
    ),
    (
        "The start window and File menu work as in Runes. Lite saves the same .runes file with the complete project, even though it shows only the first master.",
        "Startfenster und Datei-Menü funktionieren wie in Runes. Lite speichert dieselbe .runes-Datei mit dem vollständigen Projekt, zeigt aber nur den ersten Master.",
    ),
    (
        "Double-click a rune in Font View. Lite edits the first master layer with the same drawing tools, path operations and undo history. The Layers and Hinting sections stay hidden.",
        "Doppelklicke eine Rune in der Font-Ansicht. Lite bearbeitet die erste Masterebene mit denselben Zeichenwerkzeugen, Pfadoperationen und demselben Undo-Verlauf. Ebenen- und Hinting-Bereiche bleiben ausgeblendet.",
    ),
    ("Set metrics and pair kerning", "Metriken und Paar-Kerning einstellen"),
    (
        "Width, LSB and metric keys stay in the Inspector. Ctrl+K opens Kerning for individual pairs and exceptions; group kerning and group mode are hidden. The preview draws only the first master.",
        "Breite, LSB und Metrik-Schlüssel bleiben im Inspector. Strg+K öffnet das Kerning für einzelne Paare und Ausnahmen; Gruppenkerning und Gruppenmodus sind ausgeblendet. Die Vorschau zeichnet nur den ersten Master.",
    ),
    ("Finish the font", "Schrift fertigstellen"),
    (
        "Font Info shows Font, Exports and Notes. There are no master, interpolation, variable, feature or parameter tabs. OpenType export is always a static single-master CFF font.",
        "Die Font-Info zeigt Schrift, Exporte und Notizen. Master-, Interpolations-, Variablen-, Feature- und Parameter-Tabs fehlen. Der OpenType-Export ist immer eine statische CFF-Schrift mit einem Master.",
    ),
    ("Know the limits", "Die Grenzen kennen"),
    (
        "Lite hides multiple masters, variable fonts, layers, plug-ins and Python, feature code, custom parameters, manual hints, color layers, master management and group kerning. TTF and UFO export, UFO import and feature import are unavailable.",
        "Lite blendet Multiple-Master, variable Schriften, Ebenen, Plug-ins und Python, Feature-Code, eigene Parameter, manuelles Hinting, Farbschichten, Masterverwaltung und Gruppenkerning aus. TTF- und UFO-Export sowie UFO- und Feature-Import stehen nicht zur Verfügung.",
    ),
    ("Return to Runes", "Zurück zu Runes"),
    (
        "Choose Runes in the title bar or under Settings → Workspace. The full editor returns, including every hidden layer and master. Lite never deletes project data; it only changes what is visible.",
        "Wähle Runes in der Kopfleiste oder unter Einstellungen → Arbeitsumgebung. Der vollständige Editor erscheint mit allen ausgeblendeten Ebenen und Mastern. Lite löscht keine Projektdaten, sondern ändert nur die Sichtbarkeit.",
    ),
    (
        "Ctrl+N · Ctrl+O · Ctrl+S · Ctrl+Shift+S",
        "Strg+N · Strg+O · Strg+S · Strg+Umschalt+S",
    ),
    ("V P B R O T S A G M Z H", "V P B R O T S A G M Z H"),
    ("Ctrl+N · Ctrl+O · Ctrl+S", "Strg+N · Strg+O · Strg+S"),
    ("About Runes", "Über Runes"),
    ("Preferences", "Einstellungen"),
    ("Preferences…", "Einstellungen…"),
    ("Quit Runes", "Runes beenden"),
    ("New", "Neu"),
    ("New from Rune Sets…", "Neu aus Runensätzen…"),
    ("Offer the sample font on the start window", "Beispielschrift im Startfenster anbieten"),
    ("Open…", "Öffnen…"),
    ("Open", "Öffnen"),
    ("Save", "Speichern"),
    ("Save As…", "Speichern unter…"),
    ("Export as SVG…", "Als SVG exportieren…"),
    ("Export as OpenType…", "Als OpenType exportieren…"),
    ("Export OpenType", "OpenType exportieren"),
    ("Static TrueType", "Statische TrueType-Schrift"),
    ("CFF OpenType", "CFF-OpenType-Schrift"),
    ("Cubic outlines, metrics and names for one master.", "Kubische Umrisse, Metriken und Namen für einen Master."),
    ("Outline format", "Umrissformat"),
    ("TrueType", "TrueType"),
    ("OpenType CFF", "OpenType CFF"),
    (
        "Cubic CFF outlines, one master.",
        "Kubische CFF-Umrisse, ein Master.",
    ),
    (
        "Quadratic TrueType outlines.",
        "Quadratische TrueType-Umrisse.",
    ),
    (
        "Exports fvar axes and instances, plus gvar deltas interpolated from every master. Masks are resolved; CFF is available for single-master exports.",
        "Exportiert fvar-Achsen und Instanzen sowie aus allen Mastern interpolierte gvar-Deltas. Masken werden aufgelöst; CFF ist für Einzelmaster-Exporte verfügbar.",
    ),
    (
        "Masks are resolved before export; feature code and color glyphs are included. CFF keeps the original cubic curves.",
        "Masken werden vor dem Export aufgelöst; Feature-Code und Farbglyphen sind enthalten. CFF behält die ursprünglichen kubischen Kurven.",
    ),
    ("Import", "Importieren"),
    ("Open Recent", "Zuletzt geöffnet"),
    ("Clear Menu", "Liste leeren"),
    ("OpenType Font…", "OpenType-Schrift…"),
    ("UFO Package…", "UFO-Paket…"),
    ("Export UFO…", "Als UFO exportieren…"),
    ("{} imported as OpenType", "{} als OpenType importiert"),
    ("{} imported from UFO", "{} aus UFO importiert"),
    ("Glyphs File…", "Glyphs-Datei…"),
    ("Glyphs File", "Glyphs-Datei"),
    ("{} imported from Glyphs", "{} aus Glyphs importiert"),
    ("Glyphs import is available in Runes.", "Der Glyphs-Import ist in Runes verfügbar."),
    ("Exported {} as UFO", "{} als UFO exportiert"),
    ("Outlines, metrics and names for one master.", "Umrisse, Metriken und Namen für einen Master."),
    (
        "Variable axes can now be exported as fvar, gvar and HVAR.",
        "Variable Achsen können jetzt als fvar, gvar und HVAR exportiert werden.",
    ),
    ("{} glyphs", "{} Glyphen"),
    ("{} units per em", "{} Einheiten pro Em"),
    ("Font Info", "Font-Info"),
    ("Font Info…", "Font-Info…"),
    ("Close", "Schließen"),
    ("Close document", "Dokument schließen"),
    ("Undo", "Rückgängig"),
    ("Redo", "Wiederholen"),
    ("Cut", "Ausschneiden"),
    ("Copy", "Kopieren"),
    ("Paste", "Einfügen"),
    ("Duplicate", "Duplizieren"),
    ("Select All", "Alles auswählen"),
    ("Deselect All", "Auswahl aufheben"),
    ("Delete", "Löschen"),
    ("Font View", "Font-Ansicht"),
    ("Edit View", "Edit-Ansicht"),
    ("Zoom In", "Vergrößern"),
    ("Zoom Out", "Verkleinern"),
    ("Zoom to Fit", "Auf Fenster einpassen"),
    ("Show Metrics", "Metriken anzeigen"),
    ("Show Grid", "Raster anzeigen"),
    ("Show Nodes", "Knoten anzeigen"),
    ("Add Rune", "Rune hinzufügen"),
    ("Duplicate Rune", "Rune duplizieren"),
    ("Create Component from Selection", "Komponente aus Auswahl erstellen"),
    (
        "Move the selected paths into a new base rune and link it as a component",
        "Verschiebt die ausgewählten Pfade in eine neue Basisrune und verknüpft sie als Komponente",
    ),
    ("Add Backup Layer", "Sicherungsebene hinzufügen"),
    ("Remove Layer", "Ebene entfernen"),
    ("Force Extremes", "Extrempunkte erzwingen"),
    ("Add Extremes", "Extrempunkte hinzufügen"),
    (
        "Alt-click: also split very short segments",
        "Alt-Klick: auch sehr kurze Segmente teilen",
    ),
    ("Make Node First", "Knoten an den Anfang"),
    ("Decompose Components", "Komponenten auflösen"),
    (
        "Expand every component of the active layer into paths",
        "Jede Komponente der aktiven Ebene in Pfade umwandeln",
    ),
    ("Reverse Contours", "Konturen umkehren"),
    ("Correct Path Direction", "Pfadrichtung korrigieren"),
    ("Tidy up Paths", "Pfade aufräumen"),
    ("Close Open Paths", "Offene Pfade schließen"),
    ("Start Window", "Startfenster"),
    ("Toggle Sidebar", "Seitenleiste umschalten"),
    ("Toggle Inspector", "Inspektor umschalten"),
    ("Keyboard Shortcuts", "Tastenkürzel"),
    ("A font editor for people who draw letters.", "Ein Font-Editor für alle, die Buchstaben zeichnen."),

    // Tools
    ("Select", "Auswahl"),
    ("Pen", "Stift"),
    ("Pencil", "Bleistift"),
    ("Rectangle", "Rechteck"),
    ("Ellipse", "Ellipse"),
    ("Zoom", "Zoom"),
    ("Hand", "Hand"),
    ("Measure", "Messen"),
    ("Anchor", "Anker"),
    ("Anchors", "Anker"),
    ("Anchor name", "Anker-Name"),
    ("Delete anchor", "Anker löschen"),
    ("Anchor deleted", "Anker gelöscht"),
    ("Nodes deleted", "Knoten gelöscht"),
    ("Alternative tools", "Alternative Werkzeuge"),
    ("Pixel", "Pixel"),
    ("Draw Pixels", "Pixel zeichnen"),
    ("Pixel preview: the rune as a screen shows it at a small size", "Pixelvorschau: die Rune, wie ein Bildschirm sie klein zeigt"),
    ("{} px/em", "{} px/em"),
    ("Grid spacing", "Rasterabstand"),
    ("parts", "Teile"),
    ("The canvas grid. The pixel tool draws pixels of this size.", "Das Raster der Zeichenfläche. Das Pixel-Werkzeug zeichnet Pixel dieser Größe."),
    (
        "No anchors. Pick the anchor tool (A) and click the canvas.",
        "Noch keine Anker. Wähle das Anker-Werkzeug (A) und klicke auf die Zeichenfläche.",
    ),
    ("Kerning", "Kerning"),
    ("Pair", "Paar"),
    ("Group", "Gruppe"),
    ("Kerning pairs", "Kerning-Paare"),
    ("No kerning entries yet. Choose two glyphs and set a value.", "Noch keine Kerning-Einträge. Wähle zwei Glyphen und setze einen Wert."),
    ("Increase kerning", "Kerning erhöhen"),
    ("Default kerning", "Standard-Kerning"),
    ("Default Kerning", "Standard-Kerning"),
    ("Decrease default kerning", "Standard-Kerning verringern"),
    ("Increase default kerning", "Standard-Kerning erhöhen"),
    (
        "Applies to every pair without a pair or group value. Marks such as accents, spaces and glyphs without width keep 0.",
        "Gilt für jedes Paar ohne eigenen Paar- oder Gruppenwert. Markierungen wie Akzente, Leerzeichen und Glyphen ohne Breite bleiben bei 0.",
    ),
    ("Decrease kerning", "Kerning verringern"),
    ("Delete entry", "Eintrag löschen"),
    ("Exception", "Ausnahme"),
    ("Exception overrides the group pair", "Die Ausnahme überschreibt das Gruppenpaar"),
    ("Group pair", "Gruppenpaar"),
    ("Group pairs", "Gruppenpaare"),
    ("Groups", "Gruppen"),
    ("Exceptions", "Ausnahmen"),
    ("No entry", "Kein Eintrag"),
    ("Left glyph", "Linker Glyph"),
    ("Right glyph", "Rechter Glyph"),
    ("Swap glyphs", "Glyphen tauschen"),
    ("Left group", "Linke Gruppe"),
    ("Right group", "Rechte Gruppe"),
    ("Groups belong to the glyph and apply in every pair.", "Gruppen gehören zum Glyphen und gelten in jedem Paar."),
    ("Set groups on both glyphs to edit a group pair.", "Setze an beiden Glyphen Gruppen, um ein Gruppenpaar zu bearbeiten."),
    ("Search pairs", "Paare suchen"),
    ("Add runes to kern them.", "Füge Runen hinzu, um sie zu kern."),
    (
        "Choose two glyphs to preview their kerning.",
        "Wähle zwei Glyphen, um ihr Kerning zu sehen.",
    ),
    ("Group pair is active.", "Das Gruppenpaar ist aktiv."),
    (
        "{} overrides the group pair ({})",
        "{} überschreibt das Gruppenpaar ({})",
    ),
    ("{} {} applies", "{} {} gilt"),
    (
        "Select a pair in the list or set a value for the current glyphs.",
        "Wähle ein Paar aus der Liste oder setze einen Wert für die aktuellen Glyphen.",
    ),
    ("No matches", "Keine Treffer"),
    ("units", "Einheiten"),
    ("Back to Font View", "Zurück zur Font-Ansicht"),
    ("Kerning value", "Kerning-Wert"),
    ("Pairs", "Paare"),
    ("Left side", "Linke Seite"),
    ("Right side", "Rechte Seite"),
    ("How a glyph kerns against the glyph before it.", "Wie ein Glyph zum Glyphen davor kernt."),
    ("How a glyph kerns against the glyph after it.", "Wie ein Glyph zum Glyphen danach kernt."),
    (
        "No groups on this side yet. Drag glyphs from the shelf or press Auto.",
        "Auf dieser Seite gibt es noch keine Gruppen. Ziehe Glyphen aus dem Regal oder drücke Auto.",
    ),
    ("Drag glyphs here to make a new group", "Glyphen hierher ziehen, um eine neue Gruppe anzulegen"),
    ("Unassigned", "Ohne Gruppe"),
    ("Auto", "Auto"),
    (
        "Propose groups for glyphs without one, from their base letter: aacute and abreve join a.",
        "Schlägt Gruppen für Glyphen ohne Gruppe vor, nach ihrem Grundbuchstaben: aacute und abreve kommen zu a.",
    ),
    ("Search glyphs", "Glyphen suchen"),
    ("Every glyph has a group on this side.", "Jeder Glyph hat auf dieser Seite eine Gruppe."),
    (
        "No groups to propose: every glyph built on a letter has a group.",
        "Keine Gruppen vorzuschlagen: Jeder Glyph, der auf einem Buchstaben aufbaut, hat eine Gruppe.",
    ),
    ("{} glyphs grouped by their base letter", "{} Glyphen nach ihrem Grundbuchstaben gruppiert"),
    (
        "Drag glyphs onto a group. Ctrl- or Shift-click selects several.",
        "Ziehe Glyphen auf eine Gruppe. Strg- oder Umschalt-Klick wählt mehrere.",
    ),
    ("Click, then choose a glyph below", "Anklicken, dann unten einen Glyphen wählen"),
    ("Ligatures", "Ligaturen"),
    ("Ligatures\tCtrl+L", "Ligaturen\tStrg+L"),
    ("Ctrl+L", "Strg+L"),
    ("Add Ligature", "Ligatur hinzufügen"),
    ("Ligatures in this font", "Ligaturen dieser Schrift"),
    (
        "No ligatures yet. Pick the characters on the right and press Create.",
        "Noch keine Ligaturen. Wähle rechts die Zeichen und drücke „Ligatur erstellen“.",
    ),
    ("Missing: {}", "Fehlt: {}"),
    ("Edit ligature", "Ligatur bearbeiten"),
    ("Delete ligature", "Ligatur löschen"),
    ("Add runes to build ligatures from them.", "Füge Runen hinzu, um Ligaturen daraus zu bauen."),
    ("New ligature", "Neue Ligatur"),
    ("Add a character", "Zeichen hinzufügen"),
    ("Remove the last character", "Letztes Zeichen entfernen"),
    ("Standard", "Standard"),
    ("Discretionary", "Bedingt"),
    ("Historical", "Historisch"),
    ("Required", "Erforderlich"),
    (
        "Standard ligatures (liga) are on by default in apps and browsers.",
        "Standardligaturen (liga) sind in Programmen und Browsern von Haus aus eingeschaltet.",
    ),
    (
        "Discretionary ligatures (dlig) appear only where the user switches them on.",
        "Bedingte Ligaturen (dlig) erscheinen nur, wo sie eingeschaltet werden.",
    ),
    (
        "Historical ligatures (hlig) appear only where the user switches them on.",
        "Historische Ligaturen (hlig) erscheinen nur, wo sie eingeschaltet werden.",
    ),
    (
        "Required ligatures (rlig) are always applied and cannot be switched off.",
        "Erforderliche Ligaturen (rlig) werden immer gesetzt und lassen sich nicht abschalten.",
    ),
    ("Create ligature", "Ligatur erstellen"),
    ("Ligature {} created", "Ligatur {} erstellt"),
    ("Choose a glyph for every character.", "Wähle für jedes Zeichen einen Glyphen."),
    (
        "Parts with a suffix such as .ss01 cannot be named in a ligature.",
        "Teile mit einer Endung wie .ss01 lassen sich nicht in einem Ligaturnamen nennen.",
    ),
    ("{} exists already.", "{} gibt es schon."),
    (
        "Creates {} from components placed one after another.",
        "Erstellt {} aus nebeneinander gesetzten Komponenten.",
    ),
    ("Choose characters", "Zeichen wählen"),
    ("Choose the characters of the ligature.", "Wähle die Zeichen der Ligatur."),
    ("Guides", "Hilfslinien"),
    ("Horizontal", "Waagerecht"),
    ("Vertical", "Senkrecht"),
    ("Add horizontal guide", "Waagerechte Hilfslinie hinzufügen"),
    ("Add vertical guide", "Senkrechte Hilfslinie hinzufügen"),
    ("Delete guide", "Hilfslinie löschen"),
    ("Guide deleted", "Hilfslinie gelöscht"),
    (
        "No guides. Pick the guides tool (G) and click the canvas; Shift-click makes a vertical guide.",
        "Noch keine Hilfslinien. Wähle das Hilfslinien-Werkzeug (G) und klicke auf die Zeichenfläche; Umschalt-Klick erzeugt eine senkrechte Linie.",
    ),
    (
        "Click: horizontal guide · Shift-click: vertical guide",
        "Klick: waagerechte Hilfslinie · Umschalt-Klick: senkrechte Hilfslinie",
    ),
    ("Rotate", "Drehen"),
    ("Scale", "Skalieren"),
    ("Back to Font View", "Zurück zur Font-Ansicht"),
    ("Fit", "Einpassen"),
    ("Metrics", "Metriken"),
    ("Metric keys", "Metrik-Schlüssel"),
    ("Vertical metrics", "Vertikale Metriken"),
    (
        "Drag a label on the canvas to adjust it.",
        "Beschriftung auf der Zeichenfläche ziehen.",
    ),
    ("Width key", "Breite"),
    ("LSB key", "LSB"),
    ("Apply metric keys", "Metrik-Schlüssel anwenden"),
    ("Align keys", "Angleichen"),
    ("Automatic", "Automatisch"),
    ("Set by a metric key", "Wird durch einen Metrik-Schlüssel gesetzt"),
    ("=A or =A+20", "=A oder =A+20"),
    ("Unknown target", "Ziel nicht gefunden"),
    ("Cyclic key", "Zyklischer Schlüssel"),
    ("{} metrics aligned", "{} Metriken angeglichen"),
    ("{} keys unresolved", "{} Schlüssel nicht auflösbar"),
    ("Metrics are already aligned", "Metriken sind bereits angeglichen"),
    ("Nodes", "Knoten"),
    ("Grid", "Raster"),
    ("Open a rune from the Font View", "Rune aus der Font-Ansicht öffnen"),
    ("No rune open", "Keine Rune geöffnet"),
    (
        "Use the pen (P), pencil (B) or shape tools to draw",
        "Zeichne mit Stift (P), Bleistift (B) oder Formwerkzeugen",
    ),
    ("Select points to transform", "Punkte zum Transformieren auswählen"),
    ("Undo (Ctrl+Z)", "Rückgängig (Strg+Z)"),
    ("Redo (Ctrl+Shift+Z)", "Wiederholen (Strg+Umschalt+Z)"),
    ("Zoom out", "Verkleinern"),
    ("Zoom in", "Vergrößern"),

    // Start window
    ("Recent", "Zuletzt verwendet"),
    ("Document", "Dokument"),
    ("Documents", "Dokumente"),
    ("Nothing here yet — start with a new document.", "Noch nichts vorhanden – beginne mit einem neuen Dokument."),
    (
        "Runes saves projects as .runes files. Use Font Info to configure masters, metrics, exports and feature code.",
        "Runes speichert Projekte als .runes-Dateien. Font-Info verwaltet Master, Metriken, Exporte und Feature-Code.",
    ),
    ("Welcome to Runes", "Willkommen bei Runes"),
    ("What would you like to draw today?", "Was möchtest du heute zeichnen?"),
    ("Start", "Beginnen"),
    ("Choose scripts and symbols", "Schriftsysteme und Symbole wählen"),
    ("Sample Font", "Beispielschrift"),
    ("Runes Grotesk in two masters", "Runes Grotesk in zwei Mastern"),
    ("Getting Started", "Erste Schritte"),
    ("Font Settings", "Font-Einstellungen"),
    ("Show window on startup", "Startfenster beim Start anzeigen"),
    ("New Document", "Neues Dokument"),
    ("Basic Latin, ready to draw", "Basis-Latein, bereit zum Zeichnen"),
    ("Missing file", "Datei fehlt"),

    // Font view
    ("Grid view", "Rasteransicht"),
    ("List view", "Listenansicht"),
    ("Edit Rune", "Rune bearbeiten"),
    ("Delete selected runes", "Ausgewählte Runen löschen"),
    ("Duplicate selected runes", "Ausgewählte Runen duplizieren"),
    ("Add rune", "Rune hinzufügen"),
    ("Search runes", "Runen suchen"),
    ("All", "Alle"),
    ("All runes", "Alle Runen"),
    ("Categories", "Kategorien"),
    ("Subcategories", "Unterkategorien"),
    ("Languages", "Sprachen"),
    ("Latin", "Lateinisch"),
    ("Greek", "Griechisch"),
    ("Cyrillic", "Kyrillisch"),
    ("Common", "Gemeinsam"),
    ("Gothic", "Gotisch"),
    ("Black Letter", "Blackletter"),
    ("Show all runes", "Alle Runen anzeigen"),
    ("Expand", "Ausklappen"),
    ("Collapse", "Einklappen"),
    ("{} selected", "{} ausgewählt"),
    ("{} of {} glyphs", "{} von {} Glyphen"),
    ("Draw a rune to fill this cell", "Zeichne eine Rune, um diese Zelle zu füllen"),
    ("No recently used documents", "Noch keine zuletzt verwendeten Dokumente"),
    ("Scripts in this category", "Schriftsysteme dieser Kategorie"),
    ("Categories in this script", "Kategorien dieses Schriftsystems"),
    ("Show layer", "Ebene anzeigen"),
    ("Hide layer", "Ebene ausblenden"),
    ("Add layer", "Ebene hinzufügen"),
    ("Layer options", "Ebenenoptionen"),
    ("Layer filters", "Ebenenfilter"),
    ("Scripts", "Schriftsysteme"),
    ("Masters", "Master"),
    ("{} results", "{} Treffer"),
    ("{} runes", "{} Runen"),
    ("No runes match this filter", "Keine Runen passen zu diesem Filter"),
    ("RUN", "RUN"),
    ("NAME", "NAME"),
    ("UNICODE", "UNICODE"),
    ("WIDTH", "BREITE"),
    ("CATEGORY", "KATEGORIE"),
    ("Unsaved changes", "Ungespeicherte Änderungen"),
    ("All changes saved", "Alle Änderungen gespeichert"),
    ("Double-click a rune to edit", "Doppelklicke eine Rune zum Bearbeiten"),
    ("Letters", "Buchstaben"),
    ("Numbers", "Zahlen"),
    ("Separators", "Trenner"),
    ("Punctuation", "Satzzeichen"),
    ("Symbols", "Symbole"),
    ("Marks", "Markierungen"),
    ("Other", "Sonstige"),
    ("Letter", "Buchstabe"),
    ("Number", "Zahl"),
    ("Separator", "Trenner"),
    ("Symbol", "Symbol"),
    ("Mark", "Markierung"),
    ("Custom", "Benutzerdefiniert"),
    ("Unencoded", "Unkodiert"),
    ("Master", "Master"),
    ("Backup", "Sicherung"),
    ("Intermediate", "Zwischenebene"),
    ("Alternate", "Alternative"),
    ("Color", "Farbe"),
    ("Background", "Hintergrund"),

    // Inspector
    ("Name", "Name"),
    ("Rune name", "Runenname"),
    ("Unicode", "Unicode"),
    ("Width", "Breite"),
    ("LSB", "LSB"),
    ("Kerning", "Kerning"),
    ("left group", "links"),
    ("right group", "rechts"),
    ("Colour", "Farbe"),
    ("Category", "Kategorie"),
    ("Paths & layers", "Pfade & Ebenen"),
    ("Contours", "Konturen"),
    ("Points", "Punkte"),
    ("Components", "Komponenten"),
    ("Component semantics", "Komponenten-Semantik"),
    ("Semantic", "Semantik"),
    ("Plain", "Normal"),
    ("Smart", "Smart"),
    ("Cap", "Kappe"),
    ("Corner", "Ecke"),
    ("Base anchor", "Basis-Anker"),
    ("Target anchor", "Ziel-Anker"),
    ("Optional anchor in the base rune", "Optionaler Anker in der BasisRune"),
    ("Optional anchor in this layer", "Optionaler Anker in dieser Ebene"),
    (
        "Smart components align the base anchor with the same-named anchor in this layer.",
        "Smart-Komponenten richten den Basis-Anker am gleichnamigen Anker dieser Ebene aus.",
    ),
    (
        "Cap and corner components keep their shape rigid and stay attached at the anchor.",
        "Kappen- und Ecken-Komponenten behalten ihre Form und bleiben am Anker befestigt.",
    ),
    ("Cap anchor", "Kappen-Anker"),
    ("Corner anchor", "Ecken-Anker"),
    ("Smart anchor", "Smart-Anker"),
    ("No components in this layer", "Keine Komponenten in dieser Ebene"),
    ("Layers", "Ebenen"),
    ("Note", "Notiz"),
    ("Selection", "Auswahl"),
    ("Nothing selected", "Nichts ausgewählt"),
    ("Size", "Größe"),
    ("Reverse", "Umkehren"),
    ("Remove layer", "Ebene entfernen"),
    ("Add backup layer", "Sicherungsebene hinzufügen"),
    ("Boolean Operations", "Boolesche Operationen"),
    ("Path Operations", "Pfadoperationen"),
    ("Union", "Vereinigen"),
    ("Subtract", "Subtrahieren"),
    ("Intersect", "Schnittmenge"),
    ("Exclude", "Ausschluss"),
    (
        "Merge all selected paths into one shape",
        "Vereinigt alle ausgewählten Pfade zu einer Form, auch solche, die sich nicht berühren",
    ),
    (
        "Cut the frontmost selected path out of the paths beneath it",
        "Schneidet den vordersten ausgewählten Pfad aus den Pfaden darunter aus",
    ),
    (
        "Keep only what the frontmost selected path covers of the others",
        "Behält nur, was der vorderste ausgewählte Pfad von den übrigen bedeckt",
    ),
    (
        "Keep only where the frontmost path and the others do not overlap",
        "Behält nur, wo sich der vorderste Pfad und die übrigen nicht überlappen",
    ),
    (
        "Select at least two closed paths.",
        "Wähle mindestens zwei geschlossene Pfade aus.",
    ),
    ("Boolean operation applied", "Boolesche Operation angewendet"),
    ("Remove Overlap", "Überlappungen entfernen"),
    (
        "Merge overlapping contours into clean outlines",
        "Verschmilzt überlappende Konturen zu sauberen Umrissen",
    ),
    (
        "Select at least one closed path.",
        "Wähle mindestens einen geschlossenen Pfad aus.",
    ),
    (
        "Scope: selection or whole layer.",
        "Bereich: Auswahl oder ganze Ebene.",
    ),
    ("Remove Overlap applied", "Überlappungen entfernt"),
    ("No overlaps to remove.", "Keine Überlappungen zu entfernen."),
    ("Fit Curve", "Kurve anpassen"),
    ("Reverse Direction", "Richtung umkehren"),
    (
        "Flip the selected contours while keeping their geometry",
        "Kehrt die ausgewählten Konturen um, ohne ihre Form zu verändern",
    ),
    (
        "Select at least one path with two nodes.",
        "Wähle mindestens eine Kontur mit mindestens zwei Knoten aus.",
    ),
    ("Nothing to reverse.", "Nichts umzukehren."),
    ("contour", "Kontur"),
    ("contours", "Konturen"),
    ("clockwise", "im Uhrzeigersinn"),
    ("counter-clockwise", "gegen den Uhrzeigersinn"),
    ("mixed directions", "gemischte Richtungen"),
    ("open contour", "offene Kontur"),
    ("contour reversed", "Kontur umgekehrt"),
    ("contours reversed", "Konturen umgekehrt"),
    (
        "Fit or refit the selected segments as smooth Bézier curves",
        "Wandelt die ausgewählten Segmente in glatte Bézierkurven um",
    ),
    (
        "Select at least one segment (two adjacent nodes).",
        "Wähle mindestens ein Segment (zwei benachbarte Knoten) aus.",
    ),
    (
        "Selected segments get smooth Bézier handles.",
        "Ausgewählte Segmente erhalten glatte Bézier-Griffe.",
    ),
    ("Nothing to fit.", "Nichts anzupassen."),
    ("segment fitted", "Segment angepasst"),
    ("segments fitted", "Segmente angepasst"),
    ("The result is empty", "Das Ergebnis ist leer"),
    (
        "The frontmost path does not overlap the other selected paths.",
        "Der vorderste Pfad überlappt keinen der übrigen ausgewählten Pfade.",
    ),
    (
        "The path drawn last acts on the others. Rest on a button to preview the result.",
        "Der zuletzt gezeichnete Pfad wirkt auf die übrigen. Zeige auf eine Schaltfläche, um das Ergebnis vorab zu sehen.",
    ),
    ("closed path", "geschlossener Pfad"),
    ("closed paths", "geschlossene Pfade"),
    ("Select this path", "Diesen Pfad auswählen"),
    ("Mask", "Maske"),
    ("Use as mask", "Als Maske verwenden"),
    ("Remove mask", "Maskierung aufheben"),
    (
        "A mask on the bottom layer has nothing to clip.",
        "Eine Maske auf der untersten Ebene hat keine Ebene zum Beschneiden.",
    ),
    (
        "An empty mask hides all layers below.",
        "Eine leere Maske blendet alle Ebenen darunter aus.",
    ),
    ("{} pts · {}", "{} Punkte · {}"),
    ("closed", "geschlossen"),
    ("open", "offen"),
    ("Component", "Komponente"),
    ("No outlines in this layer", "Keine Konturen in dieser Ebene"),
    ("Tidy up", "Aufräumen"),
    ("Correct direction", "Richtung korrigieren"),
    ("{} runes selected", "{} Runen ausgewählt"),
    ("Changes apply to every selected rune.", "Änderungen gelten für alle ausgewählten Runen."),
    ("Batch width", "Breite für Auswahl"),
    ("units", "Einheiten"),
    ("Duplicate selection", "Auswahl duplizieren"),
    ("Delete selection", "Auswahl löschen"),
    ("empty", "leer"),
    ("No rune selected", "Keine Rune ausgewählt"),
    ("Pick a rune from the overview.", "Wähle eine Rune in der Übersicht."),

    // Editing canvas / metrics
    ("Ascender", "Oberlänge"),
    ("Cap Height", "Versalhöhe"),
    ("x-Height", "x-Höhe"),
    ("Descender", "Unterlänge"),
    ("{:.0} units · {:.1}°", "{:.0} Einheiten · {:.1}°"),

    // Dialogs
    ("New document created", "Neues Dokument erstellt"),
    ("Font info updated", "Font-Info aktualisiert"),
    ("Appearance", "Darstellung"),
    ("Language", "Sprache"),
    ("Show the start window on launch", "Startfenster beim Start anzeigen"),
    ("Node size", "Knotengröße"),
    ("Recent documents", "Zuletzt verwendete Dokumente"),
    ("No recent documents", "Keine zuletzt verwendeten Dokumente"),
    ("Remove", "Entfernen"),
    ("New document", "Neues Dokument"),
    ("Save / Save as", "Speichern / Speichern unter"),
    ("Close document", "Dokument schließen"),
    ("Undo / Redo", "Rückgängig / Wiederholen"),
    ("Select all", "Alles auswählen"),
    ("Copy / Paste", "Kopieren / Einfügen"),
    ("Next tab", "Nächster Tab"),
    ("Close tab", "Tab schließen"),
    ("Zoom in / out", "Vergrößern / Verkleinern"),
    ("Zoom to fit", "Auf Fenster einpassen"),
    ("Tools", "Werkzeuge"),
    ("Nudge points", "Punkte verschieben"),
    ("Arrows (Shift ×10, Ctrl ×100)", "Pfeiltasten (Umschalt ×10, Strg ×100)"),
    ("Constrain handle", "Griff begrenzen"),
    ("Shift while dragging", "Umschalt beim Ziehen"),
    ("Independent handle", "Unabhängiger Griff"),
    ("Scale both handles evenly", "Beide Griffe gleichmäßig skalieren"),
    ("Ctrl while dragging a handle", "Strg beim Ziehen eines Griffs"),
    ("Alt while dragging", "Alt beim Ziehen"),
    ("Unsaved Changes", "Ungespeicherte Änderungen"),
    ("Save the changes to your font before closing?", "Änderungen am Font vor dem Schließen speichern?"),
    (
        "Your document has unsaved edits. Closing without saving discards them.",
        "Das Dokument enthält ungespeicherte Änderungen. Schließen ohne Speichern verwirft sie.",
    ),
    ("Save and Quit", "Speichern und beenden"),
    ("Discard", "Verwerfen"),
    ("Cancel", "Abbrechen"),
    (
        "A font editor for drawing, spacing and exporting type.",
        "Ein Font-Editor zum Zeichnen, Spationieren\nund Exportieren von Schrift.",
    ),
    ("Choose rune sets", "Runensätze wählen"),
    ("Search sets", "Sätze suchen"),
    (
        "Runes creates an empty rune for every character in the selected sets. Add more later from the Font View.",
        "Runes legt für jedes Zeichen der gewählten Sätze eine leere Rune an. Weitere folgen später in der Font-Ansicht.",
    ),
    ("{} characters", "{} Zeichen"),
    ("Font name", "Font-Name"),
    ("Untitled", "Unbenannt"),
    ("Create Document", "Dokument erstellen"),
    ("Notes", "Notizen"),
    ("Family name", "Familienname"),
    ("Family", "Familie"),
    ("Designer", "Designer"),
    ("Your name", "Dein Name"),
    ("Units per em", "Einheiten pro Em"),
    ("Version", "Version"),
    ("Copyright", "Copyright"),
    ("Master name", "Master-Name"),
    ("Add master", "Master hinzufügen"),
    ("Duplicate master", "Master duplizieren"),
    ("Move master left", "Master nach links"),
    ("Move master right", "Master nach rechts"),
    ("Remove master", "Master entfernen"),
    ("The last master cannot be removed", "Der letzte Master kann nicht entfernt werden"),
    ("Italic angle", "Kursivwinkel"),
    ("Each master owns one layer per rune.", "Jeder Master besitzt eine eigene Ebene pro Rune."),
    ("Regular", "Regular"),
    ("Cap height", "Versalhöhe"),
    ("Weight", "Gewicht"),
    ("Notes are stored in the document and never exported.", "Notizen werden im Dokument gespeichert und nie exportiert."),
    ("{} runes · {} masters", "{} Runen · {} Master"),
    ("Done", "Fertig"),
    ("Exports", "Exporte"),
    ("Interpolation", "Interpolation"),
    ("Interpolated", "Interpoliert"),
    (
        "Blend two masters into a new static master.",
        "Zwei Master zu einem neuen statischen Master verschmelzen.",
    ),
    ("From master", "Quell-Master"),
    ("To master", "Ziel-Master"),
    ("Position", "Position"),
    ("Create interpolated master", "Interpolierten Master erstellen"),
    ("Choose two different masters.", "Wähle zwei verschiedene Master."),
    ("Add at least two masters to interpolate.", "Lege mindestens zwei Master zum Interpolieren an."),
    ("No compatible rune to preview.", "Keine kompatible Rune für die Vorschau."),
    ("missing master layer", "Masterebene fehlt"),
    (
        "shapes are not interpolation-compatible",
        "Formen sind nicht interpolationskompatibel",
    ),
    ("path node counts differ", "Pfade haben unterschiedlich viele Knoten"),
    (
        "path open/closed state differs",
        "Pfade sind unterschiedlich offen oder geschlossen",
    ),
    ("component bases differ", "Komponenten basieren auf unterschiedlichen Runen"),
    ("anchor counts differ", "Ankeranzahl unterscheidet sich"),
    ("anchor names differ", "Ankernamen unterscheiden sich"),
    ("Variable", "Variable"),
    ("Variable font", "Variable Font"),
    (
        "Define the design space and named instances, then export fvar, gvar and HVAR from File → Export as OpenType.",
        "Definiert den Designraum und benannte Instanzen und exportiert fvar, gvar und HVAR über Datei → Als OpenType exportieren.",
    ),
    ("Weight and width follow the master metrics.", "Gewicht und Breite folgen den Master-Metriken."),
    ("Weight axis", "Gewichtsachse"),
    ("Width axis", "Breitenachse"),
    ("Min", "Min"),
    ("Default", "Standard"),
    ("Max", "Max"),
    ("Custom axis", "Eigene Achse"),
    ("Remove axis", "Achse entfernen"),
    ("Add axis", "Achse hinzufügen"),
    (
        "Use a unique 1–4 character tag and a valid min/default/max range.",
        "Verwende einen eindeutigen Tag aus 1–4 Zeichen und einen gültigen Min/Standard/Max-Bereich.",
    ),
    ("Named instances", "Benannte Instanzen"),
    (
        "Instances are part of the variable font design space.",
        "Instanzen sind Teil des Designraums der Variable Font.",
    ),
    ("Instance", "Instanz"),
    ("Active", "Aktiv"),
    ("Duplicate instance", "Instanz duplizieren"),
    ("Remove instance", "Instanz entfernen"),
    ("Bold", "Fett"),
    ("Italic", "Kursiv"),
    ("Linked style", "Verknüpfter Stil"),
    ("None", "Keiner"),
    ("Add instance", "Instanz hinzufügen"),
    ("Features", "Features"),
    ("Parameters", "Parameter"),
    ("Designer URL", "Designer-URL"),
    ("License", "Lizenz"),
    ("SVG export", "SVG-Export"),
    (
        "These names and the coordinate precision are used by SVG export.",
        "Diese Namen und die Koordinatengenauigkeit werden beim SVG-Export verwendet.",
    ),
    ("Export family", "Export-Familie"),
    ("Style name", "Schnittname"),
    ("Coordinate precision", "Koordinatengenauigkeit"),
    ("digits", "Stellen"),
    ("decimal", "Nachkommastelle"),
    ("decimals", "Nachkommastellen"),
    (
        "Include designer, copyright and license in SVG metadata",
        "Designer, Copyright und Lizenz in SVG-Metadaten aufnehmen",
    ),
    ("Preview", "Vorschau"),
    (
        "Metadata is included in exported SVG files.",
        "Metadaten werden in exportierte SVG-Dateien aufgenommen.",
    ),
    (
        "Metadata is omitted from exported SVG files.",
        "Metadaten werden aus exportierten SVG-Dateien weggelassen.",
    ),
    (
        "OpenType feature code is stored with the project.",
        "OpenType-Feature-Code wird mit dem Projekt gespeichert.",
    ),
    (
        "No features yet. Add one to start writing feature code.",
        "Noch keine Features. Füge eines hinzu, um Feature-Code zu schreiben.",
    ),
    ("Tag", "Tag"),
    ("Use 1–4 letters or digits.", "Verwende 1–4 Buchstaben oder Ziffern."),
    ("Remove feature", "Feature entfernen"),
    ("Add feature", "Feature hinzufügen"),
    ("No custom parameters yet.", "Noch keine benutzerdefinierten Parameter."),
    ("Parameter", "Parameter"),
    ("Value", "Wert"),
    ("Remove parameter", "Parameter entfernen"),
    ("Add parameter", "Parameter hinzufügen"),

    // Status / errors
    ("{} opened", "{} geöffnet"),
    ("Saved", "Gespeichert"),
    ("Select a rune to export", "Wähle eine Rune zum Exportieren"),
    ("{} glyphs exported as SVG", "{} Glyphen als SVG exportiert"),
    ("Nothing to undo", "Nichts rückgängig zu machen"),
    ("Nothing to redo", "Nichts zu wiederholen"),
    ("Rune copied", "Rune kopiert"),
    ("{} runes copied", "{} Runen kopiert"),
    ("{} runes pasted", "{} Runen eingefügt"),
    ("Rune duplicated", "Rune dupliziert"),
    ("{} runes deleted", "{} Runen gelöscht"),
    ("{} components decomposed", "{} Komponenten zerlegt"),
    ("Created {} from {} paths", "{} aus {} Pfaden erstellt"),
    ("Rune added", "Rune hinzugefügt"),
    ("Backup layer added", "Sicherungsebene hinzugefügt"),
    ("Master layers cannot be removed", "Master-Ebenen können nicht entfernt werden"),
    ("No rune", "Keine Rune"),
    ("No document", "Kein Dokument"),
    ("Nothing here yet", "Noch nichts vorhanden"),
    ("This file is not a Runes document.", "Diese Datei ist kein Runes-Dokument."),
    ("Could not open document", "Dokument konnte nicht geöffnet werden"),
    ("Could not save document", "Dokument konnte nicht gespeichert werden"),
    (
        "The file could not be read. Check that it exists and that you have permission to read it.",
        "Die Datei konnte nicht gelesen werden. Prüfe, ob sie existiert und ob du Leserechte hast.",
    ),
    (
        "The file could not be written. Check the folder and its permissions.",
        "Die Datei konnte nicht geschrieben werden. Prüfe den Ordner und seine Berechtigungen.",
    ),
    (
        "The file is damaged or incomplete.",
        "Die Datei ist beschädigt oder unvollständig.",
    ),
    (
        "The file has no Runes format marker.",
        "Der Datei fehlt die Runes-Formatkennung.",
    ),
    (
        "The file has no Runes format version.",
        "Der Datei fehlt die Runes-Formatversion.",
    ),
    (
        "The file uses an unsupported Runes format version ({}).",
        "Die Datei verwendet eine nicht unterstützte Runes-Formatversion ({}).",
    ),
    (
        "The document does not contain a valid master.",
        "Das Dokument enthält keinen gültigen Master.",
    ),
    (
        "The open document was not changed.",
        "Das geöffnete Dokument wurde nicht verändert.",
    ),
    ("The document remains unsaved.", "Das Dokument bleibt ungespeichert."),
    (
        "Save the changes to your font before opening another document?",
        "Änderungen am Font vor dem Öffnen eines anderen Dokuments speichern?",
    ),
    (
        "Your document has unsaved edits. Opening another document discards them.",
        "Das Dokument enthält ungespeicherte Änderungen. Das Öffnen eines anderen Dokuments verwirft sie.",
    ),
    ("Save and Open", "Speichern und öffnen"),
    ("Save and Continue", "Speichern und fortfahren"),
    (
        "Save the changes to your font before continuing?",
        "Die Änderungen an der Schrift vor dem Fortfahren speichern?",
    ),
    (
        "Your document has unsaved edits. Continuing without saving discards them.",
        "Das Dokument enthält ungespeicherte Änderungen. Fortfahren ohne Speichern verwirft sie.",
    ),
    ("OK", "OK"),
    (
        "This document was created with a newer version of Runes (file format {}).",
        "Dieses Dokument wurde mit einer neueren Version von Runes erstellt (Dateiformat {}).",
    ),
    ("Could not read {}: {}", "{} konnte nicht gelesen werden: {}"),
    ("{} (unsaved)", "{} (ungespeichert)"),
    ("Runes File", "Runes-Datei"),

    // Relative dates
    ("Just now", "Gerade eben"),
    ("Today", "Heute"),
    ("Yesterday", "Gestern"),
    ("{} min ago", "vor {} Min."),
    ("Today, {:02}:{:02}", "Heute, {:02}:{:02}"),
    ("Yesterday, {:02}:{:02}", "Gestern, {:02}:{:02}"),

    // Development-only icon sheet
    ("Icon audit", "Icon-Prüfung"),
    ("Metrics", "Metriken"),
    ("Glyphs", "Glyphen"),
    ("Font", "Schrift"),
    ("document", "Dokument"),
    ("documents", "Dokumente"),
    ("{} {} · {} sets", "{} {} · {} Sätze"),
    ("Ctrl+N", "Strg+N"),
    ("Ctrl+O", "Strg+O"),
    ("Ctrl+S / Ctrl+Shift+S", "Strg+S / Strg+Umschalt+S"),
    ("Ctrl+Shift+W", "Strg+Umschalt+W"),
    ("Ctrl+I", "Strg+I"),
    ("Ctrl+K", "Strg+K"),
    ("Ctrl+Shift+S", "Strg+Umschalt+S"),
    ("Ctrl+Z / Ctrl+Shift+Z", "Strg+Z / Strg+Umschalt+Z"),
    ("Ctrl+A", "Strg+A"),
    ("Ctrl+C / Ctrl+V", "Strg+C / Strg+V"),
    ("Del", "Entf"),
    ("Ctrl+1", "Strg+1"),
    ("Ctrl+Tab", "Strg+Tab"),
    ("Ctrl+W", "Strg+W"),
    ("Ctrl++ / Ctrl+-", "Strg++ / Strg+-"),
    ("Ctrl+0", "Strg+0"),
    ("Arrows (Shift ×10, Ctrl ×100)", "Pfeiltasten (Umschalt ×10, Strg ×100)"),
    ("Shift while dragging", "Umschalt beim Ziehen"),
    ("Alt while dragging", "Alt beim Ziehen"),
    ("Path {}", "Pfad {}"),
    ("{} · {} runes", "{} · {} Runen"),
    ("{} of {} {} selected", "{} von {} {} ausgewählt"),
    ("{} {} exported as SVG", "{} {} als SVG exportiert"),
    ("{} {} copied", "{} {} kopiert"),
    ("{} {} cut", "{} {} ausgeschnitten"),
    ("{} {} pasted", "{} {} eingefügt"),
    ("{} {} deleted", "{} {} gelöscht"),
    ("{} {} decomposed", "{} {} zerlegt"),
    ("{} created from {} {}", "{} aus {} {} erstellt"),
    ("point", "Punkt"),
    ("points", "Punkte"),
    ("width", "Breite"),
    ("rune", "Rune"),
    ("runes", "Runen"),
    ("glyph", "Glyphe"),
    ("glyphs", "Glyphen"),
    ("component", "Komponente"),
    ("components", "Komponenten"),
    ("path", "Pfad"),
    ("paths", "Pfade"),

    // Menu shortcuts
    ("Open…\tCtrl+O", "Öffnen…\tStrg+O"),
    ("Save\tCtrl+S", "Speichern\tStrg+S"),
    ("Font Info…\tCtrl+I", "Font-Info…\tStrg+I"),
    ("Undo\tCtrl+Z", "Rückgängig\tStrg+Z"),
    ("Redo\tCtrl+Shift+Z", "Wiederholen\tStrg+Umschalt+Z"),
    ("Cut\tCtrl+X", "Ausschneiden\tStrg+X"),
    ("Copy\tCtrl+C", "Kopieren\tStrg+C"),
    ("Paste\tCtrl+V", "Einfügen\tStrg+V"),
    ("Select All\tCtrl+A", "Alles auswählen\tStrg+A"),
    ("Delete\tDel", "Löschen\tEntf"),
    ("Font View\tCtrl+1", "Font-Ansicht\tStrg+1"),
    ("Zoom In\tCtrl++", "Vergrößern\tStrg++"),
    ("Zoom Out\tCtrl+-", "Verkleinern\tStrg+-"),
    ("Zoom to Fit\tCtrl+0", "Auf Fenster einpassen\tStrg+0"),
    ("24 px grid · drawn at 34 px for inspection", "24-px-Raster · zur Kontrolle bei 34 px gezeichnet"),

    // Background images
    ("Background image", "Hintergrundbild"),
    (
        "Place a scan or sketch behind the outlines.",
        "Lege einen Scan oder eine Skizze hinter die Konturen.",
    ),
    ("Load image…", "Bild laden…"),
    ("Replace image", "Bild ersetzen"),
    ("Remove image", "Bild entfernen"),
    ("Show image", "Bild anzeigen"),
    ("Opacity", "Deckkraft"),
    ("Image scale", "Bildskalierung"),
    ("Fit to em", "Auf Geviert einpassen"),
    ("Background image loaded", "Hintergrundbild geladen"),
    ("Background image removed", "Hintergrundbild entfernt"),
    ("Image file not found", "Bilddatei nicht gefunden"),

    // Hints, color layers and plug-ins
    ("Add Color Layer", "Farbebene hinzufügen"),
    ("Color layer added", "Farbebene hinzugefügt"),
    ("Fill", "Füllung"),
    ("Add H stem", "Waagerechten Stamm-Hint hinzufügen"),
    ("Add V stem", "Senkrechten Stamm-Hint hinzufügen"),
    ("Remove hint", "Hinweis entfernen"),
    ("Plugins…", "Plug-ins…"),
    ("Plug-ins", "Plug-ins"),
    ("Python", "Python"),
    ("Reload", "Neu laden"),
    ("Reload list", "Liste neu laden"),
    ("Run script", "Skript ausführen"),
    (
        "Plug-in folder: <app data>/plugins",
        "Plugin-Ordner: <App-Daten>/plugins",
    ),
    (
        "Python scripts can read and rewrite the open font. They receive the input and output paths as arguments.",
        "Python-Skripte können die geöffnete Schrift lesen und neu schreiben. Sie erhalten Eingabe- und Ausgabepfad als Argumente.",
    ),
    ("Choose a script first.", "Wähle zuerst ein Skript."),
    (
        "Open a document before running a plug-in.",
        "Öffne ein Dokument, bevor du ein Plug-in ausführst.",
    ),
    (
        "Script finished and returned the font.",
        "Skript beendet und Schrift zurückgegeben.",
    ),
    ("Plug-in {} applied", "Plug-in {} angewendet"),
    ("{} already exists, renamed to {}", "{} gibt es schon, umbenannt in {}"),
    ("{} is not a Unicode value", "{} ist kein Unicode-Wert"),
    ("U+{} already belongs to {}", "U+{} gehört bereits zu {}"),
    ("Export", "Exportieren"),
    ("Locked", "Gesperrt"),
    ("Tags", "Tags"),
    ("separated by commas", "durch Komma getrennt"),
    ("Export name", "PS-Name"),
    ("automatic", "automatisch"),
    ("Paths", "Pfade"),
    ("Add a note", "Notiz hinzufügen"),
    ("Hinting", "Hinting"),
    ("RSB", "RSB"),
    ("Batch metrics", "Metriken der Auswahl"),
    ("Apply", "Anwenden"),
    ("RSB key", "RSB"),
    ("{} {} changed", "{} {} geändert"),
    ("Kerning\tCtrl+K", "Kerning\tStrg+K"),
    ("Variable TrueType", "Variable TrueType"),
    ("The design space, its axes and named instances.", "Der Designraum mit Achsen und benannten Instanzen."),
    ("Design space", "Designraum"),
    ("Single master", "Einzelner Master"),
    ("Export variable TTF…", "Variable TTF exportieren …"),
    ("Design space position", "Position im Designraum"),
    ("Coordinates of this master on the custom axes.", "Koordinaten dieses Masters auf den eigenen Achsen."),
    ("Define the design space and named instances, then export a variable font from File → Export as OpenType.", "Designraum und benannte Instanzen festlegen, dann über Datei → Als OpenType exportieren eine variable Schrift schreiben."),
    ("Axes", "Achsen"),
    ("{} axes · {} named instances", "{} Achsen · {} benannte Instanzen"),
    ("{} glyphs · {} units per em", "{} Glyphen · {} Einheiten pro Geviert"),
    ("{} runes · {}", "{} Runen · {}"),
    ("{} Kerning pairs", "{} Kerning-Paare"),
    ("Version {}", "Version {}"),
    ("Check for Updates…", "Nach Updates suchen…"),
    ("Check for Updates", "Nach Updates suchen"),
    ("Check for updates when Runes starts", "Beim Start nach Updates suchen"),
    ("Runes {} is available: Runes → Check for Updates…", "Runes {} ist verfügbar: Runes → Nach Updates suchen…"),
    ("The installer could not be started: {}", "Das Installationsprogramm konnte nicht gestartet werden: {}"),
    ("Looking for a newer version…", "Suche nach einer neueren Version…"),
    ("Runes {} is the latest version.", "Runes {} ist die neueste Version."),
    ("Runes {} is available.", "Runes {} ist verfügbar."),
    ("You have version {}.", "Du hast Version {}."),
    ("This release has no installer yet; the download page opens instead.", "Diese Version hat noch kein Installationsprogramm; stattdessen öffnet sich die Download-Seite."),
    ("Downloading Runes {}…", "Runes {} wird heruntergeladen…"),
    ("Runes {} is ready to install.", "Runes {} ist bereit zur Installation."),
    ("Runes closes, installs the update and starts again. Unsaved changes are asked about first.", "Runes schließt sich, installiert das Update und startet neu. Bei ungespeicherten Änderungen wird vorher gefragt."),
    ("Runes could not look for updates.", "Runes konnte nicht nach Updates suchen."),
    ("Download and Install", "Herunterladen und installieren"),
    ("Open Download Page", "Download-Seite öffnen"),
    ("Release Notes", "Versionshinweise"),
    ("Install and Restart", "Installieren und neu starten"),
    ("Try Again", "Erneut versuchen"),
    ("Later", "Später"),
    ("Imported font", "Importierte Schrift"),
    ("The font has no glyphs.", "Die Schrift enthält keine Glyphen."),
    ("The font contains only .notdef.", "Die Schrift enthält nur .notdef."),
    ("Not a readable OpenType font: {}", "Keine lesbare OpenType-Schrift: {}"),
    ("Could not write {}: {}", "{} konnte nicht geschrieben werden: {}"),
    ("Two sources share the same design space position.", "Zwei Quellen liegen an derselben Stelle des Designraums."),
    ("The design space has no default source.", "Der Designraum hat keine Standardquelle."),
    ("Variable export needs at least two masters.", "Ein variabler Export braucht mindestens zwei Master."),
    ("All masters share the same position. Move them on at least one axis.", "Alle Master liegen an derselben Stelle. Verschiebe sie auf mindestens einer Achse."),
    ("Invalid axis tag \"{}\": use one to four ASCII letters or digits.", "Ungültiges Achsenkürzel „{}“: ein bis vier ASCII-Buchstaben oder Ziffern sind erlaubt."),
    ("Axis tag {} is used more than once.", "Das Achsenkürzel {} wird mehrfach verwendet."),
    ("Master {} has an invalid axis position.", "Der Master {} hat eine ungültige Achsenposition."),
    ("Master {} has the same design space position as another master.", "Der Master {} liegt an derselben Stelle des Designraums wie ein anderer Master."),
    ("{}: the position {} is not valid", "{}: Die Position {} ist ungültig"),
    ("The font has no master.", "Die Schrift hat keinen Master."),
    ("Too many alternate layers overlap in the design space.", "Im Designraum überschneiden sich zu viele Alternativebenen."),
    ("The font has more than {} glyphs.", "Die Schrift hat mehr als {} Glyphen."),
    ("{}: the outline is too complex for an OTF font", "{}: Der Umriss ist zu komplex für eine OTF-Schrift"),
    ("\"enum\" must be followed by \"pos\".", "Auf „enum“ muss „pos“ folgen."),
    ("The code ends in the middle of a statement.", "Der Code endet mitten in einer Anweisung."),
    ("A lookup cannot contain another lookup.", "Ein Lookup darf keinen weiteren Lookup enthalten."),
    ("Only \"name\" entries are allowed in featureNames.", "In featureNames sind nur „name“-Einträge erlaubt."),
    ("A feature name must be in quotation marks.", "Ein Featurename muss in Anführungszeichen stehen."),
    ("A lookup can only contain rules of one kind.", "Ein Lookup darf nur Regeln einer Art enthalten."),
    ("A rule needs glyph names before and after \"by\".", "Eine Regel braucht Glyphennamen vor und nach „by“."),
    ("A rule must end with a semicolon.", "Eine Regel muss mit einem Semikolon enden."),
    ("Use either \"by\" or lookups, not both.", "Verwende entweder „by“ oder Lookups, nicht beides."),
    ("Anchors are positioned automatically. Remove this rule.", "Anker werden automatisch positioniert. Entferne diese Regel."),
    ("The rule has no value.", "Die Regel hat keinen Wert."),
    ("A rule positions one glyph or a pair.", "Eine Regel positioniert eine Glyphe oder ein Paar."),
    ("A value must follow a glyph.", "Ein Wert muss hinter einer Glyphe stehen."),
    ("The rule contains an empty class.", "Die Regel enthält eine leere Klasse."),
    ("\"from\" needs one glyph and one class.", "„from“ braucht eine Glyphe und eine Klasse."),
    ("The classes of the rule have different sizes.", "Die Klassen der Regel sind unterschiedlich groß."),
    ("The classes produce too many ligatures.", "Die Klassen ergeben zu viele Ligaturen."),
    ("Several glyphs can only be replaced by one glyph.", "Mehrere Glyphen lassen sich nur durch eine einzige ersetzen."),
    ("A class of the rule contains a glyph twice.", "Eine Klasse der Regel enthält eine Glyphe doppelt."),
    ("The marked glyphs of a rule must stand next to each other.", "Die markierten Glyphen einer Regel müssen nebeneinander stehen."),
    ("A value record has one or four numbers.", "Eine Wertangabe besteht aus einer oder vier Zahlen."),
    ("Feature {}, line {}: {}", "Feature {}, Zeile {}: {}"),
    ("\"{}\" is not allowed outside of a feature block.", "„{}“ ist außerhalb eines Feature-Blocks nicht erlaubt."),
    ("The block {} is missing its closing brace.", "Dem Block {} fehlt die schließende Klammer."),
    ("\"{}\" is not expected here.", "„{}“ wird hier nicht erwartet."),
    ("The statement \"{}\" is not supported.", "Die Anweisung „{}“ wird nicht unterstützt."),
    ("The lookup {} is defined twice.", "Der Lookup {} ist doppelt definiert."),
    ("The lookup {} does not exist.", "Den Lookup {} gibt es nicht."),
    ("\"{}\" is not a lookup flag.", "„{}“ ist keine Lookup-Option."),
    ("The lookup {} is of the wrong kind.", "Der Lookup {} hat die falsche Art."),
    ("{} is replaced twice in the same lookup.", "{} wird im selben Lookup zweimal ersetzt."),
    ("The class {} does not exist.", "Die Klasse {} gibt es nicht."),
    ("{}-{} is not a valid range.", "{}-{} ist kein gültiger Bereich."),
    ("There is no exported rune \"{}\".", "Es gibt keine exportierte Rune „{}“."),
    ("The classes have different sizes ({} and {}).", "Die Klassen sind unterschiedlich groß ({} und {})."),
    ("\"{}\" is not a number.", "„{}“ ist keine Zahl."),
    ("Expected \"{}\" instead of \"{}\".", "Erwartet wird „{}“ statt „{}“."),
    ("The font has more than 65,535 glyphs.", "Die Schrift hat mehr als 65.535 Glyphen."),
    ("{}: the range {} is not valid", "{}: Der Bereich {} ist ungültig"),
    ("{}: the masters are not compatible, so the rune cannot vary", "{}: Die Master sind nicht kompatibel, deshalb kann die Rune nicht variieren"),
    ("\"{}\" is not a valid tag.", "„{}“ ist kein gültiges Kürzel."),
    ("The instance no longer exists.", "Die Instanz gibt es nicht mehr."),
    ("The units per em must be between 16 and 16,384.", "Die Einheiten pro Geviert müssen zwischen 16 und 16.384 liegen."),
    ("Parameter {}: \"{}\" is not a number.", "Parameter {}: „{}“ ist keine Zahl."),
    ("Parameter {}: \"{}\" must have at most four ASCII characters.", "Parameter {}: „{}“ darf höchstens vier ASCII-Zeichen haben."),
    ("Parameter {}: \"{}\" must consist of ten numbers.", "Parameter {}: „{}“ muss aus zehn Zahlen bestehen."),
    ("{}: the outline is too large for a TrueType font", "{}: Der Umriss ist zu groß für eine TrueType-Schrift"),
    ("Two masters are too far apart to be stored in a variable font.", "Zwei Master liegen zu weit auseinander, um sie in einer variablen Schrift zu speichern."),
    ("Instance {} lies outside the {} axis ({} to {}).", "Die Instanz {} liegt außerhalb der Achse {} ({} bis {})."),
    ("{}: too many intermediate layers", "{}: zu viele Zwischenebenen"),
    ("The font is too complex for this format: a table exceeds its size limit.", "Die Schrift ist zu komplex für dieses Format: Eine Tabelle überschreitet ihre Maximalgröße."),
    ("{} font", "{}-Schrift"),
    ("{} fonts exported to {}", "{} Schriften nach {} exportiert"),
    ("Exported {}", "{} exportiert"),
    ("The web font could not be compressed: {}", "Die Webschrift ließ sich nicht komprimieren: {}"),
    ("Font family", "Schriftfamilie"),
    ("One file for every style, saved to a folder.", "Eine Datei pro Schnitt, gespeichert in einem Ordner."),
    ("Static font", "Statische Schrift"),
    ("Outlines, metrics and names of one style.", "Umrisse, Metriken und Namen eines Schnitts."),
    ("Single style", "Einzelner Schnitt"),
    ("Whole family", "Ganze Familie"),
    ("The original cubic curves.", "Die originalen kubischen Kurven."),
    ("File type", "Dateityp"),
    ("For installing and for other programs.", "Zum Installieren und für andere Programme."),
    ("Compressed for websites.", "Komprimiert für Websites."),
    ("For very old browsers.", "Für sehr alte Browser."),
    ("Style", "Schnitt"),
    ("Instances", "Instanzen"),
    ("Intermediate and alternate layers, anchors and kerning are included. The masters have to be compatible.", "Zwischen- und Alternativebenen, Anker und Kerning sind enthalten. Die Master müssen kompatibel sein."),
    ("Masks are resolved. Features, kerning, anchors, hints and color layers are included.", "Masken werden aufgelöst. Features, Kerning, Anker, Hints und Farbebenen sind enthalten."),
    ("Export family…", "Familie exportieren…"),
    ("Export variable font…", "Variable Schrift exportieren…"),
    ("{} files", "{} Dateien"),
    ("Export {}…", "{} exportieren…"),
    ("{} · {} to {}, default {}", "{} · {} bis {}, Standard {}"),
    ("The code is valid: {} single substitutions, {} ligatures ({}).", "Der Code ist gültig: {} Einzelersetzungen, {} Ligaturen ({})."),
    ("Added automatically: {}", "Automatisch ergänzt: {}"),
    ("Runes named like f_i or a.ss01, kerning and anchors become features by themselves.", "Runen mit Namen wie f_i oder a.ss01, Kerning und Anker werden von selbst zu Features."),
    ("Show the generated code", "Erzeugten Code anzeigen"),
    ("Kerning and anchors are written directly, without code.", "Kerning und Anker werden direkt geschrieben, ohne Code."),
    ("Parameters override calculated values in exported fonts: vendorID, fsType, panose, weightClass, widthClass, typoAscender, typoDescender, typoLineGap, hheaAscender, hheaDescender, hheaLineGap, winAscent, winDescent, underlinePosition, underlineThickness, strikeoutPosition, strikeoutSize, postscriptFontName, trademark, manufacturer, vendorURL, licenseURL, description, sampleText.", "Parameter ersetzen berechnete Werte in exportierten Schriften: vendorID, fsType, panose, weightClass, widthClass, typoAscender, typoDescender, typoLineGap, hheaAscender, hheaDescender, hheaLineGap, winAscent, winDescent, underlinePosition, underlineThickness, strikeoutPosition, strikeoutSize, postscriptFontName, trademark, manufacturer, vendorURL, licenseURL, description, sampleText."),
    ("No hints. Add a stem to keep its edges sharp at small sizes.", "Keine Hints. Füge einen Stamm hinzu, damit seine Kanten in kleinen Größen scharf bleiben."),
    ("The file is not valid XML.", "Die Datei ist kein gültiges XML."),
    ("The property list is empty.", "Die Property-List ist leer."),
    ("A property list contains a value without a key.", "Eine Property-List enthält einen Wert ohne Schlüssel."),
    ("The property list contains the unknown element {}.", "Die Property-List enthält das unbekannte Element {}."),
    ("The file does not contain a glyph.", "Die Datei enthält keine Glyphe."),
    ("{} already exists. Choose another folder.", "{} gibt es bereits. Wähle einen anderen Ordner."),
    ("The folder is not a UFO package and does not contain exactly one.", "Der Ordner ist kein UFO-Paket und enthält auch nicht genau eines."),
    ("UFO version {} is not supported.", "UFO-Version {} wird nicht unterstützt."),
    ("The UFO contains no glyphs.", "Das UFO enthält keine Glyphen."),
    ("The UFO contains the glyph name {} more than once.", "Das UFO enthält den Glyphennamen {} mehr als einmal."),
    ("{} is in the kerning groups {} and {}; only {} is used.", "{} steht in den Kerning-Gruppen {} und {}; nur {} wird verwendet."),
    ("{} imported from UFO with {} warnings. {}", "{} aus UFO importiert, mit {} Warnungen. {}"),
    (
        "{} imported from Glyphs with {} warnings. {}",
        "{} aus Glyphs importiert, mit {} Warnungen. {}",
    ),
    ("The UFO has no glyph layer.", "Das UFO hat keine Glyphenebene."),
    ("The designspace does not contain any masters.", "Der Designspace enthält keine Master."),
    ("{} has a different number of units per em than the other masters.", "{} hat eine andere Zahl von Einheiten pro Geviert als die übrigen Master."),
    ("Could not create {}: {}", "{} ließ sich nicht anlegen: {}"),
    ("Line {}, column {}: {}", "Zeile {}, Spalte {}: {}"),
    ("The file ends too early.", "Die Datei endet zu früh."),
    ("Unexpected \"{}\".", "Unerwartetes Zeichen „{}“."),
    ("\"{}\" expected.", "„{}“ erwartet."),
    ("Unexpected text after the end.", "Unerwarteter Text nach dem Ende."),
    ("The comment is not closed.", "Der Kommentar ist nicht geschlossen."),
    ("The quoted text is not closed.", "Der Text in Anführungszeichen ist nicht geschlossen."),
    ("The data has an odd number of digits.", "Die Daten haben eine ungerade Zahl von Ziffern."),
    ("The lists are nested too deeply.", "Die Listen sind zu tief verschachtelt."),
    ("The file is not a Glyphs source.", "Die Datei ist keine Glyphs-Quelldatei."),
    ("Glyphs format {} is not supported.", "Das Glyphs-Format {} wird nicht unterstützt."),
    ("The Glyphs source has no master.", "Die Glyphs-Quelldatei hat keinen Master."),
    ("The Glyphs source contains no glyphs.", "Die Glyphs-Quelldatei enthält keine Glyphen."),
    (
        "Vertical kerning is not supported and was not imported.",
        "Vertikales Kerning wird nicht unterstützt und wurde nicht importiert.",
    ),
    ("{} plug-in", "{} Plug-in"),
    ("{} plug-ins", "{} Plug-ins"),
    ("Put a .py file in the plug-in folder, then reload.", "Lege eine .py-Datei in den Plug-in-Ordner und lade dann neu."),
    ("Plug-in not found: {}", "Plug-in nicht gefunden: {}"),
    ("No Python command configured.", "Es ist kein Python-Befehl eingestellt."),
    ("The plug-in could not be prepared: {}", "Das Plug-in ließ sich nicht vorbereiten: {}"),
    ("Could not start {}: {}", "{} ließ sich nicht starten: {}"),
    ("The plug-in was stopped after {} seconds.", "Das Plug-in wurde nach {} Sekunden beendet."),
    ("The plug-in failed ({}).", "Das Plug-in ist fehlgeschlagen ({})."),
    ("The plug-in did not write its output file.", "Das Plug-in hat keine Ausgabedatei geschrieben."),
    ("The plug-in output could not be read: {}", "Die Ausgabe des Plug-ins ließ sich nicht lesen: {}"),
    ("The plug-in output is not valid: {}", "Die Ausgabe des Plug-ins ist ungültig: {}"),
    ("The plug-in returned a font without valid units per em.", "Das Plug-in hat eine Schrift ohne gültige Einheiten pro Geviert zurückgegeben."),
    ("The plug-in returned a font without a master.", "Das Plug-in hat eine Schrift ohne Master zurückgegeben."),
    ("The document is damaged or incomplete: {}", "Das Dokument ist beschädigt oder unvollständig: {}"),
    ("{} units · {}° · Δ {}, {}", "{} Einheiten · {}° · Δ {}, {}"),
    ("This layer is locked.", "Diese Ebene ist gesperrt."),
    ("This layer is hidden. Show it in the layer list to edit it.", "Diese Ebene ist ausgeblendet. Blende sie in der Ebenenliste ein, um sie zu bearbeiten."),
    ("There is nothing to transform.", "Es gibt nichts zu transformieren."),
    ("Snap to nodes, guides and metrics (Ctrl switches it off)", "An Knoten, Hilfslinien und Metriken einrasten (Strg schaltet es ab)"),
    ("Fonts and Runes files", "Schriften und Runes-Dateien"),
    ("{} restored", "{} wiederhergestellt"),
    ("The clipboard contains no runes or outlines.", "Die Zwischenablage enthält keine Runen oder Umrisse."),
    ("Outlines copied", "Umrisse kopiert"),
    ("Open a rune to paste outlines into it.", "Öffne eine Rune, um Umrisse in sie einzufügen."),
    ("Runes cannot open this kind of file.", "Diese Art von Datei kann Runes nicht öffnen."),
    ("Duplicate\tCtrl+D", "Duplizieren\tStrg+D"),
    ("Cut / Copy / Paste", "Ausschneiden / Kopieren / Einfügen"),
    ("Ctrl+X / Ctrl+C / Ctrl+V", "Strg+X / Strg+C / Strg+V"),
    ("Ctrl+D", "Strg+D"),
    ("Move without snapping", "Ohne Einrasten verschieben"),
    ("Ctrl while dragging", "Strg beim Ziehen"),
    ("Line to curve and back", "Linie zu Kurve und zurück"),
    ("Alt+click", "Alt+Klick"),
    ("Corner or smooth node", "Eck- oder Glattpunkt"),
    ("Double-click", "Doppelklick"),
    ("Pan", "Ansicht verschieben"),
    ("Space+drag", "Leertaste+Ziehen"),
    ("Cancel a drag, end a contour", "Zug abbrechen, Kontur beenden"),
    ("Esc", "Esc"),
    ("Unsaved Work Found", "Nicht gespeicherte Arbeit gefunden"),
    ("Runes ended unexpectedly. These documents had changes that were not saved.", "Runes wurde unerwartet beendet. Diese Dokumente hatten Änderungen, die nicht gespeichert waren."),
    ("Restore", "Wiederherstellen"),
    ("Documents you neither restore nor discard are offered again next time.", "Dokumente, die du weder wiederherstellst noch verwirfst, werden beim nächsten Mal wieder angeboten."),
    ("{} is no place in the design space", "{} ist kein Ort im Designraum"),
    ("Whole drawing", "Ganze Zeichnung"),
    ("W", "B"),
    ("H", "H"),
    ("Smooth node", "Glatter Punkt"),
    ("Corner node", "Eckpunkt"),
    ("Each handle turns on its own", "Jeder Griff dreht sich für sich"),
    ("Both handles stay in line", "Beide Griffe bleiben in einer Linie"),
    ("Rotate 90° left", "90° nach links drehen"),
    ("Rotate 90° right", "90° nach rechts drehen"),
    ("Flip horizontally", "Horizontal spiegeln"),
    ("Flip vertically", "Vertikal spiegeln"),
    ("Round to grid", "Auf Raster runden"),
    ("Move nodes and handles to whole units", "Punkte und Griffe auf ganze Einheiten setzen"),
    ("Align left edges", "Linke Kanten ausrichten"),
    ("Align centers horizontally", "Horizontal mittig ausrichten"),
    ("Align right edges", "Rechte Kanten ausrichten"),
    ("Align top edges", "Obere Kanten ausrichten"),
    ("Align centers vertically", "Vertikal mittig ausrichten"),
    ("Align bottom edges", "Untere Kanten ausrichten"),
    ("Filter", "Filter"),
    ("Filters", "Filter"),
    ("Offset Curve", "Kurvenversatz"),
    ("Offset Curve…", "Kurvenversatz…"),
    ("Changes the thickness of stems horizontally and vertically", "Ändert die Stärke von Stämmen waagerecht und senkrecht"),
    ("Make Stroke", "Strich erzeugen"),
    ("Auto Stroke", "Automatischer Strich"),
    ("Keeps the vertical dimensions of the drawing", "Behält die senkrechten Maße der Zeichnung bei"),
    ("0 % left · 100 % right", "0 % links · 100 % rechts"),
    ("Keep Compatible", "Kompatibel halten"),
    ("Corners", "Ecken"),
    ("Pointed", "Spitz"),
    ("Bevelled", "Abgeschrägt"),
    ("How the outline goes around the outside of corners", "Wie der Umriss außen um Ecken herumläuft"),
    ("Same value for both", "Gleicher Wert für beide"),
    ("Select a drawing with outlines first.", "Wähle zuerst eine Zeichnung mit Konturen."),
    ("Rounds the selected corners, or all of them", "Rundet die ausgewählten Ecken oder alle"),
    ("Round corners", "Ecken runden"),
    ("Round Corners", "Ecken runden"),
    ("Serif", "Serife"),
    ("Serifs", "Serifen"),
    ("New serif", "Neue Serife"),
    ("Attach to the selected nodes", "An die ausgewählten Knoten ansetzen"),
    ("Edit this serif", "Diese Serife bearbeiten"),
    ("Click a node with the Serif tool to attach or remove it. Alt-click turns it to the other side.", "Ein Klick mit dem Werkzeug „Serife“ auf einen Knoten setzt sie an oder entfernt sie. Alt-Klick dreht sie auf die andere Seite."),
    ("A serif is an open contour in a rune named _corner.…, drawn around the origin as at the bottom left of a stem.", "Eine Serife ist eine offene Kontur in einer Rune namens _corner.…, um den Ursprung gezeichnet wie unten links an einem Stamm."),
    ("Remove serif", "Serife entfernen"),
    ("Turn to the other side", "Auf die andere Seite drehen"),
    ("Size of the serif in this master", "Größe der Serife in diesem Master"),
    ("no open contour", "keine offene Kontur"),
    ("{}: no open contour", "{}: keine offene Kontur"),
    ("Click a node to attach the serif.", "Klicke auf einen Knoten, um die Serife anzusetzen."),
    ("A serif needs a node between two segments.", "Eine Serife braucht einen Knoten zwischen zwei Segmenten."),
    ("This font has no serif yet. Add one in the Inspector.", "Diese Schrift hat noch keine Serife. Lege im Inspector eine an."),
    ("Attach Serif", "Serife ansetzen"),
    ("Detach Serif", "Serife entfernen"),
    ("Mirror Serif", "Serife umdrehen"),
    ("Scale Serif", "Serife skalieren"),
    ("Add Serif", "Serife hinzufügen"),
    ("serifs differ", "Serifen unterscheiden sich"),
    ("Round Corners…", "Ecken runden…"),
    ("Simplify…", "Vereinfachen…"),
    ("Slant…", "Neigen…"),
    ("Stroke…", "Strich…"),
    ("Radius", "Radius"),
    ("Tolerance", "Toleranz"),
    ("Angle", "Winkel"),
    ("Drag from a corner node to round it.", "Zieh von einem Eckpunkt, um ihn abzurunden."),
    ("Only corner nodes can be rounded.", "Nur Eckpunkte lassen sich abrunden."),
    ("Removes nodes; the outline may move by this distance", "Entfernt Punkte; der Umriss darf sich um diesen Abstand verschieben"),
    ("Simplify", "Vereinfachen"),
    ("Leans the drawing to the right around the baseline", "Neigt die Zeichnung um die Grundlinie nach rechts"),
    ("Slant", "Neigen"),
    ("Turns contours into strokes of this width", "Macht aus Konturen Striche dieser Breite"),
    ("Stroke", "Strich"),
    ("Stroke ends", "Strichenden"),
    ("Flat", "Flach"),
    ("Square", "Eckig"),
    ("Round", "Rund"),
    ("The filter leaves this drawing as it is.", "Der Filter ändert an dieser Zeichnung nichts."),
    ("Add component", "Komponente hinzufügen"),
    ("Search by name or character", "Nach Name oder Zeichen suchen"),
    ("No rune fits here.", "Hier passt keine Rune."),
    ("Turn", "Drehung"),
    ("Add alternate layers: another drawing in a part of the design space", "Alternativebenen hinzufügen: eine andere Zeichnung in einem Teil des Designraums"),
    ("Add intermediate layer: corrects the drawing between the masters", "Zwischenebene hinzufügen: korrigiert die Zeichnung zwischen den Mastern"),
    ("The masters leave no room for another layer.", "Die Master lassen keinen Platz für eine weitere Ebene."),
    ("Layer name", "Ebenenname"),
    ("Value on each axis, separated by commas: {600} or {600, 90}", "Wert auf jeder Achse, durch Kommas getrennt: {600} oder {600, 90}"),
    ("Range on an axis: [wght>=600] or [400<=wght<600]", "Bereich auf einer Achse: [wght>=600] oder [400<=wght<600]"),
    ("Place", "Ort"),
    ("Text Preview\tCtrl+Shift+T", "Textvorschau\tStrg+Umschalt+T"),
    ("Text Preview", "Textvorschau"),
    ("Check Font", "Schrift prüfen"),
    ("Ctrl+Shift+T", "Strg+Umschalt+T"),
    ("The masters span no design space", "Die Master spannen keinen Designraum auf"),
    ("Masters do not fit together", "Master passen nicht zusammen"),
    ("The feature code has an error", "Der Feature-Code hat einen Fehler"),
    ("Name is used twice", "Name ist doppelt vergeben"),
    ("Unicode value is used twice", "Unicode-Wert ist doppelt vergeben"),
    ("Component without its base rune", "Komponente ohne Basisrune"),
    ("Component contains itself", "Komponente enthält sich selbst"),
    ("Metric key cannot be resolved", "Metrik-Schlüssel lässt sich nicht auflösen"),
    ("Contour is open", "Kontur ist offen"),
    ("Contour runs the wrong way", "Kontur läuft in die falsche Richtung"),
    ("Contour is drawn twice", "Kontur ist doppelt gezeichnet"),
    ("Contour has no area", "Kontur hat keine Fläche"),
    ("Nodes lie on top of each other", "Punkte liegen aufeinander"),
    ("Nodes at the extremes are missing", "Punkte an den Extremen fehlen"),
    ("Kerning for runes that do not exist", "Kerning für Runen, die es nicht gibt"),
    ("The font has no space", "Die Schrift hat kein Leerzeichen"),
    ("Nothing is drawn yet", "Noch nichts gezeichnet"),
    ("The quick brown fox jumps over the lazy dog.", "Zwölf Boxkämpfer jagen Viktor quer über den großen Sylter Deich."),
    ("Text, or runes by name: /A.alt", "Text oder Runen nach Name: /A.alt"),
    ("Show", "Zeigen"),
    ("Text", "Text"),
    ("Waterfall", "Wasserfall"),
    ("All styles", "Alle Schnitte"),
    ("{}: {}", "{}: {}"),
    ("Sentence", "Satz"),
    ("Alphabet", "Alphabet"),
    ("Figures", "Ziffern"),
    ("Current rune", "Aktuelle Rune"),
    ("Nothing to report. The font is ready to export.", "Nichts zu melden. Die Schrift ist bereit für den Export."),
    ("Fix", "Beheben"),
    ("Locked runes and layers stay as they are.", "Gesperrte Runen und Ebenen bleiben, wie sie sind."),
    ("{} · showing the active master", "{} · gezeigt wird der aktive Master"),
    ("Not in this font: {}", "Nicht in dieser Schrift: {}"),
    ("and {} more", "und {} weitere"),
    ("{} {} fixed", "{} {} behoben"),
    ("problem", "Problem"),
    ("problems", "Probleme"),
    ("note", "Hinweis"),
    ("notes", "Hinweise"),
    ("finding", "Fund"),
    ("findings", "Funde"),
    ("Build from Components\tCtrl+Shift+D", "Aus Komponenten bauen\tStrg+Umschalt+D"),
    ("Build from Components", "Aus Komponenten bauen"),
    ("Ctrl+Shift+D", "Strg+Umschalt+D"),
    ("Puts accented letters together from a letter and its marks. Anchors decide where the marks go.", "Setzt Buchstaben mit Akzenten aus Buchstabe und Marken zusammen. Anker bestimmen, wo die Marken sitzen."),
    ("{} {} built", "{} {} gebaut"),
    ("There is nothing to build here.", "Hier gibt es nichts zu bauen."),
    ("Missing: {}", "Es fehlt: {}"),
    ("Scale the drawings along", "Zeichnungen mitskalieren"),
    ("Add Rune Sets…", "Runensätze hinzufügen…"),
    ("Add Rune Sets", "Runensätze hinzufügen"),
    ("Add Runes", "Runen hinzufügen"),
    ("{} {} added", "{} {} hinzugefügt"),
    ("Drawn", "Gezeichnet"),
    ("Not drawn", "Nicht gezeichnet"),
    ("Masters do not fit", "Master passen nicht"),
    ("Not exported", "Nicht exportiert"),
    ("Uppercase", "Großbuchstaben"),
    ("Lowercase", "Kleinbuchstaben"),
    ("Status", "Status"),
    ("Light", "Hell"),
    ("Dark", "Dunkel"),
    ("Like the system", "Wie das System"),
    // History
    ("History", "Verlauf"),
    ("Opened", "Geöffnet"),
    ("Earlier steps", "Frühere Schritte"),
    ("Filter: {}", "Filter: {}"),
    ("Move", "Bewegen"),
    ("Move Anchor", "Anker bewegen"),
    ("Move Guide", "Hilfslinie bewegen"),
    ("Hint", "Hint"),
    ("Place Component", "Komponente platzieren"),
    ("Rename Rune", "Rune umbenennen"),
    ("Create Component", "Komponente erstellen"),
    ("Component Settings", "Komponenten-Einstellungen"),
    ("Automatic Alignment", "Automatische Ausrichtung"),
    ("Align automatically", "Automatisch ausrichten"),
    (
        "Follows the anchors and width of the runes before it. Switch off to place it by hand.",
        "Folgt den Ankern und der Breite der Runen davor. Ausschalten, um sie von Hand zu platzieren.",
    ),
    ("Add Guide", "Hilfslinie hinzufügen"),
    ("Remove Guide", "Hilfslinie entfernen"),
    ("Layer Visibility", "Ebenen-Sichtbarkeit"),
    ("Remove Anchor", "Anker entfernen"),
    ("Layer Color", "Ebenenfarbe"),
    ("Add Hint", "Hint hinzufügen"),
    ("Remove Hint", "Hint entfernen"),
    ("Run Plug-in", "Plug-in ausführen"),
    ("Add Path", "Pfad hinzufügen"),
    ("Add Anchor", "Anker hinzufügen"),
    ("Rename Anchor", "Anker umbenennen"),
    ("Add Intermediate Layer", "Zwischenebene hinzufügen"),
    ("Add Alternate Layers", "Alternativebenen hinzufügen"),
    ("Align", "Ausrichten"),
    ("Add Component", "Komponente hinzufügen"),
    ("Layer Condition", "Ebenenbedingung"),
    ("Rename Layer", "Ebene umbenennen"),
    ("Fix Findings", "Funde beheben"),
    ("Remove Background Image", "Hintergrundbild entfernen"),
    ("Draw Path", "Pfad zeichnen"),
    ("Draw Ellipse", "Ellipse zeichnen"),
    ("Draw Rectangle", "Rechteck zeichnen"),
    ("Convert Segment", "Segment umwandeln"),
    ("Node Type", "Knotentyp"),
    ("Production Name", "Produktionsname"),
    ("Layer Note", "Ebenennotiz"),
    ("Alignment zones", "Ausrichtungszonen"),
    ("Automatic: one zone at every vertical metric, as deep as the usual overshoot.", "Automatisch: eine Zone an jeder vertikalen Metrik, so tief wie der übliche Überhang."),
    ("Set by hand. A positive size reaches up, a negative one down.", "Von Hand gesetzt. Eine positive Größe reicht nach oben, eine negative nach unten."),
    ("Edit zones", "Zonen bearbeiten"),
    ("Remove zone", "Zone entfernen"),
    ("Add zone", "Zone hinzufügen"),
    ("Automatic zones", "Automatische Zonen"),
    ("Other Names", "Weitere Namen"),
    ("Other names", "Weitere Namen"),
    ("Layer note", "Ebenennotiz"),
    ("Add a note to this layer", "Notiz zu dieser Ebene hinzufügen"),
    ("Kerning Groups", "Kerning-Gruppen"),
    ("Export Setting", "Export-Einstellung"),
    ("Lock", "Sperren"),
    ("Flip", "Spiegeln"),
    // Readable rune names
    ("Show localized rune names", "Runennamen übersetzt anzeigen"),
    (
        "Shows names such as a Trema in the Font View instead of production names such as adieresis.",
        "Zeigt in der Font-Ansicht Namen wie „a Trema“ statt Produktionsnamen wie adieresis.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_is_default_and_english_is_available() {
        set_lang(Lang::De);
        assert_eq!(t("File"), "Datei");
        assert_eq!(t("Save and Quit"), "Speichern und beenden");
        assert_eq!(
            t(crate::ui::start::START_HINT),
            "Runes speichert Projekte als .runes-Dateien. Font-Info verwaltet Master, Metriken, Exporte und Feature-Code."
        );
        set_lang(Lang::En);
        assert_eq!(t("File"), "File");
        set_lang(Lang::De);
    }

    #[test]
    fn language_roundtrips_through_serde() {
        let json = serde_json::to_string(&Lang::En).unwrap();
        assert_eq!(serde_json::from_str::<Lang>(&json).unwrap(), Lang::En);
        assert_eq!(Lang::default(), Lang::De);
    }

    #[test]
    fn handbook_copy_has_german_translations() {
        use crate::ui::dialogs::HandbookGuide;

        for guide in [HandbookGuide::Runes, HandbookGuide::Lite] {
            for step in guide.steps() {
                for key in [step.section, step.title, step.body] {
                    assert!(
                        DE.iter().any(|(english, _)| *english == key)
                            || handbook_de::DE.iter().any(|(english, _)| *english == key),
                        "missing German handbook translation for {key:?}"
                    );
                }
                if let Some(shortcut) = step.shortcut {
                    assert!(
                        DE.iter().any(|(english, _)| *english == shortcut),
                        "missing German shortcut translation for {shortcut:?}"
                    );
                }
                for key in [step.section, step.title, step.body]
                    .into_iter()
                    .chain(step.shortcut)
                {
                    assert!(
                        has_dutch(key),
                        "missing Dutch handbook translation for {key:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn dutch_is_available() {
        set_lang(Lang::Nl);
        assert_eq!(lang(), Lang::Nl);
        assert_eq!(t("File"), "Bestand");
        assert_eq!(t("Edit"), "Bewerken");
        assert_eq!(t("Save"), "Opslaan");
        assert_eq!(t("Undo"), "Ongedaan maken");
        assert_eq!(tn(2, "rune", "runes"), "runen");
        assert_eq!(crate::tr!("{} of {} glyphs", 3, 7), "3 van 7 glyphs");
        assert_eq!(sub_category_label("Currency"), "Valuta");
        assert_eq!(script_label("Greek"), "Grieks");
        // Keys without a translation stay English rather than turning German.
        assert_eq!(t("No such key"), "No such key");
        set_lang(Lang::De);
        assert_eq!(t("File"), "Datei");
        assert_eq!(
            Lang::ALL.map(Lang::native_name),
            ["Deutsch", "English", "Nederlands"]
        );
        assert!(Lang::Nl.wants_latin1() && !Lang::En.wants_latin1());
        let json = serde_json::to_string(&Lang::Nl).unwrap();
        assert_eq!(json, "\"nl\"");
        assert_eq!(serde_json::from_str::<Lang>(&json).unwrap(), Lang::Nl);
    }

    /// The `{…}` placeholders of a text, in order.
    fn placeholders(text: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}') else {
                break;
            };
            found.push(&rest[open..open + close + 1]);
            rest = &rest[open + close + 1..];
        }
        found
    }

    #[test]
    fn every_german_text_has_a_dutch_text_with_the_same_placeholders() {
        let german: Vec<_> = DE.iter().chain(handbook_de::DE).collect();
        let dutch: HashMap<_, _> = nl::NL.iter().chain(handbook_nl::NL).copied().collect();
        let mut missing = Vec::new();
        for (key, de) in &german {
            match dutch.get(key) {
                None => missing.push(*key),
                Some(nl) => {
                    assert!(!nl.trim().is_empty(), "empty Dutch text for {key:?}");
                    assert_eq!(
                        placeholders(de),
                        placeholders(nl),
                        "placeholders differ between German and Dutch for {key:?}"
                    );
                    assert_eq!(
                        de.matches('\t').count(),
                        nl.matches('\t').count(),
                        "shortcut tab differs for {key:?}"
                    );
                }
            }
        }
        assert!(missing.is_empty(), "no Dutch text for {missing:#?}");
        // And no Dutch text for a key that no longer exists.
        for (key, _) in nl::NL.iter().chain(handbook_nl::NL) {
            assert!(
                german.iter().any(|(english, _)| english == key),
                "stale Dutch text for {key:?}"
            );
        }
    }
}
