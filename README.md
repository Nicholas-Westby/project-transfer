# Project Transfer

Mirror project folders between macOS, Windows and Linux computers on your
local network. Pair once, then preview a push, pull or sync over an encrypted
connection.

![Project Transfer main window](assets/images/project-transfer.webp)

## Install

```sh
git clone --depth 1 https://github.com/Nicholas-Westby/project-transfer.git
cd project-transfer
```

| System | Run | Build requirements |
| --- | --- | --- |
| macOS | `./install` | Apple command line tools (`xcode-select --install`) |
| Windows | `powershell -ExecutionPolicy Bypass -File .\install.ps1` | Visual Studio C++ Build Tools |
| Linux | `./install` | A C compiler, such as GCC |

The installers offer to install Rust if needed. Installed copies check
GitHub for updates and build them locally. Keep the build tools installed.

Pass `--dest <folder>` to install a separate copy. Installing or updating
one copy leaves other copies running. On Windows and Linux, a menu shortcut
that still opens another copy stays with it.

The installer checks that your processor supports the instructions used
for encryption. On 64-bit Intel and AMD processors, it checks for AES,
PCLMULQDQ, BMI1, ADX, AVX and AVX2. On 64-bit ARM processors, including
Apple silicon, it checks for NEON, AES, PMULL and SHA-2. If you use a
virtual machine, make sure it exposes those instructions to the guest.

## Transfer a project

For a guided introduction, choose **Tour** beside **New project**,
**Folders** or **Commands**, or below the transfer buttons. Computers,
Settings, Scratchpad, **Add command** and a transfer's preview have one at
the bottom, and **Help → Tours** lists all nine. The guide points at each
control as it talks about it. It presses nothing, runs no commands and
changes none of your files.

The first time you open Project Transfer, **Watch highlights** plays a
short narrated video. You can skip it and watch it later: it is at the top
of **Help → Tours** and under **Settings → Advanced → Tours**. The app
draws each scene as it plays and uses the tours' recorded voices and
captions. You can watch before pairing a computer or setting up a project.

Tours work offline. Read along as each word lights up. **Mute** turns off
the voice, and **Options** sets the speed, a pause after each step and
reduced motion. Use **Previous**, **Next** or **Replay step** to revisit a
point. Leaving the window pauses the tour. **End tour** or Escape takes you
back to your work. To hide the **Tour** buttons and the list in Help, untick
**Show tours** under **Settings → Advanced**.

1. Open the app on both computers. Choose the other computer and pair it.
   If it isn't listed, choose **Pair another computer…** and add it by the
   address that **Settings** shows on that computer.
2. Choose **New project** and pick a folder. Add more folders if needed.
   Projects can share the same folder. Changes and deletions affect every
   project using it.
3. **Push** sends this copy, **Pull** brings the other copy here, and **Sync**
   suggests a direction based on recent changes. Each transfer goes one way.
4. Review the preview. Click a file to compare both copies or untick it to
   leave it alone. **A mirror can replace or delete destination files.**
   Changes that would overwrite newer work start unticked, and so does what
   you left unticked on the project's page.

### Compare two copies

Click a file in a preview, or **Diff** beside one on the project's page. Both
copies open side by side at their first difference, with each word that
changed underlined and a small mark where a line lacks words that the other
one has. **Next difference** goes on to the others, also within one long line.
The marks beside the copies show where they are: click one to go there.
**Next file** goes on to the next one of the same list, unless that is a
preview of several projects.

Long lines go on in the next row, in both copies at the same place, so that
what stayed the same stays side by side. A long stretch that is the same is
folded: click **… characters the same** to open it. Untick **Wrap lines** to
keep each line on one row, which shows up to 2,000 characters of it.

Pictures show as pictures. Two copies stand **Side by side**, or one over the
other with a line to drag between them (**Slider**), or as one picture in
which what differs lights up, with a box round each place (**Difference**). A
sentence says how much of the picture differs, or that both are the same
picture, pixel for pixel. Tick **Actual size** to see a picture that is larger
than the window at its own size: both copies then move together, and **‹** and
**›** go from one place that differs to the next.

