<p align="center">
  <img src="assets/icon/stompforge-1024.png" alt="StompForge icon" width="120">
</p>

<h1 align="center">StompForge</h1>

<p align="center">
  <strong>Lay out the enclosure first. Get the drill template and the PCB guide from the same layout.</strong>
</p>

<p align="center">
  <a href="https://github.com/peteashton/StompForge/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/peteashton/StompForge?include_prereleases&label=release"></a>
  <a href="LICENSE"><img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-blue"></a>
  <a href="https://github.com/peteashton/StompForge/actions/workflows/build.yml"><img alt="Build" src="https://github.com/peteashton/StompForge/actions/workflows/build.yml/badge.svg"></a>
  <img alt="Platforms: macOS, Windows, Linux" src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey">
  <a href="https://discord.gg/s3JfqwAys"><img alt="Discord" src="https://img.shields.io/badge/chat-Discord-5865F2"></a>
</p>

StompForge is a free, open source layout tool for guitar pedal builders. Most
pedal layout starts with the circuit board and hopes the box works out.
StompForge starts with the **enclosure**: choose a standard box (or define your
own), drop the pots, switches, jacks, LEDs and footswitch onto the face and
sides, and let the fit checks tell you what will not work before you drill
anything. When the layout is right, one click gives you:

- a **drill template** to print at actual size, stick on the box and fold around the sides
- **PCB placement guides** (SVG and DXF) that import into KiCad and other EDA tools, so the board is designed to fit the box rather than the other way round
- a **position table** and **drill bit list**

<p align="center">
  <img src="docs/images/main-window.png" alt="The StompForge window with an example Hammond 1590BB layout" width="860">
</p>

## Features

- **Enclosure first.** A built-in library of Hammond 1590 enclosures ordered by size, plus your own custom boxes.
- **All the panels at once.** Work on the face and all four sides in one view, and drag parts from one panel to another.
- **Parts that know their size.** Pots in several sizes, toggle and rotary switches, footswitches, jacks, LEDs and DC sockets, each with a hole size, body and clearance. Add your own to a personal library.
- **Fit checks.** Warnings for overlapping holes, parts that collide, parts too close to a wall or boss, board-mounted parts that need different standoff heights, and text running into a hole or off its panel.
- **Snapping and alignment.** Snap to centre lines and other parts, line up jacks across opposite sides, and align, distribute or centre groups of parts.
- **PCB outline and artwork.** Place a board outline to see what sits on it, and import SVG artwork for the face with lock, turn, resize and "trim to content".
- **Text labels.** Add and edit labels directly on the canvas. Text turns to suit each panel so it reads the right way up once the template is stuck on the box.
- **Print-ready output.** Drill templates that tile over several A4 or Letter pages with registration marks when a box is bigger than the paper. File > Print previews the drill template, face layout, PCB overlay and drill bit list.
- **Your files are yours.** Projects are single compressed `.stomp` files, with the artwork included. Work in progress is saved aside as you go and offered back after a crash.
- **Light, dark or follow the system**, and a native menu bar on macOS.

<p align="center">
  <img src="docs/images/drill-template.png" alt="A drill template exported from the example layout" width="520">
</p>

## Download

Get the latest build from the **[Releases page](https://github.com/peteashton/StompForge/releases/latest)**.

| Platform | File | Notes |
| --- | --- | --- |
| **macOS** (Intel and Apple silicon) | `StompForge-VERSION-macos.dmg` | Open it and drag StompForge to Applications. Signed and notarised. |
| **Windows** (64-bit) | `StompForge-VERSION-windows-x86_64.zip` | Unzip and run `stompforge.exe`. The program is not code-signed yet, so Windows may show a SmartScreen warning: choose *More info* then *Run anyway*. |
| **Linux** (x86-64) | `StompForge-VERSION-linux-x86_64.AppImage` or `.tar.gz` | Make the AppImage executable (`chmod +x`) and run it. If your system lacks FUSE, run it with `--appimage-extract-and-run`. |

Checksums are published as `SHA256SUMS.txt` with each release. To open `.stomp`
files by double-clicking, the macOS app registers the file type itself. On
Windows and Linux use **File > Settings > File type**.

## Getting started

1. Start StompForge, choose an enclosure from the toolbox, and click a part tool, then click the face or a side to place it.
2. Drag parts into position. Centres snap to centre lines and other parts; hold Alt to turn snapping off.
3. Check the **Fit checks** panel, add a PCB outline, text and artwork as you need them.
4. **File > Export** writes the drill template, PCB guides and position table. **File > Print** (Cmd/Ctrl+P) prints them directly.

The **[User guide](docs/user-guide.md)** covers every tool, the KiCad workflow
and the accuracy notes in detail. **Help > Mouse and keyboard** lists the
shortcuts inside the app. The example project in
[`examples/`](examples/example-1590bb.stomp) is a good first thing to open.

## Please check your enclosure measurements

Enclosure sizes come from Hammond's published figures, but Hammond give overall
dimensions including the lid, not the drilled face, so StompForge estimates the
wall draft, boss and corner details for several sizes. Part body sizes and
depths are nominal. **Always check the first template against your real box and
parts before you drill.** The [user guide](docs/user-guide.md#accuracy) lists
what is measured and what is estimated.

## Testing status and feedback

The macOS and Linux versions have been tested extensively. **The Windows
version has had much less testing**, so please try it and tell us how it goes,
especially for printing, file dialogs and opening `.stomp` files.

- Chat, ask questions and show your builds on **[Discord](https://discord.gg/s3JfqwAys)**.
- Report bugs and request features as **[GitHub Issues](https://github.com/peteashton/StompForge/issues)**. Please say which system you are on, the StompForge version (shown in the About box), and attach the `.stomp` file if you can.
- Or email [hackingandmaking@gmail.com](mailto:hackingandmaking@gmail.com).

## Support the project

StompForge is free, has no adverts or subscriptions, and doesn't access any of your data.  Everything you do
is stored on your own computer, and not used for anything else.  It was build for my own use
and built in spare time as part of [Hacking and Making](https://hackingandmaking.com). If it saves you a ruined
enclosure, you can help keep it going:

- [Patreon](https://patreon.com/HackingAndMaking)
- [Ko-fi](https://ko-fi.com/hackingandmaking)
- [Buy Me a Coffee](https://buymeacoffee.com/hackingandmaking)
- Subscribe on [YouTube](https://youtube.com/@hackingandmaking), star the repository, and tell other pedal builders.

## Building from source

Install Rust from <https://rustup.rs>, then:

```
git clone https://github.com/peteashton/StompForge.git
cd StompForge
cargo run --release
```

Tests run with `cargo test`. The [development guide](docs/development.md)
describes the code layout, the command-line export and how releases are made.

## Contributing

Bug reports, ideas, enclosure measurements and pull requests are all welcome.
Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. Measured dimensions for
enclosures that are currently estimates are especially useful.

## Licence

StompForge is free software, released under the
[GNU General Public License, version 3](LICENSE). The bundled
[Inter](https://rsms.me/inter/) font is under the SIL Open Font License
(`assets/fonts/OFL.txt`). Hammond and 1590 are trademarks of their owners; this
project is not affiliated with or endorsed by Hammond Manufacturing.

## More from Hacking and Making

Designed by Peter Ashton; implemented with Claude. See also the iPhone, iPad
and Mac apps [PartsForge](https://apps.apple.com/gb/app/partsforge/id6754510983)
and [KanbanForge](https://apps.apple.com/gb/app/kanbanforge/id6754520287), and
the project pages and videos at [hackingandmaking.com](https://hackingandmaking.com).
