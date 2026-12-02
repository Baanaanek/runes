//! The in-app handbook. Entries are grouped into chapters so a new user can
//! read the manual front to back, while each step stays short enough to scan
//! while working. English titles and bodies are the translation keys; the
//! German copy lives in `i18n::DE`.

use crate::i18n::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandbookGuide {
    Runes,
    Lite,
}

pub struct HandbookStep {
    pub section: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub shortcut: Option<&'static str>,
}

impl HandbookGuide {
    pub fn label(self) -> &'static str {
        match self {
            Self::Runes => t("Runes"),
            Self::Lite => t("Runes Lite"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Runes => "runes",
            Self::Lite => "lite",
        }
    }

    pub fn headline(self) -> &'static str {
        match self {
            Self::Runes => t("The complete editor"),
            Self::Lite => t("The focused workspace"),
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Self::Runes => t(
                "This handbook walks through a complete project: creating a document, drawing and spacing runes, building masters, and exporting a working font. Read it once from start to finish, then keep it open beside the canvas as a reference.",
            ),
            Self::Lite => t(
                "Runes Lite keeps the daily drawing, spacing and static export workflow and hides production features. This guide covers everything Lite shows, what it hides, and how to get back to the complete editor without losing work.",
            ),
        }
    }

    pub fn steps(self) -> &'static [HandbookStep] {
        match self {
            Self::Runes => RUNES_HANDBOOK,
            Self::Lite => LITE_HANDBOOK,
        }
    }
}

const fn step(
    section: &'static str,
    title: &'static str,
    body: &'static str,
) -> HandbookStep {
    HandbookStep {
        section,
        title,
        body,
        shortcut: None,
    }
}

