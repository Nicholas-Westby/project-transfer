## Development

```
cargo fmt --check
cargo clippy --all-targets --workspace -- -D warnings
cargo test --workspace
```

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
tested. `cargo xtask tidy` clears this project's own old builds, incremental
ones included, and keeps the compiled dependencies. In a custom or linked
target directory, it leaves the incremental builds of renamed tests alone
because another workspace may use the same names. It clears nothing while
something is building or running from `target/`. For sessions in Claude Code, a
hook in `.claude/settings.json` measures `target/` after a terminal command,
at most every 10 minutes, and above 18 GB tells Claude about `tidy`. The hook
itself clears nothing.

On Linux, building needs a C compiler (`build-essential` on Debian and
Ubuntu). Neither the app nor the tests need a GPU; without one, wgpu draws
with Mesa's software Vulkan driver (`mesa-vulkan-drivers` on Ubuntu).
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

`tests/behind_nat.rs` runs a copy behind NAT and the copy on its host as two
cores on one computer. The guest listens on IPv6 loopback only, so the host
can reach it only through the connections the guest keeps parked there.
Where there is no `::1`, those tests say they were skipped. To watch the
real thing, run a copy in a container with no published port and one on the
computer it runs on, both with `RUST_LOG=debug`: the guest logs each address
it tries, and the host each connection the guest parks.

In `tests/remote`, `commands.rs` runs remote commands between two cores,
`revoke.rs` takes them back mid-run, `keep.rs` checks that a kept command's
text stays put, and `stall.rs` puts a wire that can go silent between the
two. `tests/pull_files.rs` pulls a project's files through Pull files between
two computers that may neither push nor pull. The files in `tests/control`
call the control API of one of them over real HTTP. Other tests start without
the API (`ControlPort::Never`), so no test listens on port 47821. To try it by hand, pair two copies as above, tick
one of them under Remote runs in a command of the other, and read the address
and token from `control-api.json` in the first one's home: with both copies
on one computer, the second to start takes another port. `RUST_LOG=info`
logs each request with its path, status and time, never its body or the
token; requests turned away for want of the token show with
`RUST_LOG=debug`. The instructions an assistant gets are
`src/control/help.md`; tests check that their examples have the fields the
API answers with and that their shell lines read the real file.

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

`cargo xtask icon` redraws `assets/icon.png` and `assets/icon.ico`.
`cargo xtask screenshot` redraws the README screenshot,
`assets/images/project-transfer.webp`, from the UI tests' made-up computers
and projects. Run it whenever the main window looks different, and commit the
image. Render it on a Mac: elsewhere the computer's name is followed by "this
PC" or "this computer" instead of "this Mac".

`UI_SHOTS_DIR=<folder> cargo test --test ui screenshots` draws every screen
of the UI tests to PNG files in that folder, and `UI_SHOTS_ONLY=<start>`
keeps those whose names start so. The `t-` ones show each theme on the main
window, a transfer preview, Settings and a sheet
at 1x and 2x (`t-<theme>-<screen>-<density>`). The illustrated themes
also have captures at other densities and text sizes. Compare each theme's
frame time with Dark in a separate release run using
`cargo test --release --test ui frame_time -- --ignored --nocapture`. A
theme whose frames take more than half as long again as Dark's fails it.

`words.txt` lists every word in the files git tracks, one per line, and
`word-changes.txt` lists the words a commit added (`+word`) or removed
(`-word`). A word that mixes cases, such as `ActivityKind` or `macOS` (not
`TLS`), is a phrase: `phrases.txt` lists it as written, `words.txt` lists
its parts (`activity` and `kind`), and `phrase-changes.txt` shows the
phrases a commit added or removed. A key or other random-looking phrase
adds no parts. An IP address, such as `10.0.0.5` or `fe80::1`, is a phrase
too and adds no parts, so a commit that adds one shows it in
`phrase-changes.txt`. A word that is also a phrase in lower case, such as
`coolthings` next to `CoolThings`, is listed only as the phrase. The
pre-commit hook refreshes the lists, reading what is staged, so a commit's
diff shows its new and dropped terms in two short files. Run
`cargo xtask words` to refresh them by hand. Binary files, `Cargo.lock` and
the lists themselves are left out.
