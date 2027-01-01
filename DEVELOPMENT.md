## Development

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

After a change in `xtask/`, also run
`cargo clippy -p xtask --all-targets -- -D warnings` and `cargo test -p xtask`.
Leave `--workspace` out: with it, Cargo builds the `image` crate with xtask's
features as well as the app's, and with it the library and every test a
second way beside the first. A checkout that uses both ways compiles
everything twice and keeps both.

Each file straight in `tests/` is linked into a program of its own, at some
80 MB, so most tests are in a few groups that share one: `tests/ui`,
`tests/control`, `tests/transfer`, `tests/core` and `tests/remote`. A new file
there needs a `mod` line in the group's `main.rs`, and its tests go by its
name: `cargo test --test ui chains`. A file stays on its own when its tests
can't share a process, such as `dock_menu.rs`, which needs a Mac's main
thread, and `peek_log.rs` and `transfer_failures.rs`, which read the log.

Tests that need multicast are ignored by default. Run them with
`cargo test discovery -- --ignored`.

Each commit counts the version up, and Cargo builds every version anew beside
the one before, so `target/` grows by about 5 GB with each version that is
tested. `cargo xtask tidy` clears the builds of this project that Cargo's own
records show to be replaced: a newer one was made with other dependencies or
for another version, or they need a crate that no manifest declares any more.
The builds in use stay, so nothing has to be compiled again. The newest build
counts as the one in use, also after you check out an older commit, whose own
builds may then go.
`cargo xtask tidy --all` clears every build of the app, incremental ones
included, and the next build compiles it again. Both keep the compiled
dependencies.

After a change to a `[profile]` section, Cargo builds what the change reaches
anew too, and tidy can't tell the builds from before: their records differ
only in the builds they were made from, as those of `--workspace` and of one
package do, which are both in use. Only `--all` clears them.

Cargo 1.100 and later keeps its records elsewhere, where tidy can't tell the
replaced builds yet: there it clears all of them, as with `--all`, and says so.
In a custom or linked target directory, tidy clears only builds of the app and
leaves some incremental ones alone (without `--all`, every one), because
another workspace may use the same names. It stops if a build folder
such as `debug/deps` is a symbolic link or if something is building or
running from `target/`.

For sessions in Claude Code, a hook in `.claude/settings.json` measures
`target/` after a terminal command, at most every 10 minutes, and above 18 GB
tells Claude about `tidy`. The hook itself clears nothing.

What a coding agent reads stays with it for the rest of its session, and
source it printed was most of what four sessions took in here in a morning.
So look a name up with `grep -n` and read those lines with `sed -n`, rather
than print whole files.

On Linux, building needs a C compiler (`build-essential` on Debian and
Ubuntu), though only to link with, as Apple's tools do on a Mac and the
Visual Studio C++ Build Tools on Windows, whose `rc.exe` also gives the app
its icon. No C goes into the app: TLS uses Graviola, whose assembly rustc
builds, BLAKE3 its `pure` feature, the tours' recordings `opus-pure`, and
pictures the decoders of `image` that are Rust alone. On
Intel and AMD, BLAKE3's build still tries the C compiler on an empty program,
and carries on without one.
`CC=false cargo build` fails when a new dependency needs C, as linking
doesn't read `CC`. `cc` and `ring` are still in `Cargo.lock`, for features
that are off.

Stills of videos come from the system (`src/pictures/still`). On Linux that is
GStreamer, looked up as the app runs. Without it the still's test says so and
passes: for a real run install `gstreamer1.0-plugins-base` and
`gstreamer1.0-plugins-good`.

Computers agree on a connection's keys with X25519MLKEM768 and nothing else
(`src/net/tls.rs`), so a recording of it stays private even from a quantum
computer. Versions from before protocol 6 can't connect, which
`src/net/older.rs` puts into words.

A computer proves who it is with two signatures, ML-DSA-65 and ECDSA P-384,
and both have to be right (`src/identity/keys.rs`), so a forger has to break
both:

