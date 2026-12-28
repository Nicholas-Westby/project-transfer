//! What Home says: one sentence for all the projects of a group, and how
//! each of them stands with the other computer.

use super::side_marks::Whose;
use super::widgets::plural;
use crate::core::Checked;
use crate::transfer::check::{Found, Side};

/// How a project stands, for its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// What can go which way, each with its words.
    Differs(Vec<(Whose, String)>),
    Same,
    /// Its two copies couldn't be compared.
    Failed,
    Unchecked,
}

impl Standing {
    pub fn of(checked: Option<&Checked>, peer: &str) -> Standing {
        let Some(c) = checked else {
            return Standing::Unchecked;
        };
        let (Ok(found), Some(n)) = (&c.found, c.counts()) else {
            return Standing::Failed;
        };
        let described = match found {
            Found::Same => return Standing::Same,
            Found::NotThere { .. } => {
                return Standing::Differs(vec![(Whose::Here, format!("Not on {peer} yet"))]);
            }
            Found::Newer(n) => n.description,
        };
        let mut parts = Vec::new();
        for (whose, files, side, way) in [
            (Whose::Here, n.here, Side::Here, "to push"),
            (Whose::There, n.there, Side::There, "to pull"),
        ] {
            match files {
                0 if described == Some(side) => parts.push((whose, format!("Description {way}"))),
                0 => {}
                files => parts.push((whose, format!("{files} {way}"))),
            }
        }
        if n.both > 0 {
            parts.push((Whose::Both, format!("{} changed on both", n.both)));
        }
        match parts.is_empty() {
            true => Standing::Same,
            false => Standing::Differs(parts),
        }
    }

    /// All of it as text, for a screen reader and to measure it.
    pub fn words(&self, peer: &str) -> String {
        match self {
            Standing::Differs(parts) => {
                let words: Vec<&str> = parts.iter().map(|(_, w)| w.as_str()).collect();
                words.join(", ")
            }
            Standing::Same => format!("Matches {peer}"),
            Standing::Failed => "Couldn't compare".into(),
            Standing::Unchecked => "Not checked yet".into(),
        }
    }
}

/// Home's heading: the answer to whether anything is to be done.
pub fn heading(all: &[Standing], peer: &str) -> String {
    let total = all.len() as u64;
    let count = |f: fn(&Standing) -> bool| all.iter().filter(|s| f(s)).count() as u64;
    let differ = count(|s| matches!(s, Standing::Differs(_)));
    let failed = count(|s| *s == Standing::Failed);
    let unchecked = count(|s| *s == Standing::Unchecked);
    if unchecked == total {
        return "Not checked yet".into();
    }
    if differ > 0 {
        return match (differ, total) {
            (_, 1) => format!("This project differs from {peer}"),
            (1, _) => format!("1 project of {total} differs from {peer}"),
            (2, 2) => format!("Both projects differ from {peer}"),
            _ if differ == total => format!("All {total} projects differ from {peer}"),
            _ => format!("{differ} of {total} projects differ from {peer}"),
        };
    }
    if failed > 0 {
        return format!(
            "{} couldn't be compared",
            plural(failed, "project", "projects")
        );
    }
    if unchecked > 0 {
        return format!(
            "{} of {total} projects checked, all match",
            total - unchecked
        );
    }
    match total {
        1 => format!("This project matches {peer}"),
        2 => format!("Both projects match {peer}"),
        _ => format!("All {total} projects match {peer}"),
    }
}

#[cfg(test)]
#[path = "home_words_tests.rs"]
mod tests;
