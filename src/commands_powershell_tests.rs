//! How a run of a PowerShell script ends: as its last command did.

use super::tests::{HANGS, code, collect};
use super::{CommandOutput, run};
use std::sync::mpsc;

/// What `script` ends with, and all it printed.
fn ends(script: &str) -> (Option<i32>, String) {
    let dir = tempfile::tempdir().unwrap();
    let three = "@exit /b 3\r\n";
    std::fs::write(dir.path().join("three.cmd"), three).unwrap();
    let noisy = "@echo said 1>&2\r\n@exit /b 0\r\n";
    std::fs::write(dir.path().join("noisy.cmd"), noisy).unwrap();
    let (tx, rx) = mpsc::channel();
    run(script, dir.path(), &[], tx).unwrap();
    let got = collect(&rx, HANGS);
    let lines = got.iter().filter_map(|o| match o {
        CommandOutput::Line { text, .. } => Some(text.as_str()),
        _ => None,
    });
    (code(&got), lines.collect::<Vec<_>>().join("\n"))
}

/// A chain goes on by this, and other computers are told it.
#[test]
fn a_script_ends_as_its_last_command_did() {
    let cases = [
        // A program has a code of its own.
        (r".\three.cmd", 3),
        (r"& .\three.cmd", 3),
        ("cmd /c exit 3", 3),
        ("cmd /c exit 3 | Out-String", 3),
        ("$said = cmd /c exit 3", 3),
        ("if ($true) { cmd /c exit 3 }", 3),
        ("cmd /c exit 3 # the last line", 3),
        ("cmd /c exit 3 `\n", 3),
        ("param($a)\ncmd /c exit 3", 3),
        ("Set-StrictMode -Version Latest\ncmd /c exit 3", 3),
        // What comes after it counts, as in sh.
        ("cmd /c exit 3\nWrite-Output fine", 0),
        // A command of PowerShell's has none, so 1 says that it failed.
        (r"Get-Item .\nothing", 1),
        ("Set-StrictMode -Version Latest\nGet-Item .\\nothing", 1),
        ("no-such-program", 1),
        ("Write-Error broken", 1),
        (r"Get-Item .\nothing 2>$null", 1),
        ("throw 'broken'", 1),
        ("Write-Output fine\n$cut =", 1),
        // One that is to keep quiet about it doesn't mind either.
        (r"Remove-Item .\nothing -ErrorAction SilentlyContinue", 0),
        (r"Remove-Item .\nothing -ErrorAction Ignore", 0),
        (r"$found = Get-Item .\nothing -ea 0", 0),
        ("Get-Item .\\nothing `\n -ea 0", 0),
        // Only the last one's own word on it counts.
        (r"Get-Item .\a; Get-Item .\b -ea 0", 0),
        (r"Get-Item .\a -ea 0; Get-Item .\b", 1),
        // The script's own word on it stands.
        ("cmd /c exit 3\nexit 0", 0),
        ("exit 4", 4),
        // It went well, whatever it wrote to its errors.
        (r".\noisy.cmd", 0),
        (r".\noisy.cmd 2>&1", 0),
        (r".\noisy.cmd 2>$null", 0),
        (r".\noisy.cmd 2>&1 | Out-String", 0),
    ];
    let mut wrong = vec![];
    // A few at a time: each starts a PowerShell.
    for few in cases.chunks(4) {
        std::thread::scope(|s| {
            let runs: Vec<_> = few.iter().map(|c| s.spawn(|| ends(c.0))).collect();
            for (run, (script, want)) in runs.into_iter().zip(few) {
                let (code, said) = run.join().unwrap();
                if code != Some(*want) {
                    wrong.push(format!("{script:?}: {code:?}, not {want}: {said}"));
                }
            }
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// PowerShell holds a table back until it knows how wide its columns are.
#[test]
fn a_script_that_fails_prints_all_it_had_to_say() {
    let (code, said) = ends("[pscustomobject]@{ Garden = 'Tides' }\ncmd /c exit 3");
    assert_eq!(code, Some(3));
    assert!(said.contains("Garden") && said.contains("Tides"), "{said}");
}

/// Nothing of a script that is cut off runs, and what PowerShell says of it
/// is about its own text.
#[test]
fn a_script_that_is_cut_off_runs_nothing() {
    let (code, said) = ends("Write-Output started\n$cut =");
    assert_eq!(code, Some(1));
    assert!(!said.contains("started\n"), "{said}");
    assert!(!said.contains("projectTransferPassed"), "{said}");
}

/// PowerShell puts what it runs before an error the script itself reports:
/// a name, or else its whole text, with the line the app adds to it.
#[test]
fn an_error_of_the_scripts_own_repeats_none_of_its_text() {
    let (code, said) = ends("$garden = 'Tides'\nWrite-Error \"no $garden\"");
    assert_eq!(code, Some(1));
    assert!(said.contains("This command : no Tides"), "{said}");
    assert!(!said.contains("$garden"), "{said}");
    assert!(!said.contains("projectTransferPassed"), "{said}");
}