- ML-DSA is there because a quantum computer could forge any ECDSA signature.
- P-384 is there because the `ml-dsa` crate has had no independent audit. It
  is P-384 and not P-256 because 256-bit curves are suspected of being weaker
  than thought, even without a quantum computer. As of December 2026, that is
  not confirmed.

They are combined as RFC 10073 does it (MLDSA65-ECDSA-P384-SHA512), whose test
vector `keys_tests.rs` checks. TLS has no number for that yet, so the app uses
one kept for private use, and it sends the public keys without a certificate
around them (RFC 7250). Paired computers know each other by the SHA-384 of
both public keys.

A pairing from before protocol 6 holds the SHA-256 of a P-256 certificate
instead (`Peer::must_pair_again`). That computer gets nothing until it is
paired again, which `src/core/pair_again.rs` and `src/ui/pair_again.rs` put
into words. What it was allowed, its commands and its projects then go on as
they were. The old `cert.der` and `key.der` stay in the identity folder, for a
return to an older version.

Graviola panics on a processor without the instructions it needs, so the app
and the installer look first (`src/processor/needs.rs`). In debug builds,
`GRAVIOLA_CPU_DISABLE_aes=1` stands in for such a processor.

Neither the app nor the tests need a GPU; without one, wgpu draws with Mesa's
software Vulkan driver (`mesa-vulkan-drivers` on Ubuntu).
On X11 without `libxkbcommon-x11`, the app opens a GTK dialog with the
command that installs it instead of its window (`src/missing_library.rs`).
The installer prints the same command: it includes
`src/missing_library/package.rs`, which works the command out, so that file
uses only std and libc. Folder pickers ask the desktop portal through rfd,
or show GTK's own chooser where no portal shows file choosers, as on a plain
Xfce (`src/gtk/folder.rs`). Both load GTK as the app runs (`src/gtk.rs`), so
building needs no GTK.

To run two copies on one computer, give each its own home and open them in
two terminals:

```
PROJECT_TRANSFER_HOME=/tmp/pt-a RUST_LOG=info cargo run
PROJECT_TRANSFER_HOME=/tmp/pt-b RUST_LOG=info cargo run
```

On Windows PowerShell, set the variable first with
`$env:PROJECT_TRANSFER_HOME = "$env:TEMP\pt-a"`. The second copy picks a free
port by itself, and the two find each other within a few seconds. Two copies
with the same home never run side by side: the second brings the first one's
window forward and closes.

A build under development does not start for a coding agent, such as Claude
Code or Codex, unless it names a home this way (`src/agent_start.rs`): the
library's tests have the app's file name in `target/debug/deps`, and a copy
started by mistake for them would open with this computer's own data. A copy
the installer built has no such check.

`tests/behind_nat.rs` runs a copy behind NAT and the copy on its host as two
cores on one computer. The guest listens on IPv6 loopback only, so the host
can reach it only through the connections the guest keeps parked there.
Where there is no `::1`, those tests say they were skipped. To watch the
real thing, run a copy in a container with no published port and one on the
computer it runs on, both with `RUST_LOG=debug`: the guest logs each address
it tries, and the host each connection the guest parks.

In `tests/remote`, `commands.rs` runs remote commands between two cores and
`chains.rs` chains, `chains_elsewhere.rs` and `chains_elsewhere_kept.rs` chains
with commands of other projects, `revoke.rs` takes them back mid-run,
`keep.rs` checks that a kept command's text stays put, and `stall.rs` puts a
wire that can go silent between the two. `tests/pull_files.rs` pulls a
project's files through Pull files between two computers that may neither
push nor pull. The files in
`tests/control` call the control API of one of them over real HTTP. Other
tests start without the API (`ControlPort::Never`), so no test listens on port
47821. To try it by hand, pair two copies as above, tick one of them under
Remote runs in a command of the other, and read the address
and token from `control-api.json` in the first one's home: with both copies
on one computer, the second to start takes another port. `RUST_LOG=info`
logs each request with its path, status and time, never its body or the
token; requests turned away for want of the token show with
`RUST_LOG=debug`. The instructions an assistant gets are
`src/control/help.md`; tests check that their examples have the fields the
API answers with and that their shell lines read the real file. The short
version that Help copies first is `src/control/help_brief.md`. A program reads
single parts of the long one with `?topic=`: `TOPICS` in
`src/control/help.rs` says which heading each word stands for, and a test
fails for a heading that no word leads to. `?brief` on a list and `"brief":
true` in a run, a transfer or a compare give the short answers
(`src/control/brief.rs`).

