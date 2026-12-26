//! How sizes, durations, and dates are written.

use chrono::{DateTime, Local};

/// "812 KB", "4.2 MB".
pub fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KB", "MB"] {
        if value < 1000.0 {
            let digits = if value < 10.0 && unit != "B" { 1 } else { 0 };
            return format!("{value:.digits$} {unit}");
        }
        value /= 1024.0;
    }
    format!("{value:.1} GB")
}

/// "0:07", "12:30", "1:02:03".
pub fn duration(millis: u64) -> String {
    let seconds = millis / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// "Today", "1 day ago", "3 weeks ago": how long ago, by calendar day.
pub fn relative(millis: i64, now: i64) -> String {
    let day = |millis: i64| DateTime::from_timestamp_millis(millis).map(|time| time.with_timezone(&Local).date_naive());
    let (Some(then), Some(today)) = (day(millis), day(now)) else { return String::new() };
    let days = (today - then).num_days().max(0);
    let (count, unit) = match days {
        0 => return "Today".into(),
        1..=6 => (days, "day"),
        7..=29 => (days / 7, "week"),
        30..=364 => (days / 30, "month"),
        _ => (days / 365, "year"),
    };
    format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" })
}

/// "26 Dec 2026, 14:05" in local time.
pub fn date(millis: i64) -> String {
    DateTime::from_timestamp_millis(millis)
        .map(|time| time.with_timezone(&Local).format("%-d %b %Y, %H:%M").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_durations_read_naturally() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(4 * 1024 * 1024 + 200 * 1024), "4.2 MB");
        assert_eq!(size(300 * 1024), "300 KB");
        assert_eq!(duration(7_400), "0:07");
        assert_eq!(duration(3_723_000), "1:02:03");
    }

    #[test]
    fn dates_read_as_how_long_ago() {
        const DAY: i64 = 86_400_000;
        let now = 1_800_000_000_000;
        assert_eq!(relative(now, now), "Today");
        assert_eq!(relative(now - DAY, now), "1 day ago");
        assert_eq!(relative(now - 15 * DAY, now), "2 weeks ago");
        assert_eq!(relative(now - 400 * DAY, now), "1 year ago");
    }
}
