//! The steps of a tour with their recordings, which the build holds to what
//! the steps say (`claims`).

use super::claims::{self, Target, Topic, recorded};
use crate::narration::Clip;

impl Topic {
    /// Whether it is of a sheet, and not of the window itself.
    pub fn of_a_sheet(self) -> bool {
        !matches!(
            self,
            Self::Projects | Self::Folders | Self::Transfers | Self::Commands
        )
    }

    /// Whether it is of the project that shows.
    pub fn of_a_project(self) -> bool {
        use Topic::*;
        matches!(self, Folders | Transfers | Commands | Editor)
    }
}

/// The steps of `topic` whose controls are among those `seen`.
pub(super) fn seen(topic: Topic, seen: u64) -> impl Iterator<Item = Target> {
    let steps = topic.steps().iter().copied();
    steps.filter(move |t| seen & (1 << *t as u64) != 0)
}

/// A step as the player has it.
pub(super) struct Take {
    pub title: &'static str,
    pub clip: Clip,
}

/// The recording of every step. One of anything else than what its step says
/// ends the build.
macro_rules! recordings {
    ($($target:ident = $name:literal, $title:literal { $($said:tt)* })+) => {
        impl Target {
            pub(super) fn take(self) -> Take {
                let clip = match self {
                    $(Self::$target => Clip::new(
                        include_bytes!(concat!("../../../assets/tours/", $name, ".opus")),
                        include_str!(concat!("../../../assets/tours/", $name, ".json")),
                    ),)+
                };
                let title = self.step().title;
                Take { title, clip }
            }
        }

        $(const _: () = assert!(
            recorded::is_of(
                Target::$target.step().said,
                include_bytes!(concat!("../../../assets/tours/", $name, ".opus")),
                include_bytes!(concat!("../../../assets/tours/", $name, ".json")),
            ),
            concat!(
                "The tour step \"", $name, "\" says something else than its recording. ",
                "Record it: cargo tts render ", $name, ", then cargo tts install ", $name, "."
            )
        );)+
    };
}
claims::steps!(recordings);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_is_in_one_tour_and_its_caption_fits_its_recording() {
        let mut met = Vec::new();
        for topic in Topic::ALL {
            for target in topic.steps() {
                assert!(!met.contains(target), "{target:?} is in two tours");
                met.push(*target);
                let clip = target.take().clip;
                let mut last = 0.;
                for w in &clip.caption.words {
                    assert!(
                        last <= w.s && w.s < w.e && w.e <= clip.duration(),
                        "{target:?} {}",
                        w.w
                    );
                    last = w.e;
                }
            }
        }
        assert_eq!(met.len(), Target::ALL.len(), "A step is in no tour");
        // Each is a bit in what a frame has seen.
        assert!(met.len() <= 64);
    }

    #[test]
    fn only_a_recording_of_these_very_words_passes() {
        let said = Target::Search.step().said;
        let opus = include_bytes!("../../../assets/tours/search.opus");
        let json = include_str!("../../../assets/tours/search.json");
        let fits = |json: &str| recorded::is_of(said, opus, json.as_bytes());
        assert!(fits(json));
        // As Git checks it out on Windows.
        assert!(fits(&json.replace('\n', "\r\n")));
        // An older caption, one that was edited by hand and one cut short.
        assert!(!fits(&json.replace("narrow", "shorten")));
        assert!(!fits(&json.replacen("narrow", "shorten", 1)));
        assert!(!fits(&json.replace("list.", "list")));
        let last = json.rfind("    {").unwrap();
        assert!(!fits(&json[..last]));
        assert!(!fits(&json.replace("\"stamp\"", "\"stamps\"")));
        // The words of one step with the voice of another.
        let other = include_bytes!("../../../assets/tours/compact.opus");
        assert!(!recorded::is_of(said, other, json.as_bytes()));
        assert!(!recorded::is_of(&said[..1], opus, json.as_bytes()));
        assert!(!recorded::is_of(&[], opus, json.as_bytes()));
        assert!(!recorded::is_of(said, opus, b"{}"));
    }
}
