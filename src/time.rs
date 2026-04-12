use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn parse_rfc3339_to_unix(value: &str) -> Option<i64> {
    let (date, time_and_offset) = value.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i32 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;

    let (time_part, offset_secs) = parse_time_and_offset(time_and_offset)?;
    let mut time_parts = time_part.split(':');
    let hour: i64 = time_parts.next()?.parse().ok()?;
    let minute: i64 = time_parts.next()?.parse().ok()?;
    let second_raw = time_parts.next()?;
    let second_clean = second_raw.split('.').next()?;
    let second: i64 = second_clean.parse().ok()?;

    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second - offset_secs)
}

pub fn age_in_days(timestamp: &str) -> Option<u64> {
    let unix = parse_rfc3339_to_unix(timestamp)?;
    let now = now_unix_secs() as i64;
    if unix >= now {
        return Some(0);
    }

    Some(((now - unix) / 86_400) as u64)
}

pub fn duration_hours_between(start: &str, end: &str) -> Option<u64> {
    let start = parse_rfc3339_to_unix(start)?;
    let end = parse_rfc3339_to_unix(end)?;
    if end < start {
        return None;
    }

    Some(((end - start) / 3_600) as u64)
}

pub fn age_label(days: Option<u64>) -> String {
    match days {
        Some(0) => "today".to_string(),
        Some(days) if days < 7 => format!("{days}d ago"),
        Some(days) if days < 30 => format!("{}w ago", days / 7),
        Some(days) if days < 365 => format!("{}mo ago", days / 30),
        Some(days) => format!("{}y ago", days / 365),
        None => "unknown".to_string(),
    }
}

pub fn hours_label(hours: Option<u64>) -> String {
    match hours {
        Some(hours) if hours < 24 => format!("{hours}h"),
        Some(hours) if hours < 24 * 7 => format!("{}d", hours / 24),
        Some(hours) => format!("{}w", hours / (24 * 7)),
        None => "unknown".to_string(),
    }
}

pub fn relative_unix_label(unix: u64) -> String {
    let now = now_unix_secs();
    if unix >= now {
        return "just now".to_string();
    }
    let delta = now - unix;
    match delta {
        0..=59 => format!("{delta}s ago"),
        60..=3_599 => format!("{}m ago", delta / 60),
        3_600..=86_399 => format!("{}h ago", delta / 3_600),
        _ => age_label(Some(delta / 86_400)),
    }
}

fn parse_time_and_offset(value: &str) -> Option<(&str, i64)> {
    if let Some(time) = value.strip_suffix('Z') {
        return Some((time, 0));
    }

    let plus_index = value.rfind('+');
    let minus_index = value.rfind('-');
    let offset_index = match (plus_index, minus_index) {
        (Some(plus), Some(minus)) => Some(plus.max(minus)),
        (Some(index), None) | (None, Some(index)) => Some(index),
        (None, None) => None,
    }?;

    let (time, offset) = value.split_at(offset_index);
    let sign = if offset.starts_with('-') { -1 } else { 1 };
    let offset = &offset[1..];
    let mut parts = offset.split(':');
    let hours: i64 = parts.next()?.parse().ok()?;
    let minutes: i64 = parts.next()?.parse().ok()?;
    let total = sign * (hours * 3_600 + minutes * 60);
    Some((time, total))
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = year - i32::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = month as i32 + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day as i32 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era as i64 * 146_097 + day_of_era as i64 - 719_468
}

#[cfg(test)]
mod tests {
    use super::{age_label, duration_hours_between, parse_rfc3339_to_unix, relative_unix_label};

    #[test]
    fn parses_utc_timestamp() {
        let parsed = parse_rfc3339_to_unix("2026-04-12T07:00:00Z");
        assert!(parsed.is_some());
    }

    #[test]
    fn parses_timestamp_with_offset() {
        let parsed = parse_rfc3339_to_unix("2026-04-12T15:00:00+08:00");
        assert_eq!(parsed, parse_rfc3339_to_unix("2026-04-12T07:00:00Z"));
    }

    #[test]
    fn computes_duration_hours() {
        let hours = duration_hours_between("2026-04-10T07:00:00Z", "2026-04-11T07:00:00Z");
        assert_eq!(hours, Some(24));
    }

    #[test]
    fn age_label_is_human_readable() {
        assert_eq!(age_label(Some(3)), "3d ago");
        assert_eq!(age_label(None), "unknown");
    }

    #[test]
    fn relative_unix_label_is_short() {
        let nowish = super::now_unix_secs().saturating_sub(120);
        assert!(relative_unix_label(nowish).ends_with("ago"));
    }
}
