# HexaSim

HexaSim is a physics sandbox for Windows and the browser, written in Rust with egui/eframe.
It is one of the Hexa apps, which look and work alike. `README.md` says what it can do.

## Code
- `model.rs`: the scene, connecting, cutting. `geom.rs`: outlines. `sim.rs`: moves a scene with Rapier; the water's
  pressure is our own. `light.rs`: beams, mirrors and glass, worked out anew for each picture. `scenes.rs`: ready-made scenes. `io.rs`: `.hexasim`.
- `script.rs`: the language of a scene (Rhai), its functions and its limits; `scenes/*.rhai`: the examples; `ui/code.rs`: the editor.
- `ui/app.rs`: state, time and commands. `ui/viewport.rs`: drawing and the pointer. `ui/panels.rs`: tools and fields.
- `desktop.rs` starts it on a computer, `ui/web.rs` with `web/bridge.js` in the browser.

## Checks
- Run `cargo test` before every commit and, after touching `#[cfg]` lines or web code, build the website.
- `tests/ui.rs` uses the real interface off-screen.
- Website: `web/build.sh` writes `dist/web`.

## Rules
- The document is the truth: each step writes back to it, and a change by hand makes a new `Sim` from it.
- What the simulation moves is not a change: it makes no undo step and no unsaved work.
- A script runs when Play is pressed and works on the scene of that run. Scenes come from strangers: it may never reach files,
  the network or the clock, and every call has a limit. A new function also goes into `COMMANDS`, which is the help.
- Its files end in `.hexasim`.
- The look comes from `vendor/hexa-ui`, a copy of the shared `Software\Shared\hexa-ui`. Never edit the copy: change the
  shared one and run `Software\Shared\sync.ps1`. Without that folder, leave the shared look as it is and say so.
- For colours use `hexa_ui::Palette` or this app's own theme constants. Dark is the default and greys stay neutral.
- It must work on phones: below 620 points (`hexa_ui::narrow`) nothing may stick out, everything works by touch, and the
  `phone` test stays green.
- The Android app is its website in a small shell (`Software\Shared\android`); `release.ps1 -For android` makes it.
- Releases and the website are made only with `Software\release.ps1`. Raise the version in `Cargo.toml` first.
- Commit every finished change once its tests pass. Push and publish only when asked.
- The `target` folder holds only build output.
- The code is public, under 0BSD (`LICENSE`): commit no private data, addresses or keys. After changing a library or font, run
  `python -X utf8 Shared/licence/make.py <App>` in the `Software` folder, which renews `THIRD-PARTY.txt`.
- On the web, eframe draws with `glow` (see `Cargo.toml`), not wgpu, whose WebGL drawing stays empty in Safari on the iPhone simulator.
