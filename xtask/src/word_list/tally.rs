//! Counts how many files have each word and each phrase. From one commit to
//! the next, only the files that differ are counted anew.

use crate::words::Found;
use std::collections::{HashMap, HashSet};

/// What the files of a commit hold, or the staged ones.
#[derive(Default)]
pub struct Lists<'a> {
    pub words: HashSet<&'a str>,
    pub phrases: HashSet<&'a str>,
}

#[derive(Clone, Default)]
pub struct Tally<'a> {
    words: HashMap<&'a str, i32>,
    phrases: HashMap<&'a str, i32>,
}

impl<'a> Tally<'a> {
    /// Counts a file in with `by` 1, and out again with -1.
    pub fn count(&mut self, file: &'a Found, by: i32) {
        for word in &file.words {
            *self.words.entry(word).or_default() += by;
        }
        for phrase in &file.phrases {
            *self.phrases.entry(phrase).or_default() += by;
        }
    }

    /// A word that is a phrase in lower case, as `coolthings` is next to
    /// `CoolThings`, is listed only as the phrase.
    pub fn lists(&self) -> Lists<'a> {
        let held = |(entry, files): (&&'a str, &i32)| (*files > 0).then_some(*entry);
        let phrases: HashSet<&str> = self.phrases.iter().filter_map(held).collect();
        let lower: HashSet<String> = phrases.iter().map(|p| p.to_lowercase()).collect();
        let words = self.words.iter().filter_map(held);
        Lists {
            words: words.filter(|w| !lower.contains(*w)).collect(),
            phrases,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Found {
        let mut found = Found::default();
        found.read(text, false);
        found
    }

    /// The rule covers the lists as a whole, not one file at a time.
    #[test]
    fn a_word_that_is_also_a_phrase_is_listed_as_the_phrase() {
        let files = [found("CoolThings"), found("some coolthings")];
        let mut tally = Tally::default();
        files.iter().for_each(|f| tally.count(f, 1));
        let lists = tally.lists();
        assert_eq!(lists.words, HashSet::from(["cool", "some", "things"]));
        assert_eq!(lists.phrases, HashSet::from(["CoolThings"]));
        tally.count(&files[0], -1);
        let lists = tally.lists();
        assert_eq!(lists.words, HashSet::from(["coolthings", "some"]));
        assert!(lists.phrases.is_empty());
    }

    #[test]
    fn a_word_stays_while_another_file_has_it() {
        let files = [found("apple fig"), found("fig")];
        let mut tally = Tally::default();
        files.iter().for_each(|f| tally.count(f, 1));
        tally.count(&files[0], -1);
        assert_eq!(tally.lists().words, HashSet::from(["fig"]));
    }
}
