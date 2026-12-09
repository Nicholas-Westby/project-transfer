# Project Transfer

Project Transfer is a desktop app for macOS, Windows and Linux that copies
project folders between your computers on the same local network. Open it on two
computers, pair them once, and from then on push, pull or sync a project
with one button. The app finds the other computer by itself, talks to it
over its own encrypted connection, and shows you every change before it
writes anything.

![Project Transfer main window](assets/images/project-transfer.webp)

## Install

You need Rust (stable) to build it. Clone the repository without its
history, which the install doesn't need:

```
git clone --depth 1 https://github.com/Nicholas-Westby/project-transfer.git
cd project-transfer
```

Then run the helper for your system:

| System  | Command                         |
| ------- | ------------------------------- |
| macOS   | `./install`                     |
| Windows | `.\install.ps1` (in PowerShell) |
| Linux   | `./install`                     |

Each runs `cargo xtask install`, which you can also run yourself. If Rust is
missing, they offer to install it with [rustup](https://rustup.rs) first. If
Windows says running scripts is disabled, run
`powershell -ExecutionPolicy Bypass -File .\install.ps1` instead. Linux also
needs a C compiler to build: install `build-essential` (Debian, Ubuntu) or
`gcc` (Fedora) first.

The installer builds a release binary and installs it:

| System  | What it does                                                                                                                                                                                                                                                    |
|---------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| macOS   | Builds `Project Transfer.app`, signs it ad hoc and installs it in `/Applications`, or in `~/Applications` when `/Applications` is not writable. A running copy is quit first. The old copy is kept aside until the new one is in place.                         |
| Windows | Copies `Project Transfer.exe` to `%LOCALAPPDATA%\Programs\Project Transfer` and adds a Start menu shortcut. A running copy is closed first.                                                                                                                     |
| Linux   | Copies `project-transfer` to `~/.local/bin` and adds icons and a launcher under `~/.local/share`, so it shows up in the app menu; no root needed. A running copy is closed first. As root, `./install --all-users` installs it under `/usr/local` for everyone. |

To install somewhere else, pass a folder, as in
`./install --dest ~/Desktop/test-install`; on Linux that moves only the
binary, which the launcher then opens. The installed app does not need the
source checkout. Settings and paired computers are kept when you reinstall.
On Linux, folders are chosen in the desktop portal's file chooser
(`xdg-desktop-portal`, which GNOME and KDE bring), in GTK 3's where no
portal offers one, as on a plain Xfce, or in `zenity`'s; without any of
them, the folder picker never opens. On X11, the window also needs
`libxkbcommon-x11`, which Xfce doesn't bring. Without it, the installer
prints the command that installs it, and opening the app shows the same
command.

### Updates

An installed copy looks for a newer version on GitHub a few seconds after it
starts, and again when you click **Check for updates** in Settings. When it
finds one, an **Update to v…** button shows next to the version at the top.
Updating downloads the newer source, builds it with the same installer, then
closes the app and opens the new version. The build takes a few minutes, and
the app keeps working meanwhile. If the update fails, Settings says why, and
the installer's output is in `update.log` in the log folder.

Updating needs what installing needs: Rust, plus Apple's command line tools
(`xcode-select --install`) on macOS or a C compiler on Linux. Without them,
or when the app is in a folder you can't change, such as an install for all
users, Settings says what is missing and the app doesn't look for updates.
Where there is more than one Rust, such as rustup's and Homebrew's, an update
builds with the newest. A copy you run from the source folder with
`cargo run` never updates itself.

## Using it

- **Sync** pushes or pulls, whichever way has newer changes, and its preview
  says why.
- Star a project with the ☆ at its top to learn when it needs a transfer.
  The app compares starred projects with the chosen computer every 15
  minutes, when its window comes forward and after each transfer. The list
  marks each one: ✓ when both copies match, ↓3 for three files changed on
  the other computer, ↑2 for two changed on this one. A line above the
  project's transfer buttons says which way to go and when the next check
  is. **Check now** compares it at once, and ↻ next to **Projects**
  compares them all. A check reads
  file sizes and times, and the contents of files that differ only in
  time, and changes nothing. Settings turns checks off or changes how often
  they run.
- Drag a project up or down the list to put it where you want it. **Sort**
  above the list orders the projects by hand, as added, alphabetically or
  by their latest transfer.
- Settings sets how wide the project list is: small, medium, wide enough
  for every name, or resizable. A resizable list's right edge can be
  dragged, or reached with Tab and moved with the arrow keys, and a
  double-click or Enter on it fits the names.
- To push, pull or sync several projects at once, such as back onto a
  computer you set up again, click **Select** above the project list and
  tick them, or Ctrl-click (Cmd-click on a Mac) or Shift-click them. One
  preview shows them all before anything moves.
- Click a file in a transfer's preview to see it next to the other
  computer's copy.
- Untick a line in a transfer's preview to leave that file or folder as it
  is this time, such as a note you are still editing on the other computer.
  Lines that would replace or remove something newer on the receiving
  computer start unticked. Newer means only that copy changed since the last
  transfer between the two computers or, when that doesn't settle it, that
  it was saved later.
- To put a folder somewhere else on the other computer, use the folder's
  **…** menu.
- **Add command** saves a command, such as `make deps`, to run in the project
  with one click. An optional description says what it is for. It can take
  several lines, which run as one script. It can be shared with other
  projects, and a variable such as `$INPUT_RELEASE_NOTES` in it asks for a
  value each time it runs. It can also run for another computer that asks
  for it: see Remote commands.
- On a Mac, right-click the Dock icon to repeat the last transfer.

## Remote commands

A command can run for another computer: that computer starts it, it runs on
the computer that keeps it, and what it prints goes back. Use it for what
only one computer can do, such as printing a token for an API that only that
computer is signed in to. Running one needs no permission to push or pull,
so a computer that may change nothing can still be given a few safe things
to ask for.

- On the computer that runs the command, add or edit it and tick the paired
  computers under **Remote runs**. A ticked computer can then run it whenever
  it asks, and so can a program on it that uses its control API. From then on
  the command stays on the computer that keeps it: transfers no longer send
  it, the next one deletes the copies other computers have, and nothing
  another computer sends changes it or who may run it. Its row says who it
  runs for, and the output of a run says who asked.
- It stays there when you untick every computer, or unpair them, so a command
  that holds something private never leaves by itself. To have it travel with
  its project again, untick **Keep it on this computer** in its editor.
  Deleting it sends none of its text either.
- On a ticked computer, choose the other one at the top of the window. The
  command shows with its project's commands, marked **Runs on** and the
  computer's name, with nothing to edit or delete. A link next to the
  computer's name, such as **2 remote commands**, lists them all, including
  those of projects that aren't on this computer. The computer's menu has
  the same list.
- The asking computer chooses a command and gives values for its inputs
  (`$INPUT_…`). It can't send a command of its own or change one: only the
  text saved on the other computer runs, in that project's primary folder
  there.
- Runs of one command take turns. One that waits for another to end says it
  is waiting to start.
- A command runs for other computers or is shared with other projects, not
  both, since any computer can change a shared command.
- A computer that may push can change the project's files, and with them
  what a command that uses those files does. For a command that has to do
  exactly what you saved, tick only computers that may not push. The app
  says so where you tick one that may. No other computer can move the folder
  such a command runs in.

### Control API

Other programs on a computer, such as scripts and AI assistants, can use the
remote commands offered to it through a small HTTP API. It lists them with
their names, descriptions and text, runs one, and returns its exit code and
what it printed, as it printed it:

```
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/commands"
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/run" \
  -d '{"command": "API token"}'
```

`$URL` and `$TOKEN` are the API's address and token. Both are in
`control-api.json`, a file only you can read, which is there while the API
answers. The token is a new one each time the app starts, so programs read
the file rather than keep it, and hand the token to curl as above rather
than on a command line, which other users of the computer can see.

**Help**, the ? at the top of the window, has instructions to copy for an AI
assistant, and `GET /v1/help` returns the same text. They say where the file
is and how to read it. The API listens on this computer only (`127.0.0.1`,
port 47821 or another free port if that one is taken). Apart from that
help, it answers only a program that sends the token, and never a web page.
Settings turns it off.

## Ignore list

Some folders are regenerated by tools and are not worth copying. By default
the app skips `node_modules`, `bin`, `obj`, `packages`, `dist`, `.build`,
`target`, `.vs`, `.idea`, `__pycache__`, `.pytest_cache`, `.gradle`, `.next`,
`.nuxt`, `.cache`, `.DS_Store` and `Thumbs.db`.

To leave out more, point at a file in a transfer's preview and choose
**Ignore…**. In Settings you can also untick defaults and add ignore and
**always include** patterns, written like `.gitignore` lines. The list of the
computer that starts a transfer applies to both sides.

## Local network only

The app only talks to computers on your local network, apart from asking
GitHub for updates (see below). Discovery uses mDNS,
which cannot leave the network, and the app refuses any address that is not a
private one (such as `192.168.x.x`, `10.x.x.x` or `172.16.x.x` to
`172.31.x.x`). Connections are encrypted with TLS. The app listens on TCP
port 47820, or on another free port if that one is taken; if a firewall asks,
allow it on private networks. A Linux firewall such as ufw doesn't ask: allow
TCP port 47820, and UDP port 5353 for discovery.

If your network blocks discovery, use **Add by address** with the address
shown in the other computer's Settings.

A copy in a container or a virtual machine behind NAT and the copy on the
computer it runs on find each other by themselves, within a few seconds. The
guest looks for its host where Docker Desktop, Podman, Lima, QEMU and
VirtualBox put it, and keeps a connection open there for the host to call it
back through. Pair them from either side. Computers paired with the host list
the guest through it, and can pair with it too. There's no need to forward a
port or to add either one by address, though both still work.

Updates are the one exception. An installed copy asks GitHub whether there
is a newer version, a few seconds after it starts and when you click **Check
for updates**, and downloads that version from GitHub when you update. It
sends nothing about your projects or computers.
