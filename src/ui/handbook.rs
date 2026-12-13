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

const fn step(section: &'static str, title: &'static str, body: &'static str) -> HandbookStep {
    HandbookStep {
        section,
        title,
        body,
        shortcut: None,
    }
}

/// Both guides explain the search in the same words.
const SEARCH_STEP: &str = "The search field at the top of this window finds steps by keyword; Ctrl+F puts the cursor in it while the handbook is open. Several words must all occur in a step, in any order, and part of a word is enough. Put words in quotation marks, such as \"remove overlap\", to find them as an exact phrase. Upper and lower case and accents do not matter, so uberlappung finds Überlappung. Search both handbooks also looks in the other guide and names the handbook of each result. Click a result to open its step with the hits marked; Back to results returns to the list, and Esc clears the search.";

const RUNES_HANDBOOK: &[HandbookStep] = &[
    // ------------------------------------------------------------------
    // First steps
    step(
        "First steps",
        "What Runes is and how a project is organised",
        "Runes is a font editor. A font is made of runes (glyphs), and every rune can hold several layers: one per master, plus backup, intermediate, alternate and colour layers. All of that, together with kerning, features and font metadata, lives in one .runes project file. Exporting a font writes a separate .ttf, .otf, .ufo or .svg; it never replaces the project. If you are new, start with a new document from the start window rather than opening an existing font. Getting Started on the start window opens this handbook.",
    ),
    step(
        "First steps",
        "Create a document with the right characters",
        "New Document on the start window, File → New or Ctrl+N creates a Basic Latin document right away. To choose the characters first, use New from Rune Sets… on the start window or in the File menu. The sets are grouped by writing system: pick Latin, Greek, Cyrillic or Common on the left, then tick the sets you need on the right. Basic Latin is selected by default, and the German and Dutch interfaces also select Latin-1 so that umlauts, ß and the Dutch accents are there; Latin Extended-A to -E add accents, historic, epigraphic and dialect letters; IPA Extensions, Spacing Modifier Letters and Combining Diacritical Marks cover phonetic and accent work; the curated Vietnamese set adds its 90 tone-marked vowels; Greek, Greek Extended, Cyrillic and Cyrillic Supplement add their alphabets. Use the search field to search across all scripts, then press Create Document. Runes you do not draw yet appear in the grid as light ghost letters, so you can see the planned character set without drawing it first.",
    ),
    step(
        "First steps",
        "Add rune sets to an open font",
        "Rune → Add Rune Sets… opens the same picker for the font that is open. Characters the font already has are skipped. Add Runes adds the rest as one undo step, clears the Font View filters, and selects and scrolls to the new runes, so you see at once what arrived.",
    ),
    step(
        "First steps",
        "Open, save and the unsaved-changes question",
        "Use File → Open… (Ctrl+O), the start window, or a recent file. Open accepts .runes projects as well as .otf, .ttf, .ttc and .designspace files; everything that is not a .runes file opens as a new, unsaved import, so saving never overwrites the source. Runes saves with Ctrl+S and Save As with Ctrl+Shift+S. The title bar shows a dot while the document has unsaved edits, and the status bar names the state. Closing, opening another project or quitting with unsaved work asks whether to save, discard or cancel. Save writes to the current path; Save and Quit/Open combines the save and the pending action. A failed save never damages the previous .runes file.",
    ),
    step(
        "First steps",
        "Open files from the command line or by dropping them",
        "Runes takes a file as its first command-line argument, for example runes Specimen.runes, and opens it on launch; fonts and UFO packages open as imports. A file or UFO folder dropped on the window opens too, after the usual unsaved-changes question. An image (PNG, JPEG, BMP or WebP) dropped while a rune is open in the Edit View becomes the background image of the active layer. Files Runes cannot open are reported in a short message.",
    ),
    step(
        "First steps",
        "Recover work after a crash",
        "While a document has unsaved changes, Runes keeps a copy of it every 30 seconds in its application data folder and removes the copy when you save, close or quit. If Runes ends unexpectedly, the next start shows Unsaved Work Found with every document that was left behind. Restore opens it as unsaved with its original project path, so Ctrl+S writes back to where it came from; Discard deletes the copy. Documents you neither restore nor discard are offered again next time.",
    ),
    step(
        "First steps",
        "The Font View at a glance",
        "The Font View is the overview. The left sidebar filters by category, subcategory, writing system, status and tag and lists the masters. The centre is the rune grid or list, with every rune centred in its tile. The right Inspector shows the selected rune, and the bottom bar reports selection, save state and zoom. Double-click a tile or a list row to edit that rune. A single click selects it; Ctrl-click adds or removes a rune, and Shift-click selects everything between the last selected rune and the clicked one. Select All (Ctrl+A) only takes the runes the filters show. The toolbar at the top switches between grid and list, open panels, undo and redo, and the zoom level. With a German or Dutch interface, tiles and list rows show readable names such as a Trema or komma instead of production names such as adieresis; the tooltip always names the real glyph, the search finds both, and Preferences → Show localized rune names switches back to production names.",
    ),
    step(
        "First steps",
        "The Edit View at a glance",
        "Double-clicking a rune opens the Edit View. The top bar holds the back button, the rune name, the tool capsule, undo/redo, snapping and display toggles, and zoom. The canvas shows the glyph on a metric board. The left panel lists the rune's paths and layers with visibility switches. The right Inspector holds selection, components, metrics, path operations, anchors, layers, contours, hints, colour and background controls. Tabs above the canvas switch between open runes without returning to the Font View; when they do not fit, the tab strip scrolls sideways. A right click on the canvas opens a context menu with the most common commands.",
    ),
    step(
        "First steps",
        "Find a rune and understand the filters",
        "Type into the sidebar search to match a rune name, a Unicode value such as U+00E4, a tag, or the character itself: typing ä finds the rune that shows ä, also through its additional Unicode values. Clicking a category filters the grid to that category. The chevron before a category or a language expands it. An expanded category lists its subcategories with counts, then its languages; choose a subcategory such as Spacing or Modifier to show only those runes, and choose it again to clear it. A subcategory can be combined with a language filter, and the grid title names the combination. Further down, Status filters by Drawn, Not drawn, Masters do not fit, Not exported, Uppercase or Lowercase, and Tags lists every tag in use; both combine with the other filters, and a second click clears them. Clicking All runes clears every filter but keeps the search text. Filters only change what is visible; they never move or edit a rune.",
    ),
    step(
        "First steps",
        "How to change the writing system",
        "The writing system is a filter, not a global mode. In the Font View sidebar, scroll to Languages and click a language to show only its runes; click it again or choose All runes to clear it. You can also expand Categories with the chevron, where each category lists its subcategories and the writing systems that actually contain runes, and pick the combination you want. The current filter is repeated as the grid title, for example Mark · Spacing, Latin. The Edit View always edits the selected rune's own writing system; there is no separate script switch inside the canvas. The built-in sets cover Basic Latin, Latin-1, Latin Extended-A to -E, IPA, Spacing Modifier Letters, Latin Extended Additional with a curated Vietnamese set, combining marks, Greek, Greek Extended, Cyrillic and Cyrillic Supplement. Punctuation, symbols, spacing modifiers and most combining marks are shared, so they intentionally carry no script and appear under All runes or their category. Subcategories come from the same Glyphs data and filter within their category.",
    ),
    step(
        "First steps",
        "Undo, redo and what counts as a change",
        "Every geometry, metric, kerning, layer and font-info change is an undo step. Ctrl+Z undoes, Ctrl+Shift+Z or Ctrl+Y redoes. A canvas drag is one step even though it updates continuously. Font Info is transactional: edits stay in the dialog until Done, and Cancel leaves the document untouched. Undoing back to the last saved state clears the unsaved dot. Undo history belongs to the open document and is not written to the .runes file.",
    ),
    step(
        "First steps",
        "Jump through the history",
        "Window → History lists every change since the document was opened, oldest first, with a name for each step such as Move, Draw Path or Filter: Offset Curve. The current state is highlighted, and steps you have undone stay greyed out below it. Click any row to go straight back or forward to that state; it works exactly like pressing Undo or Redo that many times, and returning to the saved state clears the unsaved dot. A new edit after a jump discards the greyed steps.",
    ),
    step(
        "First steps",
        "Arranging the workspace",
        "Use the panel buttons in the Font View header, or Window → Toggle Sidebar and Window → Toggle Inspector, to hide what you do not need. Ctrl+Tab switches to the next open rune tab and Ctrl+Shift+Tab to the previous one; Ctrl+W or a middle click closes a tab. With many tabs open, the tab strip scrolls sideways, also with the plain mouse wheel, and the active tab always moves into view. Ctrl+1 returns to the Font View. Panels and window geometry are remembered between sessions. The zoom controls in the footer and Ctrl++ / Ctrl+- / Ctrl+0 work in both views; a plain mouse wheel pans and Ctrl+wheel zooms around the pointer in the Edit View.",
    ),
    step(
        "First steps",
        "Settings, language and the workspace choice",
        "Window → Preferences… (or Runes → Preferences…) opens Settings. There you choose the workspace, the appearance (Light, Dark or Like the system, which follows the operating system), whether the start window appears on launch, the node size and the interface language (German, English or Dutch). The Runes | Runes Lite choice now lives only here, not in the title bar. Switching workspaces changes which tools are visible; it never changes the document or deletes hidden data. Choose Runes for the complete editor.",
    ),
    // ------------------------------------------------------------------
    // Drawing
    step(
        "Drawing",
        "Select and move nodes",
        "Choose the Select tool (V). Click a node to select it, Shift-click to add nodes, and drag on empty canvas to draw a marquee around several nodes. Drag a selected node to move it. Arrow keys nudge by one unit, Shift+arrow by ten and Ctrl+arrow by one hundred. Dragging a handle reshapes the curve; with several nodes selected, their handles on the same side grow and turn alike, so the sides of an O stay even. Hold Ctrl while dragging a handle to scale the handle on the other side of each selected node by the same factor. Dragging a segment moves the whole segment. Double-click a rune tile in the Font View to jump straight into its outline.",
    ),
    step(
        "Drawing",
        "Draw with the pen",
        "The Pen (P) creates an outline point by point. Click to place a corner node, click and drag to pull out smooth handles, and click the first node again to close the contour. A closing click on the start node finishes the path; pressing Escape ends an open path. New paths are inserted into the active layer, so check the layer list before drawing. The pen path stays selected so you can adjust it immediately.",
    ),
    step(
        "Drawing",
        "Draw freehand with the pencil",
        "The Pencil (B) records the pointer while you drag. Nodes and the connecting line are drawn live now, so you can see the stroke as it forms instead of waiting for the mouse release. On release the points become a normal open path with smoothed handles, ready for editing. Freehand paths do not have to be closed; an open contour is valid for a stroke, but a filled letter usually needs a closed outline. Use Path → Close Open Paths or click the first node with the pen afterwards.",
    ),
    step(
        "Drawing",
        "Rectangles and ellipses",
        "Rectangle (R) and Ellipse (O) drag out a closed primitive on the active layer. Hold Shift while dragging to keep the rectangle square or the ellipse circular. The shape is a normal closed path with editable nodes, not a special object, so you can immediately adjust it with the Select tool or run path operations on it.",
    ),
    step(
        "Drawing",
        "Tool groups",
        "Related tools share one button in the tool capsule: Pen, Pencil and Pixel; Rectangle and Ellipse; Round Corners and Serif; Rotate and Scale; Measure and Guides; Zoom and Hand. A small triangle in the corner of a button marks such a group. Right-click the button to choose another tool of the group; the button then shows that tool until you pick a different one. Every tool keeps its letter shortcut, and the shortcut turns the button as well. Select and Anchor stand alone and open no menu.",
    ),
    step(
        "Drawing",
        "Draw pixels",
        "The Pixel tool (X) sits behind the pen's button and draws on the grid. Font Info → Font sets the grid spacing, which is the size of one pixel; while the tool is active the canvas shows the grid. Click or drag to fill cells with square pixels. Starting on a filled cell clears cells instead, and Alt always clears. Every pixel is a normal closed square path, so it exports and interpolates like any other outline; Path → Remove Overlap joins neighbouring pixels into one contour. Each drag is one undo step.",
    ),
    step(
        "Drawing",
        "Pixel preview",
        "The monitor button on the right of the Edit View toolbar shows the rune the way a screen draws it at a small size. Pick the size in pixels per em next to the button: at 16 px/em, a 1000-unit em becomes sixteen pixels high. Each pixel is as dark as the share of it the outline covers, and the outline stays on top as a thin line. Use it to judge stems, counters and diagonals for screen sizes; the preview only shows and never changes the drawing.",
    ),
    step(
        "Drawing",
        "Round corners on the canvas",
        "The Round Corners tool (C) rounds a corner on the canvas: press on a corner node and drag away from it; the distance you drag is the radius, shown next to the pointer while you drag. If the node is selected, every selected corner is rounded with the same radius. Each corner becomes two smooth nodes joined by an arc, and the whole drag is one undo step. Smooth nodes and the end nodes of open paths stay as they are. Filter → Round Corners… does the same with a typed radius, for many runes at once.",
    ),
    step(
        "Drawing",
        "Serifs on nodes",
        "The Serif tool (F) sits behind the Round Corners button and hangs a serif on a corner. A serif is drawn once, as an open contour in a rune whose name starts with _corner., around the origin and as it looks at the bottom left of a stem: from the stem, which rises along the y axis, to the foot, which runs along the x axis. With the tool active, the plus button in the Inspector's Serifs section adds such a rune with a simple serif to start from. Click a node to attach the chosen serif, click it again to remove it, and Alt-click to turn the foot to the other side; if the node is selected, every selected node is changed with it. The serif is part of the outline on the canvas and in every export, and follows when you move, rotate, scale or slant the node. Where a segment is too short for it, it gets smaller. Attaching, turning and removing apply to all compatible masters in one undo step, while the size in per cent belongs to each master. The Inspector lists which serif hangs on which node. Path → Decompose Components turns serifs into ordinary nodes; boolean operations, Offset Curve and Stroke do so for the contours they change.",
    ),
    step(
        "Drawing",
        "Rotate and scale",
        "Rotate (T) and Scale (S) transform the selected outlines around the canvas pivot. Drag to rotate or scale; the Inspector shows the live values. With nothing selected the tool affects the whole active layer, anchors included. Transformations are one undo step per drag, and components keep their link to the base rune.",
    ),
    step(
        "Drawing",
        "Position, size, turn and align in the Inspector",
        "The Inspector's Selection section shows the box of the selected nodes and components, or of the Whole drawing when nothing is selected. Type X, Y, W or H to move or resize it; a typed value is one undo step. The buttons below rotate by 90° left or right and flip horizontally or vertically, and Round to grid moves nodes and handles to whole units. Flipped contours keep their direction, so counters stay holes, and with nothing selected the anchors move along. The six align buttons line up the left edges, centres, right edges, top edges, middles or bottom edges of the selected contours and components, each moved as a whole without changing its shape; of a partly selected contour only the selected nodes line up. A single contour, component or anchor lines up with the rune: with the left edge, middle or right edge of its width, or with the baseline, the x-height of a lowercase letter or the cap height of any other rune, or halfway up.",
    ),
    step(
        "Drawing",
        "Anchors: place, rename and delete",
        "The Anchor tool (A) places an anchor at the clicked position with integer coordinates. Clicking an existing anchor selects it, dragging moves it, and the Inspector lists every anchor in the active layer with editable name and X/Y fields. Delete, Backspace or Ctrl+X removes the selected anchor; the same keys remove selected outline nodes when no anchor is selected. Use anchors for mark attachment and for components that should line up automatically.",
    ),
    step(
        "Drawing",
        "Copy, paste and duplicate",
        "Ctrl+C copies the selected outlines, components and anchors, or the whole drawing when nothing is selected; Ctrl+X cuts the selection. The copy travels through the system clipboard as text, so it can be pasted into another Runes window as well. Ctrl+V pastes into the open rune at the original coordinates and selects the result. In the Font View the same keys copy and paste whole runes: pasted runes get a unique name and drop Unicode values that another rune already uses. Ctrl+D duplicates the selected outline in place, or the selected runes.",
    ),
    step(
        "Drawing",
        "The canvas context menu",
        "A right click on the canvas opens a menu with Cut, Copy, Paste, Duplicate, Delete, Make Node First, Reverse Direction, Add Extremes, Remove Overlap, Create Component from Selection, Decompose Components, Select All and Deselect All. Before it opens, the right click selects the node, segment or component under the pointer unless it already belongs to the selection; a right click on empty canvas keeps the selection. Entries that cannot apply are disabled, as in the menu bar. A right click on a tool button instead offers its related tools.",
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
        "A smooth node keeps its two handles collinear and produces a flowing curve; a corner node lets each side turn independently. Select one or more nodes and click the corner or smooth button under Node Type in the Inspector to switch them all at once; double-clicking a node switches it alone. The direction arrow at a node shows which way the contour travels. Handles can be pulled out of a node and retracted again; deleting a handle shortens the curve without deleting the node.",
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
        "Add a component from the Inspector",
        "The plus button in the Inspector's Components section opens a search by name or character. It lists only runes that can serve as a component here, because a rune can never contain itself, not even through other runes. Clicking one adds it at the position of its base and selects it. Each component then shows fields for X and Y, width and height in percent and its turn in degrees, next to its role and anchors.",
    ),
    step(
        "Paths and shapes",
        "Build runes from components",
        "Rune → Build from Components (Ctrl+Shift+D) fills a rune from the runes it is made of: accented letters from their letter and marks, the ellipsis from periods, double quotes and guillemets from the single ones, and Ǉ, ǉ and ǌ from their two letters. A mark anchor such as _top sits on the letter's top anchor; without anchors the marks are centred and stacked. Above i and j the dotless forms are used, and capitals take .case accents where they exist. A single rune is rebuilt; of several selected runes, only empty master layers are filled, and locked runes and layers stay as they are. Missing parts are named in a message, and everything is one undo step.",
    ),
    step(
        "Paths and shapes",
        "Combine shapes with boolean operations",
        "The Inspector's Path Operations and the Path menu offer Union, Subtract, Intersect and Exclude for selected closed paths. The frontmost selected path, the one drawn last, acts on the others; contours it does not reach, like the dot of an i, keep their nodes and curves. Resting the pointer on an operation previews its result on the canvas and outlines the acting path with a dashed line. The result keeps the curves of the original outlines, with a corner node only where outlines cross, and consists of ordinary, fully selected paths, with counters kept as oppositely wound contours, so you can keep editing it. With fewer than two closed paths the buttons are disabled and say why. Union merges all selected paths, also paths that do not touch: overlapping ones become one outline, the others stay as drawn. For the other operations, when the frontmost path overlaps none of the others nothing changes and a note says so; a subtraction that removes everything reports an empty result instead of silently doing nothing.",
    ),
    step(
        "Paths and shapes",
        "Remove overlap and fit curves",
        "Remove Overlap merges overlapping and self-intersecting contours of the selection, or of the whole active layer when nothing is selected. Counters remain holes, and untouched paths keep their points exactly. Fit Curve turns selected segments into smooth Bézier curves while keeping node positions, open/closed state and unselected segments unchanged. A segment counts as selected when both of its end nodes are selected. Very short segments, straight lines and paths with fewer than three nodes are deliberate no-ops and add no history entry.",
    ),
    step(
        "Paths and shapes",
        "Change outlines with filters",
        "The Filter menu changes the outline itself and keeps curves as curves. Offset Curve opens a dialog that changes the thickness of stems horizontally and vertically, optionally turns contours into strokes, and places a stroke between the left and right side of the path. Curves run parallel to the original, and Corners chooses whether the outside of a corner stays pointed, is rounded or is bevelled. Keep Compatible keeps one node for every node; without it Runes adds extremes, and nodes where a curve needs them to follow closely. Loops, overlaps and parts the offset eats up are removed, and where a narrow place closes the contour splits in two. Round Corners opens a dialog for the radius of the selected corners, or all of them; Simplify opens a dialog that removes nodes while the outline may move by the given distance; Slant opens a dialog that leans the drawing to the right around the baseline by the given angle; Stroke opens a dialog that turns contours into strokes of the given width, with Flat, Square or Round stroke ends. Each filter works on the selected contours, or on every contour of the layer, and Apply makes it one undo step. The values stay while Runes runs, so the same filter can be applied to several runes.",
    ),
    step(
        "Paths and shapes",
        "Reverse and correct contour direction",
        "Path → Reverse Direction flips the travel direction of selected contours. Node positions and the curve shape stay the same; a closed contour keeps its start node and an open path swaps its endpoints. Selecting an outer contour and its counter together preserves their relative directions and therefore the fill. The Inspector reports whether the outline is clockwise, counter-clockwise or mixed. Path → Correct Path Direction turns every outer contour of the active layer counter-clockwise and every counter clockwise, as filled outlines expect; new rectangles and ellipses already run that way.",
    ),
    step(
        "Paths and shapes",
        "Close, open and edit path ends",
        "Path → Close Open Paths closes every open path of the active layer that has more than two nodes; ends that already meet become one node. The pen also closes a contour when you click its first node. Open paths are useful for strokes and construction lines, but most letterforms need closed outlines. Removing a node from a path with fewer than two remaining nodes removes the path entirely, which is intentional and undoable.",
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
        "Font Info → Variable activates the weight and width axes and lets you add custom axes with tag, name, minimum, default and maximum. Each master gets a position on every axis. Named instances store coordinates plus active, bold, italic and style-link flags. Tags and ranges are validated and repaired on apply, and coordinates are clamped into range. The variable TTF export writes fvar, gvar and HVAR directly from this data.",
    ),
    step(
        "Layers and masters",
        "Intermediate and alternate layers",
        "With two or more masters, the Inspector's Layers section has two more buttons, for what other editors call brace and bracket layers. Add intermediate layer creates a layer that corrects the drawing at one place between the masters; it starts in the middle of the widest gap on the first axis, from the interpolated drawing. Add alternate layers creates one layer per master that replaces the drawing in a part of the design space. Select such a layer to edit its Name and its Place: a value on each axis such as {600} or {600, 90} for an intermediate layer, a range such as [wght>=600] or [400<=wght<600] for alternate layers, whose partners in the other masters follow. The Text Preview and the variable export use both kinds; alternate layers become glyphs of their own that the rvrn feature swaps in.",
    ),
    step(
        "Layers and masters",
        "Other names and layer notes",
        "A rune can carry Other names beside its own, for example the name an older version or another program used. Type them in the Inspector, separated by commas; the rune's own name and repeats are dropped. The search of the Font View finds a rune by them, UFO packages keep them and Glyphs files bring their altNames along. The font itself only ever uses the rune's name. Every layer also has a note of its own: select the layer and write in Layer note below the layer list. It belongs to that drawing only, while the Note in the rune's Inspector covers the whole rune. Both notes are saved in the project.",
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
        "Ctrl+K opens the Kerning window on its Pairs view. The large preview on top shows the pair at the active master. Below it, click Left glyph or Right glyph and choose the replacement from the tile grid; the search finds names, characters and Unicode values such as 0041, and after the left glyph the picker moves on to the right one. Change the value with the stepper or by typing. Glyph pairs are exceptions and win over group pairs. The list on the left is searchable, every add, edit, group assignment and delete is undoable, and the status line names the rule that is in effect for the pair.",
    ),
    step(
        "Spacing",
        "Kern groups and exceptions",
        "The Groups view of the Kerning window arranges kerning groups visually. Left side and Right side switch between the group a glyph uses against the glyph before it and against the glyph after it. Every group is a card of glyph tiles; the shelf on the right lists all glyphs or only those without a group on this side, with a search field. Drag a tile from the shelf onto a card to add it, onto the dotted field to start a new group named after it, or from a card back to the shelf to take it out. Ctrl-click and Shift-click select several tiles, and dragging moves all of them. Auto proposes groups for glyphs without one from their base letter, so aacute and abreve join a, as one undo step. In the Pairs view, Group mode then edits the group pair once instead of every combination. A glyph-pair exception always overrides the group pair, and removing it falls back to the group value. Groups and pairs are stored in the project and written to UFO kerning and the OpenType export.",
    ),
    step(
        "Spacing",
        "Set a default kerning",
        "The Default kerning field at the top of the Kerning window gives every pair without its own value one shared value, for example -10 to set a whole font a little tighter. Minus and plus change it by 10 units, the field takes any number, and each change is one undo step. A pair value wins over a group value, and a group value wins over the default; a pair or group value of 0 is kept and switches the default off for exactly that pair. Marks such as accents, separators such as the space and glyphs without width never take the default. The preview and the status line name the default when it is the rule in effect, and the Text Preview applies it. On export it becomes the last subtable of the kerning lookup, so it reaches every remaining pair; UFO keeps it in the lib as com.runes.defaultKerning.",
    ),
    step(
        "Spacing",
        "Build ligatures",
        "View → Ligatures (Ctrl+L) opens the Ligatures window. Click a slot and choose each character from the tile grid; the plus button adds a third or further character, the minus button removes it again. The preview sets the parts side by side and shows the resulting name, such as f_i or f_f_i. Choose the feature: Standard (liga) is on by default in apps, Discretionary (dlig) and Historical (hlig) appear only where they are switched on, Required (rlig) always; the choice becomes the name suffix, as in f_i.dlig. Create ligature adds the rune as one undo step, built from the parts as components placed one after another with their widths added up, and opens it for drawing. The list on the left shows every rune named like a ligature with its parts and feature, and opens or deletes it. On export each ligature becomes a substitution of its feature by itself, and the Text Preview sets ligatures as soon as Ligatures is switched on.",
    ),
    step(
        "Spacing",
        "Set text in the Text Preview",
        "Window → Text Preview (Ctrl+Shift+T) opens a window that stays open beside the drawing. Type text, or runes by name as /A.alt; the chips fill in a sentence, the alphabet, figures or, in the Edit View, the current rune between n, o, H and O. Lines wrap at the window edge, Size sets the em height and Kerning switches kerning on or off, and Ligatures sets the ligature runes of the font for the characters they are made of, the longest first. With several masters, a slider per axis and a chip per master and instance show any place in the design space. Show switches between running Text, a Waterfall of the first line from 10 to 96 px and, with several masters, All styles: the first line once per master and instance, lightest first, to judge the family side by side. Characters the font lacks are named in a line of their own. Ctrl+Shift+T closes the window again.",
    ),
    step(
        "Spacing",
        "Marks in the Text Preview",
        "In the Text Preview a mark sits on the rune before it, the way the exported font places it. Its _top anchor meets the top anchor of the base; a mark after another mark that has a top anchor of its own stacks on it, and a ligature offers top_1, top_2 and so on, of which the mark takes the last. The mark takes no room of its own. A mark whose base has no matching anchor keeps its normal width, which shows at a glance where an anchor is still missing. Marks are runes of the category Mark with an anchor whose name starts with an underscore.",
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
        "Change the units per em",
        "The Font tab holds the units per em. As soon as you type a new value, Scale the drawings along appears and is switched on: Done then scales outlines, metrics, kerning, anchors, hints, guides, background images, metric keys and the parameters measured in font units, rounds them to whole units and applies everything as one undo step. Numbers inside feature code stay as they are written. Switch the option off to change only the number.",
    ),
    step(
        "Font Info",
        "Features: GSUB and GPOS code",
        "Font Info → Features stores OpenType feature code per tag such as liga or ss01, written in the syntax of OpenType feature files. Add a tag, write the code and Done applies it. The editor validates while you type and reports unknown runes, duplicate substitutions, missing semicolons and other errors with their line instead of silently dropping them. Substitutions become GSUB and positioning rules GPOS in every export. On top of that, the export generates kerning, mark attachment from anchors, ligatures from names such as f_i and features from suffixes such as .ss01 or .sc. The feature code belongs to the project and survives reopening.",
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
        "In the Inspector's Hinting section you can add horizontal and vertical stems with a position and width, edit them and delete them. Each change is undoable. The TrueType export writes MDAP instructions for these stems. Hinting is per layer, so each master can carry its own stems. It is optional; an unhinted export remains valid.",
    ),
    step(
        "Production",
        "Colour fonts with COLR and CPAL",
        "Add a colour layer from the Layer menu, draw the coloured shapes, and choose one of the eight palette colours in the Inspector. The canvas shows the layer in its colour, and exports write COLR/CPAL. A variable colour export needs a matching colour layer in every master that should carry colour. Colour layers are ordinary layers otherwise, so they can be hidden, masked and undone like any other drawing.",
    ),
    step(
        "Production",
        "Python plug-ins",
        "Window → Plugins… lists .py files from the application's plugins folder. Reload rescans the folder, and Run executes the selected script with an input and an output path. A script receives the same versioned document JSON as a .runes file, may rewrite it, and its return value, standard output and errors are shown in the dialog. After a successful run the result becomes one undo step. The manager only reports what the external Python process produced; it does not bundle Python.",
    ),
    step(
        "Production",
        "Check the font before exporting",
        "Window → Check Font opens a window that lists what goes wrong later. Problems include open, duplicate and wrongly running contours, masters that do not fit together, names and Unicode values used twice, components without their base rune or containing themselves, metric keys that cannot be resolved and errors in the feature code. Notes include contours without area, nodes on top of each other, missing extreme nodes, kerning for runes that do not exist, a missing space and runes with nothing drawn yet. Click a group to expand it and a finding to open the rune with its contour selected. Fix repairs wrong directions, duplicate and empty contours, nodes on top of each other, missing extremes and stray kerning in one undo step; locked runes and layers stay as they are. The list follows every change.",
    ),
    step(
        "Production",
        "Alignment zones",
        "Alignment zones tell hinting where overshooting curves belong to a line, so round letters stay as tall as flat ones at small sizes. Each master has them automatically: one zone at the baseline and the descender that reaches down, and one at the x-height, cap height and ascender that reaches up, each as deep as the usual overshoot (16 units per 1000). Font Info → Masters lists them under Alignment zones. Edit zones turns them into zones set by hand; give each a Position and a Size (positive reaches up, negative down), add or remove zones, or go back with Automatic zones. CFF fonts write them as BlueValues and OtherBlues, UFO packages exchange the zones set by hand, and interpolated masters blend them.",
    ),
    step(
        "Production",
        "Export SVG",
        "File → Export as SVG… writes the selected rune or the current drawing as vector outlines with real curve geometry and fill-rule evenodd. Masks become clip paths. Designer, copyright and licence are included only when the export metadata switch is on, and coordinate precision follows the Font Info setting. SVG export is read-only and creates no undo step.",
    ),
    step(
        "Production",
        "Export a static TrueType or CFF font",
        "File → Export as OpenType… opens the export dialog. Single style writes one master or one named instance, chosen under Style. Outline format picks TrueType, which converts cubics to quadratics, or OpenType CFF, which keeps the cubic curves; File type picks a desktop .ttf or .otf, or WOFF2 and WOFF for websites. Masks are resolved, and features, kerning, anchors, hints and colour layers are included; family and style names come from the export settings. Whole family writes one file per active instance, or per master when there are no instances, into a folder.",
    ),
    step(
        "Production",
        "Export a variable font",
        "When the design space has more than one master and active axes, the export dialog starts on Design space and offers Export variable font…. It writes one variable TrueType file with fvar, gvar, HVAR and STAT; intermediate and alternate layers, anchors and kerning are included, and the dialog lists every axis with the range it will have. The masters have to be compatible: incompatible nodes, missing master layers or invalid axis positions stop the export with a clear message. Switch to Single style at any time for a static file.",
    ),
    step(
        "Production",
        "UFO, OpenType and feature exchange",
        "File → Export UFO… writes a UFO 3 package with GLIF contours, components, groups, kerning, feature code and glyph order; a font with several masters gets one package per master and a .designspace file that ties them together. Existing packages are never overwritten. File → Import opens .otf, .ttf, .ttc or a UFO package as a new unsaved document, importing outlines, components, Unicode values, advance widths, kerning with its groups and name/metric data. From an OpenType font the kerning comes from GPOS or the older kern table, and class pairs become kerning groups. Imports never overwrite the open project without the usual unsaved-changes question.",
    ),
    step(
        "Production",
        "Open Glyphs sources",
        "Runes opens sources from Glyphs 2 and Glyphs 3: choose File → Import → Glyphs File…, use Open, or drop a .glyphs file or .glyphspackage folder on the window. The source becomes a new, unsaved document with its masters, axes, intermediate and alternate layers, components, anchors, kerning groups, features and instances; saving creates a .runes file and never touches the original. Runes keeps one set of kerning for all masters, so only the first master's kerning is imported, and features that Glyphs generates automatically are left out because Runes generates its own.",
    ),
    step(
        "Production",
        "Save the project, not just the font",
        "Exporting produces a font for other software; it does not update the .runes project. Keep saving the project with Ctrl+S so masters, layers, features, hints, colour layers, notes and the undo-relevant source geometry stay available. A font cannot be re-opened into the same layered structure with complete fidelity, so the project file is the master copy.",
    ),
    // ------------------------------------------------------------------
    // Reference
    step("Reference", "Search the handbook", SEARCH_STEP),
    step(
        "Reference",
        "Open the handbook from a dialog",
        "Font Info, the export dialog, Settings and Plug-ins have a Handbook button. It opens this handbook at the step that explains the dialog, in Font Info at the step for the tab you are on. The dialog waits behind it with everything you typed: Close or Esc in the handbook bring you back to it, unsaved changes included.",
    ),
    step(
        "Reference",
        "Keyboard shortcuts",
        "Tools: V Select, P Pen, B Pencil, X Pixel, R Rectangle, O Ellipse, C Round Corners, F Serif, T Rotate, S Scale, A Anchor, G Guides, M Measure, Z Zoom, H Hand. File: Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+Shift+W to close the document. Edit: Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y, Ctrl+A, Ctrl+X / Ctrl+C / Ctrl+V, Ctrl+D, Delete/Backspace. Rune: Ctrl+Shift+D builds from components. View: Ctrl+1, Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+W, Ctrl++ / Ctrl+- / Ctrl+0, Ctrl+K, Ctrl+L, Ctrl+I, Ctrl+Shift+T for the Text Preview. Help → Keyboard Shortcuts shows the list, including the keys that change a drag.",
    ),
    step(
        "Reference",
        "Why a command is disabled",
        "Most path commands need a specific selection. Boolean operations need at least two closed paths, Fit Curve needs a complete segment, and Make Node First needs a closed contour. The menu entry or Inspector button explains the missing condition in its tooltip or status message. Commands that would change nothing are no-ops and add no undo entry, so pressing them is safe.",
    ),
    step(
        "Reference",
        "A rune is missing, empty or looks wrong",
        "An empty tile with a light ghost letter is a planned rune that has not been drawn. Draw it and save. If a rune seems to have vanished, click All runes to clear the category, language, status and tag filters, and empty the search field. If an outline is invisible, check the layer's eye switch, the active master and whether a mask above it is empty. If a background image is missing, the Inspector warns and keeps the stored path; restore the file or load it again. Export failures name the offending rune or table in the error dialog.",
    ),
    step(
        "Reference",
        "Known limits and where the project is heading",
        "Runes is Windows-first; the drawing, layout and export code is platform-neutral and Debian packaging exists, but Linux is not a supported desktop target yet. There is no built-in glyph coverage beyond the supplied rune sets. More than one colour palette, the axis mapping of avar and additional script sets are planned in the documentation's roadmap rather than pretending to exist today.",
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
        "The Font View sidebar works exactly as in Runes: search by name, Unicode, character or tag; click a category; expand a category with its chevron to choose one of its writing systems; or use the Languages, Status and Tags lists. The grid title repeats the active filter. Click All runes to clear it. Filters only change what is visible and never edit the project.",
    ),
    step(
        "First steps",
        "The Lite Edit View",
        "Double-click a rune to edit it. The tool capsule, canvas, tabs, path list and Inspector are the same as in Runes, minus the layer manager, outline filters, component roles and hinting controls. The first master is always the active one. Undo, redo, zoom, pan, anchors and path operations work normally, so a Lite session can produce a complete static font.",
    ),
    step(
        "Drawing",
        "Draw, select and delete",
        "All drawing tools are available: Select, Pen, Pencil, Pixel, Rectangle, Ellipse, Round Corners, Serif, Rotate, Scale, Anchor, Guides, Measure, Zoom and Hand. Select nodes with a click or marquee, move them by dragging or with the arrow keys, and delete them with Delete, Backspace or Ctrl+X. Deleting a selected anchor uses the same keys. The pencil shows its nodes and connecting line live while you draw.",
    ),
    step(
        "Drawing",
        "Repair and combine outlines",
        "Add Extremes, Make Node First, Decompose Components, Create Component from Selection, boolean operations, Remove Overlap, Fit Curve, Close Open Paths and Reverse Direction are all present in the Path and Rune menus and the Inspector. Build from Components (Ctrl+Shift+D), copy and paste, masks, guides, background images and anchors also work. Lite only leaves out the outline filters and backup and colour layers.",
    ),
    step(
        "Spacing",
        "Width, sidebearings and vertical metrics",
        "The Inspector edits width, LSB and the master-wide ascender, cap height, x-height and descender. Metric keys such as =H and =H+20 link values to another rune, and Align keys reapplies them. Drag metric edges and vertical chips directly on the canvas; each drag is one undo step.",
    ),
    step(
        "Spacing",
        "Pair kerning",
        "Ctrl+K opens Kerning with individual pairs and exceptions. Pick both glyphs from the tile grid under the preview. The Groups view and group mode are hidden in Lite, so group kerning is not editable here. The preview uses the first master. Values, search, editing and undo behave as in Runes, and the saved project keeps any group kerning that already existed.",
    ),
    step(
        "Spacing",
        "Set a default kerning",
        "The Default kerning field at the top of the Kerning window gives every pair without its own value one shared value, for example -10 to set a whole font a little tighter. Minus and plus change it by 10 units, the field takes any number, and each change is one undo step. A pair value wins over a group value, and a group value wins over the default; a pair or group value of 0 is kept and switches the default off for exactly that pair. Marks such as accents, separators such as the space and glyphs without width never take the default. The preview and the status line name the default when it is the rule in effect, and the Text Preview applies it. On export it becomes the last subtable of the kerning lookup, so it reaches every remaining pair; UFO keeps it in the lib as com.runes.defaultKerning.",
    ),
    step(
        "Spacing",
        "Build ligatures",
        "View → Ligatures (Ctrl+L) opens the Ligatures window. Click a slot and choose each character from the tile grid; the plus button adds a third or further character, the minus button removes it again. The preview sets the parts side by side and shows the resulting name, such as f_i or f_f_i. Choose the feature: Standard (liga) is on by default in apps, Discretionary (dlig) and Historical (hlig) appear only where they are switched on, Required (rlig) always; the choice becomes the name suffix, as in f_i.dlig. Create ligature adds the rune as one undo step, built from the parts as components placed one after another with their widths added up, and opens it for drawing. The list on the left shows every rune named like a ligature with its parts and feature, and opens or deletes it. On export each ligature becomes a substitution of its feature by itself, and the Text Preview sets ligatures as soon as Ligatures is switched on.",
    ),
    step(
        "Font Info",
        "The Font Info tabs Lite shows",
        "Lite shows Font, Exports and Notes. Family and style names, export metadata and notes are editable. Master management, interpolation, variable axes, features and custom parameters are hidden because Lite exports a single static master. The dialog still applies as one undo step and still discards edits on Cancel.",
    ),
    step(
        "Production",
        "Export a static font",
        "File → Export as OpenType… writes the first master as an OpenType CFF font; Lite does not offer TrueType, the style picker, the whole family or variable mode. File type still offers .otf, WOFF2 and WOFF, and SVG export remains available. OpenType import works as in Runes. UFO export and UFO import are hidden in Lite; switch to Runes for that interchange format.",
    ),
    step(
        "Production",
        "What Lite hides and what it keeps",
        "Hidden: multiple masters, variable fonts, layers, plug-ins and Python, feature code, custom parameters, manual hinting, colour fonts, smart components, outline filters, the layer panel, master management, group kerning, UFO import/export, Glyphs import and feature import. Kept: the full drawing and path tool set, anchors, masks, guides, background images, metrics, pair kerning, notes, the Text Preview, Check Font, SVG and a static font export. Hidden data is never deleted.",
    ),
    step("Reference", "Search the handbook", SEARCH_STEP),
    step(
        "Reference",
        "Open the handbook from a dialog",
        "Font Info, the export dialog and Settings have a Handbook button. It opens this handbook at the step that explains the dialog, in Font Info at the step for the tab you are on. The dialog waits behind it with everything you typed: Close or Esc in the handbook bring you back to it, unsaved changes included.",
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

// ----------------------------------------------------------------------
// Search

/// What the handbook window shows besides the chosen guide: the search and
/// the step a result opened. It lives only as long as the window is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandbookState {
    pub guide: HandbookGuide,
    pub query: String,
    /// Search the other guide too.
    pub both: bool,
    /// The step of `guide` a search result opened. The full guide is shown
    /// with the hits marked instead of the list of results.
    pub opened: Option<usize>,
    /// Scroll the opened step into view on the next frame.
    pub reveal: bool,
}

impl HandbookState {
    pub fn new(guide: HandbookGuide) -> Self {
        Self {
            guide,
            query: String::new(),
            both: false,
            opened: None,
            reveal: false,
        }
    }

    pub fn is_searching(&self) -> bool {
        !Query::parse(&self.query).is_empty()
    }

    /// The guide opened at the step titled `title` (the English text, as the
    /// steps store it), the way a dialog's help button opens it. A title the
    /// guide does not have opens the guide at its start.
    pub fn at_step(guide: HandbookGuide, title: &str) -> Self {
        let mut state = Self::new(guide);
        if let Some(index) = guide.steps().iter().position(|step| step.title == title) {
            state.opened = Some(index);
            state.reveal = true;
        }
        state
    }

    /// Esc: forget the search, keep the guide and its scroll position.
    pub fn clear_search(&mut self) {
        self.query.clear();
        self.opened = None;
        self.reveal = false;
    }

    /// Opens the step a result points to.
    pub fn open(&mut self, hit: &SearchHit) {
        self.guide = hit.guide;
        self.opened = Some(hit.index);
        self.reveal = true;
    }

    /// The guides a search looks through, the shown one first.
    pub fn scope(&self) -> Vec<HandbookGuide> {
        let other = match self.guide {
            HandbookGuide::Runes => HandbookGuide::Lite,
            HandbookGuide::Lite => HandbookGuide::Runes,
        };
        if self.both {
            vec![self.guide, other]
        } else {
            vec![self.guide]
        }
    }
}

/// A parsed search: words and quoted phrases, each of which must occur.
/// Terms are folded like the text they are looked for in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub terms: Vec<String>,
}

