# StompForge (version 0.8)

Lay out a pedal enclosure first, then get the drill template and the PCB
placement guide from the same layout.

## Run

Install Rust from <https://rustup.rs>, then in this folder:

    cargo run --release

The program is left in `target/release/stompforge`. Without a window:

    cargo run --release -- export examples/example-1590bb.stomp out

## Use

- The toolbox on the left has the enclosure tool and one tool for each kind of
  part. "»" switches between one and two columns.
- Enclosure tool: choose a size (smallest first), "Rotate" between portrait and
  landscape, or open "Enclosure details" to change dimensions and names: "Save"
  updates that library entry, "Save as new" adds one, "Delete" removes it.
- Part tools: click one, then click the face or a side. Hold or right-click a
  tool to pick another kind, such as a 24 mm pot. The part follows the pointer
  with the same snapping and fit warnings as a dragged part. Shift-click places
  several.
- Drag to move, including from one panel to another. Centres snap to the enclosure and PCB centre lines and to
  other parts; hold Alt to stop snapping. On a side panel they also snap to
  parts on the opposite side, to line up pairs of jacks.
- Shift or Cmd/Ctrl-click, or drag a box over empty space, to select several,
  then align or space them evenly.
- Click the PCB outline or artwork to get resize handles.
- File > Import artwork takes an SVG (or drop one on the window). Lock it once
  it is placed.
- Right-click for more. Scroll to pan; pinch or Cmd/Ctrl-scroll to zoom.
- Help > Mouse and keyboard lists the rest.
- File > Export lets you choose which files to write. Point at an option to
  see what it is for.
- File > Print (Cmd/Ctrl-P) previews and prints the drill template, face
  layout, PCB overlay, position table and drill bit list, one per page, with
  or without artwork. On macOS and Linux it prints directly. On Windows it
  opens a PDF to print from: choose "Actual size".

Projects, including their artwork, are saved as single `.stomp` files
(gzip-compressed JSON; `gunzip -c file.stomp` shows the contents). Projects
saved as `.json` by earlier versions still open. Unsaved
work is copied aside as you go and offered back after a crash.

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

## Code

`src/model.rs` (enclosures, parts), `src/check.rs` (fit), `src/export.rs` and
`src/draw.rs` (outputs), `src/arrange.rs` (snapping and alignment), `src/app/`
(window). `src/print.rs` builds the printed pages. The app icon is
`assets/icon/stompforge.svg`. Tests: `cargo test`.

## Licence

StompForge is free software under the GNU General Public License, version 3
(see `LICENSE`). The bundled Inter font is under the SIL Open Font License
(see `assets/fonts/OFL.txt`).

## Settings and layout (0.7)

- **File > Settings** (Ctrl/⌘ comma) holds the appearance (follow system, light or dark), the enclosure list filter (all, or only boxes whose drill template fits one A4 or A3 sheet), the grid, snapping, knobs and the toolbox columns.
- The toolbox has an artwork button (SVG import). The Artwork section of the Properties panel appears only once artwork is loaded.
- The enclosure tool opens a pop-up beside the toolbox that closes when you click anywhere else.
- The right-hand panel has a Properties part and a Fit checks part, separated by a divider you can drag.

## Text and turning the box (0.8)

- The toolbox has a text tool (below the artwork button). Click it, then click on the box to place a line of text. Edit it in the Text section of the Properties panel, which lists every piece of text with its own size, bold, italic and rotation, and has options for all of it (show, print on the drill template, size for new text).
- Text turns to suit its panel: upright on the face and bottom, upside down on the top, turned a quarter clockwise on the left and a quarter anticlockwise on the right. The rotation you set is added to that, so it follows the text when you drag it to another panel. Drag a corner to change the size.
- Text is drawn in capitals with a built-in line font, so the screen, the template and the CAD files agree. The fit checks warn if text runs into a hole or knob or over the edge of its panel.
- Arrange > Rotate enclosure and controls turns the box a quarter clockwise with its parts, text and PCB outline, so they all keep their places (the top panel becomes the right, and so on). The artwork turns with it.
- LEDs are no longer soldered to the board by default.
- Artwork can be turned a quarter at a time (Properties panel, or its right-click menu).
- **Trim to content** (Artwork section, or its right-click menu) shrinks the artwork's box to what is actually drawn in it, keeping its scale and place; **Untrim** puts the whole drawing back. Strokes are included, so very faint or white objects still count. Convert any text in the SVG to outlines in your drawing app first, because live text is drawn with whatever fonts the computer has installed and can differ between machines.

## Files and menus (0.9)

- Control labels on the drill template (and on screen) turn with the panel they sit on, so they read the right way up once the template is stuck on the box.
- On a Mac the menus are in the menu bar at the top of the screen. Windows and Linux keep them in the window.
- `.stomp` files: macOS declares the file type in the app bundle (so Finder opens them with StompForge). On Windows and Linux use **File > Settings > File type** to make `.stomp` files open with this copy of the program.
- The About box shows the version and build date; File > Open recent has a "Clear recent files" entry.

## Making a release

Pushing a tag such as `v0.9.0` (after raising `version` in `Cargo.toml` to match) runs the *release* workflow. It builds a Linux AppImage and tar.gz, a Windows zip and a macOS disk image (Intel and Apple silicon in one app), and puts them in a **draft** release with checksums. Open the draft on GitHub, check it, and press Publish. The workflow can also be run by hand from the Actions tab; that builds the files (kept for a few days under the run) but makes no release.

```
git tag v0.9.0
git push origin v0.9.0
```

### Building the Mac download on your own Mac

If GitHub has no Mac runner free, `scripts/build-mac.sh` makes the same signed and notarised disk image on your own Mac (instructions are at the top of the script). Then attach it to the release by hand: open the draft release on GitHub, Edit, drag `out/StompForge-VERSION-macos.dmg` into the files, and Save. Or: `gh release upload vVERSION out/StompForge-VERSION-macos.dmg`. The Linux and Windows files are made by the workflow either way; a run with a cancelled Mac job still keeps its other jobs' files for a few days, but the draft release itself is only made when all three jobs pass.

### Signing and notarising the Mac app

Add these five repository secrets (Settings > Secrets and variables > Actions > New repository secret). Without them the Mac build still works but is not signed, and macOS will warn users.

| Secret | What it is |
| --- | --- |
| `MACOS_CERTIFICATE` | Your *Developer ID Application* certificate and its private key, exported as a .p12 file and then converted to base64 text |
| `MACOS_CERTIFICATE_PASSWORD` | The password you chose when exporting the .p12 file |
| `APPLE_ID` | The email address of your Apple Developer account |
| `APPLE_APP_PASSWORD` | An app-specific password made at appleid.apple.com (not your normal password) |
| `APPLE_TEAM_ID` | The 10-character team ID shown at developer.apple.com under Membership details |

The bundle identifier is set by `BUNDLE_ID` at the top of `.github/workflows/release.yml`.
