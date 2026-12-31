//! How much a program reads of the answer to what it had done: a run, a
//! transfer or a compare.

use super::reworked;
use crate::control::http::Reply;
use serde_json::{Map, Value, json};

/// How much of an answer a program wants to read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Length {
    pub brief: bool,
    /// How many lines of what a run printed, from its end.
    pub last_lines: Option<usize>,
}

impl Length {
    pub fn brief(brief: bool) -> Length {
        Length {
            brief,
            last_lines: None,
        }
    }

    /// `reply` in this length. An error stays whole.
    pub fn of(self, reply: Reply) -> Reply {
        if self == Length::default() {
            return reply;
        }
        reworked(reply, |mut answer| {
            if let Some(most) = self.last_lines {
                last_lines(&mut answer, most);
            }
            Ok(match self.brief {
                true => self::answer(&answer),
                false => answer,
            })
        })
    }
}

/// How a run, a transfer or a compare went, of its whole answer `full`:
/// what it says in words, and otherwise only what is out of the ordinary.
/// Its words name all that its lists do.
pub fn answer(full: &Value) -> Value {
    let mut short = Map::new();
    for key in ["exit_code", "same"] {
        if let Some(value) = full.get(key) {
            short.insert(key.into(), value.clone());
        }
    }
    let ordinary = |v: &Value| *v == false || *v == "" || *v == 0 || v.is_null();
    for key in [
        "stdout",
        "stderr",
        "error",
        "timed_out",
        "truncated",
        LINES_LEFT_OUT,
    ] {
        if !ordinary(&full[key]) {
            short.insert(key.into(), full[key].clone());
        }
    }
    Value::Object(short)
}

/// How many lines a program's `last_lines` cost it.
pub const LINES_LEFT_OUT: &str = "lines_left_out";

/// Keeps of what `answer` printed the last `most` lines of each stream,
/// and says how many it left out.
pub fn last_lines(answer: &mut Value, most: usize) {
    let mut gone = answer[LINES_LEFT_OUT].as_u64().unwrap_or(0);
    for stream in ["stdout", "stderr"] {
        let Some(text) = answer[stream].as_str() else {
            continue;
        };
        let from = last_from(text, most);
        gone += text[..from].lines().count() as u64;
        answer[stream] = json!(text[from..]);
    }
    if gone > 0 {
        answer[LINES_LEFT_OUT] = json!(gone);
    }
}

/// Where the last `most` lines of `text` begin. One that hasn't ended is
/// a line too.
pub(in crate::control) fn last_from(text: &str, most: usize) -> usize {
    if most == 0 {
        return text.len();
    }
    let whole = text.strip_suffix('\n').unwrap_or(text);
    let mut ends = whole.rmatch_indices('\n');
    ends.nth(most - 1).map_or(0, |(at, _)| at + 1)
}
