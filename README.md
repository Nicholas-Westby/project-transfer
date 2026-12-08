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
  value each time it runs.
- On a Mac, right-click the Dock icon to repeat the last transfer.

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