The app reads PNG, JPEG, GIF, WebP, BMP, ICO and TIFF. Of a video, a PDF or
another kind of picture, such as HEIC, it shows a still that the system of the
computer with the file makes, where it can. Linux makes stills of videos
alone, with GStreamer, and sends none to another computer. A Mac keeps the
stills it makes in its own cache, as it does for Finder. Of a GIF that moves
the first frame shows and is compared. A picture from the other computer comes
whole up to 32 MiB, and a larger one as a smaller copy.

### See what differs

**Home** lists the projects of the group you show, and for each whether there
is something to push or pull. The app checks them by itself; **Settings →
General → Checks for changes** says how often, and can check starred projects
only. Star a project to have it checked while another group shows too.

Once a project has been transferred, its page lists the files that changed on
each computer. This computer's have a square, the other one's a circle.
**Diff** beside a file shows what changed in it, and **View** shows one that is
new or was removed. Neither changes anything. Untick what should stay, then
push or pull right there. Only what that list shows goes: a push of one file
leaves alone what changed on the other computer. It runs without a preview, as
you have seen every file. The button is red and says how many files it deletes,
and where. Once all of it went, the bottom of the window says so and the files
are off the list. If anything has changed since, the preview opens instead. It
also opens for long lists, for a repository that was deleted and for a file
that changed on both, with its two copies side by side. **More ways to
transfer** has **Sync** and the other choices.

**Find** (Ctrl+K or ⌘K) goes to any project, command, folder, group or
setting. **Inbox** keeps what came from other computers: messages, notes,
proposals, requests for approval or pairing, and files that were pushed
here. Choose **Decide later** to use the rest of the app while a request
waits. Reopen it from **Inbox** before it expires. **Clear all** dismisses
messages and file notices and marks notes as read. Requests that need a
decision stay in the inbox.

Use **Select** to transfer several projects at once. Right-click a project to reveal any of its folders in Finder
or File Explorer, or open it in your Linux file manager. The **…** menu on a
folder does the same.

### Send only a few files

Tick **Choose files** before **Push**, **Pull** or **Sync** when the other copy
has changes to keep. The preview then starts with nothing ticked: tick the
files that should go. **Find files** narrows the list, and **Tick found** ticks
all it shows. Only those files are copied. Everything else stays as it is on
both computers, the description and the commands too, and a later transfer
still shows it as changed. Programs name the files with `files` in
`/v1/transfer`.

### Keep the other copy up to date as you work

**Continuous push** sends each file as you save it, for example a document
that also shows on another computer. **Continuous pull** brings what changes
on the other computer here.

1. Transfer the project between the two computers once. The other computer
   has to allow this one to push or pull.
2. Choose **Add command → Built-in commands → Continuous push** and the
   computer it pushes to.
3. Start it like any other command. A save arrives within about a second, so
   an editor that saves by itself sends a document as you type. What you
   remove is removed there too.

While it is on, a bar at the top of the window says so on both computers, on
every page. **Stop** in that bar ends it at once, on either computer, and so
does **Stop** in its row. Files that arrived by then stay, and none is left
half-copied. It never starts by itself, also not with the app, and stops once
nothing has changed for an hour. **Edit** on its row sets another time. If
changes still waited as it stopped, for example because the other computer was
off, it says so, and they go the next time you run it. With more of them on
than the bar has lines for, **Show all** lists them, with **Stop all**.

Only what the sending computer changed goes. A file that the other computer
changed, or both did, stays as it is on each, and the bar and the project's
page say so. When you remove a folder, files that only the other computer has
in it stay there, ignored ones too. Ignored files, commands and the description
don't go. A push, pull or sync that you start meanwhile goes first. Recovery
history on the receiving computer keeps a file as it was before the first save
that replaced it, and then a version every 10 minutes at most.

