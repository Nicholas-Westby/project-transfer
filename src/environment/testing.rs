//! Programs for the tests, each a script for `sh`, or on Windows for `cmd`.

use super::on_path::files;
use std::path::{Path, PathBuf};

pub fn program(folder: &Path, name: &str, script: &str) -> PathBuf {
    let file = files(folder, name).pop().unwrap();
    #[cfg(windows)]
    std::fs::write(&file, format!("@echo off\r\n{script}\r\n")).unwrap();
    #[cfg(unix)]
    write_script(&file, script);
    file
}

/// Has another program write it. What another test starts just while this one
/// had the file open would have it open too for a moment, and Linux runs no
/// file that is open for writing.
#[cfg(unix)]
pub(crate) fn write_script(file: &Path, script: &str) {
    use std::process::{Command, Stdio};
    let mut sh = Command::new("sh")
        .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
        .arg(file)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = sh.stdin.take().unwrap();
    let text = format!("#!/bin/sh\n{script}\n");
    std::io::Write::write_all(&mut to, text.as_bytes()).unwrap();
    drop(to);
    assert!(sh.wait().unwrap().success());
}
