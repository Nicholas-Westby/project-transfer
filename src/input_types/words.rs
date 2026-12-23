//! How a type is put to whoever fills a value in: under a box, in a menu,
//! and in the help.

use super::{InputType, Kind};

impl InputType {
    /// What to type, as the line under a box says it: "A whole number,
    /// such as 42."
    pub fn hint(&self) -> String {
        match (self.custom(), self.known()) {
            // Where this is shown, a backtick starts or ends mono.
            (Some(c), _) => match c.valid.first() {
                Some(example) => {
                    let example = unticked(&one_line(example));
                    format!("{}, such as {example}.", unticked(&c.name))
                }
                None => format!("{}.", unticked(&c.name)),
            },
            (_, Some(b)) => format!("{}.", capitalized(b.must_be)),
            (_, None) => "A type only a newer version of Project Transfer knows.".to_string(),
        }
    }

    /// What to do about a box left empty: "Enter a whole number, such as
    /// 42."
    pub fn ask(&self) -> String {
        match (self.custom(), self.known()) {
            (Some(c), _) => match c.valid.first() {
                Some(example) => format!(
                    "Enter a value that fits the type “{}”, such as {}.",
                    c.name,
                    one_line(example)
                ),
                None => format!("Enter a value that fits the type “{}”.", c.name),
            },
            (_, Some(b)) if b.kind == Kind::Boolean => "Choose true or false.".to_string(),
            _ if self.some_text() => "Enter some text. This input is required.".to_string(),
            (_, Some(b)) => format!("Enter {}.", b.must_be),
            (_, None) => "Update Project Transfer to fill this in.".to_string(),
        }
    }

    /// The type and the rule, for whoever decides about a command by
    /// reading it: "Any text, required. Any text with something …"
    pub fn rule(&self) -> String {
        let required = match self.needs_answer() {
            Some(true) => ", required",
            Some(false) | None => "",
        };
        format!("{}{required}. {}", self.name(), self.accepts())
    }

    /// The rule and the examples in one paragraph, the examples in
    /// backticks, as the help and the small print in the window set them
    /// in mono.
    pub fn described(&self) -> String {
        let (valid, invalid) = (listed(&self.valid()), listed(&self.invalid()));
        let mut said = match self.custom() {
            Some(c) => c.marked(),
            None => self.accepts(),
        };
        if !valid.is_empty() {
            said.push_str(&format!(" Fits: {valid}."));
        }
        if !invalid.is_empty() {
            said.push_str(&format!(" Doesn't fit: {invalid}."));
        }
        said
    }
}

fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// An example within a sentence: a line break in it is written `\n`.
pub(super) fn one_line(example: &str) -> String {
    example.replace("\r\n", "\\n").replace(['\n', '\r'], "\\n")
}

/// A backtick would start or end the mono early, so it becomes a
/// straight quote.
fn unticked(text: &str) -> String {
    text.replace('`', "'")
}

/// An example between backticks, which set it in mono.
fn mono(example: &str) -> String {
    format!("`{}`", unticked(&one_line(example)))
}

/// Examples in a row. One that can't be seen is said in words.
fn listed(examples: &[String]) -> String {
    let shown: Vec<String> = examples
        .iter()
        .map(|e| match e.is_empty() {
            true => "an empty value".to_string(),
            false => mono(e),
        })
        .collect();
    shown.join(", ")
}

#[cfg(test)]
mod tests {
    use super::super::{BUILTINS, CustomType, InputType, InputTypeId};

    fn ticket(valid: &[&str]) -> InputType {
        InputType::Custom(CustomType {
            id: InputTypeId::new_v4(),
            name: "Ticket number".into(),
            pattern: "[A-Z]{2}-[0-9]{4}".into(),
            ignore_case: false,
            several_lines: false,
            allow_empty: false,
            valid: valid.iter().map(|v| v.to_string()).collect(),
            invalid: vec!["ab`1".into()],
        })
    }

