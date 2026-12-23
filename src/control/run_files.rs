//! An input that takes files, as a program gives it: the full path of a
//! file on this computer, or for one that takes several, a list of them.
//! The files are looked at before the run is asked for, and every problem
//! with them is in one answer, so a program fixes them in one go.

use super::http::Reply;
use crate::input_types::Files;
use crate::protocol::RemoteCommand;
use crate::run_files::{self, Local, Origin};
use serde_json::{Value, json};
use std::path::PathBuf;

/// The paths in `value`, given for `var`, which takes `takes`.
pub fn paths_in(value: &Value, var: &str, takes: Files) -> Result<Vec<PathBuf>, Reply> {
    let wrong = || {
        let what = match takes {
            Files::One => "the full path of a file on this computer, as a string",
            Files::AtLeastOne => "a list of full paths of files on this computer, at least one",
            Files::Any => "a list of full paths of files on this computer, or [] for none",
        };
        Reply::error(400, format!("The value for {var} must be {what}."))
    };
    let texts: Vec<&str> = match value {
        Value::String(one) => vec![one],
        // A list for one file too: how many it takes is said with the rest.
        Value::Array(items) => {
            let texts = items.iter().map(Value::as_str);
            texts.collect::<Option<_>>().ok_or_else(wrong)?
        }
        _ => return Err(wrong()),
    };
    if texts.iter().any(|t| t.is_empty()) {
        return Err(wrong());
    }
    Ok(texts.into_iter().map(PathBuf::from).collect())
}

/// What `c` needs for `var`, which takes `takes`, when it wasn't given.
pub fn missing(label: &str, var: &str, takes: Files) -> Reply {
    let what = match takes {
        Files::One => "a file: give its full path on this computer".to_string(),
        Files::AtLeastOne => {
            "files: give a list of the full paths of one or more on this computer".to_string()
        }
        Files::Any => {
            "files: give a list of their full paths on this computer, or [] for none".to_string()
        }
    };
    Reply::error(
        400,
        format!("`{label}` needs {what}, as {var} under \"inputs\"."),
    )
}

/// The files given for `c`'s inputs, looked at for the system the command
/// runs on.
pub fn gathered(c: &RemoteCommand, chosen: &[(String, Vec<PathBuf>)]) -> Result<Vec<Local>, Reply> {
    run_files::gather(&c.file_inputs(), chosen, c.os, Origin::Afar).map_err(|found| {
        let each: Vec<Value> = found
            .iter()
            .map(|p| json!({ "input": p.var, "problem": p.text }))
            .collect();
        let error = format!(
            "`{}` didn't run: the files given for it can't be sent. {}",
            c.label,
            run_files::said(&found)
        );
        Reply::json(400, &json!({ "error": error, "problems": each }))
    })
}

/// What a run's answer says it sent: each file by its input, the name its
/// copy has, and its size.
pub fn sent(files: &[Local]) -> Value {
    let each = files
        .iter()
        .map(|f| json!({ "input": f.var, "name": f.name, "bytes": f.size }));
    Value::Array(each.collect())
}
