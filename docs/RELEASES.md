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

1. **Where packages lie.** They hold our recordings, which may be heard in the game and not handed out. So
   never in this repository, its releases on GitHub, or an artifact or log of its checks. `ORIGIN` in
   `engine/update/src/names.rs` says `https://dl.instagib.win`; that is a proposal, and nothing is there.
   After the first release `ORIGIN` can't change for those who have the game: the old address must go on
   answering.
2. **The way up**: a small program `~/.config/instagib-native/upload`, for the owner alone (`chmod 700`),
   that puts one file there: `upload FILE PATH CACHE-CONTROL`. It ends with 0 when the file is up.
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

1. Raise `version` in the workspace's `Cargo.toml`. It is the one place that holds it.
2. Write what is new into `docs/releases/<version>.json`: `{"en": ["…"]}`, a few short lines. Players read
   them in the game.
3. Commit, push `main`, and pack that commit for all three systems into one folder
   (`tools/pack-windows.sh`, `pack-mac.sh`, `pack-linux.sh`), one after the other, from a checkout that has
   the recordings. What is packed, and every script that does it, comes from the commit: what else lies in the
   checkout doesn't count. Linux and Windows are built on the machine `on-linux.sh` uses, each time in a new
   folder that is thrown away afterwards, for the programs there have our recordings in them (six minutes
   each). If the line breaks meanwhile, the script says which folder stays. That makes five files: a package for
   each system, which the game updates itself with, the Windows setup program and the Mac image.
4. `tools/try-release.sh PACKAGES FROM`, where `FROM` is the commit that is out (see "Try the updater").
5. In a clean checkout of that commit: `cargo run --release -p aim-release -- sign release PACKAGES`
6. `aim-release publish`
7. Commit and push `docs/releases/record.json`.

**`sign`** shows what will change, asks for Touch ID or the Mac's password, and leaves finished files
in `target/parcel/`. Nothing goes up. It refuses uncommitted changes, a commit that isn't on
`origin/main`, a version that isn't newer, a trial build, a package that wasn't built from that commit
or that trusts other keys, and a commit whose updater wasn't tried. It opens the setup program and the
Mac image too: what is in them must be what is in the packages. And it refuses a package with a file
that `aim_update::removal` doesn't know, because the game would leave that one behind when it is removed.
Signed for a key that players don't have yet, it stops as well.

**`publish`** has the owner's program upload those files. It asks once, needs no key and never sees one. It
looks at a copy that nobody else can write to, and uploads that copy: what you say yes to is what goes up. While
one `aim-release` signs or publishes, another one does nothing. It
downloads each package again over the public address, and puts the channel up last. If it breaks off before
that, players have seen nothing: run it again.

A new version goes to 10 of 100 players first. Then, each followed by `publish`:

| | |
|---|---|
| `aim-release sign share 100` | everybody |
| `aim-release sign pause` | nobody new gets it; a download that waits is dropped |
| `aim-release sign resume` | it goes on |

And at any time:

| | |
|---|---|
| `aim-release status` | what is out, and whether its files are there |
| `aim-release check` | whether that is what was published here last: exit code 0 yes, 1 no, 2 no answer. It downloads both installers, 100 MB, and compares them with the record. For a timer |
| `--dry-run` | with `sign` or `publish`: only show what would change |

Players who press "Check now" get it whatever the share is. A pause holds for them too.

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
candidate takes a version after it.** `tools/try-release.sh PACKAGES FROM` does that with the real game
and leaves `tried-<system>.json` beside the packages; `sign release` wants all three. Before the first
release there is no `FROM`. It also sees that a version that can't start stays out, that one which breaks
as soon as it is open makes way for the one before, and that nothing is left after `--forget all`.

Linux runs on a made-up screen and Windows under Wine, both on the machine `on-linux.sh` uses; on the
Mac the game runs without a window. The trial has keys and a server of its own. That the packages have
ours in them is checked by `sign`. `tools/try-setup.sh SETUP ZIP` does the same for the Windows setup
program. A real Windows computer sees more: "To check by hand".

