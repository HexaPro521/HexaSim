# HexaSim

A physics sandbox for Windows, Android and the browser, written in Rust: draw things, connect them, pour water, press Play.

    cargo build --release          # target/release/hexasim
    hexasim scene.hexasim

## What it does

- **Bodies**: boxes, circles and any shape drawn by hand; wood, steel, stone, rubber, ice, glass, foam and more, or your own
  density, friction and bounce. A cut goes through anything.
- **Gears**: with 10 to 300 teeth that push each other. A gear hangs on an axle and fits itself into the one next to it; the Motor tool drives it.
- **Connections**: hinges, motors, welds, springs, ropes, thrusters. They can break when the load gets too high. Motors and thrusters can obey the arrow keys.
- **Light**: lasers in white or one colour. Any body can stop light, mirror it, or bend it like glass; a prism splits
  white light into its colours.
- **Buttons**: motors and thrusters can work while something touches a button, or passes a zone that things fall through.
- **Conveyor belts**: the surface of any body can carry things along.
- **Glass**: shatters where it is hit, and what hit it flies on. Any body can be made brittle.
- **Planets**: bodies can attract each other, so that planets circle a sun.
- **Water**: up to 3000 drops with real pressure. Wood floats, steel sinks.
- **Time**: play, pause, single steps, from a tenth to three times the speed, and back to the start with one key.
  While it runs, things can be pulled with the mouse and everything can be changed.
- **To learn from**: pens that draw paths, arrows for speed, graphs of speed and height, gravity of other planets.
- **Code**: a small language makes things, moves them and reacts to clicks, any letter or number key, time and crashes. The editor colours it,
  marks the line with a mistake and lists all commands. Code can only touch its own scene, and is stopped if it never ends.
- **Eighteen ready-made scenes**, such as dominoes, a car, a rocket and a boat. Four show what code can do: two games, fireworks and a factory.
- **Files**: its own `.hexasim`. Undo for 200 steps; unsaved work is stored every 30 seconds and offered after a crash.
- **Sounds**: collisions can be heard. Metal rings, wood knocks, glass shatters, and large things sound deeper. **View > Sounds** turns them off.
  Code can play sounds (`sound("coin")`) and notes (`note("C4")`).

Press F1 for the mouse and keys.

## Code

Open it with Ctrl+E or **Code**, write, and press Play. **Commands** next to the editor lists everything there is.

    let ball = circle(0, 6, 0.5);
    ball.material = "rubber";
    let hits = 0;
    on_hit(|a, b| { hits += 1; show("Hits: " + hits); });
    on_click(|x, y| { box(x, y, 1, 1); });
    on_step(|| { if key("right") { ball.push(4000, 0); } });

A body that was drawn by hand can get a name under Properties; `find("name")` gives it to the code. The language is
[Rhai](https://rhai.rs/book/language/).

## Limits

- Bodies are flat and do not bend.
- Water needs containers with walls thicker than about 5 cm when it moves fast.
- No sound, and no files of other programs.

## Tests

    cargo test        # physics against known numbers, and the real window off-screen (pictures in target/tmp/shots)

## Releases

`..\release.ps1 HexaSim` makes them; they go to `Releases\HexaSim\<version>`. `web/build.sh` builds the website into
`dist/web`. The look is shared: change it in `Shared\hexa-ui`, then run `Shared\sync.ps1`.
The physics engine is [Rapier](https://rapier.rs) (Apache-2.0), and the code runs with [Rhai](https://rhai.rs) (MIT or Apache-2.0).

## Licence

HexaSim is free and open source under the [BSD Zero Clause License](LICENSE): use it, change it, share it or sell it, for any
purpose. Naming the author is welcome, but not needed. Libraries and fonts by other people keep their own licences, which are
in [THIRD-PARTY.txt](THIRD-PARTY.txt); pass that file on with the app.
