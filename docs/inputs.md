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
| IP address | One IPv4 or IPv6 address, without a port, a `/24` or square brackets | `192.168.1.20`, `fe80::1` | `192.168.1.20:8080`, `10.0.0.0/8`, `010.0.0.5`, `localhost` |
| Simple name | Letters, digits, dots, dashes and underscores | `release-2.4` | `my branch`, `$(whoami)` |
| Path in the project folder | A file or folder under the folder the command runs in | `data/report.csv` | `../secrets.txt`, `/etc/hosts`, `~/notes.txt`, `--force` |
| JSON | One JSON value | `{"name": "Ada"}` | `{name: "Ada"}` |
| File | One file, chosen with a button, or given by its full path | `/home/me/notes/pr.md`, `C:\Users\me\pr.md` | `pr.md`, `~/notes/pr.md`, an empty value |
| Files | Any number of files, chosen with a button, or given by their full paths | `/home/me/shots/login.png` | `shots/login.png`, `~/shots/login.png` |

Tick **Required** beside an input's type for one that must not be left
empty. It then needs something to read: an empty value is refused, and so is
one of only spaces, line breaks or characters that don't show. An input of
the type **Files** needs at least one file. The command doesn't start until
every required input has its answer, wherever it is run from, and a chain
doesn't start until every step has. Only **Any text**, **Files** and a type
of your own that allows an empty value can be left empty at all. The other
types take no empty value, so their tick is fixed.

A value can look right and be refused all the same: with full-width digits
or dots, which some input methods type, with a letter of another alphabet
that looks like a plain one, or with a character that doesn't show, which
pasted text can bring along. The refusal then says which of these it is.
Whatever the type, no value can hold U+0000, a character that no command can
be given.

A command or chain that other computers may run pauses for them when an
input's type or its **Required** tick changes other than by your own edit. A
copy of the app from before inputs could be required refuses to run a command
that has one, so update Project Transfer on the computers that keep it.

Write an input's name one way. To PowerShell `$INPUT_NAME` and `$INPUT_name`
are one input. A command with both doesn't run on Windows once either has a
type or is required, and its editor there says so. To other shells they are
two inputs, each listed with its variable.

On a computer that runs Windows, a value that another computer sends can't
hold a double quote or end with a backslash, whatever its type. Windows
PowerShell hands a program such a value in pieces, without its quotes or
joined to the argument after it, however the script quotes it. So a JSON
value with text in it can't come from another computer there: have the
command take a **File** for it.

Nor can such a value hold `&`, `|`, `<`, `>`, `%` or `!` there. Windows runs
a `.cmd` or `.bat` file through `cmd.exe`, which reads those in a value as
instructions of its own, whatever the script does: another command to run, a
file to write over, a variable to fill in (`!` in a file that turns delayed
expansion on). Nothing tells the app which of the programs a script names is
such a file, so it refuses them for every command. A web address with two
parameters is among what this turns away: have the command take a **File**
for it as well. The sheet that asks for the values says so before it sends
them.

Some programs there read their arguments in the computer's code page and not
as Unicode: many written in C, and whatever starts through Java's launcher.
Where the code page lacks a character, Windows hands such a program one that
looks like it: a full-width quote `＂` arrives as a double quote, a
full-width `．` as a dot. So a value from another computer is read a second
time, as such a program gets it on the computer that runs the command. Read
that way too, it can't hold a double quote or a sign that a `.cmd` or `.bat`
file reads as an instruction, end with a backslash or come apart at a blank,
and it has to fit its type: a path of full-width dots and slashes that such
a program would follow out of the project folder is refused. The refusal
names the characters. A letter that only loses its accent that way is
refused nothing, and neither is a character the code page has nothing like,
which such a program gets as `?`.

What you type on that computer yourself is refused nothing, and a `.cmd` or
`.bat` file reads it the same way. Give an input that goes to one a type
that takes none of these characters, such as **Simple name**, **Whole
number** or **Date**.

Four more things hold for every value there, wherever it comes from. An
empty one is no argument at all, so the arguments after it move up. A `.cmd`
or `.bat` file can get a value without the `^` in it, and one with no blank
in it comes apart there at each `,`, `;` and `=`. Written as
``"`"$env:INPUT_NAME`""``, a value reaches such a file whole, also an empty
one. And of a value with several lines such a file gets the first line only,
and none of the arguments after the value: give an input that goes to one
the type **One line of text**.

**Path in the project folder** is relative to the command's working folder.
A new path is fine. The app rejects paths that escape through a symlink,
start with a dash, contain `..` components or have names ending in a space
or dot. Quote paths in scripts.

**File** gives the script a path to a temporary copy. **Files** gives it a
folder of copies. For example, `cp -R "$INPUT_SHOTS"/. docs/shots/` keeps
the chosen files after the command exits. The app removes the temporary
folder at the end of the run. The sheet that asks for the inputs shows each
chosen file with a small picture of it, and **View** opens a text or a
picture in place. A computer that has to approve the run can look at the
files it got in the same way. On Windows a file's name is read that second
way too: one that a program reading in the code page would get as a path
out of the temporary folder, such as a name of full-width dots and
backslashes, is refused.

The path ends in the file's own name. So a file that another computer sends
to one with Windows can't have `&`, `%` or `!` in its name, which a `.cmd`
or `.bat` file would read as in any other value, nor a look-alike that some
programs there get as one of them: rename it first. A file you choose on
that computer yourself can be called `Q&A.txt`, and a `.cmd` or `.bat` file
reads its name the same way. Give a command that hands files to one the
folder from **Files**, which the app names.

See [Control API help](../src/control/help.md) for remote input examples
and file limits.
