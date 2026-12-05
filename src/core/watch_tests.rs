use super::*;

const MIN: Duration = Duration::from_secs(60);

#[test]
fn intervals_stay_between_a_minute_and_a_day() {
    assert_eq!(every(0), MIN);
    assert_eq!(every(15), 15 * MIN);
    assert_eq!(every(u32::MAX), 24 * 60 * MIN);
}

#[test]
fn how_often_reads_like_speech() {
    assert_eq!(how_often(1), "every minute");
    assert_eq!(how_often(5), "every 5 minutes");
    assert_eq!(how_often(60), "every hour");
    assert_eq!(how_often(120), "every 2 hours");
    assert_eq!(how_often(90), "every 90 minutes");
}
