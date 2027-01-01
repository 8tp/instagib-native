# Releases and updates

The game looks for a newer version by itself, fetches it and puts it in place when the player closes
it. One signed file says what is out: `channel.json`. Whoever can sign it can run any program on
every player's computer, so read "The key" below before anything else.

Code: `engine/update` (in the game), `crates/app/src/ship` (its place in the program),
`crates/release` (the tool that signs, never in the game). Most of it comes from aimperion-native; what
differs between the two stands in `engine/update/src/names.rs`.

## Before the first release

Until these are there, the game asks nobody for a new version, and nothing can be packed for players.
Only the owner can decide or do them:

1. **Where packages lie**: `https://dl.instagib.win`, a bucket of the owner's at Cloudflare (R2,
   `instagib-downloads`), there since 2027-01-01 and still empty. Packages hold our recordings, which may be heard in
   the game and not handed out. So they are never in this repository, its releases on GitHub, or an artifact or log of
   its checks. After the first release `ORIGIN` in `engine/update/src/names.rs` can't change for those who have the
   game: the old address must go on answering. Another place would have to
   - say 404 for what isn't there, `channel.json` before the first release too, also with something behind a `?`;
   - send a part of a file when it is asked for one: 206 with `Content-Range`, for a download goes on where it
     stopped. `curl -sI -r 0-9 ADDRESS` shows it. One that sends the whole file with 200 passes the first look, and
     then `publish` stops;
   - answer at that address itself. The game follows no redirection.
2. **The way up**: a small program `~/.config/instagib-native/upload`, for the owner alone, that puts one file
   there: `upload FILE PATH CACHE-CONTROL`. It ends with 0 when the file is up. It is on the owner's Mac, and uses the
   sign-in of Cloudflare's `wrangler` there. Nobody else may change it or look at it, and so the tool wants the folder
   closed as well: `chmod 700 ~/.config/instagib-native ~/.config/instagib-native/upload`.
3. **Two keys** ("The key"), whose public halves go into `KEYS`, and that list into `EVER`, both in `names.rs`.
4. **The game's number at Discord**, if its status is to work from the first day ([PRESENCE.md](PRESENCE.md)):
   it goes into `APPLICATION` in `crates/app/src/discord.rs`, and nowhere else. The pack scripts take it from
   the commit, for a Mac's app names the links it opens in its own list.
5. **Certificates**, if Windows and macOS are not to warn ([SIGNING.md](SIGNING.md)). It works without.

To try the packages before that: `UNRELEASED=1 tools/pack-….sh FOLDER`. They are called
`Instagib-Arena-<version>-try-<commit>-…`, and `aim-release` does not take them.

Whose work is in the game stands in `crates/app/src/ship/licences.txt`, which the game shows and every package
holds. `tools/licences.py` writes it from `Cargo.lock`, the fonts and `CREDITS.md`; run it after any of them
changed, or packing stops. C code that one of our own crates compiles is not in `Cargo.lock` as something that is
linked: its notice goes into `tools/licences/`, as SDL's does.

Which recordings belong to a commit stands in `tools/recordings.sha256`, by name and SHA-256; the sounds
themselves are not in the repository. After the exporter has made new ones, and somebody has looked at what lies
in `assets/recorded/`: `tools/recordings.sh write`, read `git diff`, commit. A file that is not on the list, one
that is missing or another one, and any link stops the packing.

## Make a release

In what follows `aim-release` stands for `cargo run --release -p aim-release --`, in a clean checkout of the
commit that is packed. Every block of commands on this page is run as it stands here by
`crates/release/tests/command.rs`, with keys and a server made for it: whoever changes one sees there whether it
still works.

1. Raise `version` in the workspace's `Cargo.toml`. It is the one place that holds it, but `Cargo.lock` names it
   too, and is only brought up to date by a build: `cargo check -p instagib`, then `python3 tools/licences.py`. The
   scripts that pack take both from the commit and change neither, so they would stop.
2. Write what is new into `docs/releases/<version>.json`: `{"en": ["…"]}`, a few short lines. Players read
   them in the game.
3. Commit all of that, push `main`, and pack that commit for all three systems into one folder
   (`tools/pack-windows.sh`, `pack-mac.sh`, `pack-linux.sh`), one after the other, from a checkout that has
   the recordings. What is packed, and every script that does it, comes from the commit: what else lies in the
   checkout doesn't count. Linux and Windows are built on the machine `on-linux.sh` uses, each time in a new
   folder that is thrown away afterwards, for the programs there have our recordings in them (six minutes
   each). If the line breaks meanwhile, the script says which folder stays. That makes five files: a package for
   each system, which the game updates itself with, the Windows setup program and the Mac image. For each
   program the scripts say whether it is signed for Windows or macOS ([SIGNING.md](SIGNING.md)).
4. `tools/try-release.sh PACKAGES FROM`, where `FROM` is the commit that is out (see "Try the updater").
5. Sign it, and put it up:
   ```sh
   aim-release sign release PACKAGES
   aim-release publish
   ```
6. Commit and push `docs/releases/record.json`.

