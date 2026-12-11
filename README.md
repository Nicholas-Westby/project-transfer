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
- Choose a theme from the previews in Settings. Dark is the default.
  Light and High contrast keep things simple too. Match system follows
  the computer between Dark and Light. The illustrated themes are Future
  neon, Legal pad, Blueprint, Green screen, Chalkboard, Cartoon, Whiteboard,
  Anime, Denim, Nature and Bubbles. Bubbles, Denim and Future neon use
  still highlights and shadows to give buttons depth. The app keeps the
  drawings to reuse across frames. Nothing in a theme moves on its own.
  Text stands out at least 4.5:1 against its background, including the
  artwork. Outlines, focus rings and marks meet 3:1, and no state relies
  on colour alone.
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
- A computer takes in one transfer of a project at a time. A push that
  arrives while it pulls the same project, or a pull it starts while a push
  of that project arrives, doesn't start, and says which transfer is under
  way.
- To put a folder somewhere else on the other computer, use the folder's
  **…** menu.
- **Add command** saves a command, such as `make deps`, to run in the project
  with one click. An optional description says what it is for. It can take
  several lines, which run as one script. It can be shared with other
  projects, and a variable such as `$INPUT_RELEASE_NOTES` in it asks for a
  value each time it runs. Each such input can be held to a type, such as a
  whole number or a date: see Input types. It can also run for another
  computer that asks for it: see Remote commands. Its **Built-in commands**
  tab has **Pull files**, which lets chosen computers copy the project's
  files: see Pull files.
- On a Mac, right-click the Dock icon to repeat the last transfer.

### Keyboard, screen readers and text size

- Everything works from the keyboard. Tab and Shift-Tab move through the
  controls in the order they read; Space or Enter presses a button, ticks a
  box or opens a menu; Escape closes a menu, or a sheet with no work under
  way, and puts the keyboard back where it was. In a group of choices, such
  as the themes or the text sizes in Settings, the arrow keys move from one
  to another and stop at the group's edge; Tab leaves it. The arrow keys,
  Page Up, Page Down, Home and End scroll a list. In a transfer's preview,
  Up and Down move through the lines, Space ticks or unticks one and Enter
  opens its file. Alt and Up or Down (Option on a Mac) moves a project in
  the list.
- A screen reader hears every control by name and kind. Buttons that repeat
  on every row are named after their row, such as "Edit Fetch
  dependencies". Sheets are dialogs named by their title, with headings. It
  is told without asking the latest activity line, an error under a field
  and when a pairing request has less than 30 seconds left.
- A pairing request waits 2 minutes for an answer, and the sheet counts
  down; **More time** adds 2 minutes, as often as you need. An older copy
  of the app on the other computer still stops after 2 minutes.
- Settings sets the text size (100 to 200 percent), and Ctrl with + or -
  (Cmd on a Mac) changes it; the window keeps the size you leave it at.
- Names in other scripts, such as Japanese, Arabic or Hindi, show in a font
  the system has.

## Input types

A command's input (`$INPUT_…`) takes any text unless you give it a type. With
a type, a value that doesn't fit stops the run before anything starts,
whether the command is run from this window, by another computer or through
the control API.

In a command's editor, each input is listed under **Asks when it runs** with
its type next to it. Choose another from the menu, and what fits it and what
doesn't shows under it. Whoever runs the command sees what to type under
each box, and what is wrong with a value that doesn't fit.

| Type | Takes | Fits | Doesn't fit |
| --- | --- | --- | --- |
| Any text | Anything, also nothing or several lines | `Fix the login page` | |
| One line of text | Text on one line, not empty and not only spaces | `v2.4 (beta)` | an empty value |
| Whole number | Digits, with a minus sign in front below zero and no zero in front that it doesn't need | `42`, `-7` | `4.5`, `1,000`, `007`, `ten` |
| Number | A whole number, or one with a point before its decimals | `3.14`, `-0.5` | `1,5`, `1e3`, `01.5` |
| True or false | `true` or `false`, chosen with a click | `true`, `false` | `yes`, `1` |
| Date | A day of the calendar as YYYY-MM-DD | `2026-03-09` | `09/03/2026`, `2026-02-30` |
| Email address | One plain address | `ada@example.com` | `Ada <ada@example.com>`, `-rf@example.com` |
| Web address | A link that starts with `http://` or `https://` | `https://example.com/docs?page=2` | `example.com`, `ftp://example.com` |
| Simple name | Letters, digits, dots, dashes and underscores | `release-2.4` | `my branch`, `$(whoami)` |
| Path in the project folder | A file or folder under the folder the command runs in | `data/report.csv` | `../secrets.txt`, `/etc/hosts`, `~/notes.txt`, `--force` |
| JSON | One JSON value | `{"name": "Ada"}` | `{name: "Ada"}` |
| File | One file, chosen with a button, or given by its full path | `/home/me/notes/pr.md`, `C:\Users\me\pr.md` | `pr.md`, `~/notes/pr.md`, an empty value |
| Files | Any number of files, chosen with a button, or given by their full paths | `/home/me/shots/login.png` | `shots/login.png`, `~/shots/login.png` |