    #[test]
    fn a_box_says_what_to_type_and_what_to_do_when_it_is_left_empty() {
        let hints: Vec<(String, String)> = ["integer", "boolean", "line", "json"]
            .iter()
            .map(|id| InputType::builtin(id))
            .map(|t| (t.hint(), t.ask()))
            .collect();
        assert_eq!(
            hints,
            [
                (
                    "A whole number, such as 42.".to_string(),
                    "Enter a whole number, such as 42.".to_string()
                ),
                (
                    "True or false.".to_string(),
                    "Choose true or false.".to_string()
                ),
                (
                    "One line of text.".to_string(),
                    "Enter one line of text.".to_string()
                ),
                (
                    "Valid JSON, such as {\"name\": \"Ada\"}.".to_string(),
                    "Enter valid JSON, such as {\"name\": \"Ada\"}.".to_string()
                ),
            ]
        );
        let t = ticket(&["AB-1234"]);
        assert_eq!(t.hint(), "Ticket number, such as AB-1234.");
        assert_eq!(
            t.ask(),
            "Enter a value that fits the type “Ticket number”, such as AB-1234."
        );
        // An example of several lines stays in the sentence, and a
        // backtick doesn't set the rest of it in mono.
        let lines = ticket(&["AB-1234\nCD-`5678"]);
        assert_eq!(lines.hint(), "Ticket number, such as AB-1234\\nCD-'5678.");
        assert!(lines.ask().ends_with("such as AB-1234\\nCD-`5678."));
        let bare = ticket(&[]);
        assert_eq!(bare.hint(), "Ticket number.");
        assert_eq!(
            bare.ask(),
            "Enter a value that fits the type “Ticket number”."
        );
        let newer = InputType::builtin("phase_of_the_moon");
        assert!(newer.hint().contains("newer version"));
        assert!(newer.ask().starts_with("Update Project Transfer"));
    }

    #[test]
    fn a_type_is_described_with_what_fits_and_what_does_not() {
        assert_eq!(
            InputType::builtin("boolean").described(),
            "The word true or the word false, in small letters. Fits: `true`, `false`. Doesn't \
             fit: `yes`, `1`, `True`."
        );
        assert_eq!(
            InputType::builtin("line").described(),
            "Text on one line, with something to read in it: not empty, and not only spaces. Fits: `Fix the login page`, `v2.4 (beta)`. \
             Doesn't fit: an empty value, `first line\\nsecond line`."
        );
        assert!(
            InputType::builtin("text")
                .described()
                .ends_with("Fits: `Fix the login page`, `v2.4 (beta)`.")
        );
        assert!(
            ticket(&["AB-1234"])
                .described()
                .ends_with("Fits: `AB-1234`. Doesn't fit: `ab'1`.")
        );
    }

    #[test]
    fn a_pattern_is_set_apart_from_the_words_around_it() {
        let said = ticket(&["AB-1234"]).described();
        assert!(
            said.starts_with("Text that fits the pattern `[A-Z]{2}-[0-9]{4}`, upper"),
            "{said}"
        );
        // One with the mark that sets it apart stays as written.
        let InputType::Custom(mut odd) = ticket(&["a`b"]) else {
            unreachable!()
        };
        odd.pattern = "a`b".into();
        let said = InputType::Custom(odd).described();
        assert!(
            said.starts_with("Text that fits the pattern a`b, upper"),
            "{said}"
        );
    }

    #[test]
    fn every_type_of_the_apps_own_reads_as_sentences() {
        for b in BUILTINS {
            let t = InputType::builtin(b.id);
            for said in [t.hint(), t.ask(), t.accepts()] {
                assert!(said.ends_with('.'), "{said}");
                assert!(said.starts_with(char::is_uppercase), "{said}");
            }
            assert!(b.name.starts_with(char::is_uppercase), "{}", b.name);
            assert!(b.must_be.starts_with(char::is_lowercase), "{}", b.must_be);
        }
    }
}
