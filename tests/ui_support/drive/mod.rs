//! Copies of the app worked by whoever writes command files into a
//! folder, with no window on the desktop: what a person or a program
//! tests by hand with while someone else uses the computer. Nothing here
//! takes the foreground, moves the pointer, types, touches the clipboard,
//! starts a file manager or makes a sound, and every copy keeps to
//! folders of its own.
//! `DEVELOPMENT.md` lists the commands.

mod act;
mod copy;
mod tree;
mod words;

use copy::Copy;
use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::Duration;
use words::Line;

/// How often the folder is looked at for new files.
const LOOK: Duration = Duration::from_millis(50);

pub struct Driver {
    dir: PathBuf,
    copies: BTreeMap<String, Copy>,
}

impl Driver {
    /// A driver whose copies and pictures are kept in `dir`.
    pub fn new(dir: &Path) -> Driver {
        Driver {
            dir: dir.to_owned(),
            copies: BTreeMap::new(),
        }
    }

    /// Runs the lines of `text` in turn up to the first that fails, and
    /// returns what each one told and whether a `quit` was among them.
    pub fn answer(&mut self, text: &str) -> (String, bool) {
        let mut out = String::new();
        let mut stopped = false;
        let asked = |l: &&str| !l.trim().is_empty() && !l.starts_with('#');
        for line in text.lines().filter(asked) {
            out += &format!("> {line}\n");
            if stopped {
                out += "skipped\n";
                continue;
            }
            match self.line(line) {
                Ok(Some(said)) => said.iter().for_each(|s| out += &format!("{s}\n")),
                Ok(None) => return (out + "ok\n", true),
                Err(why) => {
                    out += &format!("error: {why}\n");
                    stopped = true;
                }
            }
        }
        (out, false)
    }

    /// What a line tells, or nothing for a `quit`.
    fn line(&mut self, line: &str) -> Result<Option<Vec<String>>, String> {
        let said = match words::read(line)? {
            Line::Quit => return Ok(None),
            Line::Start(name) => self.start(name)?,
            Line::Stop(name) => {
                let gone = self.copies.remove(&name);
                gone.ok_or_else(|| format!("No copy named {name} is running."))?;
                vec!["ok".into()]
            }
            Line::Wait(seconds) => {
                let frames = (seconds / copy::FRAME).ceil() as usize;
                for _ in 0..frames {
                    self.copies.values_mut().for_each(|c| c.step(1));
                    std::thread::sleep(Duration::from_secs_f32(copy::FRAME));
                }
                vec!["ok".into()]
            }
            Line::To(name, ask) => {
                let shots = self.dir.join("shots");
                let copy = self.copies.get_mut(&name).ok_or_else(|| {
                    format!("No copy named {name} is running. Start it with: start {name}")
                })?;
                // A fault of the app's is what a test is after: it ends
                // that copy, and the others go on.
                let done = catch_unwind(AssertUnwindSafe(|| act::run(copy, ask, &shots)));
                let Ok(done) = done else {
                    self.copies.remove(&name);
                    return Err(format!(
                        "The app panicked, and copy {name} is stopped. The driver's own output \
                         says where. Start it again with: start {name}"
                    ));
                };
                // Also when the line failed: a picker that was cancelled
                // is often why.
                let handed = copy.handed();
                let mut said =
                    done.map_err(|why| [vec![why], handed.clone()].concat().join("\n"))?;
                said.extend(handed);
                said.push(format!("ok at {:.2} s", copy.time()));
                said
            }
        };
        Ok(Some(said))
    }

    fn start(&mut self, name: String) -> Result<Vec<String>, String> {
        if self.copies.contains_key(&name) {
            return Err(format!("Copy {name} is running already."));
        }
        let dir = self.dir.join("copies").join(&name);
        let started = catch_unwind(AssertUnwindSafe(|| Copy::start(&dir)));
        let copy = started.map_err(|_| "The app panicked while it started.".to_owned())??;
        let said = vec![
            format!("ok: copy {name} listens on 127.0.0.1:{}", copy.port()),
            format!("its folders are in {}", dir.display()),
        ];
        self.copies.insert(name, copy);
        Ok(said)
    }
}

/// A file of commands as text: UTF-8, or the UTF-16 a Windows shell
/// writes unasked.
fn decode(bytes: &[u8]) -> Result<String, String> {
    if let Some(wide) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units = wide
            .as_chunks::<2>()
            .0
            .iter()
            .map(|u| u16::from_le_bytes(*u));
        return char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .map_err(|_| "The file is not text. Write it as UTF-8.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "The file is not UTF-8.".to_owned())?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text).to_owned())
}

/// The `.txt` files waiting in `inbox`, in the order of their names.
fn waiting(inbox: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(inbox).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = files
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    found.sort();
    found
}

/// Answers the command files put into `dir/in` with files of the same
/// names in `dir/out`, until one says `quit`.
pub fn serve(dir: &Path) -> Result<(), String> {
    let fault =
        |what: &str, e: std::io::Error| format!("Could not {what} in {}: {e}", dir.display());
    let (inbox, outbox) = (dir.join("in"), dir.join("out"));
    for part in [&inbox, &outbox, &dir.join("shots")] {
        fs::create_dir_all(part).map_err(|e| fault("make the folders", e))?;
    }
    // One driver a folder: two would start the same copies twice.
    let lock = fs::File::create(dir.join("driver.lock")).map_err(|e| fault("write", e))?;
    if lock.try_lock().is_err() {
        return Err(format!("Another driver serves {}.", dir.display()));
    }
    // What an earlier driver left would run, or be read as an answer.
    for old in [&inbox, &outbox] {
        let files = fs::read_dir(old).into_iter().flatten().flatten();
        files.for_each(|f| drop(fs::remove_file(f.path())));
    }
    let mut driver = Driver::new(dir);
    println!("Answering the command files put into {}", inbox.display());
    loop {
        for asked in waiting(&inbox) {
            // One that can't be read yet is still being written.
            let Ok(bytes) = fs::read(&asked) else {
                continue;
            };
            let (answer, quit) = match decode(&bytes) {
                Ok(text) => driver.answer(&text),
                Err(why) => (format!("error: {why}\n"), false),
            };
            let name = asked.file_name().unwrap_or_default();
            let part = outbox.join(name).with_extension("part");
            fs::write(&part, answer).map_err(|e| fault("write an answer", e))?;
            fs::rename(&part, outbox.join(name)).map_err(|e| fault("write an answer", e))?;
            fs::remove_file(&asked).map_err(|e| fault("take a command file away", e))?;
            if quit {
                return Ok(());
            }
        }
        std::thread::sleep(LOOK);
    }
}
