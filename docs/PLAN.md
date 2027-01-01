# Plan

A program of its own for Instagib Arena: better mouse input, steadier frames and a better picture than
a browser can give, small enough to download in a moment, and fit to be sold or given away on Steam.

## Decisions

| | |
|---|---|
| Language | Rust. One program, no web view, no Electron |
| Picture | wgpu: Direct3D 12 on Windows, Metal on macOS, Vulkan on Linux |
| Engine | `engine/` comes from aimperion-native: mouse, clock, frames, UI ([engine/README.md](../engine/README.md)) |
| Rules | The web repository stays the only source of maps, art, sounds and movement. `tools/export` turns them into files for this program; nothing is drawn or tuned twice |
| Servers | The same as the browser's. Both kinds of players meet in the same matches |
| Look | That of 2.1.3; how screens are written: [UI.md](UI.md) |

What follows from the third line: a change of the web game reaches this program by running the exporter.
Code that exists twice (movement, effects, the HUD) is held together by tests where that is possible:
movement plays back 15,960 recorded ticks of the web game and must land on the same numbers.

## What it does better than a browser

- **Mouse.** Read raw on a thread of its own, every report, up to 8000 a second; no pointer acceleration,
  nothing of a browser in between. Keys and clicks are read in order with the motion, so a shot goes
  where the mouse was when the button went down, not where the frame ended.
- **Frames.** One frame waits for the graphics card at most, and the mouse is read last before drawing.
- **Picture.** Lightmaps at 12.5 cm a texel (40 to 55 in the browser), 4096 shadows with soft edges,
  four samples a pixel in HDR, no banding.
- **Sound.** Buffers of 2.7 ms.
- **Start of a match.** About 70 ms from the click, so there is no loading page.

Measured on an M5 Pro at 1920x1080, all effects on, a made-up mouse at 8000 Hz
(`instagib --bench 7 --mouse-hz 8000 --size 1920x1080`):

| | middle | 1 of 100 |
|---|---|---|
| Whole frame, no limit | 1.82 ms (530 a second) | 2.46 ms |
| Processor | 0.22 ms | 0.71 ms |
| Graphics card | 0.83 ms | 0.88 ms |
| A report of the mouse waits | 0.93 ms | 1.98 ms |
| Every click | one shot, 0.000000° off | |

The download is 36 MB packed: 11 MB of program, 32 MB of assets before packing.

On Windows with an i9-14900KS and an RTX 4090, over Direct3D 12, before the pages and the looks were in:

| | 1920x1080 | 2560x1440 |
|---|---|---|
| Whole frame, no limit | 0.66 ms (1410 a second), 1 of 100 1.46 ms | 0.81 ms (1189 a second), 1 of 100 1.33 ms |
| Processor | 0.32 ms: 0.07 the match, 0.20 writing it down, 0.05 handing it over | the same |
| Graphics card | 0.16 ms | 0.25 ms |
| A report of the mouse waits | 0.36 ms | 0.42 ms |

Vulkan is a little quicker there (1672 a second in 1920x1080), but Direct3D says when the screen is ready
for the next frame and tears where that is wanted, so it stays. Windows slows down a program without a
window unless it asks not to be (810 a second instead of 1410); the bench asks, and so does the game.

**Not measured yet:** a real 8000 Hz mouse, a real window on Windows, and anything slower than these two.

## Phases

Each ends with something that can be checked.

### 1. Playable (done, apart from the real machines)

Seven maps, matches alone with bots, matches with others (free for all, duel, teams), HUD, board, chat,
map vote, settings, sounds, and the shots, hits and kills of 2.1.3.

Ends when: somebody has played ten matches on Windows with a mouse of 1000 Hz or more, and `--bench`
there shows no lost count and no late shot.

### 2. All of the web game

Decided on 31 December 2026: everything the web game has, natively, and nothing that only opens a browser.
One owner for each part; the crates are made so that none waits for another.

