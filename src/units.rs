//! Counts, sizes, speeds and durations as people read them.

use std::time::Duration;
use time::{OffsetDateTime, UtcOffset};

/// How far apart things are that come once in `seconds`, after "every":
/// "second", "10 minutes".
pub fn gap(seconds: std::num::NonZeroU32) -> String {
    let n = seconds.get();
    match n {
        1 => "second".into(),
        60 => "minute".into(),
        3600 => "hour".into(),
        86400 => "day".into(),
        _ if n.is_multiple_of(3600) => format!("{} hours", n / 3600),
        _ if n.is_multiple_of(60) => format!("{} minutes", n / 60),
        _ => format!("{} seconds", count(n as usize)),
    }
}

/// `n` with its thousands marked: "14,998".
pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

pub fn size(n: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if n < 1000 {
        let unit = if n == 1 { "byte" } else { "bytes" };
        return format!("{n} {unit}");
    }
    let mut v = n as f64 / 1000.0;
    let mut unit = 0;
    // Judged by the rounded value, or 999.96 KB would print as "1000.0 KB".
    while (v * 10.0).round() >= 10_000.0 && unit < UNITS.len() - 1 {
        v /= 1000.0;
        unit += 1;
    }
    format!("{v:.1} {}", UNITS[unit])
}

/// How long something took: tenths only while they still matter.
pub fn took(d: Duration) -> String {
    // Zero is no time that anything takes.
    if d < Duration::from_millis(50) {
        return "under 0.1 s".into();
    }
    // Not up to 10 s: 9.96 s would print as "10.0 s".
    if d < Duration::from_millis(9_950) {
        return format!("{:.1} s", d.as_secs_f64());
    }
    clock(Duration::from_secs_f64(d.as_secs_f64().round()))
}

