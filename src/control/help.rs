//! The instructions for the control API: one text, shown in the app's
//! Help to copy for an AI assistant and served by the API itself.

use crate::input_types::{BUILTINS, InputType};
use std::path::Path;

/// What the instructions say about this copy of the app.
pub struct Info<'a> {
    /// Where the API listens, such as `http://127.0.0.1:47821`.
    pub url: &'a str,
    /// The file with the address and the token.
    pub file: &'a Path,
    /// This computer's name in Project Transfer.
    pub computer: &'a str,
}

/// The text, with `{url}`, `{file}` and `{computer}` where this copy's
/// own go, `{file_sh}` where the file goes as a shell reads it, and
/// `{types}` where the app's own types of input are listed. Its
/// paragraphs are one line each, so that a terminal, an assistant and the
/// app's Help each wrap them to their own width.
const TEXT: &str = include_str!("help.md");

/// The app's own types, one to a line, each with what fits it and what
/// doesn't. Written from the types themselves, so the help can't tell a
/// program anything the checks don't do.
fn types() -> String {
    let lines: Vec<String> = BUILTINS
        .iter()
        .map(|b| {
            let about = InputType::builtin(b.id).described();
            format!("- `{}` ({}): {about}", b.id, b.name)
        })
        .collect();
    lines.join("\n")
}

