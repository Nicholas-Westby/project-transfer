//! What asks for this computer's user is heard as it comes and marks the
//! window's icon, whatever the window does: minimized, it draws nothing.

use super::super::alerts::{Alert, Heard};
use super::paired::pair;
use super::*;
use crate::model::{AwaySounds, Sounds};
use crate::notifications::Kind;
use crate::sound::Speaker;
use egui::{Context, RawInput, UserAttentionType, ViewportCommand, ViewportId};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Window {
    InFront,
    Behind,
    /// Straight from the front: nothing was drawn since.
    Minimized,
    Covered,
}

const AWAY: [Window; 3] = [Window::Behind, Window::Minimized, Window::Covered];

/// Whether a system says of a hidden window that it is minimized, that it is
/// out of sight, and that it has lost the keyboard.
type Told = [bool; 3];

const TOLD: [Told; 6] = [
    // macOS: eframe asks it for the first only as the window is made.
    [false, true, true],
    // Windows never says the second.
    [true, false, true],
    // X11, and Wayland.
    [true, true, true],
    [false, false, true],
    // macOS and Windows, where the word on the keyboard is late or lost.
    [false, true, false],
    [true, false, false],
];

fn input(window: Window, [minimized, covered, keyboard]: Told) -> RawInput {
    let hidden = [Window::Minimized, Window::Covered].map(|w| w == window);
    let says = [minimized && hidden[0], covered && hidden.contains(&true)];
    let mut input = RawInput {
        focused: window == Window::InFront || !keyboard && says.contains(&true),
        ..Default::default()
    };
    let v = input.viewports.entry(ViewportId::ROOT).or_default();
    v.minimized = Some(says[0]);
    v.occluded = covered.then_some(says[1]);
    input
}

/// Tells `ctx` how its window stands, as eframe does: one that is hidden
/// gets no frame. Returns what the app asked of the window since.
fn stands(ctx: &Context, window: Window, told: Told) -> Vec<ViewportCommand> {
    let input = input(window, told);
    let drawn = match window {
        Window::InFront | Window::Behind => true,
        Window::Minimized => false,
        // Where nothing says that it is covered, it is just behind.
        Window::Covered => !told[1],
    };
    if drawn {
        let mut out = ctx.run_ui(input, |_| {});
        out.textures_delta.clear();
        let all = out.viewport_output.into_values();
        return all.flat_map(|v| v.commands).collect();
    }
    let out = ctx.run_logic(&input, |_| {});
    out.viewport_commands.into_values().flatten().collect()
}

/// `f`'s core with a window that stands so, as a system that says `told`
/// has it, and a speaker of its own.
fn with_window(f: &Fixture, window: Window, told: Told) -> (Core, Context) {
    let ctx = Context::default();
    stands(&ctx, Window::InFront, told);
    stands(&ctx, window, told);
    let mut core = f.core.core.clone();
    core.ui = StateHandle::new(f.core.state().clone(), Some(ctx.clone()));
    core.speaker = std::sync::Arc::new(Speaker::silent());
    core.heard = Default::default();
    (core, ctx)
}

/// Whether `what` is heard, and whether it marks the window's icon: the
/// same on every system.
fn alerted(f: &Fixture, window: Window, level: AwaySounds, what: Alert) -> (bool, bool) {
    let each = TOLD.map(|told| {
        let (core, ctx) = with_window(f, window, told);
        let mut me = core.shared.settings.blocking_read().clone();
        me.away_sounds = level;
        core.alert(&me, what);
        let mark = ViewportCommand::RequestUserAttention(UserAttentionType::Informational);
        let asked = stands(&ctx, window, told);
        assert!(asked.iter().all(|c| *c == mark), "never more: {asked:?}");
        (core.speaker.played() == 1, asked.len() == 1)
    });
    let same = [each[0]; TOLD.len()];
    assert_eq!(each, same, "{what:?} {window:?} {level:?}");
    each[0]
}

const LAPTOP: InstanceId = InstanceId::from_u128(1);

/// The ones that can wait first.
const ALL: [Alert; 6] = [
    Alert::Message(Kind::Info),
    Alert::Message(Kind::Success),
    Alert::Proposal,
    Alert::Message(Kind::Urgent),
    Alert::Approval(LAPTOP),
    Alert::Pairing,
];

#[test]
fn everything_is_heard_wherever_the_window_is_unless_its_user_chose_less() {
    let f = Fixture::new();
    for window in AWAY.into_iter().chain([Window::InFront]) {
        for what in ALL {
            let heard = alerted(&f, window, AwaySounds::default(), what).0;
            assert!(heard, "{what:?}, {window:?}");
        }
    }
}

#[test]
fn the_level_says_what_is_heard_while_another_window_is_in_front() {
    let f = Fixture::new();
    for (at, what) in ALL.into_iter().enumerate() {
        for window in AWAY {
            let heard = |level| alerted(&f, window, level, what).0;
            assert_eq!(heard(AwaySounds::Urgent), at >= 3, "{what:?} {window:?}");
            assert!(!heard(AwaySounds::Never), "{what:?} {window:?}");
        }
        for level in [AwaySounds::Urgent, AwaySounds::Never] {
            let heard = alerted(&f, Window::InFront, level, what).0;
            assert!(heard, "{what:?} in front at {level:?}");
        }
    }
}