fn is_quote(c: char) -> bool {
    matches!(c, '"' | '„' | '“' | '”' | '«' | '»')
}

impl Query {
    pub fn parse(input: &str) -> Self {
        let mut terms: Vec<String> = Vec::new();
        let mut push = |raw: &str| {
            // A phrase matches with single spaces between its words.
            let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            let term = fold(&collapsed).text;
            if !term.is_empty() && !terms.contains(&term) {
                terms.push(term);
            }
        };
        let mut current = String::new();
        let mut quoted = false;
        for c in input.chars() {
            if is_quote(c) {
                push(&current);
                current.clear();
                quoted = !quoted;
            } else if c.is_whitespace() && !quoted {
                push(&current);
                current.clear();
            } else {
                current.push(c);
            }
        }
        // An unclosed quote still counts as a phrase.
        push(&current);
        Self { terms }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Whether every term occurs in one of `fields`.
    pub fn matches(&self, fields: &[&str]) -> bool {
        let folded: Vec<String> = fields.iter().map(|field| fold(field).text).collect();
        self.terms
            .iter()
            .all(|term| folded.iter().any(|field| field.contains(term.as_str())))
    }

    /// Byte ranges of every hit in `text`, sorted and merged.
    pub fn ranges(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        let folded = fold(text);
        let mut ranges = Vec::new();
        for term in &self.terms {
            let mut from = 0;
            while let Some(at) = folded.text[from..].find(term.as_str()) {
                let start = from + at;
                let end = start + term.len();
                ranges.push(folded.origin[start].0..folded.origin[end - 1].1);
                from = end;
            }
        }
        ranges.sort_by_key(|range| (range.start, range.end));
        let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
        for range in ranges {
            match merged.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => merged.push(range),
            }
        }
        merged
    }
}