const RUNES_HANDBOOK: &[HandbookStep] = &[
    // ------------------------------------------------------------------
    // First steps
    step(
        "First steps",
        "What Runes is and how a project is organised",
        "Runes is a font editor. A font is made of runes (glyphs), and every rune can hold several layers: one per master, plus backup and colour layers. All of that, together with kerning, features and font metadata, lives in one .runes project file. Exporting a font writes a separate .ttf, .otf, .ufo or .svg; it never replaces the project. If you are new, start with a new document from the start window rather than opening an existing font.",
    ),
    step(
        "First steps",
        "Create a document with the right characters",
        "Choose New Document on the start window, or File → New Document while working. The sets are grouped by writing system: pick Latin, Greek, Cyrillic or Common on the left, then tick the sets you need on the right. Basic Latin is selected by default; Latin-1 and Latin Extended-A to -E add accents, historic, epigraphic and dialect letters; IPA Extensions, Spacing Modifier Letters and Combining Diacritical Marks cover phonetic and accent work; the curated Vietnamese set adds its 90 tone-marked vowels; Greek, Greek Extended, Cyrillic and Cyrillic Supplement add their alphabets. Use the search field to search across all scripts, then press Create. Runes you do not draw yet appear in the grid as light ghost letters, so you can see the planned character set without drawing it first.",
    ),
    step(
        "First steps",
        "Open, save and the unsaved-changes question",
        "Use File → Open… (Ctrl+O), the start window, or a recent file. Runes saves with Ctrl+S and Save As with Ctrl+Shift+S. The title bar shows a dot while the document has unsaved edits, and the status bar names the state. Closing, opening another project or quitting with unsaved work asks whether to save, discard or cancel. Save writes to the current path; Save and Quit/Open combines the save and the pending action. A .runes file is JSON and is written atomically, so a failed save does not truncate the previous file.",
    ),
    step(
        "First steps",
        "The Font View at a glance",
        "The Font View is the overview. The left sidebar filters by category, subcategory and writing system and lists the masters. The centre is the rune grid or list. The right Inspector shows the selected rune, and the bottom bar reports selection, save state and zoom. Double-click a tile to edit that rune. A single click selects it; Shift-click adds to the selection. The toolbar at the top switches between grid and list, open panels, undo and redo, and the zoom level.",
    ),
    step(
        "First steps",
        "The Edit View at a glance",
        "Double-clicking a rune opens the Edit View. The top bar holds the back button, the rune name, the tool capsule, undo/redo, snapping and display toggles, and zoom. The canvas shows the glyph on a metric board. The left panel lists the rune's paths and layers with visibility switches. The right Inspector holds metrics, selection, path operations, anchors, layers, contours, hints, colour and background controls. Tabs above the canvas switch between open runes without returning to the Font View.",
    ),
    step(
        "First steps",
        "Find a rune and understand the filters",
        "Type into the sidebar search to match a rune name, a Unicode value such as U+00E4, or a tag. Clicking a category filters the grid to that category. The chevron before a category or a language expands it. An expanded category lists its subcategories with counts, then its languages; choose a subcategory such as Spacing or Modifier to show only those runes, and choose it again to clear it. A subcategory can be combined with a language filter, and the grid title names the combination. Clicking All Runes clears every filter. Filters only change what is visible; they never move or edit a rune.",
    ),
    step(
        "First steps",
        "How to change the writing system",
        "The writing system is a filter, not a global mode. In the Font View sidebar, scroll to Languages and click a language to show only its runes; click it again or choose All Runes to clear it. You can also expand Categories with the chevron, where each category lists its subcategories and the writing systems that actually contain runes, and pick the combination you want. The current filter is repeated as the grid title, for example Mark · Spacing, Latin. The Edit View always edits the selected rune's own writing system; there is no separate script switch inside the canvas. The built-in sets cover Basic Latin, Latin-1, Latin Extended-A to -E, IPA, Spacing Modifier Letters, Latin Extended Additional with a curated Vietnamese set, combining marks, Greek, Greek Extended, Cyrillic and Cyrillic Supplement. Punctuation, symbols, spacing modifiers and most combining marks are shared, so they intentionally carry no script and appear under All runes or their category. Subcategories come from the same Glyphs data and filter within their category.",
    ),
    step(
        "First steps",
        "Undo, redo and what counts as a change",
        "Every geometry, metric, kerning, layer and font-info change is an undo step. Ctrl+Z undoes, Ctrl+Shift+Z or Ctrl+Y redoes. A canvas drag is one step even though it updates continuously. Font Info is transactional: edits stay in the dialog until Done, and Cancel leaves the document untouched. Undoing back to the last saved state clears the unsaved dot. Undo history belongs to the open document and is not written to the .runes file.",
    ),
    step(
        "First steps",
        "Arranging the workspace",
        "Use the panel buttons in the Font View header, or Window → Sidebar and Window → Inspector, to hide what you do not need. Ctrl+Tab cycles between open rune tabs and Ctrl+W closes the current tab. Ctrl+1 returns to the Font View. Panels and window geometry are remembered between sessions. The zoom controls in the footer and Ctrl++ / Ctrl+- / Ctrl+0 work in both views; a plain mouse wheel pans and Ctrl+wheel zooms around the pointer in the Edit View.",
    ),
    step(
        "First steps",
        "Settings, language and the workspace choice",
        "Window → Preferences… (or Runes → Preferences…) opens Settings. There you choose the interface language (German or English), whether the start window appears on launch, and the workspace. The Runes | Runes Lite choice now lives only here, not in the title bar. Switching workspaces changes which tools are visible; it never changes the document or deletes hidden data. Choose Runes for the complete editor.",
    ),
    // ------------------------------------------------------------------
    // Drawing
    step(
        "Drawing",
        "Select and move nodes",
        "Choose the Select tool (V). Click a node to select it, Shift-click to add nodes, and drag on empty canvas to draw a marquee around several nodes. Drag a selected node to move it. Arrow keys nudge by one unit, Shift+arrow by ten and Ctrl+arrow by one hundred. Dragging a handle reshapes the curve; dragging a segment moves the whole segment. Double-click a rune tile in the Font View to jump straight into its outline.",
    ),
    step(
        "Drawing",
        "Draw with the pen",
        "The Pen (P) creates an outline point by point. Click to place a corner node, click and drag to pull out smooth handles, and click the first node again to close the contour. A closing click on the start node finishes the path; pressing Escape ends an open path. New paths are inserted into the active layer, so check the layer list before drawing. The pen path stays selected so you can adjust it immediately.",
    ),
    step(
        "Drawing",
        "Draw freehand with the pencil",
        "The Pencil (B) records the pointer while you drag. Nodes and the connecting line are drawn live now, so you can see the stroke as it forms instead of waiting for the mouse release. On release the points become a normal open path with smoothed handles, ready for editing. Freehand paths do not have to be closed; an open contour is valid for a stroke, but a filled letter usually needs a closed outline. Use Path → Close Path or click the first node with the pen afterwards.",
    ),
    step(
        "Drawing",
        "Rectangles and ellipses",
        "Rectangle (R) and Ellipse (O) drag out a closed primitive on the active layer. Hold Shift while dragging to keep the rectangle square or the ellipse circular. The shape is a normal closed path with editable nodes, not a special object, so you can immediately adjust it with the Select tool or run path operations on it.",
    ),
    step(
        "Drawing",
        "Rotate and scale",
        "Rotate (T) and Scale (S) transform the selected outlines around the canvas pivot. Drag to rotate or scale; the Inspector shows the live values. With nothing selected the tool affects the whole active layer. Transformations are one undo step per drag, and components keep their link to the base rune.",
    ),
    step(
        "Drawing",
        "Anchors: place, rename and delete",
        "The Anchor tool (A) places an anchor at the clicked position with integer coordinates. Clicking an existing anchor selects it, dragging moves it, and the Inspector lists every anchor in the active layer with editable name and X/Y fields. Delete, Backspace or Ctrl+X removes the selected anchor; the same keys remove selected outline nodes when no anchor is selected. Use anchors for mark attachment and for components that should line up automatically.",
    ),
    step(
        "Drawing",
        "Guides and measurement",
        "The Guides tool (G) places a horizontal guide with a click and a vertical guide with Shift-click. Drag a guide to move it, or edit its exact coordinate in the Inspector. Delete removes the selected guide. The Measure tool (M) reads distances between points and the metric board, which is useful for checking stem widths and sidebearings. Guides and measurements live on the active layer.",
    ),
    step(
        "Drawing",
        "Navigate the canvas",
        "The Hand (H) pans by dragging. The Zoom tool (Z) zooms in on click and out with Alt-click. The mouse wheel pans, Ctrl+wheel zooms around the pointer, and the middle button pans at any time. Fit in the footer (or Ctrl+0) frames the glyph. Panels, tabs and the current rune stay put while zooming, so you can switch tools without losing your place.",
    ),
    step(
        "Drawing",
        "Smooth and corner nodes",
        "A smooth node keeps its two handles collinear and produces a flowing curve; a corner node lets each side turn independently. Select nodes and use the Inspector's node controls to switch the type. The direction arrow at a node shows which way the contour travels. Handles can be pulled out of a node and retracted again; deleting a handle shortens the curve without deleting the node.",
    ),
    // ------------------------------------------------------------------
    // Paths and shapes
    step(
        "Paths and shapes",
        "Add extremes without changing the shape",
        "Path → Add Extremes inserts nodes where a curve reaches its horizontal and vertical extremes, which makes hinting and interpolation more predictable. The command works on the selection or, without a selection, on every path of the active layer. Alt-click the menu entry (Force Extremes) also splits very short segments that are normally skipped. Every run is one undo step, and the outline keeps exactly the same shape.",
    ),
    step(
        "Paths and shapes",
        "Move the start node of a closed contour",
        "Path → Make Node First makes the selected node the first node of its closed contour. This matters for TrueType export and for matching point order between masters. Start-node changes are undoable; the command is disabled for open paths because they already have a defined beginning.",
    ),
    step(
        "Paths and shapes",
        "Decompose components",
        "Path → Decompose Components replaces every component of the active master layer with the transformed paths of its base rune. Nested components are resolved too. Missing bases and cyclic references are left alone rather than producing a broken outline. Decomposition changes only the active layer and is one undo step.",
    ),
    step(
        "Paths and shapes",
        "Turn a selection into a component",
        "Select one or more paths and choose Rune → Create Component from Selection. Runes moves them into a new, non-exported base rune named after the current rune (.part) and leaves a component at the position of the first path. All selected paths end up in that one component. This is the quickest way to reuse a shape across runes while keeping a single source of truth.",
    ),
    step(
        "Paths and shapes",
        "Combine shapes with boolean operations",
        "The Inspector's Path Operations and the Path menu offer Union, Subtract, Intersect and Exclude for selected closed paths. The first selected path is the base. The result consists of ordinary, fully selected paths, with counters kept as oppositely wound contours, so you can keep editing it. With fewer than two closed paths the buttons are disabled and say why. Union of separate shapes stays two shapes; a subtraction that removes everything reports an empty result instead of silently doing nothing.",
    ),
    step(
        "Paths and shapes",
        "Remove overlap and fit curves",
        "Remove Overlap merges overlapping and self-intersecting contours of the selection, or of the whole active layer when nothing is selected. Counters remain holes, and untouched paths keep their points exactly. Fit Curve turns selected segments into smooth Bézier curves while keeping node positions, open/closed state and unselected segments unchanged. A segment counts as selected when both of its end nodes are selected. Very short segments, straight lines and paths with fewer than three nodes are deliberate no-ops and add no history entry.",
    ),
    step(
        "Paths and shapes",
        "Reverse and correct contour direction",
        "Path → Reverse Direction flips the travel direction of selected contours. Node positions and the curve shape stay the same; a closed contour keeps its start node and an open path swaps its endpoints. Selecting an outer contour and its counter together preserves their relative directions and therefore the fill. The Inspector reports whether the outline is clockwise, counter-clockwise or mixed. Correct Direction applies the convention expected for filled outlines when you need a quick repair.",
    ),
    step(
        "Paths and shapes",
        "Close, open and edit path ends",
        "Path → Close Path joins the two ends of an open path with a straight segment; the pen also closes a contour when you click its first node. Open paths are useful for strokes and construction lines, but most letterforms need closed outlines. Removing a node from a path with fewer than two remaining nodes removes the path entirely, which is intentional and undoable.",
    ),
    // ------------------------------------------------------------------
    // Layers and masters
    step(
        "Layers and masters",
        "Understand master layers, backup layers and colour layers",
        "Every master owns one master layer per rune. Backup layers hold alternative drawings for the same master, for example a corrected version or a sketch; they are not exported. Colour layers carry palette fills for COLR/CPAL colour fonts. The left panel in the Edit View lists them with their kind and a visibility switch, and the Inspector's Layers section switches the active layer. Switching layers never changes the outlines in the other layers.",
    ),
    step(
        "Layers and masters",
        "Hide, show, mask and delete layers",
        "The eye button next to a layer toggles its visibility and is undoable. Hiding a layer removes it from the canvas and from previews without deleting it. The mask button marks a visible layer as a mask: the mask itself is not drawn, it clips every layer below it, and an empty mask hides everything below. A mask on the bottom layer has nothing to clip. The trash button deletes backup and colour layers after confirmation; master layers are tied to their master and are managed in Font Info.",
    ),
    step(
        "Layers and masters",
        "Add and manage masters",
        "Font Info → Masters creates, duplicates, renames, reorders and removes masters. Each new master gets its own layer for every rune, so you can draw the bold weight without touching the regular. Duplicate copies metrics and existing layers; Remove deletes only that master's layers and is refused for the last remaining master. Weight, width and italic angle belong to the master and are saved with it. Reordering changes the design-space order shown elsewhere.",
    ),
    step(
        "Layers and masters",
        "Interpolate between two masters",
        "Font Info → Interpolation blends two compatible masters at a position between 0 and 100 percent. The preview draws a real rune from the mix. Create Interpolated Master turns the preview into a normal static master with layers for every rune. Geometry, width, LSB, anchors and master metrics are interpolated; incompatible node, component or anchor lists stop the operation without touching the document. The whole dialog is applied as one undo step.",
    ),
    step(
        "Layers and masters",
        "Set up a variable design space",
        "Font Info → Variable activates the weight and width axes and lets you add custom axes with tag, name, minimum, default and maximum. Each master gets a position on every axis. Named instances store coordinates plus active, bold, italic and style-link flags. Tags and ranges are validated and repaired on apply, coordinates are clamped into range, and instance IDs stay unique. The variable TTF export writes fvar, gvar and HVAR directly from this data.",
    ),
    // ------------------------------------------------------------------
    // Spacing
    step(
        "Spacing",
        "Width, sidebearings and vertical metrics",
        "The Inspector edits the advance width and the left sidebearing of the active rune. On the canvas, drag the left or right metric edge to change them directly; the two values update together and form one undo step. Ascender, cap height, x-height and descender are master-wide: edit them in the Inspector or drag their labelled chips on the canvas. All four values are stored per master and restored on reopen.",
    ),
    step(
        "Spacing",
        "Link metrics with metric keys",
        "A width or LSB key such as =H, =H+20 or =H-20 makes a value follow another rune of the same master. Chains are resolved recursively, so a key can point to a rune that is itself linked. Invalid, unknown or cyclic keys stay visible in the field but change no value. Align keys reapplies the links after a source change and is now a labelled button rather than a tiny icon. Setting, aligning and undoing each count as one step, and bound fields are locked with a key symbol.",
    ),
    step(
        "Spacing",
        "Kern a pair",
        "Ctrl+K opens the Kerning window. Pick two runes, inspect the pair at real size, and change the value with the stepper or by typing. Glyph pairs are exceptions and win over group pairs. The list is searchable, and every add, edit, group assignment and delete is undoable. The preview uses the active master, and the status line names which rule is currently in effect.",
    ),
    step(
        "Spacing",
        "Kern groups and exceptions",
        "In group mode, a pair is edited through the kerning groups of the two runes. Assign groups in the Kerning window, then edit the group pair once instead of every combination. A glyph-pair exception always overrides the group pair. Removing an exception falls back to the group value. Groups and pairs are stored in the project and are written to UFO kerning and to the OpenType export.",
    ),
    // ------------------------------------------------------------------
    // Font Info
    step(
        "Font Info",
        "What Font Info changes and when",
        "Font Info (Ctrl+I) is transactional. All tabs edit a private draft; Done applies the draft as one undo step, Cancel discards it. The Font tab holds family and style names plus notes. Exports holds the export family name, style name, coordinate precision and SVG metadata (designer, copyright, licence). The metadata switch controls whether those fields are written into exports. Closing the window with the window button behaves like Cancel.",
    ),
    step(
        "Font Info",
        "Features: real GSUB code",
        "Font Info → Features stores OpenType feature code per tag such as liga or ss01. Add a tag, write the code and Done applies it. The editor validates while you type and reports unknown runes, duplicate substitutions, missing semicolons and unsupported positioning rules instead of silently dropping them. Single and ligature substitutions become a real GSUB table in TTF, OTF and variable exports. The feature code belongs to the project and survives reopening.",
    ),
    step(
        "Font Info",
        "Custom parameters and notes",
        "Parameters are free name/value pairs for your own production notes or tooling. Add, edit and remove them in Font Info; they are saved in the .runes file. The Notes tab stores longer project notes. Neither field changes the exported outline, so they are safe places for decisions, sources and to-dos.",
    ),
    // ------------------------------------------------------------------
    // Production
    step(
        "Production",
        "Manual TrueType hinting",
        "In the Inspector's Hinting section you can add horizontal and vertical stems with a position and width, edit them and delete them. Each change is undoable. The TrueType export writes MDAP instructions for these stems and records the maximum instruction length in maxp. Hinting is per layer, so each master can carry its own stems. It is optional; an unhinted export remains valid.",
    ),
    step(
        "Production",
        "Colour fonts with COLR and CPAL",
        "Add a colour layer from the Layer menu, draw the coloured shapes, and choose one of the eight palette colours in the Inspector. The canvas shows the layer in its colour, and exports write COLR/CPAL. A variable colour export needs a matching colour layer in every master that should carry colour. Colour layers are ordinary layers otherwise, so they can be hidden, masked and undone like any other drawing.",
    ),
    step(
        "Production",
        "Python plug-ins",
        "Window → Plug-ins… lists .py files from the application's plugins folder. Reload rescans the folder, and Run executes the selected script with an input and an output path. A script receives the same versioned document JSON as a .runes file, may rewrite it, and its return value, standard output and errors are shown in the dialog. After a successful run the result becomes one undo step. The manager only reports what the external Python process produced; it does not bundle Python.",
    ),
    step(
        "Production",
        "Export SVG",
        "File → Export as SVG… writes the selected rune or the current drawing as vector outlines with real curve geometry and fill-rule evenodd. Masks become clip paths. Designer, copyright and licence are included only when the export metadata switch is on, and coordinate precision follows the Font Info setting. SVG export is read-only and creates no undo step.",
    ),
    step(
        "Production",
        "Export a static TrueType or CFF font",
        "File → Export as OpenType… writes one master as TrueType or OpenType CFF. TrueType converts cubics to quadratics and resolves components; CFF keeps cubic Type-2 charstrings. Both include cmap, hmtx, hhea, head, maxp, OS/2, name and post, plus GSUB features, hint instructions and COLR/CPAL where present. Masks are resolved geometrically before writing, and family/style names come from the export settings. Choose the format in the dialog, then pick the destination file.",
    ),
    step(
        "Production",
        "Export a variable font",
        "When the design space has more than one master and active axes, the export dialog defaults to Variable and offers Export variable TTF. The file contains fvar with axes and named instances, gvar with deltas for every non-default master, and HVAR for advance widths. The default master supplies glyf, head, hmtx and OS/2. Incompatible nodes, missing master layers or invalid axis positions stop the export with a clear message. Switch to Single master at any time for a static file.",
    ),
    step(
        "Production",
        "UFO, OpenType and feature exchange",
        "File → Export UFO… writes the active master as a UFO 3 package with GLIF contours, components, groups, kerning and glyph order; the target folder must be empty or new. File → Import opens .otf, .ttf, .ttc or a UFO package as a new unsaved document, importing outlines, components, Unicode values, advance widths, kerning with its groups and name/metric data. Imports never overwrite the open project without the usual unsaved-changes question.",
    ),
    step(
        "Production",
        "Save the project, not just the font",
        "Exporting produces a font for other software; it does not update the .runes project. Keep saving the project with Ctrl+S so masters, layers, features, hints, colour layers, notes and the undo-relevant source geometry stay available. A font cannot be re-opened into the same layered structure with complete fidelity, so the project file is the master copy.",
    ),
    // ------------------------------------------------------------------
    // Reference
    step(
        "Reference",
        "Keyboard shortcuts",
        "Tools: V Select, P Pen, B Pencil, R Rectangle, O Ellipse, T Rotate, S Scale, A Anchor, G Guides, M Measure, Z Zoom, H Hand. File: Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S. Edit: Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y, Ctrl+A, Delete/Backspace, Ctrl+X. View: Ctrl+1, Ctrl+Tab, Ctrl+W, Ctrl++ / Ctrl+- / Ctrl+0, Ctrl+K, Ctrl+I. Help → Keyboard Shortcuts shows the complete list, including menu paths.",
    ),
    step(
        "Reference",
        "Why a command is disabled",
        "Most path commands need a specific selection. Boolean operations need at least two closed paths, Fit Curve needs a complete segment, and Make Node First needs a closed contour. The menu entry or Inspector button explains the missing condition in its tooltip or status message. Commands that would change nothing are no-ops and add no undo entry, so pressing them is safe.",
    ),
    step(
        "Reference",
        "A rune is missing, empty or looks wrong",
        "An empty tile with a light ghost letter is a planned rune that has not been drawn. Draw it and save. If a rune seems to have vanished, clear the category and language filters and the search field. If an outline is invisible, check the layer's eye switch, the active master and whether a mask above it is empty. If a background image is missing, the Inspector warns and keeps the stored path; restore the file or load it again. Export failures name the offending rune or table in the error dialog.",
    ),
    step(
        "Reference",
        "Known limits and where the project is heading",
        "Runes is Windows-first; the drawing, layout and export code is platform-neutral and Debian packaging exists, but Linux is not a supported desktop target yet. There is no dark mode and no built-in glyph coverage beyond the supplied rune sets. Smart components, bracket layers, alignment zones, OpenType feature generation, additional script sets and a searchable handbook are planned in the documentation's roadmap rather than pretending to exist today.",
    ),
];

