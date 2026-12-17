# Development guide

## Building

Install Rust from <https://rustup.rs>, then in the repository:

```
cargo run --release          # run the app
cargo test                   # run the tests
cargo run --release -- export examples/example-1590bb.stomp out   # export without a window
```

The program is left in `target/release/stompforge`. Continuous integration
(`.github/workflows/build.yml`) runs the tests and builds on macOS, Windows and
Linux for every push and pull request.

## Code layout

| Path | What it holds |
| --- | --- |
| `src/model.rs` | Enclosures, parts, projects and the saved-file format |
| `src/check.rs` | Fit checks |
| `src/export.rs`, `src/draw.rs` | The drill template and PCB guides, and the line font |
| `src/arrange.rs` | Snapping, alignment and distribution |
| `src/print.rs` | The printed pages and tiling |
| `src/app/` | The window: canvas, panels, menus, settings, and platform code (macOS menu bar and file opening, file-type registration) |
| `assets/` | The icon, the Inter font and the macOS `Info.plist` template |

The app uses [egui](https://github.com/emilk/egui)/eframe. The app icon is
`assets/icon/stompforge.svg`.

## Making a release

Pushing a tag such as `v0.9.2` (after raising `version` in `Cargo.toml` to
match) runs the *release* workflow (`.github/workflows/release.yml`). It builds a
Linux AppImage and tar.gz, a Windows zip and a macOS disk image (Intel and Apple
silicon in one app), and puts them in a **draft** release with checksums. Open
the draft on GitHub, check it, and press Publish. The workflow can also be run
by hand from the Actions tab; that builds the files (kept for a few days under
the run) but makes no release.

```
git tag v0.9.2
git push origin v0.9.2
```

### Building the Mac download on your own Mac

If GitHub has no Mac runner free, `scripts/build-mac.sh` makes the same signed
and notarised disk image on your own Mac (instructions are at the top of the
script). Attach it to the release by hand: open the draft release on GitHub,
Edit, drag `out/StompForge-VERSION-macos.dmg` into the files, and Save, or run
`gh release upload vVERSION out/StompForge-VERSION-macos.dmg`. If the Mac job
fails or never gets a runner, the draft release is still made from the Linux and
Windows files.

### Signing and notarising the Mac app

Add these five repository secrets (Settings > Secrets and variables > Actions >
New repository secret). Without them the Mac build still works but is not
signed, and macOS will warn users.

| Secret | What it is |
| --- | --- |
| `MACOS_CERTIFICATE` | The *Developer ID Application* certificate and its private key, exported as a .p12 file and converted to base64 text |
| `MACOS_CERTIFICATE_PASSWORD` | The password chosen when exporting the .p12 file |
| `APPLE_ID` | The email address of the Apple Developer account |
| `APPLE_APP_PASSWORD` | An app-specific password made at appleid.apple.com (not the normal password) |
| `APPLE_TEAM_ID` | The 10-character team ID shown at developer.apple.com under Membership details |

The bundle identifier is set by `BUNDLE_ID` at the top of
`.github/workflows/release.yml` (and in `scripts/build-mac.sh`). The `.stomp`
file type is declared in `assets/macos/Info.plist.in`. If double-clicking a
`.stomp` file does nothing after an upgrade, macOS may be holding a stale record
of the app: `lsregister -f -R -trusted /Applications/StompForge.app` fixes it.

The Windows zip is not yet code-signed.
