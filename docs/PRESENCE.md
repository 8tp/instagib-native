# Discord, and links into the game

While Discord runs on the same computer, a player's profile there says what they do in the game, with a
picture of the map, and friends can come into an open match with Join. `crates/presence` has the words
and the pipe to Discord, `crates/app/src/discord.rs` what there is to tell, `link.rs` and `schemes.rs`
the links.

## What is needed once

A game on Discord is an *application*: <https://discord.com/developers/applications>, New Application,
named as it is to stand there (`Playing Instagib Arena`), with the game's icon. Its number, the
*Application ID*, is no secret. It goes into `APPLICATION` in `crates/app/src/discord.rs`, or into the
build as `INSTAGIB_DISCORD_ID=…`; as a variable of a running program it goes before both. Without one the
game never looks for Discord. Nothing else is set up there: no key, no login, no pictures.

## What is shown

| The player is | First line | Second line | Clock |
|---|---|---|---|
| on a page | `In the menu`, `In the locker`, `At the market` … | `Quill` | |
| waiting for a match | `Looking for a match` | `Quill` | since then |
| in a match | `Free for all on Causeway` | `12 kills, 2nd place` | time left |
| in a team match | `Team match on Reactor` | `14 to 11` | time left |
| in a duel | `Duel on Overdue`, `Ranked duel on …` | `5 to 3 against zippier73` | time left |
| on the hill | `King of the Hill on Lounge` | `34 points, 1st place` | time left |
| alone with bots | `Against bots on Derrick` | `12 kills, 1st place` | since it began |
| choosing the next map | `Won on Causeway` | `Free for all · 25 kills, 1st place` | |
| watching | `Watching a duel on Overdue` | `Quill` | time left |

- The large picture is the map's own from the website, `https://instagib.win/maps/….webp`, and leads to
  its page; the robot is the small one. `pictures.rs` has the names.
- In a match that others can join there is `Join` and how many are in it: `(3 of 8)`. Everywhere else
  there is a button to the website instead, for Discord takes only one of the two.
- In an open match the picture and the first line lead into it with a browser, for friends without the
  program.

Settings, Discord has the switches: show anything at all, mode map and score, the name (the opponent's
too), Join, and Join into private matches. The last one is off to begin with. The card beside them is made
by the same words.

## Join

1. The status has a `party` (an id and how many of how many) and a secret, `ig1:join:KJ4PX`. Only the
   friend who presses Join gets to see the secret. The id of a private match says nothing: it is different
   with every start of the game.
2. Their game hears `ACTIVITY_JOIN` with the secret, leaves whatever it was in and joins. Nobody is taken
   out of a ranked match.
3. If their game is closed, Discord opens `discord-<application>://`, which starts it, and then tells it.
   This works for a player who shows nothing, too: then the game listens for three minutes.
4. A friend may also ask to join. Then the game has a panel at the right edge for 30 seconds: Let in, or
   Not now. The answer is for the match they asked for: once that is left, or nobody may come into it any
   more, or Discord was closed in between, nobody is let in.

How many a private match holds only whoever made it is told. For its guests it is the mode's number, 8 or
2, so that a friend of theirs may be told that a smaller one is full.

There is no Join in a ranked match, in one that is full, alone with bots, while watching, or on another
server than the game's own.

## Links

| | |
|---|---|
| `instagib://` | brings the game forward |
| `instagib://play`, `instagib://play/duel` | the fullest match, of this kind (`ffa`, `tdm`, `duel`) |
| `instagib://join/KJ4PX`, `instagib://watch/KJ4PX` | this very match |
| `instagib://player/NAME` | somebody's card |
| `instagib://locker`, `market`, `cases`, `top-shelf`, `trades`, `progress`, `weekly`, `leaderboard`, `ranked`, `friends`, `mail`, `news`, `training`, `drive-in`, `settings` | a page |
| `https://instagib.win/?join=KJ4PX` | the same as `join`, when it is handed to the program |

Any web page can hold such a link, so they can do no more than a click in the menu, and everything that is
not in `link.rs` is refused. The system starts `instagib --link LINK`, and nothing behind that one word is
read, so that a link cannot bring options along.

- **Windows, Linux:** the game says at each start that these links are its own, for this player alone
  (`schemes.rs`: the registry under `HKCU\Software\Classes`, or `instagib-link.desktop`). A debug build
  does not.
- **macOS:** `Info.plist` has to name both schemes under `CFBundleURLTypes`. The link comes as an event,
  also to the game that runs already.

## Between the game and Discord

It speaks over Discord's own pipe (`\\?\pipe\discord-ipc-0` to `9`) or socket (`discord-ipc-0` to `9` in the
folder for temporary files, for Flatpak and Snap too). No sign-in, no token, nothing over the network.

- Once in every frame a hash of the state is compared. When it is new, it goes into a channel and a bell
  rings. That never waits; the thread `discord` does the rest, below all others.
- Discord takes five states in 20 seconds. The newest goes, 5 seconds after the one before at the
  earliest, once it has lasted a second. Of the five, one may take it away again when the player switches
  it off; more often than that, only the closed line does. Nothing is written in the last second of a match.
- Discord refuses a status as a whole when it does not know a part of it. Then it goes again without the
  links in it, and then without Join.
- Without Discord it is looked for after 2, 5, 10 and 30 seconds, then once a minute.

## Tests never show on a profile

A debug build does not look for Discord at all, and a hidden run of any build does not either. To see what
the game says, there is a stand-in:

```sh
cargo run -p ig-presence --example fake -- /tmp/ig-fake     # on Windows \\.\pipe\ig-fake
instagib --discord /tmp/ig-fake
```

It prints what it is told. Typed in, `join KJ4PX` is a friend's Join and `ask nelly` somebody who wants in.
To try the real one, ask whose profile it is first.

## One more state

A case in `status::Doing`, its words in `activity.rs`, a line in `tests/words.rs`, and where it comes from
in `crates/app/src/discord.rs`.
