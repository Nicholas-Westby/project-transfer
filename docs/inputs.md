# Command input reference

Use a variable such as `$INPUT_RELEASE_NOTES` in a script. The editor lists
each input under **Asks when it runs**. Choose a built-in type there or
define one in **Settings → Advanced → Input types**. The computer running the command checks each
value before the script starts, including values sent by a peer.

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

On a computer that runs Windows, a value that another computer sends can't
hold a double quote or end with a backslash, whatever its type. Windows
PowerShell hands a program such a value in pieces, without its quotes or
joined to the argument after it, however the script quotes it. So a JSON
value with text in it can't come from another computer there: have the
command take a **File** for it.

**Path in the project folder** is relative to the command's working folder.
A new path is fine. The app rejects paths that escape through a symlink,
start with a dash, contain `..` components or have names ending in a space
or dot. Quote paths in scripts.

**File** gives the script a path to a temporary copy. **Files** gives it a
folder of copies. For example, `cp -R "$INPUT_SHOTS"/. docs/shots/` keeps
the chosen files after the command exits. The app removes the temporary
folder at the end of the run.

See [Control API help](../src/control/help.md) for remote input examples
and file limits.
