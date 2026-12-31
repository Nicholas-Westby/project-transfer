use super::*;
use std::time::Duration;

/// One of the tours' own recordings: silence, words and all.
fn pull() -> Clip {
    Clip::new(
        include_bytes!("../../assets/tours/pull.opus"),
        include_str!("../../assets/tours/pull.json"),
    )
}

/// A player whose speaker is `play`, so that no test opens a device.
fn through(play: impl Fn(&mut Feed) -> Result<(), String> + Send + Sync + 'static) -> Player {
    let mut player = Player::default();
    player.speaker = Some(Arc::new(play));
    player
}

/// How far the captions go once the speaker has said something, or that it
/// can't.
fn first(player: &mut Player) -> f32 {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        match player.elapsed(0.) {
            0. if player.ready.is_some() && Instant::now() < until => std::thread::yield_now(),
            moved => return moved,
        }
    }
}

#[test]
fn every_recording_holds_the_words_of_its_caption() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/tours");
    let mut found = 0;
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "opus") {
            continue;
        }
        found += 1;
        let opus = Vec::leak(std::fs::read(&path).unwrap());
        let json = std::fs::read_to_string(path.with_extension("json")).unwrap();
        let clip = Clip::new(opus, &json);
        let pcm = recording::samples(opus).unwrap();
        assert_eq!(pcm.len() as f32 / recording::RATE as f32, clip.duration());
        let at = |s: f32| (s * recording::RATE as f32) as usize;
        for w in &clip.caption.words {
            assert!(w.s < w.e && w.e <= clip.duration(), "{path:?} {}", w.w);
            let loud = pcm[at(w.s)..at(w.e)].iter().any(|x| x.abs() > 300);
            assert!(loud, "{path:?} has nothing to hear at {}", w.w);
        }
        // A speaker may drop the last tenth of a second as the next step
        // begins, so there is quiet to spare, also at the highest speed.
        let end = clip.caption.words.last().unwrap().e;
        assert!(clip.duration() - end >= 0.2, "{path:?} ends in its voice");
        assert!(pcm[at(end + 0.1)..].iter().all(|x| x.abs() < 200));
    }
    assert!(found > 0);
}

#[test]
fn a_voice_that_was_stopped_takes_up_again_at_the_start_of_the_word() {
    let clip = pull();
    let ends = |w: &&Word| w.w.ends_with('.');
    let word = clip.caption.words.iter().find(ends).unwrap();
    let (heard, all) = mpsc::channel();
    let mut player = through(move |feed| {
        let mut pcm = Vec::new();
        while let Some(piece) = feed.next() {
            pcm.extend_from_slice(piece);
            feed.playing(0);
        }
        heard.send(pcm).unwrap();
        Ok(())
    });
    let middle = (word.s + word.e) / 2.;
    for (from, start, speed) in [
        (0., 0., 1.),
        (middle, word.s, 1.),
        (middle, word.s, 1.25),
        // Between two sentences there is no word to go back to.
        (word.e + 0.2, word.e + 0.2, 1.),
    ] {
        let asked = Instant::now();
        player.play(&clip, from, speed);
        let moved = first(&mut player) * speed - (start - from);
        let most = asked.elapsed().as_secs_f32() * speed;
        assert!((-0.001..=most).contains(&moved), "{from}: {moved}");
        assert!(!player.failed && player.elapsed(0.1) == 0.1);
        let lasts = all.recv_timeout(Duration::from_secs(20)).unwrap().len() as f32
            / recording::RATE as f32;
        assert!((lasts - (clip.duration() - start) / speed).abs() < 0.001);
    }
}

#[test]
fn reading_on_from_the_very_end_is_no_failure() {
    let mut player = through(|_| panic!("nothing is left to say"));
    let clip = pull();
    player.play(&clip, clip.duration(), 1.);
    first(&mut player);
    assert!(!player.failed);
}