## When the web game changes too

Movement and hits must be the same in both ([CLAUDE.md](../CLAUDE.md)), and the server decides. So:

1. Port the change, pack and try the game, and `sign` it. `publish` comes later.
2. Deploy the website and its server.
3. Publish a few minutes later with `sign release PACKAGES --needed`. That writes into the channel that older
   versions don't fit the server any more, and it stays there for later releases. Everybody who has one gets
   the new version whatever the share is, and the first page says why.

A game that is open looks once an hour. One whose weekly run the server didn't take for its old rules looks as
soon as the player is back on the pages.

## Take a release back

`sign pause` and `publish` first: that works within minutes for everybody who hasn't installed it. Whoever has it
already keeps it, because the game never goes to a lower version. So fix it, or put the old code back,
and release that as a **higher** version.

A version that doesn't start puts itself back: if it crashes, if nothing happens for a minute before its first
turn, or if it then draws nothing for 20 seconds in a window that can be seen, the version before returns and isn't
offered that one again. A window that is minimised or covered is no sign of anything, and the 20 seconds stand
still. If the game isn't told whether its window can be seen, closing it black twice counts as much.

## The key

None was made yet, and `KEYS` is empty.

| | |
|---|---|
| Release key | in the Secure Enclave of the owner's Mac; `~/.config/instagib-native/release-key.json` names it |
| Spare key | kept by the owner, somewhere else, and **never brought to this Mac** |
| Public halves | `KEYS` in `engine/update/src/names.rs`, release key first. `p256:` is one of a Mac's chip, `ed25519:` one that lies in a file |

Not aimperion's keys: a stolen key would then open both games, though what it signs for one is refused by
the other.

The release key is made in the chip and never leaves it: there is no copy, and nobody can make one.
What the file holds is of use to that chip alone. Every signature asks for Touch ID or the password, and
the question names the version, the share and the serial: **say yes only to what you have just asked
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
| `aim-release sign … --spare` | without an id: says the id of each key in `KEYS`, and signs nothing |

### Sign with the spare

1. On the Mac: `aim-release sign … --spare ID`, with the id of the key that will seal it. It writes
   `target/parcel/unsigned.json`, which no other key can seal.
2. Take that file to a computer that has nothing to do with the Mac. Build the tool there from GitHub.
3. `aim-release seal unsigned.json channel.json --key SPARE.pem`. It shows what it signs, with the
   checksums of the packages: compare them with the Mac's. The folder of the key needs `chmod 700`,
   the file `chmod 600`.
4. Put `channel.json` into `target/parcel/` on the Mac, then `aim-release publish`.

### Lost, or somebody else may have it

A thief needs a key **and** a way to our players: the place where packages lie, or a certificate for its
address. Take it that they have both. A is the release key below, B the spare, and C a new key that is made with
`keygen` where B lies, or with `key make` on a Mac that nobody else has had.

1. **Close that place first**: take away every token and sign-in that can write there. Until then
   they can put their channel back, and every game that has not yet seen ours takes it.
2. **The release key was stolen, or is lost:** `aim-release sign pause --spare B --mend`, seal with B, `publish`.
   The pause is of our own last version, whatever the server shows. A game that has seen one channel of
   the spare takes none of the release key any more.
3. Then a release that brings C. In its commit `KEYS` are B and C, in this order. Every game out there knows A and
   B only, so **B signs this one too**: `aim-release sign release PACKAGES --spare B`, seal with B, `publish`.
   `sign` refuses C here, for nobody would take it. Until most players have it, there is no second spare.
4. Once they have it, C can sign: `aim-release sign … --spare C`. The first channel of C ends B, and whoever is
   still on a version that knows only A and B then downloads by hand. So don't, as long as B is safe.

**The spare was stolen:** it outranks the release key, so only the spare itself can answer. Steps 1 to 3
are the same. Step 4 is then needed, as soon as most players have the release: it ends the stolen key.