/// A running clock in whole seconds.
pub fn clock(d: Duration) -> String {
    let secs = d.as_secs();
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min {} s", secs / 60, secs % 60),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

/// How long a run of a command took: "400ms", "25s400ms", "5m25s400ms",
/// and without milliseconds from an hour on, "1h5m25s". Cut off, as
/// `millis` is, so that a program reads the same time.
pub fn run_time(d: Duration) -> String {
    let mut parts = hours_down(d);
    if parts[0].0 == 0 {
        parts.push((d.subsec_millis().into(), "ms"));
    }
    let counts = |(n, _): &(u64, &str)| *n > 0;
    let Some(last) = parts.iter().rposition(counts) else {
        return "0ms".into();
    };
    parts.truncate(last + 1);
    joined(&parts)
}

/// The same while the run goes on, in whole seconds: "25s", "5m0s".
pub fn run_clock(d: Duration) -> String {
    joined(&hours_down(d))
}

/// A run's time as a program gets it.
pub fn millis(d: Duration) -> u64 {
    d.as_millis().try_into().unwrap_or(u64::MAX)
}

fn hours_down(d: Duration) -> Vec<(u64, &'static str)> {
    let secs = d.as_secs();
    vec![
        (secs / 3600, "h"),
        (secs % 3600 / 60, "m"),
        (secs % 60, "s"),
    ]
}

/// From the first unit that counts, or else the last one alone.
fn joined(parts: &[(u64, &str)]) -> String {
    let first = parts.iter().position(|(n, _)| *n > 0);
    let from = first.unwrap_or(parts.len() - 1);
    let each = parts[from..].iter().map(|(n, unit)| format!("{n}{unit}"));
    each.collect()
}

/// An estimate, rounded so it does not twitch from one second to the next.
pub fn about(d: Duration) -> String {
    let secs = d.as_secs_f64();
    // Seconds round up to a multiple of five, so past 55 they would read "about 60 s".
    if secs <= 55.0 {
        let five = ((secs / 5.0).ceil() as u64).max(1) * 5;
        return format!("about {five} s");
    }
    let mins = ((secs / 60.0).round() as u64).max(1);
    if mins < 60 {
        return format!("about {mins} min");
    }
    let mins = (mins + 2) / 5 * 5;
    match mins % 60 {
        0 => format!("about {} h", mins / 60),
        m => format!("about {} h {m} min", mins / 60),
    }
}

/// "14:03:12", by this computer's clock on the wall. With " UTC" where the
/// system doesn't say how far that is off.
pub fn time_of_day(at_ms: i64) -> String {
    let Ok(t) = OffsetDateTime::from_unix_timestamp(at_ms.div_euclid(1000)) else {
        return "--:--:--".into();
    };
    let (t, zone) = match UtcOffset::local_offset_at(t) {
        Ok(offset) => (t.to_offset(offset), ""),
        Err(_) => (t, " UTC"),
    };
    format!("{:02}:{:02}:{:02}{zone}", t.hour(), t.minute(), t.second())
}

/// What a transfer wrote: "42 files" or, where no file went, "1 folder".
pub fn written(files: u64, folders: u64) -> String {
    let (n, what) = match (files, folders) {
        (0, 1..) => (folders, "folder"),
        _ => (files, "file"),
    };
    match n {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

/// Average speed, once enough moved for it to mean something.
pub fn speed(bytes: u64, took: Duration) -> Option<String> {
    let secs = took.as_secs_f64();
    (bytes >= 1_000_000 && secs >= 1.0).then(|| format!("{}/s", size((bytes as f64 / secs) as u64)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn s(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    #[test]
    fn folders_are_told_of_where_no_file_went() {
        assert_eq!(written(0, 1), "1 folder");
        assert_eq!(written(0, 2), "2 folders");
        // The preview and its button count files, so these do too.
        assert_eq!(written(3, 2), "3 files");
        assert_eq!(written(1, 0), "1 file");
        assert_eq!(written(0, 0), "0 files");
    }

    #[test]
    fn counts_are_said_with_thousands_marked() {
        assert_eq!(count(7), "7");
        assert_eq!(count(999), "999");
        assert_eq!(count(14_998), "14,998");
        assert_eq!(count(1_000_000), "1,000,000");
    }

    #[test]
    fn sizes_read_simply() {
        assert_eq!(size(12), "12 bytes");
        assert_eq!(size(1), "1 byte");
        assert_eq!(size(0), "0 bytes");
        assert_eq!(size(1_500), "1.5 KB");
        assert_eq!(size(2_300_000), "2.3 MB");
    }

    #[test]
    fn a_size_that_rounds_up_to_the_next_unit_is_written_in_it() {
        assert_eq!(size(999_949), "999.9 KB");
        assert_eq!(size(999_999), "1.0 MB");
        assert_eq!(size(999_999_999), "1.0 GB");
    }

    #[test]
    fn short_times_keep_a_tenth_and_long_ones_read_in_minutes() {
        assert_eq!(took(Duration::from_millis(12)), "under 0.1 s");
        assert_eq!(took(Duration::from_millis(50)), "0.1 s");
        assert_eq!(took(Duration::from_millis(3_100)), "3.1 s");
        assert_eq!(took(Duration::from_millis(42_400)), "42 s");
        assert_eq!(took(Duration::from_millis(2_409_300)), "40 min 9 s");
        assert_eq!(took(s(3_900)), "1 h 5 min");
    }

    #[test]
    fn a_time_that_rounds_up_to_ten_seconds_has_no_tenth() {
        assert_eq!(took(Duration::from_millis(9_940)), "9.9 s");
        assert_eq!(took(Duration::from_millis(9_960)), "10 s");
    }

    #[test]
    fn the_clock_counts_whole_seconds() {
        assert_eq!(clock(Duration::from_millis(7_900)), "7 s");
        assert_eq!(clock(s(754)), "12 min 34 s");
        assert_eq!(clock(s(3_600)), "1 h 0 min");
    }

    #[test]
    fn a_runs_time_is_told_to_the_millisecond_until_it_takes_an_hour() {
        let ms = Duration::from_millis;
        for (took, said) in [
            (ms(0), "0ms"),
            (ms(7), "7ms"),
            (ms(400), "400ms"),
            (ms(25_400), "25s400ms"),
            (ms(325_400), "5m25s400ms"),
            (ms(3_925_400), "1h5m25s"),
            (s(98_765), "27h26m5s"),
        ] {
            assert_eq!(run_time(took), said);
        }
    }

    /// Nothing is left out from the middle, where it would be missed.
    #[test]
    fn a_runs_time_ends_with_the_last_unit_that_counts() {
        let ms = Duration::from_millis;
        for (took, said) in [
            (s(25), "25s"),
            (s(300), "5m"),
            (s(3_600), "1h"),
            (s(3_900), "1h5m"),
            (ms(300_400), "5m0s400ms"),
            (s(3_605), "1h0m5s"),
            // Too short to show beside an hour.
            (ms(3_600_400), "1h"),
        ] {
            assert_eq!(run_time(took), said);
        }
    }

    /// A program reads whole milliseconds, cut off, of the same run.
    #[test]
    fn a_runs_time_is_cut_off_as_a_programs_is() {
        assert_eq!(run_time(Duration::from_micros(999)), "0ms");
        assert_eq!(run_time(Duration::from_micros(1_999_999)), "1s999ms");
        assert_eq!(millis(Duration::from_micros(1_999_999)), 1_999);
        assert_eq!(millis(Duration::MAX), u64::MAX);
    }

    #[test]
    fn the_clock_of_a_run_keeps_its_seconds() {
        let ms = Duration::from_millis;
        for (so_far, said) in [
            (ms(0), "0s"),
            (ms(7_900), "7s"),
            (s(60), "1m0s"),
            (s(325), "5m25s"),
            (s(3_600), "1h0m0s"),
        ] {
            assert_eq!(run_clock(so_far), said);
        }
    }

    #[test]
    fn estimates_round_coarsely() {
        assert_eq!(about(s(0)), "about 5 s");
        assert_eq!(about(s(41)), "about 45 s");
        assert_eq!(about(s(59)), "about 1 min");
        assert_eq!(about(s(90)), "about 2 min");
        assert_eq!(about(s(1_500)), "about 25 min");
        assert_eq!(about(s(3_570)), "about 1 h");
        assert_eq!(about(s(3_900)), "about 1 h 5 min");
        assert_eq!(about(s(7_300)), "about 2 h");
    }

    #[test]
    fn an_estimate_just_under_a_minute_reads_as_a_minute_not_sixty_seconds() {
        assert_eq!(about(s(55)), "about 55 s");
        assert_eq!(about(s(56)), "about 1 min");
    }

    #[test]
    fn speed_needs_enough_to_go_on() {
        assert_eq!(speed(9_973_000_000, s(2_409)).as_deref(), Some("4.1 MB/s"));
        assert_eq!(speed(14, s(3)), None);
        assert_eq!(speed(5_000_000, Duration::from_millis(400)), None);
    }
}
