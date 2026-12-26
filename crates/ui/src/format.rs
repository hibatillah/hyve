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
}