/// Text folded for matching, with the byte range in the original text that
/// every folded byte came from.
pub struct Folded {
    pub text: String,
    pub origin: Vec<(usize, usize)>,
}

/// Lower case without accents, so `uberlappung` finds `Überlappung` and
/// `strasse` finds `Straße`.
pub fn fold(text: &str) -> Folded {
    let mut folded = Folded {
        text: String::with_capacity(text.len()),
        origin: Vec::with_capacity(text.len()),
    };
    for (at, c) in text.char_indices() {
        let span = (at, at + c.len_utf8());
        let before = folded.text.len();
        for lower in c.to_lowercase() {
            match lower {
                'ß' => folded.text.push_str("ss"),
                'æ' => folded.text.push_str("ae"),
                'œ' => folded.text.push_str("oe"),
                c if c.is_whitespace() => folded.text.push(' '),
                c => folded.text.push(base_letter(c)),
            }
        }
        folded
            .origin
            .extend(std::iter::repeat_n(span, folded.text.len() - before));
    }
    folded
}

/// The letter under an accent, for the Latin letters the handbook and
/// its readers use; everything else stays as it is.
fn base_letter(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' | 'ģ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
        'ľ' | 'ł' | 'ĺ' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ŕ' | 'ř' => 'r',
        'ś' | 'ş' | 'š' | 'ș' => 's',
        'ţ' | 'ť' | 'ț' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        '‘' | '’' => '\'',
        '‐' | '‑' | '‒' | '–' | '—' => '-',
        c => c,
    }
}