If a folder or most of its files are gone at once from one of the two
computers, as when its drive is unplugged, nothing is removed on the other one,
and it goes on once they are back. If you meant it, push or pull the project.

If you work on both computers, run one of each: what you save here goes
there, and what you save there comes here.

### Archive and group projects

Right-click a project and choose **Move to Archive** to take it out of the
list, or **Move to new group…** for a group of your own. The title of the
project list swaps between **Main** and your groups, as do the names at the top
of **Home**. In a group, right-click a project and choose **Move to Main** to
bring it back. **Manage groups…** shows all of them at once: rename, reorder
and delete them there, or tick projects and move them.

Groups can go inside groups, up to five levels deep: choose where a new one
goes under **Inside**, or **Move to…** for one that is there. The list then
shows each group in the one you chose under a heading that folds it.

To move several at once, choose **Move several projects…** in that menu, or
**Select** beside it. Tick them, then choose **Move to group**.

Groups only decide what the list shows on this computer. Archived projects
keep their files, commands and permissions, and paired computers use them as
before. Deleting a group moves what is in it to the group around it, or back
to **Main**.

Open **Help** and type in **Search help** to search the project guide,
keyboard shortcuts and Control API instructions. Search for `rollback`
to open file recovery on the computer that received a transfer.

**Search settings** in **Settings** (Ctrl+F or ⌘F) finds settings on all
three tabs, also by what other apps call them: `dark mode` finds the theme,
`undo` finds file recovery and `gitignore` the ignore list. Enter goes to
the first one found. Choose a tab to see everything on it again.

### Choose what to ignore

- Use **Settings → Ignore list** for rules that apply to every project.
  Choose **Project ignores** next to **Add folder** for extra patterns in
  one project. **Rules from Settings** shows the global rules it inherits.
- In a preview, **Ignore…** on a line starts with that project selected.
  Choose **All projects** to add a global rule. **Ignore files…** next to
  batch totals starts with all projects selected. Adding a rule refreshes
  the preview, including the direction of a Sync.
- Enter a pattern such as `*.log` or `exports/` and press Enter. Paths
  start inside each project folder. For example, `/exports/` matches only
  at the top of each folder. Names are case-sensitive.
- **Built-in patterns** leave out build output, caches and what Office,
  LibreOffice, Vim and Emacs keep beside a file that is open. Untick one to
  send such files.
- To keep ordinary `bin` folders and skip C# build output, untick **`bin/`**
  and tick **`bin/ alongside *.csproj`** under **Conditional defaults**.
  A file like `src/App/App.csproj` excludes `src/App/bin/` and leaves
  `src/App/tools/bin/` alone. There are also options for `obj/` alongside
  `*.csproj` and `target/` alongside `Cargo.toml`. These are off by default.
- Choose **Add condition** on either list or in a preview to require a
  file name or wildcard in the same directory. For example, ignore
  `*.map` with **Only alongside** set to `package.json`. Even an ignored
  file can satisfy the condition. A directory or symbolic link cannot.

The computer starting a transfer applies its global and project rules
to both copies. A matching file on **either** computer activates a
condition for both copies. Update both apps to use conditions. Rules
stay in the initiating computer's settings. **Always include** takes
priority unless a parent folder was skipped. **Send everything** bypasses
both lists once, except for Project Transfer's temporary files.
Removing a parent folder still removes its ignored contents.

A program on a paired computer can propose rules for a project. You see what
each one changes, and untick those you don't want.

### Find out why a path was skipped

Open **Explain a path** in **Project ignores**, **Settings → Ignore list**
or a transfer preview. Choose the project folder to see up to ten suggested
paths. Type a file name or part of a path to find the paths that have it,
then choose one to check it. An editor searches the folder as you type, up
to a limit in a very large one: type a folder and `/` to search inside it.
A transfer preview suggests from a limited sample of what the two computers
scanned. You can always enter a relative path such as
`src/App/bin/tool.dll`. Omit the project folder and leading slash. End
folder names with `/`.
The result identifies the rule, its scope and the first folder skipped.
For a conditional rule it also shows a file that activated it.

