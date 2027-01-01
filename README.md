# Instagib Native

[Instagib Arena](https://github.com/8tp/instagib-arena) as a program of its own: Rust, no browser inside.
It plays on the same servers as the website. Not released yet; [docs/PLAN.md](docs/PLAN.md) says what is
there, what is missing and what comes next.

```sh
cargo run --release -p instagib                          # the game
cargo run --release -p instagib -- --bots --map reactor  # straight into a match with bots
cargo run --release -p instagib -- --bench 7 --mouse-hz 8000   # what a frame costs, how long the mouse waits
cargo run --release -p instagib -- --help
```

| | |
|---|---|
| `crates/app` | The program: window, menu, HUD, effects, matches with bots |
| `crates/sim` | Movement and hits, the same to the last digit as in the web game |
| `crates/net` | The line to the server |
| `crates/render` | Maps, robots, guns, beams, paper |
| `crates/audio` | Mixer and speakers |
| `crates/pack` | The files in `assets/` |
| `engine/` | Mouse, clock, frames, UI, from aimperion-native ([engine/README.md](engine/README.md)) |
| `tools/export` | Makes `assets/` from a checkout of the web game |

## Assets

They come from the web game, so that art is made once. In a checkout of it run `npm ci`, then here:

```sh
node tools/export/run.mjs ../instagib-arena            # everything
node tools/export/run.mjs ../instagib-arena map:lounge # or maps, env, character, gun, sounds, pictures, vectors
```

`CHROME_BIN` has to name a Chrome. Those in `assets/` are from 2.1.3 (`5d52a8bb`).

The recorded sounds of the web game may be heard in the game but not handed out, so they are not in this
repository, and git ignores `assets/recorded.pack`. Without it the game plays sounds it makes itself and a
free announcer. With the recordings in the web checkout (`npm run sounds -- <folder>` there), the exporter
makes that file.

## Licence

None chosen yet, so all rights are reserved for now. What others made is in [CREDITS.md](CREDITS.md).

## Checks

```sh
cargo test --workspace && cargo clippy --workspace --all-targets
INSTAGIB_SERVER=ws://127.0.0.1:8788/ws/instagib cargo test -p instagib --test online -- --ignored --nocapture
cargo run -p instagib -- --shot out.png --page match --map derrick --model 6 --fired 0.1
```

The second needs a server of the web game on this machine: `PORT=8788 HOST=127.0.0.1 DATA_DIR=/tmp/ig npx tsx server/index.ts`.
