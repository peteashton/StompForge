# StompForge (version 0.1)

Lay out a pedal enclosure first, then get the drill template and the PCB
placement guide from the same layout.

## Run

Install Rust from <https://rustup.rs>, then in this folder:

    cargo run --release

The program is left in `target/release/stompforge`. Without a window:

    cargo run --release -- export examples/example-1590bb.json out

## Use

- Choose an enclosure, or edit "Dimensions / custom".
- Click a part, then click the face or a side. Shift-click places several.
- Drag to move; arrows nudge; R rotates; Delete removes; Cmd/Ctrl-Z undoes.
- Scroll to zoom; right-drag to pan.
- "Define a new part" or edit "Part dimensions", then "Keep in my library".
- "Export all" writes the files below.

| File | Use |
| --- | --- |
| drill-template.pdf / .svg | Print at 100%, check the 50 mm bar, stick on the face, fold the tabs down |
| pcb-controls.svg / .dxf | Board-mounted parts: outlines, shaft centres, PCB outline |
| pcb-keepouts.svg / .dxf | Walls, corner bosses and the shadows of other parts |
| positions.csv | Centres relative to the face centre, y down |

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

- Enclosure figures come from <https://stompboxlayout.com/enclosures/>, which
  cites Hammond drawings and STEP models. Measure your own box; powder coat and
  other makers' versions differ.
- Hole sizes follow common pedal practice. **Part body sizes and depths are
  nominal estimates.** Check them against the datasheets of what you buy.
- Fit checks use simple boxes and cylinders. Solder lugs, wiring, batteries and
  knob heights are not modelled.
- Wall draft is used for the template tab shape only.
- PCB standoff heights are blank until you enter them. Then the app warns when
  board-mounted parts need different heights.

## Code

`src/model.rs` (enclosures, parts), `src/check.rs` (fit), `src/export.rs` and
`src/draw.rs` (outputs), `src/app.rs` (window). Tests: `cargo test`.
No licence has been chosen yet; add one before publishing.