In the editors, **Check path** uses your edits and the files on this
computer. In a preview it uses the scan of both computers, even if the
files have changed since then. You can pick a skipped folder there too.

### Recover files

The computer receiving a transfer saves previous versions of regular
files before replacing or deleting them, including files inside removed
folders. This covers incoming pushes, pulls and automatic transfers.
Open **Settings → Advanced → Recovery history** on that computer.
Search for a file or project, then choose a version.

- **Restore** puts the file back in its original folder. If a file
  already has that name, the copy gets a name like `notes (recovered).txt`.
- **Save copy** lets you choose a folder, even if you removed the project.
- **Clear recovery history** permanently removes all saved versions after
  confirmation. Project files and configuration backups stay in place.

Recovery starts enabled with a **2 GB** total limit per computer. Change
it in **Settings → Advanced → File recovery**. Oldest versions expire
first. Lowering the limit can remove older versions as soon as you save.
Turning recovery off leaves existing history available.

The limit includes metadata and a minimum allowance of 4 KB per version.
An individual version too large to fit is skipped. Links, temporary files
and names that cannot be represented as text are skipped too. If a copy
cannot be saved because of an I/O error, the corresponding change fails.
Keep separate backups of important files. Recovery copies stay in the
app's local data folder and can contain sensitive data. A project folder
must not overlap the recovery folder.

## Commands and automation

- **Add command** saves a script that runs in the project's primary folder,
  under a name of up to 100 characters. Share it across projects or link to
  an existing shared command. Each project keeps its own remote permissions.
  Shared scripts can travel with transfers. When a transfer changes the
  script or input rules, remote runs pause until you review and save the
  command. Your own save of a shared script applies in every project that
  links it, and the editor names the computers that then run the new text.
- Tick **Confirm every local run** when editing a command to review it
  each time you start it here, even when the script hasn't changed. This
  setting stays on this computer. **Require approval for every remote run**
  controls requests from other computers separately.
- **Rate limit** in the command or chain editor sets the minimum time
  between starts, from one second to a day. The default is **Off**.
  Each project keeps its own limit on this computer, even for a shared
  script. It covers your own runs and all paired computers together.
  A request that comes too soon tells you how long to wait. Steps and
  retries count as starts of their commands. A step that hits its limit
  ends the chain. **Transfer status** and **Compare project** can each
  have a limit too. Automatic checks, transfers and backups are separate.
  Time that this computer sleeps counts. Quitting resets the timers and
  keeps the limits.
- **Organize** groups commands under names you choose, also groups inside
  groups: add one as `Build > Release`, or choose **Move to…** for one that
  is there. Move groups and commands up or down, or sort by name inside each
  group. Each project keeps its own layout on this computer, including
  commands offered by other computers. Choose the heading of a group to
  fold it. If a program changes the layout while **Organize** is
  open, it shows the new one, or lets you choose if you have edited yours.
- **Search commands** (Ctrl+F or ⌘F) filters by name, description, group
  and computer. In a computer's remote command list you can search by
  project too. Enter goes to the first command found, also in a folded
  group. Clear the search to see all commands again.
- **Collapse all** hides every output, and in the compact view folds every
  open command. Choose it again, now **Collapse groups**, to see only the
  names of the groups. Running commands go on.
- **Compact**, on the same line as the search, lists the groups and the
  commands by name only, to find one at a glance. Choose a name to open its
  command under it, and again to fold it. Choosing a name never runs
  anything, and a folded command says when it is running and how its last
  run ended.
  Search and groups work as before. The app remembers the choice, and a
  computer's remote command list has the same box.
