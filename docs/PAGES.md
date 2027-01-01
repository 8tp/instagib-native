# Writing the pages

Every group of pages is a crate of its own: `social`, `shop`, `career`, `casino`, `plaza`, `training`. Each has one type that
implements `Pages` (`crates/shell/src/page.rs`), and `crates/app/src/others.rs` knows them all. A page never
touches the window, the match or the network by itself. It is given a `Cx` and answers with `Ask`s.

[UI.md](UI.md) says how a screen is built, `crates/shell/src/kit` has this game's own pieces (slabs, tabs,
switches, the top bar, symbols). One logical pixel is one `--u` of the web game's CSS, so sizes can be copied.

## Where things come from

| | |
|---|---|
| the server's pages | `cx.desk.get::<T>("/market?…")` every frame; it asks once. `get_within` for what grows old, `refresh` and `forget` after a change, `send` and `answer` for doing something. Every crate reads an address in types of its own, and has what it knows of it to itself |
| who we are | `cx.desk.me()`; `known` is false until the server has said so |
| the live line | `heard(kind, message, cx)` gets every message that is none of a match's business, chat outside of one and `join-failed` included; `cx.ask(Ask::Say(json))` sends one |
| items, tiers, prices, ranks, levels | `ig_items::all()`, which reads `assets/content.json`; written by `tools/export` from the web game's own tables. Numbers the page needs and this file lacks go into `tools/export/content.ts`, never into Rust |
| flat pictures | `kit::image(ui, el, "items/hat.crown")`: everything one can own, square, as the web game's shop shows it; `cases/<id>`, `head-<skin>`, and the maps. Words (titles, name colours) have none. Each is a file in `assets/pictures`, read by a thread of its own; until then its place is empty. A page never decodes one itself: a large one takes longer than a frame |
| things in three dimensions | push a `Doll` into `cx.dolls`: a robot in its clothes, a gun, a car, a case, somebody who shows a finisher (`Shown::Plays`), a whole intro (`Shown::Film`), or everybody on a block in the map (`Shown::Row`). It is drawn between the room behind a page (`kit::room_behind`, which splits the picture there) and everything the page draws after that |
| names | `ig_shell::names::style(&mut ui.res.text, name, font, usual)`: in the font somebody has on, never wider than in the usual one |
| small things to remember | `cx.keep` |
| time | `cx.now` counts seconds since the start, `cx.clock` is the server's clock in milliseconds |

`cx.calm` means that nothing flies about, `cx.fine` that the good picture is wanted. A page that waits says so; one
that failed says what the server said, in the web game's words (`trouble.error` is its code), and offers to try again.

Besides `view` a page's crate can have (`Pages`, all with an answer that does nothing): `over` for what lies on top of
every page and of a match, `key` for a key while the match has the keyboard, `step` once a frame whatever is shown,
`level` and `searching` for what others see of us, and `holds` while nobody may take the page away, as when a case
is being opened.

Something that costs is pressed only when the button means what it meant as the press began: an answer that comes
in between can turn "free" into a price (`meant` in `crates/shop/src/bits.rs`). And when an answer is lost, the
server is asked what there is now, with a question of its own (`till.rs`); what cannot be found out is said so.

The server is the only judge: coins, odds, results and prices are shown as it says them, and nothing is taken for
granted before it has answered. No page may invent a number.

## Trying a page

```sh
node tools/town/run.mjs ../instagib-web-2.1.3          # a server with a town in it, and accounts to use
cargo run -- --server ws://127.0.0.1:8788/ws/instagib --size 1440x810 --walk steps.txt
```

`steps.txt` is what somebody does, one step on each line; `crates/app/src/walk.rs` has all of them:

```text
sign tester tester-123
page market
click Hats
shot /tmp/market.png
words
```

It takes about a second. `slow 3 4 market` opens a page and tells of every frame of the next four seconds that took
longer than 3 ms, and of what in it: a page that opens for the first time is where they are. Look at the pictures at 1440x810, 1920x1080 and 1024x640, and put them beside the web
game's own (its laboratories are at `/?uilab=…` of its dev server; `src/screens/lab/UiLab.tsx` lists them).

Logic that can be tested without a server is: what a page does with an answer, what it asks, when it gives up.
`Desk::pretend` answers from a table.