**`sign`** shows what will change, asks for Touch ID or the Mac's password, and leaves finished files
in `target/parcel/`. Nothing goes up. The question says who gets it, read out of the very bytes that are signed:
"for 10 of 100 players", or "for everybody before 0.3.0 and 10 of 100 others" when older versions don't fit the
server any more. It refuses uncommitted changes, a commit that isn't on `origin/main`, a version that isn't newer,
a trial build, a package that wasn't built from that commit or that trusts other keys, one that lacks a file the
game knows its folder by, and packages that `try-release.sh` has not tried, down to the last byte. It opens the
setup program and the Mac image too: what is in them must be what is in the packages. And it refuses a package with a file
that `aim_update::removal` doesn't know, because the game would leave that one behind when it is removed.
Signed for a key that players don't have yet, it stops as well.

**`publish`** has the owner's program upload those files. It asks once, needs no key and never sees one. It
looks at a copy that nobody else can write to, and uploads that copy: what you say yes to is what goes up. A
channel goes up with its packages, or if they are out already. A signature that comes back late, when something
else was signed here since, is refused. While one `aim-release` signs or publishes, another one does nothing. It
downloads each package again over the public address, and puts the channel up last. If it breaks off before
that, players have seen nothing: run it again.

A new version goes to 10 of 100 players first. Then, each followed by `publish`:

| | |
|---|---|
| `aim-release sign share 100` | everybody |
| `aim-release sign pause` | nobody new gets it; a download that waits is dropped. Of all changes it alone goes up also when one of the files is gone from the server |
| `aim-release sign resume` | it goes on |

And at any time:

| | |
|---|---|
| `aim-release status` | what is out, and whether its files are there |
| `aim-release check` | whether that is what was published here last: exit code 0 yes, 1 no, 2 no answer. It downloads both installers, 100 MB, and compares them with the record. For a timer |
| `--dry-run` | with `sign` or `publish`: only show what would change |

Players who press "Check now", or the button that starts the new version, get it whatever the share is. A pause holds
for them too. What came by itself and has not gone in yet is dropped when the share gets smaller.

### What is in a package

A folder "Instagib Arena" with one program and `Licences.txt`, on Linux also a menu entry and its picture; on
a Mac the app. Maps, models and sounds are inside the program (`INSTAGIB_PACKED`, `crates/app/src/ship/build.rs`).
So an update is one file that is there or not, never half of a folder. An `assets` folder beside the
program still works, and is asked only by programs that have nothing in them.

### The record

`docs/releases/record.json` holds every channel that was ever signed, as it was signed and with the id of the
key, and which one is out. It is no secret, and no proof either: whatever `sign` takes over from it, such as the
packages for a new share, has to carry the signature of a key in `KEYS`. The server can't be asked what was last:
whoever writes there can put an older channel back. So the next serial is always higher than every one we signed,
and `sign` stops when the server shows something else than the record. When you know why, `--mend` goes on from
the record.

- *"somebody has put it back"*: `publish` puts the last one up again, as long as `target/parcel/` is
  still that one. Otherwise `sign … --mend`.
- *"this record does not know"*: `git pull` first. If it still says so, somebody else signs with our
  key: "Lost, or somebody else may have it".

### Try the updater

Whoever takes a version whose updater is broken can only be reached by a download by hand. So
**before every release, on all three systems, the version that is out takes the candidate, and the
candidate takes a version after it.** `tools/try-release.sh PACKAGES FROM` does that, in two parts:

- **The very files**: the program out of each package is started on a system it is for. It has to say the version and
  the commit, open for some seconds and close without a note of a crash. `tried-<system>.json` beside the packages has
  the SHA-256 of what was started; `sign release` wants all three, about the files that lie there.
- **The way of an update**, with the same sources and other builds: they have keys and a server of the trial's, for
  nobody can sign a later version with ours here. So what is wrong in our list of keys, or in a signed program alone,
  doesn't show in it.

The setup program and the Mac image are in neither: `sign` compares what is in them, and `tools/try-setup.sh` tries the
first one. Before the first release there is no `FROM`. It also sees that a version that can't start stays out, that one which breaks
as soon as it is open makes way for the one before, and that nothing is left after `--forget all`.

Linux runs on a made-up screen and Windows under Wine, both on the machine `on-linux.sh` uses; on the
Mac the game runs without a window. That the packages have our keys in them is checked by `sign`.
`tools/try-setup.sh SETUP ZIP` installs, updates and removes with the finished setup program. A real Windows computer
sees more: "To check by hand".

## When the web game changes too

Movement and hits must be the same in both ([CLAUDE.md](../CLAUDE.md)), and the server decides. So:

1. Port the change, pack the game and try it. Then sign it, once. Nothing goes up yet:
   ```sh
   aim-release sign release PACKAGES --needed
   ```
   `--needed` writes into the channel that older versions don't fit the server any more, and it stays there for
   later releases. Everybody who has one gets the new version whatever the share is, and the first page says why.
2. Deploy the website and its server.
3. As soon as it answers:
   ```sh
   aim-release publish
   ```

A game that is open looks once an hour. One whose weekly run the server didn't take for its old rules looks as
soon as the player is back on the pages.

## Take a release back

`sign pause` and `publish` first: that works within minutes for everybody who hasn't installed it, whatever else is
wrong with the files out there. Whoever has it
already keeps it, because the game never goes to a lower version. So fix it, or put the old code back,
and release that as a **higher** version.

A version that doesn't start puts itself back: if it crashes, if nothing happens for a minute before its first
turn, or if it then draws nothing for 20 seconds in a window that can be seen, the version before returns and isn't
offered that one again. A window that is minimised or covered is no sign of anything, and the 20 seconds stand
still. If the game isn't told whether its window can be seen, closing it black twice counts as much.