A path can't start at the top of a disk or at a home folder, step out of a
folder with `..`, or pass through a link that leads out of the project
folder. It can't start with a dash, which a command could take for an
option (write `./-x` for a file called `-x`), and no name in it ends with a
dot or a space, which Windows leaves off. The computer that runs the command
follows it on its own disk as the run starts: the check can't see what
changes in the folder after that. The file or folder doesn't have to be
there yet.

The types are stricter than the wider world on purpose, so that a value that
fits is one a script can use as it is. A whole number has no zero in front,
because a shell's arithmetic reads `010` as eight. One line of text has
nothing in it that ends a line for some program, and no control characters.

When none of these fits, make a type of your own in **Settings**, under
**Input types**. It has a name, a pattern (a regular expression) that the
whole of a value has to fit, and at least one value that fits, which whoever
fills the input in gets to see. Three ticks settle what a pattern alone
leaves open. Each is off until you tick it:

- **Ignore upper and lower case**. Off, `a` in the pattern takes `a` and not
  `A`.
- **Allow several lines**. Off, a value with more than one line doesn't fit.
  On, each line has to fit the pattern on its own.
- **Allow an empty value**. Off, an empty value doesn't fit, whatever the
  pattern. On, it fits, whatever the pattern.

The editor says at once when the pattern can't be read or a listed value
disagrees with it, and **Try a value** shows whether any other value fits.
In a pattern, `\d`, `\w` and `\s` stand for the plain digits, letters and
spaces of English only. With **Ignore upper and lower case** ticked, letters
of every language match in either case, and by Unicode's pairing `k` then
also takes the Kelvin sign and `s` the long s. Set case with the tick, not
with `(?i)` in the pattern.

A command carries the types its inputs use, so they travel with it and are
checked the same way on every computer. A type you change in Settings
changes in every command on this computer that uses it, and one you remove
stays in the commands that use it until you choose another type for them.
The computer that runs a command always checks the values itself, so a value
another computer or a program sends is held to the type as well. A command
with a type from a newer version of Project Transfer doesn't run on a
computer whose version can't read that type, and says to update it there.

Two things stop a command whatever values it is given, and it says so when
you run it. At most 64 of a command's inputs can have a type. And on
Windows, where PowerShell reads `$env:INPUT_COUNT` and `$env:INPUT_Count` as
one variable, an input with a type has to be written the same way each time.

### Files

An input of the type **File** or **Files** takes files instead of text. When
the command runs, its sheet has a button that opens the system's file
picker: **Choose a file…** for a File, and **Add files…** for Files, which
adds more each time. The files chosen are listed with their sizes, and
**Remove** takes one off the list.

The command never gets your files themselves. Project Transfer copies them
into a folder of the run's own, in its data folder on the computer that runs
the command, and the input holds a path there: the copy's, for a File, and
for Files the folder's, which holds the copies under their own names. The
folder is removed when the command ends, however it ends, so a command that
keeps the files copies them somewhere itself, such as
`cp -R "$INPUT_SHOTS"/. docs/shots/`. Put the input in double quotes, as
here: the path has spaces in it on every system.

This is how a remote command takes what another computer made. An AI
assistant in a sandbox, say, writes a pull request's description and takes
screenshots, and a command on the host that is signed in to GitHub opens
the pull request with them.

- The copies travel with the run, or for a command on this computer are
  copied into its folder first, and the run says how far they've got until
  the command starts. **Stop** then stops them, the command never starts,
  and what came is removed.
