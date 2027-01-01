//! What the tours say, and what holds it true. A sentence stands with the
//! claims behind it, and one without a claim doesn't build. Each claim has a
//! test of its own that fails once it is untrue (`tests/ui/tour_claims`), or
//! those tests don't build.
//!
//! This folder uses nothing else of the app: the tests and the recorder
//! (`tts`) compile it too, each for itself.

/// A sentence and the claims it stands on, which are nobody else's to see:
/// no other part of the app can make one without them.
#[derive(Debug)]
pub struct Said {
    pub text: &'static str,
    claims: &'static [Claim],
}

/// The only way to a `Said`: with a claim, or the build ends here.
macro_rules! said {
    ($text:literal => [$($claim:ident),+]) => {
        Said {
            text: $text,
            claims: &[$(Claim::$claim),+],
        }
    };
    ($text:literal $($no_claim:tt)*) => {
        compile_error!(concat!(
            "A tour says only what a claim holds true. Name the claims behind \"",
            $text,
            "\": src/ui/tour/claims/claim.rs has them."
        ))
    };
}

mod claim;
pub mod recorded;
mod steps;
mod tours;

pub use claim::Claim;
pub(crate) use steps::steps;
pub use tours::{FILM, IN_A_PREVIEW, LIST, START, Topic};

/// A step of a tour.
#[derive(Debug)]
pub struct Step {
    /// What its recording is called in `assets/tours`. The recorder goes by it,
    /// and the app has the recording itself.
    #[allow(dead_code)]
    pub name: &'static str,
    pub title: &'static str,
    pub said: &'static [Said],
}

/// Every control that a tour points at, with its step.
macro_rules! targets {
    ($($target:ident = $name:literal, $title:literal {
        $($text:literal $(=> [$($claim:ident),* $(,)?])?),+ $(,)?
    })+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Target {
            $($target,)+
        }

        impl Target {
            pub const ALL: &[Target] = &[$(Target::$target),+];

            pub const fn step(self) -> &'static Step {
                match self {
                    $(Self::$target => &Step {
                        name: $name,
                        title: $title,
                        said: &[$(said!($text $(=> [$($claim),*])?)),+],
                    },)+
                }
            }
        }
    };
}
steps!(targets);

/// Marks the claims behind `said` among those that something stands on.
const fn stands(on: &mut [bool; Claim::ALL.len()], said: &Said) {
    assert!(
        !said.claims.is_empty(),
        "A tour says something that no claim holds true. Write it with said!."
    );
    let mut n = 0;
    while n < said.claims.len() {
        on[said.claims[n] as usize] = true;
        n += 1;
    }
}

// A claim that no text stands on any more would keep its test for nothing.
const _: () = {
    let mut on = [false; Claim::ALL.len()];
    stands(&mut on, START);
    stands(&mut on, FILM);
    stands(&mut on, LIST);
    stands(&mut on, IN_A_PREVIEW);
    let mut n = 0;
    while n < Topic::ALL.len() {
        stands(&mut on, Topic::ALL[n].about());
        n += 1;
    }
    n = 0;
    while n < Target::ALL.len() {
        let said = Target::ALL[n].step().said;
        let mut i = 0;
        while i < said.len() {
            stands(&mut on, &said[i]);
            i += 1;
        }
        n += 1;
    }
    n = 0;
    while n < on.len() {
        assert!(on[n], "{}", Claim::ALL[n].unused());
        n += 1;
    }
};