/// The mark makes no noise, so it doesn't go by the level.
#[test]
fn what_waits_for_its_user_marks_the_icon_of_a_window_not_in_front() {
    let f = Fixture::new();
    for (at, what) in ALL.into_iter().enumerate() {
        for level in [AwaySounds::All, AwaySounds::Never] {
            for window in AWAY {
                let marks = alerted(&f, window, level, what).1;
                assert_eq!(marks, at >= 2, "{what:?} {window:?}");
            }
            assert!(!alerted(&f, Window::InFront, level, what).1, "{what:?}");
        }
    }
}

#[test]
fn muted_nothing_is_heard_anywhere() {
    let f = Fixture::new();
    f.act(Action::SetSounds(false));
    for what in ALL {
        for window in AWAY.into_iter().chain([Window::InFront]) {
            let heard = alerted(&f, window, AwaySounds::All, what).0;
            assert!(!heard, "{what:?} {window:?}");
        }
    }
}

/// A computer can ask again as soon as it is turned down, and one that asks
/// to pair may be nobody this user knows.
#[test]
fn a_computer_that_asks_again_and_again_makes_little_noise() {
    let f = Fixture::new();
    let (core, _ctx) = with_window(&f, Window::Behind, TOLD[0]);
    let me = core.shared.settings.blocking_read().clone();
    let heard = |what, times| {
        let before = core.speaker.played();
        (0..times).for_each(|_| core.alert(&me, what));
        core.speaker.played() - before
    };
    assert_eq!(heard(Alert::Pairing, 5), 1);
    assert_eq!(heard(Alert::Approval(LAPTOP), 30), 10);
    let desk = InstanceId::from_u128(2);
    assert_eq!(heard(Alert::Approval(desk), 1), 1, "another one's is heard");
}

/// Nor does it mark the icon each time.
#[test]
fn a_run_asked_for_again_and_again_marks_the_icon_a_few_times_only() {
    let (now, mut heard) = (Instant::now(), Heard::default());
    let mut marks = |from, times| {
        let asked = (0..times).filter(|_| heard.marks(Alert::Approval(from), now));
        asked.count()
    };
    assert_eq!(marks(LAPTOP, 100), 10);
    assert_eq!(marks(InstanceId::from_u128(2), 1), 1, "another one's does");
}

/// Nobody can turn such a computer away for good, so it dies down.
#[test]
fn one_that_asks_to_pair_on_and_on_is_noticed_less_and_less() {
    let (start, mut heard) = (Instant::now(), Heard::default());
    let (mut sounds, mut marks) = (Vec::new(), Vec::new());
    for s in 0..3600 {
        let now = start + Duration::from_secs(s);
        let pairing = Alert::Pairing;
        sounds.extend(heard.sounds(pairing, now).then_some(s));
        marks.extend(heard.marks(pairing, now).then_some(s));
    }
    assert_eq!(sounds, [0, 60, 180, 420, 900, 1860]);
    assert_eq!(marks, [0, 5, 15, 35, 75, 155, 315, 635, 1275, 2555]);
}

/// Someone who cancelled and asks again waits for an answer too.
#[test]
fn a_second_try_to_pair_marks_the_icon_without_a_sound() {
    let (start, mut heard) = (Instant::now(), Heard::default());
    let mut at = |s| {
        let now = start + Duration::from_secs(s);
        [
            heard.marks(Alert::Pairing, now),
            heard.sounds(Alert::Pairing, now),
        ]
    };
    assert_eq!(at(0), [true, true]);
    assert_eq!(at(20), [true, false]);
}

/// What nobody heard doesn't keep the next one quiet.
#[test]
fn a_request_to_pair_is_heard_once_sounds_are_on_again() {
    let f = Fixture::new();
    let (core, _ctx) = with_window(&f, Window::InFront, TOLD[0]);
    let mut me = core.shared.settings.blocking_read().clone();
    me.sounds = Sounds::Muted;
    core.alert(&me, Alert::Pairing);
    me.sounds = Sounds::default();
    core.alert(&me, Alert::Pairing);
    assert_eq!(core.speaker.played(), 1);
}

#[test]
fn after_a_pairing_the_next_request_is_heard_at_once() {
    let [f, laptop] = [(); 2].map(|_| Fixture::new());
    pair(&f, &laptop, None, None);
    let (core, _ctx) = with_window(&f, Window::Behind, TOLD[0]);
    let me = core.shared.settings.blocking_read().clone();
    let heard = || {
        let before = core.speaker.played();
        core.alert(&me, Alert::Pairing);
        core.speaker.played() - before
    };
    assert_eq!([heard(), heard()], [1, 0]);
    let peer = core.shared.peers.blocking_read()[0].clone();
    let runtime = f.core.runtime.as_ref().unwrap();
    runtime.block_on(core.net_event(NetEvent::Paired {
        peer,
        asked_here: false,
    }));
    assert_eq!([heard(), heard()], [1, 0]);
}

/// The core says so itself: the window may not draw for hours.
#[test]
fn a_run_to_approve_is_heard_as_it_comes() {
    let f = Fixture::new();
    let p = f.create("Garden", "garden");
    let text = crate::command_text::CommandText::new("Water", "echo water");
    f.act(Action::AddCommand(p.id, text));
    let p = f.project();
    let ask = Approval::new(LAPTOP, "Laptop", &p, &p.commands[0]);
    let (core, id) = (f.core.core.clone(), ask.id);
    let runtime = f.core.runtime.as_ref().unwrap();
    let asked = runtime.spawn(async move { core.approve(ask.into()).await.is_ok() });
    wait_until(&f.core, "the sound", |_| f.core.sounds_played() == 1);
    f.act(Action::AnswerRun(id, true));
    assert!(runtime.block_on(asked).unwrap());
}