- Don't change a file until the command has started: one that changes on the
  way stops the run before the command starts.
- A run takes at most 100 files and 1 GB in all. The computer that runs the
  command keeps at most 4 GB of files for runs at once, and leaves 1 GB of its
  disk free. It gives up on files that come slower than 100 KB a second.
- A folder can't be chosen: choose the files in it.
- Each copy keeps its file's name, so the name has to be one the computer
  that runs the command can use. A name can't start with a dash or a dot, as
  a hidden file's does: a command could take the one for an option, and
  copy the other along unseen. On Windows that also rules out a name such as
  `con.txt`, one with `:` in it and one that ends with a dot or a space. Two
  files of one input need names of their own, and on a Mac or Windows
  `Login.png` and `login.png` are the same name. Where two have the same
  name, the list says which folder each is in.
- All of that is checked when you choose the files, before any of them
  travels, and again by the computer that runs the command. That computer
  also checks what only it can tell: on Windows, that a copy's path there
  comes to at most 259 characters, which many programs need.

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
  another computer sends changes who may run it, or changes the command
  unless you accept a change it proposes (see Proposed commands). Its row
  says who it runs for, and the output of a run says who asked.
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
  (`$INPUT_…`), and files for an input that takes them (see Files). It can't
  send a command of its own or change one, only propose them: only the text
  saved or accepted on the other computer runs, in that project's primary
  folder there. A value that doesn't fit its input's type (see Input types)
  is refused there before anything runs.
- Runs of one command take turns. One that waits for another to end says it
  is waiting to start.
- A command runs for other computers or is shared with other projects, not
  both, since any computer can change a shared command.
- A computer that may push can change the project's files, and with them
  what a command that uses those files does. For a command that has to do
  exactly what you saved, tick only computers that may not push. The app
  says so where you tick one that may. No other computer can move the folder
  such a command runs in, or choose it: while that folder has no place on
  this computer, only you give it one, under **Folders**.

### Pull files

**Pull files** is a command the app has built in. Added to a project, it lets
the computers you tick copy that project's files from this computer to
themselves whenever they ask, whatever else they may do here. Use it where
a computer should be able to fetch one project's files and nothing more: a
sandbox, say, that needs what a command on the host just downloaded.

- On the computer that has the files, choose **Add command**, then
  **Built-in commands**, tick the computers under **May pull** and choose
  **Add Pull files**. Its row says who may pull, and its **Edit** changes
  that. It runs nothing and has no text to edit. Like every remote command
  it stays on the computer that keeps it.
- A ticked computer can copy every file in the project's folders, also the
  ones this computer's ignore list leaves out. It gets none of the project's
  commands, no leave to push, and nothing outside those folders.
- While a project has it, only you choose where the project's folders are on
  this computer. No other computer can add a folder to the project or move
  one, even one that may push. A folder you take in from another computer,
  by a pull or **Sync details**, waits without a place until you choose one
  under **Folders**. The sheet that sets who may pull lists the folders it
  covers, by where they are.
- On a ticked computer, **▶ Pull files** shows with the project's commands
  and in the list of the other computer's commands, and the project's own
  **Pull** button works too. Each opens the usual preview of a pull. A
  project that isn't on that computer yet can be pulled the same way, and
  **Select** pulls several together when each of them has it.
- A program on a ticked computer pulls through the control API, as it runs
  any remote command. Nobody looks such a pull over first, and it is the
  whole pull all the same, as if every line of its preview were ticked: that
  computer's copy ends up like this one's. What that computer changed or
  made since the last transfer is replaced or removed too, and so are
  commits made there in a repository's `.git` folder. None of it is kept
  anywhere. The answer names what was removed, a folder that could only be
  removed in part, what was replaced or removed with no record that this
  computer ever had it, what the ignore list kept out, and where the files
  are. A project or folder new to that computer goes under its Projects
  folder, and a folder of that name already there, in no project, becomes
  the project's. The pull shows in the window while it runs, where it can
  be cancelled.

### Proposed commands

A paired computer can propose commands to this one: new remote commands for
its projects, or changes to the ones this computer runs for it. A program on
that computer proposes them through its control API (`POST /v1/proposals`),
one to ten at a time, each with a short note on what it is for or what it
changed. Nothing changes here until you accept.