`a_stolen_key_is_replaced_by_the_commands_in_the_docs` goes this whole way with the real program.

If the thief has used up the serials of a stolen spare (`aim-release` says so), games that saw it can't
be reached any more, and neither if **both keys are lost**. Players have to download the game again: say so on
the website.

`aim-release check` on a timer tells us about a foreign channel before players do.

A test holds every list `KEYS` ever had (`a_change_of_keys_loses_no_player_and_brings_no_key_back`):
add the new one to `EVER`. Its order is the rank.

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
- **Tries again** when the change didn't work, for example because a virus scanner held a file. After
  three times it shows a button to the download page; the next version starts afresh. That the player
  opened the game again, or has it open in another account, is no failure and isn't counted.
- **Keeps its working files** (the new version, the way back, a journal) beside the game, on a Mac in
  the player's own folder. It believes a journal only if this account wrote it and nobody else can, and
  reads it back before the first file moves. On Windows this account has to be the only one that may write to the
  folder, by its list of rights, and the helper is started from one place alone.
- **Remembers** the highest serial and key it has seen in `updates/state.json`, and the same once more in
  `state.again.json`. When neither can be read because of the disk, it takes no channel at all; when a new one
  can't be written down, it doesn't take that one, and says so.
- **Keeps room for the way back**: 8 MB from the beginning of an update, so that a disk that fills up meanwhile
  doesn't keep a version that dies.
- **Has a folder for each copy of the game**, `updates/copies/…` in the player's folder, with the program
  that puts a version in place. Two copies share nothing there, and what belongs to a copy that is gone is
  cleared away. If that copy lay on another disk, its folder stays: the disk may only be unplugged, and the
  folder can hold its way back.
- **Opens whatever happens.** When the way back fails, the version that is there opens and says so, with a
  button to the download page. The next start tries the way back once more, unless there is none left or it was tried three times.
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

The remover of the setup program is written once and **never updated**. So it knows nothing itself and
asks the game: `"Instagib Arena.exe" --forget sign-in|all --removing` (`crates/app/src/ship/forget.rs`). It
never removes a folder with what is in it: NSIS follows a link, and a player's own files may lie behind one.
Only `Licences.txt` it takes itself, together with the program: by that file the game knows its folder, and
the player can still stop when something stays.

| Code | |
|---|---|
| 0 | done |
| 3 | the game is open, or a new version is moving in: ask again |
| 5 | files are still there, or the player's folder is a link: what it leads to is the player's to remove |

The remover says each of them. Without a window (`/S`) it goes on and ends with the same code.

On a Mac and on Linux the player throws the app or the folder away; `--forget all` before that takes the rest.
Both `all` and `--removing` also take back that links such as `instagib://join/…` lead to this copy, and leave
those that lead to another one. Both halves of a sign-in go, a half-written one as well. On Linux `--menu-entry add` puts the game among the programs of the desktop, and
`--menu-entry remove` takes it out again. What `xdg-mime` has written into `mimeapps.list` stays: a line that
leads nowhere. Signing out happens on this computer: the session stays valid on the server until it runs out.

## When the setup program runs

It unpacks beside the game, in `.instagib-update\setup`, starts the new program there with `--self-check`, and only
then puts licences, remover and program in their places, each in one step. So whatever stops it, the program that
is there is a whole one. Codes, for those who run it without a window (`/S`):

| Code | |
|---|---|
| 0 | done |
| 3 | the game is open |
| 4 | Windows is older than 10 |
| 6 | the program it brings does not start here: a full disk, a virus scanner, a damaged file. What was there stays |

## Rules for every version from now on

- **`--forget`, its words and its codes keep their meaning**: the remover from the first day calls them.
- **A file that a package has beside the program goes into `aim_update::removal::beside`** (`LINUX` in
  `names.rs`) and stays there, also when later packages no longer have it.