/// Everything a program, or an assistant writing one, needs to use the
/// API. It names the file that holds the token, never the token.
pub fn instructions(info: &Info) -> String {
    let file = info.file.display().to_string();
    // In single quotes a shell takes every character as it is, but for
    // the quote itself.
    let quoted = format!("'{}'", file.replace('\'', "'\\''"));
    let types = types();
    let fills = [
        ("{url}", info.url),
        ("{file}", file.as_str()),
        ("{file_sh}", quoted.as_str()),
        ("{computer}", info.computer),
        ("{types}", types.as_str()),
    ];
    // In one pass, so a name that holds a placeholder stays as typed.
    let mut out = String::with_capacity(TEXT.len() + 256);
    let mut rest = TEXT;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match fills.iter().find(|(key, _)| rest.starts_with(key)) {
            Some((key, value)) => {
                out.push_str(value);
                rest = &rest[key.len()..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::commands::{Offered, listed};
    use crate::control::run::{Collected, Ended, RunBody, result};
    use crate::input_types::TypedInput;
    use crate::protocol::RemoteCommand;

    fn text() -> String {
        instructions(&Info {
            url: "http://127.0.0.1:50123",
            file: Path::new("/home/me/.local/share/Project Transfer/control-api.json"),
            computer: "Studio Amber Otter",
        })
    }

    #[test]
    fn the_instructions_are_about_this_copy_of_the_app() {
        let text = text();
        assert!(text.contains("it is called \"Studio Amber Otter\""));
        assert!(text.contains("answers at http://127.0.0.1:50123,"));
        assert!(text.contains("/home/me/.local/share/Project Transfer/control-api.json"));
        // No address but this copy's, and no placeholder left over.
        let here = text.matches("http://127.0.0.1:50123").count();
        assert_eq!(text.matches("http://127.0.0.1:").count(), here, "{text}");
        assert!(!text.contains("{file") && !text.contains("{url}"), "{text}");
    }

    /// A command line shows to every user of the computer, and the address
    /// in an old copy of this text may be another program's by now.
    #[test]
    fn the_examples_take_the_address_and_the_token_from_the_file() {
        let text = text();
        let calls: Vec<&str> = text.lines().filter(|l| l.contains("curl -s")).collect();
        assert_eq!(calls.len(), 2, "{calls:#?}");
        for call in calls {
            let call = call.trim_start();
            let piped = "printf 'Authorization: Bearer %s' \"$TOKEN\" | curl -s -H @- \"$URL/v1/";
            assert!(call.starts_with(piped), "{call}");
        }
        assert!(!text.contains("-H \"Authorization"), "{text}");
        let file = "FILE='/home/me/.local/share/Project Transfer/control-api.json'\n";
        assert!(text.contains(file), "{text}");
    }

    /// Changed in one place only, the text would tell programs wrong.
    #[test]
    fn the_limits_the_instructions_give_are_the_ones_in_force() {
        use crate::control::commands::{ASK_WAIT, LEFT_ALONE};
        use crate::control::run::{MOST_SECONDS, OUTPUT_ROOM, USUAL_SECONDS};
        use crate::remote_commands::MAX_INPUT_BYTES;
        let text = text();
        let says = |part: String| assert!(text.contains(&part), "{part}");
        says(format!("of at most {} KiB", MAX_INPUT_BYTES / 1024));
        says(format!("1 to {MOST_SECONDS}. Left out, {USUAL_SECONDS}."));
        says(format!("more than {} MiB", OUTPUT_ROOM / (1024 * 1024)));
        let wait = ASK_WAIT.as_secs();
        says(format!("can take {wait} seconds to give up on"));
        assert_eq!(LEFT_ALONE.as_secs(), 60, "the text says a minute");
    }

    #[test]
    fn every_type_is_listed_with_what_fits_it_and_what_does_not() {
        let text = text();
        assert!(!text.contains("{types}"), "{text}");
        for b in BUILTINS {
            let line = format!("- `{}` ({}): {}", b.id, b.name, b.accepts);
            assert!(text.contains(&line), "{line}");
            for example in b.valid.iter().chain(b.invalid) {
                let shown = example.replace('\n', "\\n");
                assert!(example.is_empty() || text.contains(&shown), "{example}");
            }
        }
        assert!(text.contains("- `integer` (Whole number): "), "{text}");
        assert!(text.contains(" Fits: `42`, `-7`, `0`. Doesn't fit: `4.5`,"));
        assert!(text.contains("- `custom`: a type the other computer's user made"));
    }

    #[test]
    fn the_file_is_quoted_for_a_shell_whatever_its_path_holds() {
        let text = instructions(&Info {
            url: "http://127.0.0.1:50123",
            file: Path::new("/home/o'brien/it's $HOME `x`/control-api.json"),
            computer: "Studio Amber Otter",
        });
        let quoted = "      FILE='/home/o'\\''brien/it'\\''s $HOME `x`/control-api.json'\n";
        assert!(text.contains(quoted), "{text}");
    }

    #[test]
    fn a_name_that_looks_like_a_placeholder_stays_as_typed() {
        let text = instructions(&Info {
            url: "http://127.0.0.1:50123",
            file: Path::new("/home/{computer}/control-api.json"),
            computer: "{url} {file}",
        });
        assert!(text.contains("it is called \"{url} {file}\""), "{text}");
        assert!(text.contains("      /home/{computer}/control-api.json\n"));
    }

    #[test]
    fn the_examples_are_json_a_program_could_send_and_get() {
        let text = text();
        // Each indented block that starts with a brace, as one string.
        let mut blocks: Vec<String> = Vec::new();
        let mut open = false;
        for line in text.lines() {
            let code = line.strip_prefix("    ");
            match code {
                Some(c) if open => blocks.last_mut().unwrap().push_str(c),
                Some(c) if c.starts_with('{') => {
                    blocks.push(c.to_string());
                    open = true;
                }
                _ => open = false,
            }
        }
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        for b in &blocks {
            let parsed: Result<serde_json::Value, _> = serde_json::from_str(b);
            assert!(parsed.is_ok(), "{b}: {parsed:?}");
        }
        // With the fields the API really answers with, so the two can't
        // drift apart.
        let keys = |v: &serde_json::Value| -> Vec<String> {
            v.as_object().unwrap().keys().cloned().collect()
        };
        let cmd = Offered {
            computer: uuid::Uuid::nil(),
            computer_name: "Desktop".into(),
            command: RemoteCommand {
                project: uuid::Uuid::nil(),
                project_name: "garden".into(),
                id: uuid::Uuid::nil(),
                label: "Token".into(),
                line: "./scripts/token.sh \"$INPUT_ENVIRONMENT\"".into(),
                description: String::new(),
                input_types: vec![TypedInput {
                    var: "INPUT_ENVIRONMENT".into(),
                    kind: InputType::builtin("name"),
                }],
                os: crate::model::Os::MacOs,
            },
        };
        let list: serde_json::Value = serde_json::from_str(&blocks[0]).unwrap();
        assert_eq!(keys(&list), ["commands", "unreachable"]);
        assert_eq!(keys(&list["commands"][0]), keys(&listed(&cmd)));
        // The input, word for word: what a type takes is said in one place.
        let shown = &list["commands"][0];
        assert_eq!(shown["command"], cmd.command.line);
        assert_eq!(shown["inputs"], listed(&cmd)["inputs"]);
        assert!(RunBody::read(blocks[1].as_bytes()).is_ok(), "{}", blocks[1]);
        let out = Collected::with_room(8);
        let answer = result(&cmd, &out, &Ended::TimedOut, Default::default());
        let shown: serde_json::Value = serde_json::from_str(&blocks[2]).unwrap();
        assert_eq!(keys(&shown), keys(&answer));
    }
}
