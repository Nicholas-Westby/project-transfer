//! Reading a custom type's pattern: a regular expression held to the whole
//! of a value. Reading one takes far longer than using it, and a sheet
//! checks what is typed on every frame, so the last ones read are kept.

use regex_automata::meta::Regex;
use regex_syntax::ParserBuilder;
use regex_syntax::ast::{self, Ast, Flag, GroupKind};
use regex_syntax::hir::{Hir, Look};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Longer than any pattern a person writes for one value.
pub const MAX_PATTERN_CHARS: usize = 1000;
/// What a pattern may grow to once read. A pattern can come from a paired
/// computer inside a command, and a short one can ask for a great deal:
/// this bounds the work before any of it is done.
const MAX_BUILT_BYTES: usize = 1 << 20;
/// How deep brackets may nest, for the same reason.
const MAX_NESTING: u32 = 50;
/// Twice what one command has read at most, so that a sheet which checks
/// every value on every frame finds all of its patterns here.
const KEPT: usize = 2 * super::MAX_TYPED_INPUTS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Unreadable {
    TooLong,
    /// It reads, but asks for more than `MAX_BUILT_BYTES`.
    TooMuch,
    /// What is wrong with it, in the parser's words.
    Syntax(String),
}

type Read = Result<Regex, Unreadable>;

/// A pattern and whether it ignores case.
type Key = (String, bool);

/// The patterns read last, each with when it was last asked for.
#[derive(Default)]
struct Kept {
    read: HashMap<Key, (Read, u64)>,
    asked: u64,
}

impl Kept {
    fn get(&mut self, key: &Key) -> Option<Read> {
        self.asked += 1;
        let (read, last) = self.read.get_mut(key)?;
        *last = self.asked;
        Some(read.clone())
    }

    /// Once full, in place of the one asked for longest ago. Dropping
    /// them all would have a sheet read each of its patterns again.
    fn put(&mut self, key: Key, made: Read) {
        if self.read.len() >= KEPT && !self.read.contains_key(&key) {
            let oldest = self.read.iter().min_by_key(|(_, (_, last))| *last);
            if let Some(key) = oldest.map(|(key, _)| key.clone()) {
                self.read.remove(&key);
            }
        }
        self.asked += 1;
        self.read.insert(key, (made, self.asked));
    }
}

static READ: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);

fn kept() -> std::sync::MutexGuard<'static, Kept> {
    READ.lock().unwrap_or_else(|e| e.into_inner())
}

/// The pattern as something to hold values against. It fits only a whole
/// value, whatever anchors the pattern has or lacks.
pub(super) fn read(pattern: &str, ignore_case: bool) -> Read {
    let key = (pattern.to_string(), ignore_case);
    if let Some(found) = kept().get(&key) {
        return found;
    }
    // Not under the lock: a pattern that takes long to read in the window
    // doesn't keep a run's check of another one waiting.
    let made = build(pattern, ignore_case);
    kept().put(key, made.clone());
    made
}

fn build(pattern: &str, ignore_case: bool) -> Read {
    if pattern.chars().count() > MAX_PATTERN_CHARS {
        return Err(Unreadable::TooLong);
    }
    let hir = ParserBuilder::new()
        .case_insensitive(ignore_case)
        .nest_limit(MAX_NESTING)
        .build()
        .parse(&plain_classes(pattern))
        .map_err(|e| Unreadable::Syntax(in_a_line(&e)))?;
    // Put together from the parts rather than as text around the pattern,
    // which a bracket or a comment in the pattern could break out of.
    let whole = Hir::concat(vec![Hir::look(Look::Start), hir, Hir::look(Look::End)]);
    Regex::builder()
        .configure(Regex::config().nfa_size_limit(Some(MAX_BUILT_BYTES)))
        .build_from_hir(&whole)
        .map_err(|e| match e.size_limit() {
            Some(_) => Unreadable::TooMuch,
            None => Unreadable::Syntax(e.to_string()),
        })
}

/// Whether the pattern turns upper and lower case on or off itself, as
/// `(?i)` does. A type says of itself what its tick says, so one whose
/// pattern says otherwise is not saved.
pub(super) fn sets_case(pattern: &str) -> bool {
    let parsed = ast::parse::ParserBuilder::new()
        .nest_limit(MAX_NESTING)
        .build()
        .parse(&plain_classes(pattern));
    parsed.is_ok_and(|ast| case_set_in(&ast))
}

