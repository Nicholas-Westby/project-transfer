//! The log file in the data home, plus stderr while developing.

use anyhow::Context;
use std::path::Path;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

/// Keep the log folder from growing without bound.
const KEEP_DAYS: usize = 14;

/// Starts logging to `<logs_dir>/project-transfer.<date>.log` (a new file each
/// day) and to stderr, at `info` unless `RUST_LOG` says otherwise. Keep the
/// guard alive for as long as the app runs: dropping it flushes the file.
pub fn init(logs_dir: &Path) -> anyhow::Result<WorkerGuard> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    init_with_filter(logs_dir, filter)
}

fn init_with_filter(logs_dir: &Path, filter: EnvFilter) -> anyhow::Result<WorkerGuard> {
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("project-transfer")
        .filename_suffix("log")
        .max_log_files(KEEP_DAYS)
        .build(logs_dir)
        .with_context(|| format!("could not open a log file in {}", logs_dir.display()))?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    // What opens a note's link logs the address below this level, and notes
    // stay out of the log, also with `RUST_LOG=debug`.
    let filter = filter.add_directive("webbrowser=info".parse()?);
    // A second init (another test, say) keeps the first subscriber; that is
    // harmless, so it is not an error.
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_ansi(false).with_writer(writer))
        .with(fmt::layer().with_writer(std::io::stderr))
        .try_init();
    log_panics();
    Ok(guard)
}

/// Sends a fault in any thread or task to the log as well. An installed
/// copy has no terminal, so the usual message alone reaches nobody, and
/// what the app says of such a fault points at the log.
fn log_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |fault| {
            tracing::error!("{}", one_line(&fault.to_string()));
            usual(fault);
        }));
    });
}

/// `text` with its line breaks escaped, for a reason that may quote a file
/// name, so each warning stays one line to read and search.
pub fn one_line(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(['\n', '\r']) {
        text.replace('\n', "\\n").replace('\r', "\\r").into()
    } else {
        text.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_line_breaks_are_escaped() {
        assert_eq!(one_line("two\nlines\r\n"), "two\\nlines\\r\\n");
        let plain = "\"same.txt\" is not a file";
        assert_eq!(one_line(plain), plain);
    }

    #[test]
    fn writes_events_to_a_dated_file_in_the_logs_folder() {
        let dir = tempfile::tempdir().unwrap();
        let guard = init_with_filter(
            dir.path(),
            EnvFilter::new("project_transfer::logging=info,webbrowser=trace"),
        )
        .unwrap();
        tracing::info!("logging test marker");
        tracing::debug!(target: "webbrowser::common", "https://seeds.example/tomato");
        // An installed copy has no terminal: a fault in a task is only
        // ever seen if the log has it.
        let fault = std::thread::spawn(|| panic!("a fault\nwith two lines"));
        assert!(fault.join().is_err());
        drop(guard);
        let files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1, "{files:?}");
        let name = files[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("project-transfer.") && name.ends_with(".log"),
            "{name}"
        );
        let body = std::fs::read_to_string(&files[0]).unwrap();
        assert!(body.contains("logging test marker"), "{body}");
        assert!(!body.contains("seeds.example"), "{body}");
        let fault = body.lines().find(|l| l.contains("a fault"));
        let fault = fault.unwrap_or_else(|| panic!("the log has no word of the fault: {body}"));
        assert!(
            fault.contains(" ERROR ") && fault.contains("panicked at "),
            "{fault}"
        );
        assert!(fault.ends_with("a fault\\nwith two lines"), "{fault}");
    }
}