- **The program must run whichever of its other files are there.** While a new version moves in, the
  power can go between two files.
- **A document that older versions can't read says so** by another `version` in it, and is named in
  `DOCUMENTS` (`crates/app/src/ship/mod.rs`; today only `settings.json`). After a way back, such a file is put
  aside and the one from before the update returns. One that older versions can still read stays as it is.
- **`--self-check` and `--finish-update` keep their meaning**: the version before calls the first one.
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
| What goes up is another thing than what the owner said yes to | `aim-release`: `what_was_looked_at_is_what_goes_up`, `nothing_else_is_signed_while_a_question_waits` |
| An app forgets what it has seen, because its disk fails or is full | `a_disk_that_cannot_be_read_is_no_first_start`, `what_a_full_disk_does_not_keep_is_not_taken`, `what_cannot_be_read_or_written_down_is_not_forgotten` |
| A stolen release key, with or without the place where packages lie | `the_spare_key_ends_the_release_key`; `aim-release`: `the_spare_ends_a_stolen_release_key`, `a_stolen_key_is_replaced_by_the_commands_in_the_docs`, `a_key_that_players_do_not_have_yet_signs_nothing` |
| A stolen spare | `aim-release`: `a_stolen_spare_is_answered_with_the_spare` |
| A program in the owner's account wants the key | It isn't to be had: made in the chip, and never outside it. With a yes of the owner's it gets one signature. `aim-release`: `a_key_of_the_chip_signs_channels_and_nothing_else`, `without_the_owner_there_is_no_signature` |
| A signature of one kind of key counts for the other, or in a second form | `a_signature_of_one_kind_is_none_of_the_other`, `a_chips_signature_has_one_form`, `a_key_says_which_kind_it_is` |
| A foreign channel, or another installer, that nobody notices | `aim-release`: `the_check_tells_what_is_out_from_what_we_put_there` |
| The computer that packs puts another program into an installer, which no app checks | `aim-release`: `an_installer_with_another_program_is_none`. A changed part of the setup program itself isn't seen |
| A change of keys that loses players or brings a stolen key back | `a_change_of_keys_loses_no_player_and_brings_no_key_back` |
| A package from another place, or a path that leads out | `a_package_lies_beside_its_channel` |
| A changed, longer or half package | `only_the_signed_file_is_kept`, `a_part_that_was_changed_is_thrown_away`, `what_the_server_swaps_does_not_go_in` |
| The file is changed between check and use | `a_package_that_changes_while_it_is_put_in_place_stays_out` |
| Somebody else's journal beside the app starts their program | `a_journal_starts_no_program_of_somebody_else`, `a_folder_that_others_can_write_to_is_not_believed` |
| A package that writes outside its folder, or two names for one file | `no_name_leads_out_of_the_folder_or_means_two_things`, `two_names_for_one_file_are_none`, `only_files_and_folders_come_out` |
| A package that fills the disk, or a disk that is full | `a_package_that_is_too_much_is_stopped`, `a_full_disk_leaves_the_app_as_it_was`, `a_full_disk_does_not_keep_a_version_that_dies` (`tools/try-small-disk.sh`) |
| A signed package that holds another build | `a_package_that_is_not_what_the_channel_says_never_moves_in` |
| A bad release reaches everybody | With our own server: `a_pause_stops_everybody_and_a_share_only_those_who_did_not_ask`, `the_server_has_the_last_word` |
| A new version that doesn't start | `a_version_that_does_not_run_gives_the_place_back_at_once` and `…_goes_back_later_too` |
| The way back fails too | `a_way_back_that_fails_leaves_an_app_that_opens`, `a_way_back_that_is_gone_leaves_an_app_that_opens`, `a_way_back_that_dies_each_time_leaves_an_app_that_opens`, `a_version_before_that_was_taken_away_comes_back_all_the_same` |
| A disk that forgets whose a file is, so that no way back would be believed | `where_no_journal_would_be_believed_nothing_is_changed` |
| Two copies of the app with one player's folder | `two_copies_of_the_app_keep_apart`, `what_was_kept_for_a_disk_that_is_away_stays` |
| A link where a folder of ours belongs, to a disk of the player's | `what_a_link_leads_to_stays`, `a_folder_that_becomes_a_link_meanwhile_loses_nothing`, `what_a_link_leads_to_is_not_swept`, `what_a_link_leads_to_is_not_tidied`; `instagib`: `what_the_players_folder_leads_to_stays` |
| Removing the app takes what isn't ours, or runs into an update | `engine/update/src/removal/tests.rs`; `instagib`: `ship::forget::tests`; `tools/try-setup.sh` |
| A sign-in stays on the computer after signing out | `ig-desk`: `no_cookie_stays_after_signing_out`; `instagib`: `a_half_written_sign_in_goes_too` |
| The setup program is stopped in the middle, or brings a broken program | `tools/try-setup.sh` |
| A good version is taken for one that hangs, since nobody sees its window | `a_window_that_nobody_can_see_is_no_hang` |
| A version that stays black is taken for one whose window nobody sees | `one_without_a_picture_is_not_one_that_nobody_sees`, `a_version_without_a_picture_goes_back_by_itself`, `a_window_that_is_closed_black_twice_goes_back` |
| The new version takes somebody out of a match | `a_match_that_has_begun_is_not_left`, `nobody_is_taken_out_of_a_match` |
| A crash that hangs keeps the game from being started again | `instagib`: `a_crash_waits_for_nobody`, on Windows and Linux |
| A new version whose updater is broken | `tools/try-release.sh`; `aim-release`: `a_release_needs_a_tried_updater_on_every_system`, `a_program_that_trusts_others_is_none` |
| A virus scanner, or the app itself, holds a file (Windows) | `a_file_that_somebody_has_open_is_waited_for` |
| A slow computer takes a good version for a broken one | `a_version_that_is_slow_to_answer_is_tried_again`, `three_failures_count_for_one_version` |
| Power loss in the middle | The helper ends at each step, at any moment and twice in a row: `no_moment_is_a_bad_one_for_the_power_to_go`, `the_helper_can_end_at_any_moment`, `the_power_goes_again_while_it_mends`. A check of the new version that then never ends: `a_program_that_never_goes_is_no_obstacle`. What a disk had not yet written isn't tried |
| Two copies install at once, or the app is started meanwhile | `of_two_that_close_together_one_puts_it_in_place`, `the_app_can_be_started_again_at_any_moment`, `an_old_app_started_in_the_moment_of_the_change_leaves_the_new_one_its_way_back` |
| Somebody who reopens the app quickly is sent to the download page | `a_player_who_comes_back_quickly_every_time_still_gets_it`, `an_app_that_another_account_has_open_is_changed_later` |
| Settings are lost on the way back | `the_way_back_loses_nothing_that_was_played`, `settings_a_new_version_wrote_do_not_stay_behind_it` |
| A download costs a match its frames | It stops: `a_run_stops_it_and_the_menus_go_on`. The call in each frame takes no lock: `a_frame_of_a_run_waits_for_nothing`. Frames of the real game: `--bench`, by hand |
| Test keys or a test server in a player's app | A release build with the feature `trial` doesn't compile; the pack scripts and `sign` refuse a program that has it |
| A release without a key to follow it, or without the recordings | `aim-release`: `nothing_is_packed_for_players_without_keys_or_recordings`, `without_a_key_and_its_spare_there_is_no_release` |
| A file of the owner's gets into a program with the recordings | `aim-release`: `only_the_recordings_that_the_commit_names_are_packed`, `a_program_takes_no_recording_that_is_not_listed` |
| A release from the wrong commit, or with something in it that no commit has | `aim-release`: `a_package_of_another_commit_is_none`, `a_version_that_is_not_newer_stays_here`, `what_is_packed_comes_from_the_commit`, `a_build_that_failed_leaves_nothing_to_pack` |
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