- **History** beside a command lists this session's runs, newest first.
  Check who requested a run, when it started, how long it took and how it
  ended. Each chain step has its own entry, including retries. The time is
  the command's own, such as `5m25s400ms`, by the computer that ran it: not
  the wait for approval, an earlier run or files. A chain's includes the
  pauses between its repeats. The line under a command's output shows it
  too, with a clock while the command runs, and so does the entry in
  **Activity** once the run ended. **Show inputs**
  reveals the values supplied for one run and its files, and **View** beside
  a file a preview: the start of a text or a small picture. **Show
  output** opens what it printed, so far if it still runs, and **Copy
  output** there puts it on the clipboard. Treat both as sensitive: the
  inputs hide again when the window goes into the background, and an output
  shows until you go back to the history. Saved
  configuration values and interactive replies stay out of history, unless
  the command prints them. **Clear history** removes the entries for that
  command. Quitting clears all history. It lives in memory only, up to 50
  runs per command, 512 overall and 64 KiB of inputs per run. Of a long
  output it keeps the last 2,000 lines, up to 1 MiB. Once all output
  together passes 16 MiB, the oldest runs lose theirs. The history says when
  some of it is gone. Previews go the same way: the first 12 files of a run
  have one, and past 32 MiB for all, the oldest go.
- **Inputs** such as `$INPUT_VERSION` prompt at run time. Choose an
  [input type](docs/inputs.md) for validation or to pass files. Tick
  **Required** for one that must not be left empty: the command doesn't
  start without it, wherever it is run from. Files you choose show with a
  small picture of each, and **View** opens one in place, to check what you
  send.
- **Saved values** such as `$CONFIG_SERVER` or `$env:CONFIG_SERVER` on
  PowerShell are set in the command editor for each project. Callers
  cannot supply or read them through the API. The app stores them in
  plain text in local configuration and backups. A command with a saved
  value stays on this computer: transfers stop sending it and remove the
  copies other computers have. A variable left without a value keeps
  what the app's own environment gives it.
- **Shared secrets** in **Settings → Advanced** hold values that several
  commands need, such as an access token, each saved once. A command gets
  one only where you add it, in the command's sheet or in the secret's own,
  and reads it by its name, such as `$GITHUB_TOKEN`. Change it once, and
  every command that has it runs with the new value. As with saved values,
  the app keeps them in plain text on this computer and in backups, and the
  commands that have one stay here.
- **Hide script from other computers** keeps the script out of command
  listings, chain steps and transfers, including its shared library entry.
  Earlier copies remain readable. Names, descriptions, input rules and
  output remain visible, so avoid printing secrets.
- The words beside a command's name say how its last run went. Choose them
  to show or hide what it printed, and **Copy output** to copy the retained
  lines. A run you start opens its output. One that another computer or a
  program starts leaves the list as it is.
- For a question during a local run, type under the output and press
  **Enter** or **Send**. Replies start hidden. Use **End input** for EOF.
  This works for individual commands and chain steps. On macOS and Linux
  commands can also read from the terminal. On Windows use standard input
  or PowerShell's `Read-Host`. The local PowerShell session reads plain and
  `-AsSecureString` replies without echoing them. Tools that need a Windows
  console or individual key presses can require a separate terminal.
  The command itself can still print what it reads. Remote runs take only
  their declared inputs.
- On macOS and Linux a local run has a terminal of its own. It closes when
  the script ends, which also ends what the script left running with `&`.
  To keep that running, start it with `nohup`, such as
  `nohup npm run dev &`. **Stop** still ends it.
- Quitting the app ends every command it runs, also for a paired computer. So
  does an update, which restarts the app.
- A run passes when the last command of its script does. To end the script
  at an earlier one that fails, join them with `&&` on macOS and Linux. On
  Windows put `if ($LASTEXITCODE) { exit $LASTEXITCODE }` after a program,
  also in a `.ps1` file that the script calls, which passes otherwise.
- **Chain** runs commands one after another. Put steps in groups,
  and groups in groups. The line above each says when it runs, such as **If
  all earlier steps passed**. A step or a group can repeat until it passes,
  until it fails or several times, always with a limit. **Stop** ends it all.
  Tick **Share with other projects** to add the chain and its steps to this
  computer's library. Choose a linked chain to follow edits or a separate
  copy to make changes independently. New links reuse matching shared steps.
  Check each project's saved values and permissions before running.