const LITE_HANDBOOK: &[HandbookStep] = &[
    step(
        "First steps",
        "What Runes Lite is",
        "Runes Lite is the same editor with production features hidden. It edits the first master, keeps every drawing and spacing tool, and exports a static font. The project format is identical: a Lite user can open any .runes file, and a full Runes user can reopen the same file with every master, layer and feature intact. Lite is a view, not a smaller file format.",
    ),
    step(
        "First steps",
        "Create, open and save",
        "New Document, New from Rune Sets, Open, Save and Save As behave as in Runes. A Lite document still contains the complete project, even though only the first master is shown. The unsaved-changes question appears before closing or opening another file, and Save writes to the current path without asking again.",
    ),
    step(
        "First steps",
        "Find runes and change the writing system",
        "The Font View sidebar works exactly as in Runes: search by name, Unicode or tag; click a category; expand a category with its chevron to choose one of its writing systems; or use the Languages list. The grid title repeats the active filter. Click All Runes to clear it. Filters only change what is visible and never edit the project.",
    ),
    step(
        "First steps",
        "The Lite Edit View",
        "Double-click a rune to edit it. The tool capsule, canvas, tabs, path list and Inspector are the same as in Runes, minus the layer manager and hinting controls. The first master is always the active one. Undo, redo, zoom, pan, anchors and path operations work normally, so a Lite session can produce a complete static font.",
    ),
    step(
        "Drawing",
        "Draw, select and delete",
        "All drawing tools are available: Select, Pen, Pencil, Rectangle, Ellipse, Rotate, Scale, Anchor, Guides, Measure, Zoom and Hand. Select nodes with a click or marquee, move them by dragging or with the arrow keys, and delete them with Delete, Backspace or Ctrl+X. Deleting a selected anchor uses the same keys. The pencil shows its nodes and connecting line live while you draw.",
    ),
    step(
        "Drawing",
        "Repair and combine outlines",
        "Add Extremes, Make Node First, Decompose Components, Create Component from Selection, boolean operations, Remove Overlap, Fit Curve, Close Path and Reverse Direction are all present in the Path menu and Inspector. Masks, guides, background images and anchors also work. The only difference is that Lite does not offer backup or colour layers.",
    ),
    step(
        "Spacing",
        "Width, sidebearings and vertical metrics",
        "The Inspector edits width, LSB and the master-wide ascender, cap height, x-height and descender. Metric keys such as =H and =H+20 link values to another rune, and Align keys reapplies them. Drag metric edges and vertical chips directly on the canvas; each drag is one undo step.",
    ),
    step(
        "Spacing",
        "Pair kerning",
        "Ctrl+K opens Kerning with individual pairs and exceptions. Group mode is hidden in Lite, so group kerning is not editable here. The preview uses the first master. Values, search, editing and undo behave as in Runes, and the saved project keeps any group kerning that already existed.",
    ),
    step(
        "Font Info",
        "The Font Info tabs Lite shows",
        "Lite shows Font, Exports and Notes. Family and style names, export metadata and notes are editable. Master management, interpolation, variable axes, features and custom parameters are hidden because Lite exports a single static master. The dialog still applies as one undo step and still discards edits on Cancel.",
    ),
    step(
        "Production",
        "Export a static font",
        "File → Export as OpenType… writes a single-master font; Lite always uses TrueType in this workspace and does not offer the CFF choice, master picker or variable mode. SVG export and a static OpenType export remain available. UFO export and OpenType/UFO import are hidden in Lite; switch to Runes for those interchange formats.",
    ),
    step(
        "Production",
        "What Lite hides and what it keeps",
        "Hidden: multiple masters, variable fonts, layers, plug-ins and Python, feature code, custom parameters, manual hinting, colour fonts, smart components, the layer panel, master management, group kerning, UFO import/export and feature import. Kept: the full drawing and path tool set, anchors, masks, guides, background images, metrics, pair kerning, notes, SVG and a static font export. Hidden data is never deleted.",
    ),
    step(
        "Reference",
        "Return to the complete editor",
        "Open Settings (Window → Preferences…) and choose Runes under Workspace. The title-bar switch has been removed on purpose, so the workspace choice has one clear home. The full editor returns with every master, layer, feature, hint and colour layer. If you only need to check one hidden value, switching back and forth is safe because Lite never rewrites the document.",
    ),
    step(
        "Reference",
        "Everyday troubleshooting in Lite",
        "An empty ghost tile means the rune is planned but undrawn. A missing outline often means the rune is drawn on a later master; switch to Runes to see it. A disabled path command is waiting for a closed path or a complete segment. If a font export fails, read the dialog: it names the rune or table that could not be written. The project file remains untouched by failed exports.",
    ),
];