After "Restart" the version before stands by for that. A version that came in when the game closed is on its own at
its first start: should it get stuck so early that it can't even count its starts, nothing brings the old one back.
It got that far a moment before, when the version before asked it with `--self-check`. And the old program still
lies there, also after the game was moved: in `.instagib-update/old` in the game's folder, on a Mac the whole app in
`updates/copies/…/old` in the player's. On a Mac that several accounts share, only the account that installed the
new version has that, and only there does it go back by itself; the others see a game that doesn't run until then. Copied over the new one by hand it is the old game again, which then clears up; "New versions come by
themselves" has to be off until a better one is out.

## The key

The spare was made on 2027-01-01. The release key is still to come, and until then `KEYS` is empty.

| | |
|---|---|
| Release key | in the Secure Enclave of the owner's Mac; `~/.config/instagib-native/release-key.json` names it |
| Spare key | on a server of the owner's, made there, and **never brought to this Mac** |
| Public halves | `KEYS` in `engine/update/src/names.rs`, release key first. `p256:` is one of a Mac's chip, `ed25519:` one that lies in a file |

Not aimperion's keys: a stolen key would then open both games, though what it signs for one is refused by
the other.

The release key is made in the chip and never leaves it: there is no copy, and nobody can make one.
What the file holds is of use to that chip alone. Every signature asks for Touch ID or the password, and
the question names the version, who gets it and the serial: **say yes only to what you have just asked
for.** `crates/release/signer/main.swift` does that, and signs nothing but channels.

What this doesn't do: a program that already runs as the owner can use the file and ask a question of its
own. **One careless yes is one signature for that program, on whatever it likes; the key it doesn't get.**
Such a signature is a channel nobody of us published: "Lost, or somebody else may have it" is for that
too. And if the Mac is lost or erased, the release key is gone. Then the spare takes over.

| | |
|---|---|
| `aim-release key make` | a new release key, in this Mac's chip; it asks once, to see that the key signs |
| `aim-release key public` | its public half |
| `aim-release keygen PEM` | a new spare, in the open: run it where the spare stays |
| `aim-release sign pause --spare` | without an id: says the id of each key in `KEYS`, and signs nothing |

### Sign with the spare

Such a key lies in a file on a computer that has nothing to do with the Mac. The Mac prepares a channel for it,
which no other key can seal; the file is carried there, and the sealed one back. In all that follows `A`, `B`,
`C` and `D` stand for the ids of keys, as `aim-release sign pause --spare` names them, and `B.pem` for the file
of B.

```sh
aim-release sign pause --spare B                           # the Mac
aim-release seal unsigned.json channel.json --key B.pem    # where B lies
aim-release publish                                        # the Mac
```

1. The first one writes `target/parcel/unsigned.json`. Take it to the other computer, and build the tool there from
   GitHub. Its folder for the key needs `chmod 700`, the file `chmod 600`. Called from within that folder, as here,
   it finds both by their names.
2. `seal` shows what it signs: who gets it, each package with its build and its SHA-256, and one SHA-256 over all
   of it. The Mac has shown the same. **Compare them, the last line above all, before you say yes.**
3. Put `channel.json` into `target/parcel/` on the Mac. If something else was signed there meanwhile, `publish`
   says so, and it has to be done again.

### Lost, or somebody else may have it

A thief needs a key **and** a way to our players: the place where packages lie, or a certificate for its
address. Take it that they have both. A is the release key, B the spare, and C a new key. Where C is made decides
how it signs later: `keygen` puts it into a file, where B lies; `key make` into the chip of a Mac that nobody else
has had. Each block below goes as in "Sign with the spare": what one line leaves is carried to the next.

**The release key was stolen, or is lost:**

1. **Close that place first**: take away every token and sign-in that can write there. Until then
   they can put their channel back, and every game that has not yet seen ours takes it.
2. Stop everything. The pause is of our own last version, whatever the server shows. A game that has seen one
   channel of the spare takes none of the release key any more.
   ```sh
   aim-release sign pause --spare B --mend
   aim-release seal unsigned.json channel.json --key B.pem
   aim-release publish
   ```
3. Then a release that brings C. In its commit `KEYS` are B and C, in this order, and that list stands below the
   others in `EVER`. Every game out there knows A and B only, so **B signs this one too**; `sign` refuses C here,
   for nobody would take it. And it goes to everybody at once: 10 of 100 stay 10 of 100 however long one waits, and
   the others would be lost with step 5.
   ```sh
   aim-release sign release PACKAGES --spare B --share 100
   aim-release seal unsigned.json channel.json --key B.pem
   aim-release publish
   ```
   On the website `APP_CHANNEL_KEYS` becomes B and C as well, and is deployed: without it the download page shows
   nothing from step 5 on, and until then it would still believe A.
4. **Wait until the players have it.** The place where packages lie sees it: every game that is open asks for
   `channel.json` once an hour and says its version (`instagib/0.3.0`). Go on when hardly any older one has asked
   for a week. Whoever is still on a version that knows only A and B after the next step has to download by hand.
5. Now C signs, which ends B for good. If C lies in a file:
   ```sh
   aim-release sign share 100 --spare C
   aim-release seal unsigned.json channel.json --key C.pem
   aim-release publish
   ```
   If C is in the chip of a Mac, there, where it is the release key now (`aim-release key public` says whether it is):
   ```sh
   aim-release sign share 100
   aim-release publish
   ```
   As long as B is safe there is no hurry, and B signs the releases meanwhile.