- Choose **Built-in commands** in a step's menu to have the app do a step
  itself: push or pull the project's files, compare its two copies, check its
  transfer status, list the environment or save a backup. Say which computer
  it is with, such as "Build, then push to Laptop". A push or pull in a chain
  shows no preview. If the computer the files go to has changes of its own,
  such as files that were edited or removed there, nothing is copied and the
  step fails. A file that someone saves there while the step is copying stays
  as it is, and the step fails too. Tick **Replace changes made on** that
  computer to copy anyway.
  The step's output names what it replaced or removed. A folder with no files
  in it never empties the other copy. **Compare project** and **Transfer
  status** fail when the copies differ, so a step that runs **If any earlier
  step failed** can push them. Backups go to the `backups` folder in the app's
  data folder, which keeps the newest 10.
- A chain's step can also run a command of another project, such as one that
  keeps the scripts you use everywhere. Choose **From another project** below
  this project's commands, or type the command's name there. The step runs in
  its own project's folder, by that project's saved values, rate limit and
  history, and always as the command is there now. Every step of a chain
  finds the folder of the chain's own project in `$CHAIN_FOLDER`, or
  `$env:CHAIN_FOLDER` on PowerShell, so `./format.sh "$CHAIN_FOLDER"` works
  for each project whose chain uses it.
  Shared with other projects, the chain runs that same command in all of them.
- **Remote runs** lets selected paired computers run a command or a chain on
  its host. A chain runs its commands for them even if you haven't shared
  those by themselves, and the app names the ones it adds. That goes for
  commands of other projects too: a computer that may push to one of those
  can change the files such a step runs. Review scripts and
  grant access only to computers you trust. Tick **Require approval for
  every remote run** to review the request on the host. Tick **Show input
  values and files** in it to see what came: **View** opens a text, a picture
  or a still from a video before you allow the run. **Approve once**
  covers the entire chain, including retries, for that run. When the chain
  starts without approval, gated steps still ask each time. A denial,
  timeout or disconnection cancels the request. **Settings → Advanced → Remote commands**
  sets the time to approve incoming requests and the default time limit
  for programs here using `/v1/run` (10 minutes, adjustable from 1 to 60).
- Under **Built-in commands**, **Pull files** and **Push files** grant
  access to one project's files. The computers you tick start them: **Pull
  files** takes files from this computer to theirs, and **Push files** from
  theirs to this one. The row says so with both names, such as "From this
  computer to Laptop, when that computer asks". Give each a description and
  choose whether to approve each transfer, including its preview. A push can
  replace or delete files. General push and pull permissions still grant
  independent access, and the app names the computers that need no approval
  because of them. Turn those off for a peer if it should use only gated
  transfers.
- **Compare project** lists paths found only here, only on the other
  computer, or with different contents, and reports description changes.
  Under **Add command → Built-in commands**, tick the computers allowed to
  compare. On a ticked computer, run **Compare project** in the remote
  command list. Each copy uses its own ignore rules. This grants access to
  relative paths and fingerprints of included files, which can reveal
  predictable contents. It grants no push or pull permission. You can
  require approval for every comparison. It reads every file, so it also
  finds one that changed while keeping its size and time, which a transfer
  takes as unchanged and leaves as it is.
- **Transfer status** lets a paired computer check whether files or the
  description differ. It suggests a push or pull without listing files or
  granting transfer access. Each computer uses its own ignore rules. A
  computer that checks many times can work out how many files the project
  has and when it last changed.
- **Environment** lists this computer's system, processor, memory, volumes,
  shells and developer tools, such as Node, Bun, Rust and Git, each with its
  version. It takes a few seconds and changes nothing. Tick the paired
  computers that may run it, and a program there can check whether what it
  builds fits this computer. `project-transfer environment` prints the same
  in a terminal.
