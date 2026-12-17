# Contributing to StompForge

Thank you for helping. Every kind of contribution is welcome.

## Reporting a problem

Open a [GitHub Issue](https://github.com/peteashton/StompForge/issues) and
include:

- your system (macOS, Windows or Linux, and the version)
- the StompForge version (shown in the About box)
- what you did, what you expected and what happened
- the `.stomp` file, if the problem is with a particular layout

The Windows version has had the least testing, so reports from Windows are
especially welcome. Questions and ideas are welcome on
[Discord](https://discord.gg/s3JfqwAys) too.

## Enclosure and part measurements

Several enclosure details (wall draft, bosses, corner radii) and all part body
sizes are estimates. If you have measured a real box or part, please open an
issue with the numbers and, if you can, a photo or a link to the datasheet.

## Code changes

1. Fork the repository and make a branch.
2. Build and test with `cargo build` and `cargo test` (see
   [docs/development.md](docs/development.md)).
3. Keep changes focused, and add a test where it is easy to.
4. Open a pull request that explains what it changes and why. For anything
   large, please open an issue or ask on Discord first so we can agree the
   approach.

By contributing you agree that your work is released under the project's
[GPL-3.0 licence](LICENSE).
