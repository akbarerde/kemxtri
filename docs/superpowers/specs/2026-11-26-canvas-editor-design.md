# Canvas editor — design

## Intent

The user, on the Canvas tab: "saya ingin halaman sepenuhnya canvas yang bisa
di Scroll Zoom, Shortcut (CTRL+Z dan lainnya) dan lainnya seperti aplikasi
CorelDRAW, InDesign atau Illustrator", plus snapping ("Snap to Grid, Object
dan lainnya"), CorelDRAW's selection ("ada kotak untuk Resize yang di klik
2x berubah menjadi Rotate", with screenshots of CorelDRAW's scale and rotate
handles), a right panel with the editor's tools, and "QR Code UID dan Text
UID tidak terpisah". The user answered "Mulai" to my proposal, so the
details below are my calls unless marked as theirs.

The person placing fields knows CorelDRAW; the editor should feel like it:
place, size and turn things with the mouse, precisely, with the shortcuts
their hands already know.

## Decided by the user

- The Canvas tab is a full canvas: wheel zoom, panning, shortcuts.
- Snapping to the grid, to objects and more.
- Click an object: scale handles; click it again: rotate handles.
- A right panel with the editor's tools.
- The QR and its UID text are not separate (my reading, proposed and not
  corrected: they move as one group, like CorelDRAW's Group).

## Goals, non-goals

- Goals: CorelDRAW-like direct manipulation (move, scale, rotate, multiple
  selection, groups), undo/redo, clipboard, snapping with visible snap
  lines, rulers and guides, zoom and pan, a complete right panel.
- Non-goals: skew, mirror, free text (text comes from data columns), new
  element kinds, nested groups, saving guides or the view with the layout.
- Anti-goals: anything that makes the screen differ from the print. The
  outlines still come from the engine; the engine's limits (QR 8–20 mm,
  text 3–72 pt, box limits, 20 elements) stay as they are.

## My calls

### Layout

- The editor fills the window below the wristband's tabs (measured, at
  least 420 px high): toolbar on top, the workspace (rulers, pasteboard,
  status bar) and the right panel (18 rem).
- The wristband sits on a pasteboard; elements may hang off it (the layout
  limits allow it).

### View

- Mouse wheel zooms at the cursor (CorelDRAW's default); Ctrl+wheel and
  trackpad pinch too. Shift+wheel and horizontal wheel pan sideways,
  Alt+wheel pans up and down. Middle button or Space+drag pans.
- Zoom % is relative to real size (100% = 1 mm at 96 dpi), 10% to 3200%.
- Zoom to the wristband on open and with Shift+F4 / Ctrl+0; F4 zooms to all
  objects, Shift+F2 to the selection, Ctrl+= / Ctrl+- zoom in and out.
- The artwork is rendered by the engine at the displayed width (up to the
  4000 px cap); the previous image stays while a sharper one loads.

### Selection and transforms (CorelDRAW)

- Click selects; Shift+click adds or removes; drag on empty space selects
  the objects fully inside the marquee; Esc clears.
- Clicking a selected object again (or a double-click) switches between
  scale handles (8 squares, × at the centre) and rotate handles (curved
  arrows at the corners, ◎ at the centre). Skew arrows are not shown: the
  engine has no skew.
- One element: the frame follows the element's rotation. Several: one
  axis-aligned frame around them.
- Scaling: corners keep proportions; sides stretch one way; Shift scales
  from the centre. A text's corners scale its box and its point size; its
  sides change only the box. A QR stays square (8–20 mm). With several
  objects, side handles move them and stretch only unrotated (0/90/180/270)
  boxes, never a QR.
- Rotating: about the frame centre; Ctrl steps 15°.
- Moving: drag (3 px before it starts, so a click never nudges); Ctrl locks
  to horizontal or vertical. Arrows nudge 0.1 mm, Shift+arrows 1 mm.

### Groups (the QR and its UID)

- Elements carry an optional `group` id (saved in the layout JSON; old
  layouts load unchanged, no migration). One level of groups.
- The standard QR panel preset adds the QR and its code text as a group.
- Clicking a member selects its group; Ctrl+click selects the member alone.
  Ctrl+G groups, Ctrl+U ungroups. Members stay together in the stacking
  order; a group of one is dissolved.

### Shortcuts

Ctrl+Z, Ctrl+Y / Ctrl+Shift+Z, Ctrl+S, Ctrl+A, Ctrl+C / X / V (paste in
place), Ctrl+D (duplicate, 2 mm right and down), Delete, Ctrl+G, Ctrl+U,
Ctrl+PgUp / Ctrl+PgDn (forward / backward one), Shift+PgUp / Shift+PgDn
(to front / back), L R T B C E (align left, right, top, bottom, vertical
centres, horizontal centres; to the selection, or to the wristband with one
object), P (centre on the wristband), Tab / Shift+Tab (next / previous
object), and the view keys above. They are listed in a Shortcuts dialog
from the toolbar. They don't fire while typing in a field.

### Undo

- A history of the draft (100 steps). A drag is one step; typing in one
  field coalesces into one step. Saving keeps the history (the editor is no
  longer rebuilt after a save).

### Snapping

- Targets: the grid, other objects (edges and centres), the wristband
  (edges, centre lines, the security-cut line) and guides. Each can be
  turned off in the toolbar's Snap menu; Alt while dragging skips snapping.
- The dragged frame's edges and centre snap within 6 screen pixels; the
  lines it snapped to show while dragging.
- Defaults: objects, wristband and guides on; grid off and hidden, 1 mm.
  Settings are kept on this PC (browser storage, per user convenience).

### Rulers and guides

- Rulers in mm along the top and left, origin at the wristband's top-left,
  with the cursor marked. Drag from a ruler to add a guide; drag a guide
  to move it, back onto the ruler to remove it. Guides are kept per
  wristband on this PC, not in the layout.

### Right panel

- Two tabs: Properties and Objects.
- Properties with nothing selected: the wristband (size, security cut) and
  the view settings (grid, snapping). With one element: the existing
  inspector. With several: their count, X/Y of the frame, a shared colour,
  Group/Ungroup. Always with a selection: Align (to the selection or to the
  wristband), Distribute (3+), Order, Duplicate, Delete.
- Objects: every element, top first, groups with their members; click,
  Shift+click or Ctrl+click to select.
- A right-click menu on the workspace offers the same edits.

### Text boxes fit their text (follow-up)

The user: "ukuran box Static terlalu besar dan ukurannya tidak menyesuaikan
valuenya". A text's box now follows its text, like CorelDRAW's artistic
text: as wide as the widest value of its column (measured over every row
by the `text_metrics` command, per font, at 1 pt) and as high as the
capitals. The box moves so the printed text stays where it was (the
engine aligns the text in its box and centres the capitals), and a panel
stays put. The fit applies whenever the size, font, column or data change;
it is part of the edit that caused it, not an undo step. Fitting alone is
not an unsaved change (nothing printed moves). Width and height are shown
but not typed; a fitted text has corner handles only (they scale the point
size). A text whose column is missing keeps its box.

### Add (follow-up)

The user asked for Add to offer Sequential Number, QR Code or Static and
accepted my proposal: the standard number panel, the standard QR panel
(with its UID, one group) and a text, each from a column of that format.

### Unchanged

- Save, Preview, the row navigator, the leave guard, the lock (read-only:
  select, zoom and pan only), the 20-element limit, Add and its presets.

## What's left to the builder

Exact styling, handle and cursor details, ruler tick steps, and the
coalescing window for typed values.
