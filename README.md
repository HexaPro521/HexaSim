# HexaSim

A physics sandbox for Windows, Android and the browser, written in Rust: draw things, connect them, pour water, press Play.

    cargo build --release          # target/release/hexasim
    hexasim scene.hexasim

## What it does

- **Bodies**: boxes, circles and any shape drawn by hand; wood, steel, stone, rubber, ice, foam and more, or your own
  density, friction and bounce. A cut goes through anything.
- **Connections**: hinges, motors, welds, springs, ropes, thrusters. Motors and thrusters can obey the arrow keys.
- **Light**: lasers in white or one colour. Any body can stop light, mirror it, or bend it like glass; a prism splits
  white light into its colours.
- **Water**: up to 3000 drops with real pressure. Wood floats, steel sinks.
- **Time**: play, pause, single steps, from a tenth to three times the speed, and back to the start with one key.
  While it runs, things can be pulled with the mouse and everything can be changed.
- **To learn from**: pens that draw paths, arrows for speed, graphs of speed and height, gravity of other planets.
- **Nine ready-made scenes**, such as dominoes, a car, a rocket and a boat.
- **Files**: its own `.hexasim`. Undo for 200 steps; unsaved work is stored every 30 seconds and offered after a crash.

Press F1 for the mouse and keys.

## Limits

- Bodies are flat and do not bend or break.
- Water needs containers with walls thicker than about 5 cm when it moves fast.
- No sound, no scripts, and no files of other programs.

## Tests

    cargo test        # physics against known numbers, and the real window off-screen (pictures in target/tmp/shots)

## Releases

`..\release.ps1 HexaSim` makes them; they go to `Releases\HexaSim\<version>`. `web/build.sh` builds the website into
`dist/web`. The look is shared: change it in `Shared\hexa-ui`, then run `Shared\sync.ps1`.
The physics engine is [Rapier](https://rapier.rs) (Apache-2.0).

## Licence

HexaSim is free and open source under the [BSD Zero Clause License](LICENSE): use it, change it, share it or sell it, for any
purpose. Naming the author is welcome, but not needed. Libraries and fonts by other people keep their own licences, which are
in [THIRD-PARTY.txt](THIRD-PARTY.txt); pass that file on with the app.