fn case_set_in(ast: &Ast) -> bool {
    let sets = |flags: &ast::Flags| flags.flag_state(Flag::CaseInsensitive).is_some();
    match ast {
        Ast::Flags(set) => sets(&set.flags),
        Ast::Group(group) => {
            let own = match &group.kind {
                GroupKind::NonCapturing(flags) => sets(flags),
                _ => false,
            };
            own || case_set_in(&group.ast)
        }
        Ast::Repetition(repeated) => case_set_in(&repeated.ast),
        Ast::Alternation(either) => either.asts.iter().any(case_set_in),
        Ast::Concat(row) => row.asts.iter().any(case_set_in),
        _ => false,
    }
}

/// The parser's complaint without the drawing it comes with.
fn in_a_line(e: &regex_syntax::Error) -> String {
    match e {
        regex_syntax::Error::Parse(e) => e.kind().to_string(),
        regex_syntax::Error::Translate(e) => e.kind().to_string(),
        other => other.to_string(),
    }
}

/// `\d`, `\w` and `\s` as most people mean them: the digits 0 to 9, the
/// letters a to z with digits and the underscore, and the space, tab and
/// line-break characters. Left alone they would also take every other
/// script's digits and letters, which the program a value is for rarely
/// expects. Their opposites follow, and so do all of them inside brackets.
fn plain_classes(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('d') => out.push_str("[0-9]"),
            Some('D') => out.push_str("[^0-9]"),
            Some('w') => out.push_str("[0-9A-Za-z_]"),
            Some('W') => out.push_str("[^0-9A-Za-z_]"),
            // The space as an escape: a pattern with `(?x)` drops a bare
            // one, also between brackets.
            Some('s') => out.push_str(r"[\t\n\x0B\x0C\r\x20]"),
            Some('S') => out.push_str(r"[^\t\n\x0B\x0C\r\x20]"),
            // Any other escape, a written-out backslash included, as it is.
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_classes_are_written_out_and_nothing_else_changes() {
        assert_eq!(plain_classes(r"\d+\.\d"), r"[0-9]+\.[0-9]");
        assert_eq!(plain_classes(r"[\w-]\W"), "[[0-9A-Za-z_]-][^0-9A-Za-z_]");
        // The space as an escape: a pattern with (?x) drops a bare one.
        assert_eq!(
            plain_classes(r"\s\S"),
            r"[\t\n\x0B\x0C\r\x20][^\t\n\x0B\x0C\r\x20]"
        );
        assert_eq!(plain_classes(r"\\d\\\d"), r"\\d\\[0-9]");
        assert_eq!(plain_classes(r"\p{L}\x41\b\"), r"\p{L}\x41\b\");
        assert_eq!(plain_classes("плюс é"), "плюс é");
    }

    #[test]
    fn a_comment_at_the_end_of_a_pattern_does_not_swallow_the_end_of_the_value() {
        let re = read("(?x) a b # the letters", false).unwrap();
        assert!(re.is_match("ab"));
        assert!(!re.is_match("abc"));
    }

    #[test]
    fn says_why_a_pattern_cannot_be_read() {
        assert_eq!(
            read("(", false).unwrap_err(),
            Unreadable::Syntax("unclosed group".into())
        );
        assert_eq!(
            read(&"a".repeat(MAX_PATTERN_CHARS + 1), false).unwrap_err(),
            Unreadable::TooLong
        );
        assert_eq!(
            read(r"(\pL{1000}){1000}", false).unwrap_err(),
            Unreadable::TooMuch
        );
        let deep = format!("{}a{}", "(".repeat(60), ")".repeat(60));
        assert!(matches!(read(&deep, false), Err(Unreadable::Syntax(_))));
    }

    #[test]
    fn a_full_store_drops_only_the_pattern_asked_for_longest_ago() {
        let mut kept = Kept::default();
        let key = |n: usize| (format!("p{n}"), false);
        for n in 0..KEPT {
            kept.put(key(n), Err(Unreadable::TooLong));
        }
        // Asked for again, so the next one in is not at its cost.
        assert!(kept.get(&key(0)).is_some());
        kept.put(key(KEPT), Err(Unreadable::TooLong));
        assert!(kept.get(&key(0)).is_some());
        assert!(kept.get(&key(1)).is_none());
        assert!((2..=KEPT).all(|n| kept.get(&key(n)).is_some()));
    }

    #[test]
    fn the_same_pattern_reads_apart_with_and_without_case() {
        assert!(!read("ab", false).unwrap().is_match("AB"));
        assert!(read("ab", true).unwrap().is_match("AB"));
        assert!(!read("ab", false).unwrap().is_match("AB"));
    }
}
