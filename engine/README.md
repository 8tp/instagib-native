# Engine

Copied from aimperion-native at `73cec270db9eb008984d71480db93f793d6c739c`. Both programs need the same
mouse, the same clock and the same UI, and aimperion's are tried by people every day.

| | |
|---|---|
| `rt` | Clock, threads and their priorities, waiting, histograms |
| `input` | The mouse: raw on Windows, GCMouse or NSEvent on macOS, evdev, X11 or Wayland on Linux |
| `gpu` | The card, the swap chain, when a frame begins, what it took |
| `ui` | Boxes, words, pictures, and the widgets |

Of this game's own, and not in aimperion:

| | |
|---|---|
| `pad` | Controllers without the computer they are plugged into: what they can do, and how a gyro becomes turns |
| `sdl` | Reads the real ones through SDL 3, built from its source |
| `update` | Looks for a new version, checks its signature, puts it in place, and goes back if it does not start ([RELEASES.md](../docs/RELEASES.md)) |

## Changed here

Only `ui`. `rt`, `input` and `gpu` are the same to the byte, with their tests.

- Examples and tests folders are gone; they need aimperion's own files.
- This game's two typefaces; the Japanese one and its test are gone; words of the body face stand
  closer together.
- Words can have two shadows. `number(..).even()` for digits of one width.
- `Ui::written` says which words are in the picture and where, for walks that click at words.
- Public now: `dragged`, `listen`, `settle`, `Heard`, `typing`, `resolve_id`.

Everything else should go to aimperion first, and come from there. The format is theirs, too: `cargo fmt`
only with `-p` and one of `crates/`. If a third game wants it, it becomes a repository of its own.
