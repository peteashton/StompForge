# StompForge user guide

This guide covers the main tools, the files StompForge writes and how to use
them. The in-app **Help > Mouse and keyboard** lists every shortcut.

## Contents

- [Starting a layout](#starting-a-layout)
- [Placing and arranging parts](#placing-and-arranging-parts)
- [Text](#text)
- [PCB outline and artwork](#pcb-outline-and-artwork)
- [Settings](#settings)
- [Saving, exporting and printing](#saving-exporting-and-printing)
- [Into KiCad](#into-kicad)
- [Accuracy](#accuracy)

## Starting a layout

The toolbox on the left has the enclosure tool and one tool for each kind of
part. The "»" button switches between one and two columns.

- **Enclosure tool.** Choose a size (smallest first) and use "Rotate" to switch
  between portrait and landscape. Open "Enclosure details" to change
  dimensions and names: "Save" updates that library entry, "Save as new" adds
  one, "Delete" removes it.
- **Boxes that fit your paper.** In **File > Settings** the enclosure list can
  show only the boxes whose drill template fits one A4 or A3 sheet.
- **Rotate enclosure and controls** (Arrange menu) turns the box a quarter
  clockwise with its parts, text, PCB outline and artwork, so everything keeps
  its place.

## Placing and arranging parts

- **Part tools.** Click one, then click the face or a side. Hold or
  right-click a tool to pick another kind, such as a 24 mm pot. The part
  follows the pointer with the same snapping and fit warnings as a dragged
  part. Shift-click places several.
- **Moving.** Drag to move, including from one panel to another. Centres snap
  to the enclosure and PCB centre lines and to other parts; hold **Alt** to stop
  snapping. On a side panel they also snap to parts on the opposite side, to
  line up pairs of jacks.
- **Selecting.** Shift or Cmd/Ctrl-click, or drag a box over empty space, to
  select several. Then align, space them evenly, or centre them on the panel
  (or on the PCB) from the Arrange menu or the right-click menu.
- **Cut, copy, paste, duplicate and rotate** work on parts and on text
  (Cmd/Ctrl+X, C, V, D, and R to rotate).
- **Right-click** for more. Scroll to pan; pinch or Cmd/Ctrl-scroll to zoom.
- **Fit checks.** The panel at the bottom right lists problems such as
  overlapping holes, parts too near a wall, and text over a hole. Standoff heights are blank until you enter them; once you do, the
  app warns when board-mounted parts need different heights.

## Text

The text tool (below the artwork button) places a line of text. Click it, click
on the box, then type: the text is editable in place, and double-clicking any
text on the canvas edits it. The Text section of the Properties panel lists
every piece of text with its own size, bold, italic and rotation, and has
options for all of it (show, print on the drill template, size for new text).

- Text turns to suit its panel: upright on the face and bottom, upside down on
  the top, a quarter clockwise on the left and a quarter anticlockwise on the
  right, so it reads correctly once the template is stuck on the box. The
  rotation you set is added to that, so it follows the text when you drag it to
  another panel.
- Drag a corner to change the size. Sizes step by 0.5 mm.
- Text is drawn in capitals with a built-in line font, so the screen, the
  template and the CAD files agree.
- Control labels on the drill template turn with their panel in the same way.

## PCB outline and artwork

- **PCB outline.** Add one from the toolbox or the Arrange menu. Click it for
  resize handles, or enter its size and centre in the Properties panel.
- **Artwork.** The artwork button in the toolbox (or File > Import artwork, or
  dropping an SVG on the window) places a drawing on the face. Click it for
  resize handles. Lock it once it is placed, turn it a quarter at a time, or
  use **Trim to content** to shrink its box to what is actually drawn (strokes
  count, so very faint or white objects still count; **Untrim** puts the whole
  drawing back). Convert any text in the SVG to outlines in your drawing app
  first: live text is drawn with whatever fonts the computer has installed and
  can differ between machines.

## Settings

**File > Settings** (Ctrl/Cmd+comma) holds:

- appearance: follow the system, always light or always dark
- the enclosure list filter (all, or only boxes that fit one A4 or A3 sheet)
- grid size, snapping and knob display
- toolbox columns
- on Windows and Linux, a button to make `.stomp` files open with StompForge

## Saving, exporting and printing

Projects, including their artwork, are saved as single `.stomp` files
(gzip-compressed JSON; `gunzip -c file.stomp` shows the contents). Projects
saved as `.json` by earlier versions still open. Unsaved work is copied aside as
you go and offered back after a crash. File > Open recent keeps a list, with a
"Clear recent files" entry.

**File > Export** lets you choose which files to write; point at an option to
see what it is for.

| File | Use |
| --- | --- |
| drill-template.pdf / .svg | Print at 100%, check the 50 mm bar, stick on the face, fold the tabs down |
| pcb-controls.svg / .dxf | Board-mounted parts: outlines, shaft centres, PCB outline |
| pcb-keepouts.svg / .dxf | Walls, corner bosses and the shadows of other parts |
| positions.csv | Centres relative to the face centre, y down |

**File > Print** (Cmd/Ctrl+P) previews and prints the drill template, face
layout, PCB overlay, position table and drill bit list, one per page, with or
without artwork. On macOS and Linux it prints directly. On Windows it opens a
PDF to print from: choose "Actual size". A template bigger than the paper is
split over several overlapping sheets with registration crosses to match up.

The same files can be written without a window:

```
stompforge export examples/example-1590bb.stomp out
```

## Into KiCad

1. PCB editor: File > Import > Graphics. Pick `pcb-controls.svg` or `.dxf`,
   layer `User.Drawings` (or `F.Silkscreen`), scale 1, units mm.
2. Import the keep-outs on another user layer at the same position. The two
   files share a page, so they line up.
3. Move each footprint so its **shaft centre** sits on its cross. A footprint's
   origin is often pin 1, not the shaft, so check this in the footprint.

**Which side?** If the board's F side faces the drilled face, leave "Mirror PCB
guides" clear. If the pots are on the B side (F faces the back lid), tick it.

## Accuracy

- Enclosure sizes and largest PCB figures are Hammond's, from
  <https://www.hammfg.com/electronics/small-case/diecast/1590> and the part
  pages linked there. Hammond give overall sizes including the 4 mm lid, not
  the size of the drilled face, so StompForge takes the draft off each side.
  Draft, wall, boss and corner radius were measured for the 1590A, B, N1, BB,
  XX and DD, and are **estimates for the other sizes**. Measure your own box.
- The templates for the 1590H, A, B, BB, N1, XX, DD and similar fit A4. Larger
  boxes need A3. When you print a template that is bigger than the paper it is
  split over several overlapping sheets with registration crosses to match up.
  The enclosure window can list only the boxes whose template fits one A4 or A3
  sheet.
- Hole sizes follow common pedal practice. **Part body sizes and depths are
  nominal estimates.** Check them against the datasheets of what you buy.
- Fit checks use simple boxes and cylinders. Solder lugs, wiring, batteries and
  knob heights are not modelled.
- Wall draft is used for the template tab shape only.
- PCB standoff heights are blank until you enter them. Then the app warns when
  board-mounted parts need different heights.