`project-transfer environment` prints what the built-in command Environment
does. `cargo run -- environment` tries it without a window. Tests ask the real
tools of the computer they run on, so what they check holds with any of them
missing.

Only copies built by `cargo xtask install` look for updates: `build_release`
sets `PROJECT_TRANSFER_INSTALLED`, which the app reads when it is built, so
`cargo run` and the tests never look. Installed copies read `main`'s
`Cargo.toml` through GitHub's API, so a push is on offer as soon as it lands,
where raw.githubusercontent.com would keep the old file for 5 minutes. The
update tests serve a made-up `Cargo.toml` and source archive from a server on
`127.0.0.1` (`src/update/testing.rs`) and install with a stand-in for cargo,
so no test reaches GitHub or builds anything. An installed copy logs each step
of an update with `updates:` in front, and the installer's own output goes to
`update.log` in the log folder. Run without cargo, as an update runs it, the
installer builds with the newest Rust it finds (`xtask/src/toolchain.rs`) and
says which at the top of that log.

The installer closes a running copy with SIGTERM on macOS and Linux, and on
Windows as a click on its close button does. Either way the app first ends the
commands it runs and removes `control-api.json` (`src/core/quit.rs`). Only a
crash or SIGKILL leaves them, and the next start clears the file.

Explorer doesn't notice when the program behind a shortcut is replaced. On
Windows the installer therefore tells it that the app and the shortcuts pinned
to the taskbar changed (`xtask/src/windows/icons.rs`), or a pinned copy would
keep the icon of an older version.

`cargo xtask icon` redraws `assets/icon.png` and `assets/icon.ico`.
`cargo xtask screenshot` redraws the README screenshot,
`assets/images/project-transfer.webp`, from the UI tests' made-up computers
and projects. Run it whenever the main window looks different, and commit the
image. On macOS the session bar leaves space for the system's window
buttons. On Linux and Windows the app draws them at the right, as it does in
the screenshot wherever that is made.

The tours in `src/ui/tour` take positions from the window. `tour::mark`,
where a control is made, says that a step is about it, and a tour leaves out
the steps whose control doesn't show. The guide and the player have a strip
of the window to themselves (`stage.rs`), so they never cover what they
point at.

What a tour says stands in `src/ui/tour/claims` and nowhere else, each
sentence with the claims behind it. A claim (`claim.rs`) is one statement
about the app, in the words of its doc line, and a test of the same name in
`tests/ui/tour_claims` holds it true. That test uses the app as the tour tells
a user to and looks at what follows, over loopback with two copies where a
second computer has a part in it. To change a tour or add a step:

1. Write the sentences in `steps.rs`, each with its claims. A new step also
   needs its control, the name of its recording, a title that its claims bear
   out and a place in a tour in `tours.rs`, which has what Help says of each
   tour too.
2. For what no claim holds yet, add the claim to `claim.rs` and its proof to
   the list in `tests/ui/tour_claims/mod.rs`. Break the app for a moment and
   see the proof fail: one that finds its words elsewhere in the window, such
   as in the strip at the bottom, proves nothing.
3. Mark the control of a new step with `tour::mark`.
4. Record the step anew, as below.