6. C needs a spare behind it. Make a new one, D. The next release has C and D in `KEYS`, that list stands below the
   others in `EVER` like every new one, and on the website `APP_CHANNEL_KEYS` becomes C and D. C signs it. If C lies in
   a file, as everything from here on until there is a key in a chip again:
   ```sh
   aim-release sign release PACKAGES --spare C
   aim-release seal unsigned.json channel.json --key C.pem
   aim-release publish
   ```
   If C is the key of the Mac, in the ordinary way:
   ```sh
   aim-release sign release PACKAGES
   aim-release publish
   ```

**The spare was stolen:** it outranks the release key, so only the spare itself can answer, and all the steps are
the same. Step 5 then ends the stolen key, so don't put it off longer than step 4 takes.

`a_stolen_key_is_replaced_by_the_commands_in_the_docs` goes this whole way with the real program, once with C in a
file and once with C as the key of the Mac.

If the thief has used up the serials of a stolen spare (`aim-release` says so), games that saw it can't
be reached any more, and neither if **both keys are lost**. Players have to download the game again: say so on
the website.

`aim-release check` on a timer tells us about a foreign channel before players do.

`EVER` in `names.rs` holds every list `KEYS` ever had, and is in the game: which key ends which has to be the
same in games of every age, for an old and a new copy may share what they know of the server. Add the new list
below the others (`a_change_of_keys_loses_no_player_and_brings_no_key_back`).

## What a player's computer does

- **Looks** after the first picture and every hour, only in the menus. About in the settings says when the server
  last answered.
- **Downloads** only in the menus. A match stops it at once; it goes on from there afterwards. If the player has
  switched off that new versions come by themselves, it only says that there is one, with a button that gets it.
- **Changes nothing** where the disk doesn't keep whose a file is, as FAT, exFAT and some network drives
  don't: there it couldn't trust its own way back. The player gets the button to the download page.
- **Installs** after the game has closed, or by the button that starts the new version, which works on the pages
  alone: not in a match and not on the way into one, also if that began after the button was pressed. It asks the server once more whether this
  version is still wanted (2.5 s at most), checks size and SHA-256, unpacks beside the game, starts
  the new program with `--self-check` and compares its version and commit with the channel. Then old
  and new change places by renaming.
- **Gives up what came by itself** when fewer players are to get it by then. What the player asked for goes in.
- **Tries again** when the change didn't work, for example because a virus scanner held a file. After
  three times it shows a button to the download page; the next version starts afresh. That the player
  opened the game again, has it open in another account, or shuts the computer down meanwhile is no failure and
  isn't counted.
- **Keeps its working files** (the new version, the way back, a journal) beside the game, on a Mac in
  the player's own folder. **Nobody deletes what the way back needs before the new version has shown that it runs,
  or the old one is back whole**: not another start, not the setup program, not its remover, not one who finds the
  journal damaged. Whoever can't read it at the moment touches nothing. One place ends what others left behind,
  `swap::settle`, and that one looks which program lies there: an old version may have been started in the very
  moment of the change.
- **Knows the version before by its seal** (`known.rs`): the SHA-256 of its program, and on a Mac of
  everything in the app, with the names and what may be run, as well. The journal has it. Whatever else lies where the version before should wait isn't
  started and isn't put in place, and where there are two copies, the whole one comes back. Nothing counts as back
  before the seal is right in the game's own place.