- A proposal opens a sheet, with a short chime of its own. It shows each
  command in full: its project, name, description, text, inputs with their
  types and the rule of each, the folder it would run in and the computers
  it would run for. For a change it shows each part before and after, with
  the lines of the text marked **Removed** and **Added**, and a new
  command's lines numbered, so a line that wraps can't pass for two. The
  note and the description are in frames marked as the other computer's
  words. Nothing in the text hides: three or more empty lines, twenty or
  more spaces, forty or more of one character and marks stacked past two
  on a letter show as how many there are, such as ‹14,998 empty lines›,
  and a character that shows nothing as its code, such as ‹U+200B›. So
  does a character in a command that could pass for ASCII, such as a
  curly quote, which a shell doesn't take for a quote. A screen reader
  says each is a marker. Names and notes can't hold such characters or
  stacked marks, and a name that reads like one the project has, such as
  one with a Cyrillic е for an e or that differs only in case, spaces or
  accents, is turned away.
- Accept or reject each item, or all of them at once, and add a reply if you
  like: the program reads it with what you decided. **Accept all** comes
  after the last item, so it is reached only past every one. An Accept
  takes no click or key for a second after what it accepts shows or
  changes, or the window comes to the front. **Decide later**, or Escape,
  puts the proposal off, and **Review proposed commands** at the bottom of
  the window brings it back. A proposal that comes while another sheet is
  open waits until you close it, and says so. One that the other computer
  takes back while it shows says so, and the next one shows only once you
  go on. If it took it back just before your decision reached it, the
  sheet says nothing you decided was saved.
- An input type you made goes in as Settings have it when you accept. If you
  change it while the proposal shows, the sheet shows it anew; if you
  delete it, the item can only be rejected.
- A new command you accept runs for the computer that proposed it alone, and
  stays on this computer like every remote command. A change you accept
  keeps who may run the command, and the sheet says when it runs for other
  computers too. A proposal never changes who may run a command or the
  folder it runs in, and what runs is the text you accepted.
- A proposal can also ask for **Pull files** for a project, for that computer
  alone. The sheet says what that gives it.
- Each computer that proposes gets one proposal at a time, and at most ten
  an hour, so a program that goes wrong can't fill the window. A waiting
  proposal is still there after a restart. Unpairing a computer drops what
  it proposed.
- **Let paired computers propose commands**, in Settings, turns proposals
  off, the waiting ones too: the program is told so. **Mute all sounds**
  silences the chime and every other sound the app makes.
- The computer that proposed asks how it went, as this one never calls it
  back, and its window says when you decide. `GET /v1/proposals/<id>` tells
  the program, with your reply.

### Control API

Other programs on a computer, such as scripts and AI assistants, can use the
remote commands offered to it through a small HTTP API. It lists them with
their names, descriptions and text, and with what each input takes and
values that fit it. It runs one, unless a value doesn't fit its input's
type, and returns its exit code and what it printed, as it printed it. An
input that takes files is given their full paths on this computer, and the
files go with the run, as from the window. Where
another computer offers **Pull files**, it pulls that project's files to
this computer the same way, and returns what came and where it is. Where
another computer lets this one push or pull, it pushes a project there or
pulls one from there, and lists which projects can go which way. It can
compare a project's two copies first, and list the files each computer
changed since their last transfer, reading both and changing neither. A
transfer is the whole transfer, with no preview first: the project's
folders on the computer it goes to end up like the ones it comes from, and
what it replaces or removes there is gone for good. The list says where
each project's folders are on this computer, and the answer says where they
went and what was replaced or removed. **Let programs push and pull
projects**, under the control API in Settings, turns all of these transfers
and compares off, **Pull files** included, and stops a transfer under way.

```
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/commands"
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/run" \
  -d '{"command": "API token"}'
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/run" \
  -d '{"command": "Open a pull request", "inputs": {"body": "/home/me/pr/body.md",
       "shots": ["/home/me/pr/login.png", "/home/me/pr/home.png"]}}'
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/run" \
  -d '{"command": "Pull files", "project": "garden-planner"}'
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/projects"
printf 'Authorization: Bearer %s' "$TOKEN" | curl -s -H @- "$URL/v1/transfer" \
  -d '{"direction": "push", "project": "garden-planner", "computer": "Desktop"}'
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
