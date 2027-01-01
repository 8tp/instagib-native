# Working notes

Native client of Instagib Arena. [README.md](README.md) has the map and the commands, [docs/PLAN.md](docs/PLAN.md)
the decisions, [docs/UI.md](docs/UI.md) how a screen is written, [docs/PAGES.md](docs/PAGES.md) how a page gets
what it shows and how it is tried.

- The web game is the source. Before changing a look, a sound or a rule, read how its **newest release** does it
  (`git fetch` there first), name the file in the comment here, and compare pictures of both.
- Movement must stay equal to the web game's: `crates/sim` has a recording of it. Never tune it here.
- Skill stays sacred: nothing may show, hide or aim at players other than in the browser. The server decides;
  this program never says what it scored. The one exception is the web game's own: a match against bots is handed in,
  and the server gives a little for it within its own limits (`crates/app/src/runs.rs`).
- No allocation, lock, file or print on the way from the mouse to the picture. After touching that way run `--bench`.
- Everything that moves does so by seconds, not by frames. `calm` and `fine` must both be respected.
- Somebody may be using this machine: test with `--shot`, `--walk`, `--bench`, `--hidden` and synthetic input. Never take the
  real mouse, and play nothing aloud.
- Heavy builds one at a time, under `nice`.
- `engine/` belongs to aimperion-native; see its README before changing it. `cargo fmt` only with `-p <one of crates/>`.
- No new dependency without asking. No `unwrap()` outside tests without a word on why it holds.
- Commit and push only when asked.