- The **Control API** lets local programs run offered commands, compare and
  transfer projects, or propose adding, editing or deleting commands and
  chains. A chain they propose can also run commands of other projects, such
  as a repo of scripts that all of your projects share.
  To set up an AI assistant, copy the short version of the instructions from
  **Help → Control API**. It says what there is, and the assistant reads each
  part from the API when it needs it. Lists have a short form too:
  `/v1/commands?brief` answers the names alone, and `?command=` with a name
  all about that one. `"brief": true` and `"last_lines": 40` keep the answer
  to a run short.
  Use `/v1/groups` to organize local rows. With `?computer=` and a
  name it lists how a paired computer groups the commands of projects both
  have, by name only and while that computer takes proposals. To reorganize
  them, include a `groups` item in `/v1/proposals`. It can move any of them,
  also one this computer can't run, which moving it doesn't change. The host
  reviews the moves before saving. Use `/v1/events` to wait
  for a command or chain to finish on a paired computer. Use
  `POST /v1/transfer-events` to follow incoming and outgoing transfers on
  this computer, including each pass that sends changes during a continuous
  transfer. Send `{}` once, then pass the returned `cursor` as `after` each time.
  A program can also propose a new project, a name or description change,
  or an additional folder through `/v1/proposals`. The user on the receiving
  computer reviews each change and chooses any new folder locally. The sheet
  names the computers that can then read or replace the files in it.
  Proposals require approval on the host. A program can ask for a new command
  with its settings: approval for every run, a rate limit, a hidden script,
  no direct runs, or a group. You see them under the command's name, the rate
  limit also where there is none. Each change to a command says why the
  program wants it, in a frame that names its computer. Choose **Revise**
  before accepting to change the script, settings, or who can run it directly.
  Under **Settings → General → Proposed commands**, write down how you like
  commands to be named, grouped and written: programs on paired computers
  get that to read before they propose. For **Push
  files** and **Pull files**, choose **Revise → Require approval for every
  remote run** to approve each future transfer individually. In a batch, open
  a numbered item to review it. Its heading shows its status. A decision opens
  the next waiting item. You can write a separate reason for each rejection
  as well as a reply for the whole proposal. **Accept all** requires each
  waiting item to have been
  on the window for a second, again if it changed. An item it could not save
  opens with the reason. **API transfers skip the preview.** Send notifications
  with `POST /v1/notify`. Choose chimes, spoken labels or silence under
  **Settings → General → Notifications** on the receiving computer. Open
  **Help** or see the [API reference](src/control/help.md).

The app makes a sound for a notification, for proposed commands, for a run
that needs your approval and for a computer that asks to pair, also while its
window is minimized or behind others. A computer that keeps asking to pair is
heard less and less often. Under **Settings → General → Sounds** choose to
hear only the urgent ones, or none, while you use another window, or mute
them all.

## Send text and files between computers

Open **Scratchpad** beside Activity. Give a note a name and enter up to
64 KiB of text. **Save note** keeps it on this computer. Choose a paired
computer and **Send copy** to put a separate copy in its scratchpad.
Sending works without saving first. The recipient can turn off delivery
under **Settings → General → Scratchpad**. The scratchpad fills most of
the window, so a larger window shows more of a note at once.

**Attach files** adds files or whole folders to a note, and dropping them on
the open scratchpad does too. A note with files needs no name or text. They are
copied when you send the note, and **Stop sending** ends that. On the other
computer, open the note, then **Files**, and choose **Save all to a folder…**.
Nothing there is replaced: a name that is taken gets a number. A note takes up
to 10,000 files and folders and 4 GB. Links inside a folder are left out. The
copies on the receiving computer go with their note, so save what you want to
keep. Both computers need a version that has this.

**Open note** selects a saved or received note. A received one reads
**From** and the computer that sent it until you edit and save it, which
makes it yours. Edit the name or text and save again to update it.
**Clear note** removes only this copy. With several notes, save or discard
any edits first, then choose **Clear all notes** and **Confirm clear all**
to empty this computer's scratchpad. Copies on other computers stay.