| | |
|---|---|
| The ground (done) | Signing in, with the same account and no change to the server: the site's own cookie, kept beside the settings. Everything one can own with its picture. Pages in crates of their own ([PAGES.md](PAGES.md)) |
| People (done) | Home, accounts, friends, ranked, leaderboards, weekly, goals, mail, news, cards, results |
| Things (done) | Locker, market, cases, the Top Shelf, trades |
| The games hall (done) | Seven games for coins that cannot be bought. The server deals and counts; this program only shows. One sits down at them in the Drive-in |
| How everybody looks (done) | Finishes, beams, dyes, bodies, hats, faces, backs, taunts, effects, names in their own fonts |
| The Drive-in (done) | The place itself, who is there, stalls, cars, trades and case battles face to face, and the way to the games hall |
| Worlds (done) | Deep water, doors, the hill, the two maps that need them, and walls in flat colours |
| Moments (done) | Finishers, spawn effects, parting shots, intros, the gun in the hands, and everybody on a block after a match |
| Training (done) | Nine drills, the course, free practice, the first minute, the challenge of the week |
| Afterwards (done) | The flight to whoever got us, the final kill and the play of the game, results |
| Discord (done, but for its number) | What one is playing with the map's picture, Join and ask to join, `instagib://` links ([PRESENCE.md](PRESENCE.md)) |
| Sound (done) | Music, announcers, every sound of a match and the pages |
| Settings and controllers (done) | Every setting of the web game, its codes, and controllers with all it does for them |

Ends when: a player who signs in looks the same here and in the browser, from both sides, and misses nothing.

### 3. Something to hand out

The program updates itself, goes back when a new version does not start, packs for all three systems are
made by `tools/pack-*.sh`, and GitHub runs every check on all three ([RELEASES.md](RELEASES.md)). What is
missing is the owner's to give: where the packages lie, the keys, the certificates, Discord's number.

- Updates: aimperion's `aim-update`. Signed lists, checked before the swap, and a way back.
- Signing: Azure Artifact Signing for Windows (from $9.99 a month), Apple's program for macOS ($99 a
  year). Without it Windows warns and macOS refuses the first start, which bunnyhop's client ran into.
- Reports of crashes, and coming back after the graphics driver restarts.
- Builds for Windows, macOS and Linux from CI.

Ends when: a fresh Windows machine installs it without a warning, and updates itself to the next version.

### 4. Where it differs from the web game (to be kept up)

Every mode and every other setting of the web game is here. What is different is so on purpose:

- The camera does not dip on a landing, only the gun does: the middle of the picture is where a shot goes.
- Nothing is claimed of a trade or a battle whose end was not heard; the web game says that nothing changed hands.
- A confirmation that costs is held, with the mouse, a key or a controller, and anew for other terms.
- The mouse is always read raw, so there is no switch for it.

Ends when: this list is all there is.

### 5. Steam

Ends when: the store page is public and the build has passed Valve's review.

## What the server needs

| What | Why | When |
|---|---|---|
| Nothing, to play | This program sends `Origin: https://<host>`, which `allowedOrigin()` asks for | now |
| A way in for programs: a code that works once, and a session that is no cookie | The session's cookie can't leave the browser | phase 2 |
| A word for "native" in `hello` | To see how many play with it, and to ask old versions to update | phase 2 |
| `/auth/steam` | Steam players expect not to be asked for a password | phase 5 |
| UDP | TCP stalls when a packet is lost. Railway lets no UDP in, so this means another host for matches (`docs/NETCODE-UDP-PLAN.md` in the web repository) | its own decision |

A browser's player and a native one are in the same ranked matches. The native one sees more frames and
waits less for the mouse. Whether that is fine is for the owner to say.

## Risks

- **Two drawings of one game.** Effects and HUD are written by hand here. They were already behind once
  during this work, twice even. What helps: pictures of both side by side for every release of the web game
  (the exporter's browser can take them), and moving what is numbers into the packs.
- **Recorded sounds.** They may be played in the game but not handed out, so neither repository has them. The
  exporter makes `assets/recorded.pack` from a web checkout that has them in `sounds/`; releases must be
  built with it, and CI has to fetch it the way the web game's build does (`SOUNDS_FROM`).
- **Cheating.** A program is easier to change than a page is, but the server decides every hit, speed and
  score, as it does for browsers. Nothing here may be trusted more than a browser is.
- **Cards and drivers.** Tried on an Apple card, one of Nvidia's, and the made-up ones of GitHub's machines. None
  of AMD's or Intel's yet.
