//! The types a proposal gives a command's inputs, by name: the app's own
//! by their ids, or the ones this computer's user made, by the names they
//! gave them. A command carries the whole of a type it uses, so what it
//! keeps of one this computer's user made is that type as their Settings
//! have it when they accept (`current`), not as it was when the proposal
//! came: they may have changed it since, and every command that uses it
//! follows it.

use crate::input_types::{BUILTINS, CustomType, InputType, TypedInput, find};

/// What ends the name of a type for an input that must have an answer.
const REQUIRED: &str = " (required)";

/// The type `name` is on this computer: one of the app's own by its id,
/// or else one its user made, by its name whatever its case. `name` can
/// also ask that the input must have an answer (`required_name`), unless
/// a type here goes by just that name.
pub fn resolve(name: &str, custom: &[CustomType]) -> Option<InputType> {
    let name = name.trim();
    called(name, custom).or_else(|| {
        let kind = called(name.strip_suffix(REQUIRED)?, custom)?;
        Some(kind.required())
    })
}

fn called(name: &str, custom: &[CustomType]) -> Option<InputType> {
    if find(name).is_some() {
        return Some(InputType::builtin(name));
    }
    let wanted = name.to_lowercase();
    let made = custom
        .iter()
        .find(|c| c.name.trim().to_lowercase() == wanted);
    made.map(|c| InputType::Custom(c.clone()))
}

/// `types` with each type this computer's user made as `custom`, their
/// Settings, has it now, found by its id, so also through a new name; and
/// the names of those gone from there, which keep the copy they had.
pub fn current(types: &[TypedInput], custom: &[CustomType]) -> (Vec<TypedInput>, Vec<String>) {
    let mut gone = Vec::new();
    let now = types.iter().map(|t| {
        let InputType::Custom(then) = t.kind.base() else {
            return t.clone();
        };
        match custom.iter().find(|c| c.id == then.id) {
            Some(c) => TypedInput {
                var: t.var.clone(),
                kind: t.kind.with_base(InputType::Custom(c.clone())),
            },
            None => {
                gone.push(then.name.clone());
                t.clone()
            }
        }
    });
    (now.collect(), gone)
}

/// The type `name` for an input that must have an answer, as a proposal
/// names it. A version from before inputs could be required has no type of
/// that name and refuses the proposal, rather than take the input in as
/// one that may be left empty.
pub fn required_name(name: &str) -> String {
    format!("{name}{REQUIRED}")
}

/// The names `resolve` knows, for a program that gave another: the app's
/// own ids, then the names of the types this computer's user made.
pub fn type_names(custom: &[CustomType]) -> String {
    let own: Vec<String> = BUILTINS.iter().map(|b| format!("`{}`", b.id)).collect();
    let made: Vec<String> = custom.iter().map(|c| format!("`{}`", c.name)).collect();
    match made.is_empty() {
        true => format!("{}.", own.join(", ")),
        false => format!(
            "{}, and the ones made there: {}.",
            own.join(", "),
            made.join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag() -> CustomType {
        CustomType {
            id: uuid::Uuid::from_u128(7),
            name: "Release tag".into(),
            pattern: r"v\d+\.\d+".into(),
            ignore_case: false,
            several_lines: false,
            allow_empty: false,
            valid: vec!["v2.4".into()],
            invalid: vec![],
        }
    }

    #[test]
    fn an_id_of_the_apps_own_finds_that_type() {
        assert_eq!(resolve("integer", &[]), Some(InputType::builtin("integer")));
        assert_eq!(resolve(" name ", &[]), Some(InputType::builtin("name")));
        assert_eq!(resolve("text", &[]), Some(InputType::builtin("text")));
        assert_eq!(resolve("Integer", &[]), None, "ids are as written");
    }

    #[test]
    fn a_name_finds_the_type_this_computers_user_made_in_any_case() {
        let made = [tag()];
        assert_eq!(
            resolve("release TAG", &made),
            Some(InputType::Custom(tag()))
        );
        assert_eq!(resolve("Release tags", &made), None);
        assert_eq!(
            resolve("Release tag", &[]),
            None,
            "made on another computer"
        );
    }

    #[test]
    fn a_name_can_ask_that_the_input_must_have_an_answer() {
        assert_eq!(required_name("text"), "text (required)");
        let loose = CustomType {
            allow_empty: true,
            ..tag()
        };
        assert_eq!(
            resolve(&required_name("text"), &[]),
            Some(InputType::builtin("text").required())
        );
        assert_eq!(
            resolve(&required_name("release tag"), std::slice::from_ref(&loose)),
            Some(InputType::Custom(loose).required())
        );
        // One that always has to stays as it is.
        assert_eq!(
            resolve(&required_name("integer"), &[]),
            Some(InputType::builtin("integer"))
        );
        assert_eq!(
            resolve(&required_name("Release tag"), &[tag()]),
            Some(InputType::Custom(tag()))
        );
        assert_eq!(resolve(&required_name("Release tags"), &[tag()]), None);
        assert_eq!(resolve(" (required)", &[tag()]), None);
        // A type made here under that very name is that type.
        let named = CustomType {
            name: "Text (required)".into(),
            ..tag()
        };
        assert_eq!(
            resolve(&required_name("text"), std::slice::from_ref(&named)),
            Some(InputType::Custom(named))
        );
    }

    #[test]
    fn a_type_as_settings_have_it_now_leaves_an_input_as_required_as_it_was() {
        let loose = CustomType {
            allow_empty: true,
            ..tag()
        };
        let input = |kind: InputType| TypedInput {
            var: "INPUT_TAG".into(),
            kind,
        };
        let proposed = [input(InputType::Custom(loose.clone()).required())];
        let wider = CustomType {
            pattern: ".*".into(),
            ..loose
        };
        let (now, gone) = current(&proposed, std::slice::from_ref(&wider));
        assert_eq!(now, [input(InputType::Custom(wider).required())]);
        assert!(gone.is_empty());
        // Gone from Settings, it keeps the copy it had, and is said to be.
        let (now, gone) = current(&proposed, &[]);
        assert_eq!(
            (now.as_slice(), gone),
            (&proposed[..], vec!["Release tag".into()])
        );
    }

    #[test]
    fn the_names_known_are_listed_for_a_program_that_gave_another() {
        let all = type_names(&[tag()]);
        assert!(all.starts_with("`text`, `line`, `integer`"), "{all}");
        assert!(
            all.ends_with(", and the ones made there: `Release tag`."),
            "{all}"
        );
        assert!(type_names(&[]).ends_with("`files`."));
    }
}