A note keeps what it held before each save. A program on this computer can
replace a note too, and the computer that sent one can replace it, so an
agent can keep one note up to date. **Versions** beside the note's name then
shows two versions side by side, with what changed in each line marked.
Choose others in the lists over them. **Restore version** makes the older one
the newest again, with its files. If another version comes while you look,
**Show new version** at the top leads to it. If a note is replaced while you
edit it, your draft stays, and **Save note** puts it on top. Each note keeps up
to 50 earlier versions with 1 MiB of text in all. The oldest go first, and
yours last. Files that only earlier versions have go when newer ones need the
room.

A note holds only what shows: one
with a character that would not show, such as a zero-width space, names
the character and its line, and **Remove hidden characters** takes them
out. Each computer keeps up to 32 notes until you quit. Quitting clears them
and the files that came with them. Unpairing a computer clears the notes it
sent, and its versions of the others. Local programs with the
Control API token can read, edit, clear and send notes using
`/v1/scratchpad`. A paired computer can only send new notes and replace the
ones it sent.

The web addresses in a note are listed under its text, or in a low window
by **All links** beside the buttons. Click one to open it in your browser.
The site it leads to always shows. A letter in it that could pass for
another shows as its code, such as `‹U+0430›`, and a capital as a small
letter, since a capital i looks like a small L. Look before you open a link
that someone else sent. An address with a name or password before the site,
as in `https://name@site`, is not listed, as it can read like another site
than it opens.

## Back up and restore configuration

Open **Settings → General → Backup and restore** or add **Backup** and **Restore**
from **Add command → Built-in commands**. These local shortcuts work on
**all projects**. Give them descriptions, then choose a file each time.
The JSON file has folder locations, project descriptions, project ignores, scripts,
chains, groups, shared commands, shared secrets and, by default, global settings.
Keep it private: scripts, saved values and secrets are plain text in it.

Choose a new file outside the app's data folder. To restore, pick a trusted
backup and confirm replacement. The window closes. Reopen it to apply the
configuration before networking starts.

Each successful restore leaves a separate `before-restore-<id>.json` in
the app's data folder. To undo a restore, choose that file in **Restore
configuration**. These copies contain readable scripts and stay there
until you delete them. During a restore, leave `restore-pending.json`
and `restore-rollback.json` in place so the app can recover if interrupted.

Restoring keeps this computer's identity and pairings. A command's remote
permissions return only for computers still paired with matching keys.
Review the paths when moving between operating systems. Project files,
transfer history, logs, pending requests and private keys stay out of
the backup.

### From a terminal

```text
project-transfer backup
project-transfer restore project-transfer-2026-12-30.json
project-transfer environment
```

`backup` saves a new file named by the day in the current folder. Give it
another file or folder to save there. It also works while the app is open,
so a scheduled task can run it. `restore` closes the app first, unless a
transfer or command is running, and says which file undoes it. Closing the
app clears its scratchpad notes, as quitting it does. Add `--skip-settings`
to either one to leave global settings out.

**Settings → General → Backup and restore** shows the command with the full
path of your copy and copies it. By default, the program is here:

| System | Program |
| --- | --- |
| macOS | `/Applications/Project Transfer.app/Contents/MacOS/project-transfer` |
| Windows | `%LOCALAPPDATA%\Programs\Project Transfer\Project Transfer.exe` |
| Linux | `~/.local/bin/project-transfer` |

PowerShell doesn't wait for a program that opens a window. To have it wait
and show the answer in order, add `| Out-Host`.

## Network and compatibility

Project traffic stays on private networks, over TLS 1.3 with post-quantum
keys: X25519MLKEM768 to encrypt, and ML-DSA-65 together with P-384 to prove
who is who. Versions before 0.1.187 can't connect to 0.1.187 or later. Update
both computers, then choose **Pair again** on one of them. Permissions,
commands and projects stay as they were. Allow TCP 47820 for transfers and
UDP 5353 for discovery. See [Development](DEVELOPMENT.md) for builds, tests
and screenshots.