/// One step that matches a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub guide: HandbookGuide,
    pub index: usize,
}

impl SearchHit {
    pub fn step(self) -> &'static HandbookStep {
        &self.guide.steps()[self.index]
    }
}

/// Steps of `guides` that contain every term, in the displayed language.
/// Within a guide, steps whose title holds a term come first; otherwise the
/// handbook's order is kept.
pub fn search(query: &Query, guides: &[HandbookGuide]) -> Vec<SearchHit> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for &guide in guides {
        let mut found: Vec<(bool, SearchHit)> = guide
            .steps()
            .iter()
            .enumerate()
            .filter(|(_, step)| query.matches(&[t(step.section), t(step.title), t(step.body)]))
            .map(|(index, step)| {
                let in_title = !query.ranges(t(step.title)).is_empty();
                (in_title, SearchHit { guide, index })
            })
            .collect();
        found.sort_by_key(|(in_title, _)| !in_title);
        hits.extend(found.into_iter().map(|(_, hit)| hit));
    }
    hits
}

/// Characters a snippet shows before the first hit.
const SNIPPET_BEFORE: usize = 48;
/// Characters a snippet shows in all.
const SNIPPET_LENGTH: usize = 180;

/// A short excerpt of `body` around its first hit, cut at spaces, with an
/// ellipsis where text is left out.
pub fn snippet(query: &Query, body: &str) -> String {
    let first = query.ranges(body).first().map_or(0, |range| range.start);
    let chars: Vec<(usize, char)> = body.char_indices().collect();
    let hit = chars.iter().position(|(at, _)| *at >= first).unwrap_or(0);
    let mut start = hit.saturating_sub(SNIPPET_BEFORE);
    if start > 0 {
        // Begin after a space rather than inside a word.
        while start < hit && !chars[start - 1].1.is_whitespace() {
            start += 1;
        }
    }
    let mut end = (start + SNIPPET_LENGTH).min(chars.len());
    if end < chars.len() {
        while end > hit + 1 && !chars[end].1.is_whitespace() {
            end -= 1;
        }
    }
    let byte = |index: usize| chars.get(index).map_or(body.len(), |(at, _)| *at);
    let mut text = String::new();
    if start > 0 {
        text.push('…');
    }
    text.push_str(body[byte(start)..byte(end)].trim());
    if end < chars.len() {
        text.push('…');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{set_lang, Lang};

    #[test]
    fn folding_ignores_case_and_accents_and_maps_back() {
        let folded = fold("Überlappung Straße");
        assert_eq!(folded.text, "uberlappung strasse");
        assert_eq!(folded.text.len(), folded.origin.len());
        let query = Query::parse("uberlapp STRASSE");
        assert_eq!(query.ranges("Überlappung Straße"), vec![0..9, 13..20]);
    }

    #[test]
    fn queries_split_words_and_keep_quoted_phrases() {
        assert_eq!(
            Query::parse("  remove \"OVERLAP  merges\" „Fit Curve“ remove").terms,
            ["remove", "overlap merges", "fit curve"]
        );
        assert!(Query::parse(" \"\" ").is_empty());
        assert_eq!(Query::parse("\"open phrase").terms, ["open phrase"]);
    }

    #[test]
    fn every_word_must_occur_and_phrases_match_exactly() {
        set_lang(Lang::En);
        let hits = search(&Query::parse("remove overlap"), &[HandbookGuide::Runes]);
        assert!(!hits.is_empty());
        for hit in &hits {
            let text = format!(
                "{} {} {}",
                hit.step().section,
                hit.step().title,
                hit.step().body
            )
            .to_lowercase();
            assert!(text.contains("remove") && text.contains("overlap"));
        }
        let phrase = search(&Query::parse("\"overlap merges\""), &[HandbookGuide::Runes]);
        assert_eq!(phrase.len(), 1);
        assert_eq!(phrase[0].step().title, "Remove overlap and fit curves");
        assert!(search(&Query::parse("\"curves fit\""), &[HandbookGuide::Runes]).is_empty());
        assert!(search(&Query::parse("overlap zzqx"), &[HandbookGuide::Runes]).is_empty());
        set_lang(Lang::De);
    }

    #[test]
    fn german_search_reads_the_german_text_and_both_guides() {
        set_lang(Lang::De);
        let hits = search(&Query::parse("uberlappungen"), &[HandbookGuide::Runes]);
        assert_eq!(
            hits[0].step().title,
            "Remove overlap and fit curves",
            "the German title holds the word, so that step comes first"
        );
        // English-only words do not find the German text.
        assert!(search(&Query::parse("\"overlap merges\""), &[HandbookGuide::Runes]).is_empty());
        let both = search(
            &Query::parse("arbeitsumgebung"),
            &[HandbookGuide::Lite, HandbookGuide::Runes],
        );
        assert!(both.iter().any(|hit| hit.guide == HandbookGuide::Lite));
        assert!(both.iter().any(|hit| hit.guide == HandbookGuide::Runes));
        let first_runes = both
            .iter()
            .position(|hit| hit.guide == HandbookGuide::Runes)
            .unwrap();
        assert!(
            both[..first_runes]
                .iter()
                .all(|hit| hit.guide == HandbookGuide::Lite),
            "the shown guide's results come first"
        );
    }

    #[test]
    fn snippets_show_the_first_hit_with_some_context() {
        let body = "Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda my ny xi omikron pi rho sigma tau ypsilon phi chi psi omega and then a lot more words that go on and on until the snippet has to stop somewhere far away. Even more words follow here, so that the excerpt has to leave out a good part of the end of this long body text.";
        let query = Query::parse("sigma");
        let text = snippet(&query, body);
        assert!(text.starts_with('…') && text.ends_with('…'), "{text}");
        assert!(text.contains("sigma"));
        assert!(text.chars().count() <= SNIPPET_LENGTH + 2);
        assert!(!text.contains("Alpha"));
        assert!(
            !query.ranges(&text).is_empty(),
            "the hit can be marked in the snippet"
        );
        assert_eq!(snippet(&Query::parse("alpha"), "Alpha beta"), "Alpha beta");
    }
}