- **Finds its way back after it was moved.** On a Mac what the way back needs lies in the player's folder under the
  name of the place where the game was, and is about one app: the file `apps` beside the journal names it by its
  number on the disk, which stays when it is moved or renamed. A copy, or another app where this one was, has another
  one: it gets a folder of its own (so one that was copied before the new version's first start has no way back), and
  the other waits until its app comes back, for 60 days at most if that is
  gone. On Windows and Linux it lies beside the program; on Windows the helper in the player's folder is made anew
  from there.
- **Counts the starts** of a new version, and how often the way back was tried, in one small file, `count`, and
  nowhere else. It is written over in its place, each time the older of two halves, so it works where no new file can
  be made, and a half that the power cut off doesn't count. What can't be counted isn't tried: the game opens then.
  A start that went well counts for nothing, also when something holds the journal and it can't go yet.
- **Believes a journal** only if this account wrote it and nobody else can, and reads it back before the first
  file moves. On Windows this account has to be the only one that may write to the
  folder, by its list of rights, and the helper is started from one place alone.
- **Remembers** the highest serial and key it has seen in `updates/state.json`, and the same once more in
  `state.again.json`, each with a sum over it: one wrong letter counts as damage, and the other file is taken. The
  first one is written last, so a pair that was written by half is as if nothing had come. When neither can be read because of the disk, it takes no channel at all; when a new one
  can't be written down, it doesn't take that one, and says so. Files that are there and damaged are no first
  start: it says so and takes nothing until the player, who has read that, presses "Begin again". That puts the damaged one aside as
  `state.damaged.json` and is as if the game were new here: an older channel of ours could reach it then.
- **Says when a version is held back**: whoever is too old for the server and has to wait, because we stopped the
  newer one, reads that, and not that theirs is the newest.
- **Keeps room for the way back**: 8 MB from the beginning of an update, so that a disk that fills up meanwhile
  doesn't keep a version that dies.
- **Has a folder for each copy of the game**, `updates/copies/…` in the player's folder, with the program
  that puts a version in place. Two copies share nothing there, and what belongs to a copy that is gone is
  cleared away. If that copy lay on another disk, its folder stays: the disk may only be unplugged, and the
  folder can hold its way back.
- **Opens whatever happens.** When the way back fails, the version that is there opens and says so, with a
  button to the download page. The next start tries the way back once more, unless there is none left or it died
  three times on the way. One that comes back and says why not, or that a virus scanner didn't even let start, was
  no try: something held a file, or another copy was at work on the game, and that passes.
- **Installs what the player has read.** The button that starts a new version is for that version: if the server has
  another one by then, it says so, and the player presses again. If the one they pressed for is now for fewer
  players, they get it. What the server said last and could not be written down here ends the offer,
  until the server says something that can.
- **Leaves alone** what it can't write to, and shows a button to the download page instead.
- `updates/last.txt` in the player's folder says how the last attempt went, with the seconds since it began.

The look sends the address of the file and the game's version; the server sees an IP address, as with
any request. The number that decides who is among the first 10% is made up on the player's computer
and never leaves it.

A player whose line to our server is cut stays on their version and isn't told a reason, because the
game can't know one; "Look for a newer one" then says that the server did not answer. There is no expiry
date: a game that was off for a year must still be able to update.

## When the game crashes

It writes a note into `crashes/` in the player's folder, and the next start says so once, with a button
that shows the folder. **Nothing is sent.** Ten are kept. A note has the version, the system, the graphics
card and where in the program it was; the home folder and the account's name are taken out.

A crash in a driver may hold the lock of the memory or of the libraries for good. So the first lines use only what
was prepared before, a list of the libraries among it that is renewed every 20 seconds. How the program came there
is looked up last, and after 5 seconds the program ends with what it has. A library that came in the last seconds
is an address without a name.

To read one: the addresses count from the program's start, and `symbols/` beside the packages has the
program of that very commit with its line numbers (`gzip -d`, then `atos -o FILE -l 0x100000000`
on a Mac, `addr2line -fCe FILE` elsewhere). Keep `symbols/` of every release; they are not for players.

## When the game is removed

The remover of the setup program is written once and **never updated**. So it knows nothing itself and asks the
game (`crates/app/src/ship/forget.rs`):

1. It waits until the game is closed, and takes the program out of its place, as `Instagib Arena.removed.exe`. From
   here on nobody starts it, and every further step goes through that one.
2. `"Instagib Arena.removed.exe" --forget sign-in|all --removing`: what is the player's. The way back of a version
   that has yet to run stays, also with `all`: whoever stops here gets the program back into its place, and it may
   be one that doesn't run.
3. `… --forget copy`: the way back too. From here on nobody gets the game back. If something stays, the program and
   the entry among the installed apps stay with it, and the next time goes on from here.
4. The program, the licences, the shortcuts, the remover, the entry.

So it can be stopped or cut off anywhere. Setup and remover hold one lock from their first step to the last
(`Local\Instagib Arena setup`), questions to the player included: neither works in what the other has just made.

| Word | |
|---|---|
| `sign-in` | the sign-in, and the downloads. What it knows of the server stays, and so does every other copy's way back: there may be another copy |
| `all` | everything in the player's folder. The player has ticked "Delete my settings too", or written the word |
| `copy` | what the updater keeps for this copy of the game alone, its way back. It does nothing as long as the program is in its place |

The remover never removes a folder with what is in it: NSIS follows a link, and a player's own files may lie behind
one. Only `Licences.txt` it takes itself, after the program: by that file the game knows its folder. The entry among
the installed apps goes last. As long as the program or the remover can't be deleted, it stays, and with it the way
to try again. If something else has taken the program, a virus scanner say, nobody knows what there is: the remover
takes its own, and says that files stay.

| Code | |
|---|---|
| 0 | done |
| 3 | the game is open, or a new version is moving in: ask again |
| 5 | files are still there, the program itself perhaps, or the player's folder is a link: what it leads to is the player's to remove |

The remover says each of them, and asks. Without a window (`/S`) it stops there and ends with the same code: in step 2
the game is back in its place, in step 3 it can only go on. But that program is a
copy of the remover, which can't delete itself: **the one that was called is over at once, and says 0**. Whoever
wants to wait for the end and its code calls it with its own folder as the last word, without quotes, and then deletes
the remover: `"C:\…\Instagib Arena\Remove Instagib Arena.exe" /S _?=C:\…\Instagib Arena`.

On a Mac and on Linux the player throws the app or the folder away; `--forget all` before that takes the rest.
Both `all` and `--removing` also take back that links such as `instagib://join/…` lead to this copy, and leave
those that lead to another one. Both halves of a sign-in go, a half-written one as well. On Linux `--menu-entry add` puts the game among the programs of the desktop, and
`--menu-entry remove` takes it out again. What `xdg-mime` has written into `mimeapps.list` stays: a line that
leads nowhere. Signing out happens on this computer: the session stays valid on the server until it runs out.

## When the setup program runs

It unpacks beside the game, in `.instagib-update\setup`, writes that through to the disk, starts the new program there
with `--self-check`, which has to say this version, and only then puts licences, remover and program in their places,
each in one step. So whatever stops it, the program that is there is a whole one. While it works it holds
`.instagib-update\lock`, by which the game's updater and a second setup stay out. What else lies in
`.instagib-update` is the way back from a version that has yet to run: it stays, and the game clears it up.

Codes, for those who run it without a window (`/S`):

| Code | |
|---|---|
| 0 | done |
| 3 | the game is open, or something else is installing it |
| 4 | Windows is older than 10 |
| 6 | the program it brings could not be written or does not start here: a full disk, a virus scanner, a damaged file. What was there stays |
| 7 | a newer version is there, and stays. `/S /OLDER` puts the older one in all the same. One that doesn't start counts by the version that stands in its file |

## Rules for every version from now on

- **`--forget`, its words, its codes and the order of its two calls keep their meaning**, also when the program is called
  `Instagib Arena.removed.exe`: the remover from the first day calls them.
- **A file that a package has beside the program goes into `aim_update::removal::beside`** (`LINUX` in
  `names.rs`) and stays there, also when later packages no longer have it.
- **The program must run whichever of its other files are there.** While a new version moves in, the
  power can go between two files.
- **A document that older versions can't read says so** by another `version` in it, and is named in
  `DOCUMENTS` (`crates/app/src/ship/mod.rs`; today only `settings.json`). After a way back, such a file is put
  aside and the one from before the update returns. One that older versions can still read stays as it is.
- **`--self-check`, `--version` and `--finish-update` keep their meaning**, and the first two their one line,
  "instagib VERSION COMMIT": the version before and the setup program go by them.
- **The channel only gains fields.** Games skip fields they don't know. Another `schema` or `channel`
  name is refused by every game that is out.
- **The names stay**: `Instagib Arena`, `win.instagib.native`, the folder of the player, and what
  `names.rs` says.

## Threats, and the test for each

In `engine/update` unless it says otherwise.

| Threat | Test |
|---|---|
| A channel somebody else signed, or changed | `a_foreign_key_opens_nothing`, `a_damaged_channel_is_refused` |
| Unsigned bytes reach the JSON parser | The envelope is JSON and is read first, 64 KB at most. What is in it, only after the signature: `nothing_is_read_before_the_signature` |
| Something else we signed is passed off as a channel | `a_signature_is_for_one_purpose` |
| A weak key or signature that fits many messages | `a_signature_that_fits_everything_fits_nothing` |
| Another channel of ours at this address | `another_of_our_channels_is_none_for_this_app` |
| An older channel of ours, with a version that has a hole | An app that saw the newer one: `an_older_channel_stays_out_after_a_restart_too`. **Any other app takes it**, and a pause doesn't hold then: `an_older_channel_of_ours_reaches_only_who_has_not_seen_a_newer_one` |
| The tool signs a serial that players refuse | `aim-release`: `the_next_serial_is_higher_than_every_one_we_ever_signed`, `what_was_signed_and_never_went_up_keeps_its_number` |
| The same channel under another key is taken for the one we know | `aim-release`: `the_same_words_under_another_key_are_another_channel` |
| A changed record gets into the next signature | `aim-release`: `a_record_that_was_changed_leads_to_no_signature` |
| What goes up is another thing than what the owner said yes to | `aim-release`: `what_was_looked_at_is_what_goes_up`, `nothing_else_is_signed_while_a_question_waits`, `a_late_signature_does_not_go_up_as_something_else` |
| The owner says yes to a tenth, and everybody gets it | `aim-release`: `who_gets_it_is_said_as_the_app_sees_it`, `the_owner_is_asked_about_what_is_signed` |
| An app forgets what it has seen, because its disk fails or is full | `a_key_with_a_wrong_letter_is_not_believed`, `what_was_written_by_half_has_not_happened`, `nobody_begins_again_by_a_press_that_was_meant_otherwise`, `a_disk_that_cannot_be_read_is_no_first_start`, `what_is_damaged_is_no_first_start`, `what_is_damaged_waits_for_the_player`, `what_a_full_disk_does_not_keep_is_not_taken`, `what_cannot_be_read_or_written_down_is_not_forgotten` |
| A stolen release key, with or without the place where packages lie | `the_spare_key_ends_the_release_key`; `aim-release`: `the_spare_ends_a_stolen_release_key`, `a_stolen_key_is_replaced_by_the_commands_in_the_docs`, `a_key_that_players_do_not_have_yet_signs_nothing` |
| A stolen spare | `aim-release`: `a_stolen_spare_is_answered_with_the_spare` |
| A program in the owner's account wants the key | It isn't to be had: made in the chip, and never outside it. With a yes of the owner's it gets one signature. `aim-release`: `a_key_of_the_chip_signs_channels_and_nothing_else`, `without_the_owner_there_is_no_signature` |
| A signature of one kind of key counts for the other, or in a second form | `a_signature_of_one_kind_is_none_of_the_other`, `a_chips_signature_has_one_form`, `a_key_says_which_kind_it_is` |
| A foreign channel, or another installer, that nobody notices | `aim-release`: `the_check_tells_what_is_out_from_what_we_put_there` |
| The computer that packs puts another program into an installer, which no app checks | `aim-release`: `an_installer_with_another_program_is_none`. A changed part of the setup program itself isn't seen |
| A change of keys that loses players or brings a stolen key back | `a_change_of_keys_loses_no_player_and_brings_no_key_back`, `a_key_keeps_its_place_in_later_apps`; an older copy of the game beside a new one: `an_older_copy_of_the_app_brings_no_ended_key_back` |
| A package from another place, or a path that leads out | `a_package_lies_beside_its_channel` |
| A changed, longer or half package | `only_the_signed_file_is_kept`, `a_part_that_was_changed_is_thrown_away`, `what_the_server_swaps_does_not_go_in` |
| The file is changed between check and use | `a_package_that_changes_while_it_is_put_in_place_stays_out` |
| Somebody else's journal beside the app starts their program | `a_journal_starts_no_program_of_somebody_else`, `a_folder_that_others_can_write_to_is_not_believed` |
| A package that writes outside its folder, or two names for one file | `no_name_leads_out_of_the_folder_or_means_two_things`, `two_names_for_one_file_are_none`, `only_files_and_folders_come_out` |
| A package that fills the disk, or a disk that is full | `a_package_that_is_too_much_is_stopped`, `a_full_disk_leaves_the_app_as_it_was`, `a_full_disk_does_not_keep_a_version_that_dies` (`tools/try-small-disk.sh`) |
| A signed package that holds another build | `a_package_that_is_not_what_the_channel_says_never_moves_in` |
| A bad release reaches everybody | With our own server: `a_pause_stops_everybody_and_a_share_only_those_who_did_not_ask`, `the_server_has_the_last_word`, `what_came_by_itself_goes_when_it_is_for_fewer_players`; `aim-release`: `a_pause_goes_up_whatever_is_gone` |
| A new version that doesn't start | `a_version_that_does_not_run_gives_the_place_back_at_once` and `…_goes_back_later_too`, `starts_are_counted_where_the_journal_cannot_be_written`, `the_last_count_is_the_one_that_counts`, `half_a_count_is_none` |
| The way back fails too | `a_way_back_that_fails_leaves_an_app_that_opens`, `a_way_back_that_is_gone_leaves_an_app_that_opens`, `a_way_back_that_dies_each_time_leaves_an_app_that_opens`, `a_version_before_that_was_taken_away_comes_back_all_the_same`, `a_version_before_that_lies_there_twice_comes_back_by_either`, `a_way_back_that_was_never_started_is_not_used_up`, `a_way_back_that_was_held_up_is_not_used_up`, `a_way_back_that_finds_the_program_held_is_not_used_up`, `a_way_back_that_cannot_be_counted_is_not_begun`, `a_count_that_cannot_be_read_now_begins_again`, `the_app_beside_the_new_one_is_known_as_the_version_before`, `what_comes_back_is_whole` |
| Somebody clears away what the way back needs before the new version has run | A start that can't read the journal: `what_cannot_be_read_now_takes_no_way_back`. A damaged one: `a_damaged_journal_goes_when_the_version_runs`. A version put there by hand: `a_version_put_there_by_hand_ends_nothing_before_it_runs`. The setup program and its remover: `tools/try-setup.sh`, `the_way_back_goes_after_the_program`. The removal of another copy: `a_copy_that_goes_takes_nothing_of_another`. An old version that was started in the moment of the change: `an_old_app_started_in_the_moment_of_the_change_leaves_the_new_one_its_way_back`. Another copy, after the app was moved: `an_app_that_was_moved_keeps_its_way_back`, `a_twin_of_an_app_that_was_moved_does_not_take_its_way_back`, `a_twin_that_runs_does_not_end_the_way_back_of_the_one_that_was_moved`, `an_app_that_was_moved_on_another_disk_keeps_its_way_back`, `a_way_back_that_may_be_for_another_app_is_left_alone`. The player's settings: `the_last_copy_of_the_version_before_does_not_go_with_the_settings`. The way back itself: `an_app_that_cannot_be_read_now_is_not_thrown_away` |
| The way back over two disks, when the second one is full | `a_way_back_over_two_disks_has_a_second_one` |
| A disk that forgets whose a file is, so that no way back would be believed | `where_no_journal_would_be_believed_nothing_is_changed` |
| Two copies of the app with one player's folder | `two_copies_of_the_app_keep_apart`, `what_was_kept_for_a_disk_that_is_away_stays` |
| A link where a folder of ours belongs, to a disk of the player's | `what_a_link_leads_to_stays`, `a_folder_that_becomes_a_link_meanwhile_loses_nothing`, `what_a_link_leads_to_is_not_swept`, `what_a_link_leads_to_is_not_tidied`; `instagib`: `what_the_players_folder_leads_to_stays` |
| Removing the app takes what isn't ours, or runs into an update | `engine/update/src/removal/tests.rs`; `instagib`: `ship::forget::tests`; `tools/try-setup.sh` |
| A sign-in stays on the computer after signing out | `ig-desk`: `no_cookie_stays_after_signing_out`; `instagib`: `a_half_written_sign_in_goes_too` |
| The button for a new version brings another one, or does nothing | `a_press_is_for_the_version_that_was_shown`, `what_a_full_disk_does_not_keep_is_not_taken` |
| A press that was meant otherwise forgets which versions there were | `nobody_begins_again_by_a_press_that_was_meant_otherwise` |
| The setup program is stopped in the middle, brings a broken program or an older one, has no room, or runs twice at once or beside the updater | `tools/try-setup.sh`, `a_setup_program_and_the_updater_keep_each_other_out` |
| Whoever has to wait for a version is told that theirs is the newest | `whoever_has_to_wait_for_a_version_is_not_told_that_all_is_well` |
| A good version is taken for one that hangs, since nobody sees its window | `a_window_that_nobody_can_see_is_no_hang` |
| A version that stays black is taken for one whose window nobody sees | `one_without_a_picture_is_not_one_that_nobody_sees`, `a_version_without_a_picture_goes_back_by_itself`, `a_window_that_is_closed_black_twice_goes_back` |
| The new version takes somebody out of a match | `a_match_that_has_begun_is_not_left`, `nobody_is_taken_out_of_a_match` |
| A crash that hangs keeps the game from being started again | `instagib`: `a_crash_waits_for_nobody`, on Windows and Linux, and `a_panic_waits_for_nobody` |
| A new version whose updater is broken | `tools/try-release.sh`; `aim-release`: `a_release_needs_a_tried_updater_on_every_system`, `a_program_that_trusts_others_is_none` |
| A virus scanner, or the app itself, holds a file (Windows), or the program that is to start (Linux too) | `a_file_that_somebody_has_open_is_waited_for`, `a_program_that_is_still_being_written_is_waited_for` |
| A slow computer takes a good version for a broken one | `a_version_that_is_slow_to_answer_is_tried_again`, `a_version_whose_check_is_ended_from_outside_is_tried_again`, `three_failures_count_for_one_version` |
| Power loss in the middle | The helper ends at each step, at any moment and twice in a row: `no_moment_is_a_bad_one_for_the_power_to_go`, `the_helper_can_end_at_any_moment`, `the_power_goes_again_while_it_mends`. A check of the new version that then never ends: `a_program_that_never_goes_is_no_obstacle`. What a disk had not yet written isn't tried |
| A good version is taken back, since its journal can't be removed | `a_version_that_runs_stays_though_nobody_can_take_its_journal_away` |
| Two copies install at once, or the app is started meanwhile | `of_two_that_close_together_one_puts_it_in_place`, `the_app_can_be_started_again_at_any_moment`, `an_old_app_started_in_the_moment_of_the_change_leaves_the_new_one_its_way_back` |
| Somebody who reopens the app quickly is sent to the download page | `a_player_who_comes_back_quickly_every_time_still_gets_it`, `an_app_that_another_account_has_open_is_changed_later` |
| Settings are lost on the way back | `the_way_back_loses_nothing_that_was_played`, `settings_a_new_version_wrote_do_not_stay_behind_it` |
| A download costs a match its frames | It stops: `a_run_stops_it_and_the_menus_go_on`. The call in each frame takes no lock: `a_frame_of_a_run_waits_for_nothing`. Frames of the real game: `--bench`, by hand |
| Test keys or a test server in a player's app | A release build with the feature `trial` doesn't compile; the pack scripts and `sign` refuse a program that has it |
| A release without a key to follow it, or without the recordings | `aim-release`: `nothing_is_packed_for_players_without_keys_or_recordings`, `without_a_key_and_its_spare_there_is_no_release` |
| A file of the owner's gets into a program with the recordings | `aim-release`: `only_the_recordings_that_the_commit_names_are_packed`, `a_program_takes_no_recording_that_is_not_listed` |
| A release from the wrong commit, or with something in it that no commit has | `aim-release`: `a_package_of_another_commit_is_none`, `a_version_that_is_not_newer_stays_here`, `what_is_packed_comes_from_the_commit`, `a_build_that_failed_leaves_nothing_to_pack` |
| A package that lacks a file the game needs, or that nobody has started | `aim-release`: `a_package_without_what_belongs_in_it_is_none`, `a_release_needs_a_tried_updater_on_every_system` |
| A release goes out unsigned for Windows or macOS, and nobody notices | `aim-release`: `what_should_be_signed_is_never_packed_without` |
| The commands on this page don't work on the day they are needed | `aim-release`: `a_release_goes_out_by_the_commands_in_the_docs` and the three others of `tests/command.rs` |
| The first download from the website | Nothing checks it yet but https. Code signing will |

Decided for now: no expiry date in the channel, so an app that hasn't looked for a while can be handed
any channel we signed since its last look. Losing `updates/state.json` is such a case too.

Not covered: another program that already runs as the player. It can change the app without us.

## Try it without a server and without the key

Test builds have the feature `trial`: their address and key come from `AIM_TRIAL`, and a release build
with that feature doesn't compile. The keys are made for each run. None of this talks to the real server.

| | |
|---|---|
| `cargo test -p aim-update --features trial` | every check above, and `whole_way`: real programs without a window find, fetch, change places, break and go back |
| `cargo test -p aim-release` | what goes up, in which order, and what is refused |
| `cargo test -p instagib --lib ship` | the game's side: removing, notes, the menu entry, and a lost graphics card |
| `tools/try-release.sh FOLDER` | the real game on three systems: the version before takes this one, this one a later one, and one that can't start stays out |
| `tools/try-small-disk.sh` | a full disk, on a small one that is thrown away |

## To check by hand

- A real Windows computer: the setup program, an update with Windows' virus scanner on (it reads a program of
  60 MB that it has never seen), and the game in front with the mouse after "Restart".
- macOS asks for "App Management" when an app in `/Applications` replaces itself: see what the player
  gets to read, and what happens on "Don't allow".
- The game that "Restart" opens is in front and takes the mouse, on a Mac and on a Linux desktop.
- A graphics card that really goes: a driver update on Windows, sleep, an unplugged one.