The build ends, and says what to do, for a sentence without a claim, a claim
that no sentence goes by any more and a step that says anything else than its
recording. The UI tests don't build while a claim has no proof.
`cargo test --test ui tour_claims` runs all the proofs.

The highlights play some of these steps as a film (`SCENES` in
`src/ui/tour/highlights.rs`). What each scene shows is drawn in `highlights/art`
from how far its step has come, so a step whose words change may need its
drawing changed too. The app offers them when it starts with a data home that
has no `instance.json`: to see that by hand, set `PROJECT_TRANSFER_HOME` to an
empty folder.

Offer a new tour with `tour::heading` beside a heading, `tour::offer_beside`
in a sheet's row of buttons or `tour::offer`, and add it to
`tests/ui_support/tours.rs`. The tests and the pictures go through that list.
None of the three draws a button while **Show tours** is off in Settings.

The player in `src/narration` uses only the recordings and word timings in
`assets/tours`. A headless window uses the same timing without audio. Tests
never open an audio device: they give the player a stand-in for the speaker.

The recordings are Ogg Opus files, which take a fifth of the room of a WAV and
which `opus-pure`, Rust alone, decodes to the exact sample. The player
hands a system 20 ms at a time (`Feed`), so that a voice told to stop fades
out instead of clicking. A new system's player only passes those pieces on.

The recorder reads the sentences from `src/ui/tour/claims` too, and there is
no other place to give it one. Run `cargo tts setup` once, then
`cargo tts render pull` to record and check a preview of the Pull step. Listen
to `tts/target/tours/pull.wav`, then use `cargo tts install pull` to update
the recording and its word times together. The [narration guide](tts/README.md)
covers pronunciation, pauses, offline use and tests. The Rust recording tool
has its own workspace and lockfile, so it runs also while the app doesn't
build because a step waits for its recording. App builds, installs and updates
do not build the tool or fetch models.

`UI_SHOTS_DIR=<folder> cargo test --test ui screenshots` draws every screen
of the UI tests to PNG files in that folder, and `UI_SHOTS_ONLY=<start>`
keeps those whose names start so. `UI_SHOTS_THEME=<theme>` draws all of them
in one theme. The `t-` ones show each theme on the main
window, a transfer preview, Settings and a sheet
at 1x and 2x (`t-<theme>-<screen>-<density>`). The illustrated themes
also have captures at other densities and text sizes. Compare each theme's
frame time with Dark in a separate release run using
`cargo test --release --test ui frame_time -- --ignored --nocapture`. A
theme whose frames take more than half as long again as Dark's fails it.

`cargo test --release --test core continuous_speed -- --ignored --nocapture`
times how long a save takes to the other computer with a continuous push, or
with `PULL=1` a continuous pull, in projects of 1,000, 10,000 and 50,000 files
(`FILES` names other sizes). `QUIET=60` leaves each on for that many seconds
without a change, to look at what its process costs then, and `OFF=1` stops it
before that, to compare with.

To test by hand without a window, work copies of the app through a folder.
`UI_DRIVE_DIR=<folder> cargo test --test ui drive::serve -- --exact --nocapture`
answers each command file put into `<folder>/in` with a file of the same name
in `<folder>/out`, until one says `quit` (`tests/ui_support/drive`). The
copies are the real app, each over a core of its own on `127.0.0.1`, with the
window laid out and drawn by the UI tests' harness. Nothing shows on the
desktop, takes the pointer, the keyboard or the clipboard, opens a dialog of
the system's or plays a sound, so this is how to test while someone uses the
computer. Each copy keeps its data home, its user's home and its Projects
folder under `<folder>/copies/<name>`, and its control API answers as usual
(`home/control-api.json`). Write a command file as UTF-8 under a new name
each time, as `<name>.tmp`, and rename it to `<name>.txt`. It holds one
command a line, and a line that fails ends its file:

```
start a                    start the copy named a, new or as it was left
stop a                     stop it
wait 2                     every copy goes on for 2 seconds
quit                       stop the driver
a tree                     what a's window holds: roles, names, states, places
a tree note                only what has "note" in its name or role
a value Note text          a field's whole value
a click Save note          click the control so named
a click #2 Restore         the second of them
a click at 300 420         a point, in points from the top left
a double …   a right …     likewise, and "a hover …" moves the pointer there
a press Accept             press it as a screen reader does, with no pointer
a focus Note name          move the keyboard to it as a screen reader does
a focused                  what the keyboard is on
a type one\ntwo            type text into the field the keyboard is on
a paste text               paste text, as it is
a key Cmd+A                a key, with Ctrl, Shift, Alt or Cmd held
a scroll 0 200             turn the wheel: the view goes 200 points down
a drag 300 200 300 320     press at one point and let go at another
a pick /work/seeds         what the next folder or file picker answers
a size 900 600             the window's size in points ("a scale 2" for 2x)
a shot name                save <folder>/shots/name.png
a step 4                   four frames and no more
a until Saved. within 20   wait until something so named shows
a gone Working             wait until nothing is so named
```

A name is a control's accessible name, whole, or failing that a part of it,
and a control comes before a text that reads the same. So `#2` counts what
a click could take: where a control has the name, the texts that `tree`
lists by it don't count, and a click by a name that several have answers
with each one's number. In quotes a name is that very name: `"Pair"` is not
`Pair a computer`. A click by name fails where it
would not reach the control, behind a sheet for one, and `type` and `paste`
fail where no field has the keyboard. Text takes `\n`, `\r`, `\t`, `\\` and
`\u{200b}`. `Cmd` is Ctrl off a Mac. `pick` takes `a | b` for several files,
each path as it is with no escapes, and `nothing` to cancel. `until` and
`gone` wait 10 seconds unless `within` says. A line of `tree` stops a name or
a value at 120 characters and says how long it is; `value` gives a field's
whole. An answer tells what the app copied or opened (`copied:`, `opened:`)
and what each picker was asked. A copy starts no file manager: where the app
would, as for a folder's menu or **Open log folder**, the answer has
`opened:` and the command it would have run. A copy that is stopped and
started again keeps its data and its port. A
copy's clock adds 0.05 seconds a frame and stands still between commands,
and each answer ends with it: a click at a point takes three frames, a click
by name seven, and `step` counts them out to time something, such as the
second a proposal's Accept waits. What only a
real window has still needs one: the system's own keys, clipboard and emoji
panel, the title bar, and what a file manager shows.

`words.txt` lists every word in the files git tracks, one per line, and
`word-changes.txt` lists the words added (`+word`) or removed (`-word`) since
the last push: by the commit it is in and by each one before it that no
remote has. A word that one commit adds and a later one removes is listed as
both, because a push publishes both commits. A word that mixes cases, such as
`ActivityKind` or `macOS` (not `TLS`), is a phrase: `phrases.txt` lists it as
written, `words.txt` lists its parts (`activity` and `kind`), and
`phrase-changes.txt` shows the phrases added or removed since the last push. A
key or other random-looking phrase adds no parts. An IP address, such as
`10.0.0.5` or `fe80::1`, is a phrase too and adds no parts, so a new one shows
in `phrase-changes.txt`. A word that is also a phrase in lower case, such as
`coolthings` next to `CoolThings`, is listed only as the phrase. Binary files,
`Cargo.lock` and the lists themselves are left out.

The pre-commit hook refreshes the lists. It reads what is staged and the files
of each unpushed commit, so before a push the last commit's two short files
show every new and dropped term. They don't where that commit was made by a
revert, a cherry-pick, a rebase or a merge without conflicts, for which git
runs no such hook, or by `git commit --amend`, whose hook still counts the
commit it replaces. Then run `cargo xtask words` and add the result with
`git commit --amend --no-edit --no-verify`. In a clone that knows no remote,
nothing says what was pushed, and each commit lists only its own changes.