#[test]
fn a_recording_of_any_length_has_its_end_where_its_last_sample_is() {
    // Up to half a minute, which no step comes near.
    for samples in 0..30 * recording::RATE {
        let seconds = samples as f32 / recording::RATE as f32;
        assert_eq!(recording::at(seconds), samples);
    }
}

#[test]
fn a_speaker_that_does_not_answer_holds_the_captions_up_once_and_says_nothing_late() {
    let (asked, asks) = mpsc::channel();
    let (wake, sleeping) = mpsc::channel::<()>();
    let sleeping = std::sync::Mutex::new(sleeping);
    let (heard, all) = mpsc::channel();
    let mut player = through(move |feed| {
        asked.send(()).unwrap();
        let _ = sleeping.lock().unwrap().recv();
        heard.send(feed.next().is_some()).unwrap();
        feed.playing(0);
        Ok(())
    });
    let long = Duration::from_secs(20);
    let clip = pull();
    player.play(&clip, 0., 1.);
    asks.recv_timeout(long).unwrap();
    assert_eq!(player.elapsed(1.), 0.);
    assert_eq!(player.elapsed(1.), 1.);
    assert!(player.failed);
    // The steps after it go by their captions at once.
    player.play(&clip, 0., 1.);
    assert!(player.failed);
    assert_eq!(player.elapsed(0.1), 0.1);
    // The speaker wakes. What it was asked for then is no longer wanted.
    wake.send(()).unwrap();
    assert!(!all.recv_timeout(long).unwrap());
    while player.stuck.strong_count() > 0 {
        std::thread::yield_now();
    }
    wake.send(()).unwrap();
    player.play(&clip, 0., 1.);
    assert!(all.recv_timeout(long).unwrap());
    first(&mut player);
    assert!(!player.failed);
}

#[test]
fn no_speaker_leaves_a_silent_reading_and_the_next_step_tries_again() {
    let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = tries.clone();
    let mut player = through(move |feed| match count.fetch_add(1, Ordering::Relaxed) {
        0 => Err("no speaker".into()),
        1 => panic!("a player that breaks down"),
        _ => {
            feed.playing(0);
            Ok(())
        }
    });
    let clip = pull();
    for fails in [true, true, false] {
        player.play(&clip, 0., 1.);
        first(&mut player);
        assert_eq!(player.failed, fails);
    }
    assert_eq!(tries.load(Ordering::Relaxed), 3);
}

/// How a system's own player keeps time, for a run by hand on each system
/// with `cargo test --lib through_the_speaker -- --ignored --nocapture`.
/// Nobody hears it: every sample is silence.
#[test]
#[ignore = "opens this computer's speaker, to play silence"]
fn silence_through_the_speaker_ends_on_time_and_stops_at_once() {
    for (seconds, stop_at) in [(1., None), (5., Some(0.6)), (5., Some(0.))] {
        let stop = Arc::new(AtomicBool::new(false));
        let (started, begins) = mpsc::channel();
        let pcm = vec![0; (seconds * recording::RATE as f32) as usize];
        let mut feed = Feed::new(pcm, stop.clone(), started);
        let asked = Instant::now();
        let voice = std::thread::spawn(move || (system(&mut feed), Instant::now()));
        let began = begins.recv_timeout(Duration::from_secs(5)).unwrap();
        if let Some(after) = stop_at {
            std::thread::sleep(Duration::from_secs_f32(after));
            stop.store(true, Ordering::Release);
        }
        let told = Instant::now();
        let (played, ended) = voice.join().unwrap();
        played.unwrap();
        let (opened, lasted) = (began - asked, (ended - began).as_secs_f32());
        println!("{seconds} s, stopped at {stop_at:?}: {opened:?} to begin, {lasted:.3} s long");
        match stop_at {
            Some(_) => assert!(ended - told < Duration::from_millis(400)),
            None => assert!((lasted - seconds).abs() < 0.3),
        }
    }
}
