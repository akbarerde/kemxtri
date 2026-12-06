//! The 30-day lifetime of a backup, using its publication date in Jakarta.

use time::{Date, Month};

const DAY_MS: i64 = 24 * 60 * 60 * 1_000;
const RETENTION_MS: i64 = 30 * DAY_MS;
const JAKARTA_OFFSET_MS: i64 = 7 * 60 * 60 * 1_000;

/// Uses an exact manifest timestamp when it agrees with the set's date.
/// A missing or conflicting timestamp leaves only the day as evidence. Use
/// the end of that day so copying or restoring the set cannot extend its lifetime.
pub fn creation_ms(date: &str, timestamp: Option<i64>) -> Option<i64> {
    let [year, month, day]: [&str; 3] = [date.get(..4)?, date.get(5..7)?, date.get(8..10)?];
    if date.len() != 10
        || date.as_bytes()[4] != b'-'
        || date.as_bytes()[7] != b'-'
        || ![year, month, day]
            .iter()
            .all(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    let date = Date::from_calendar_date(
        year.parse().ok()?,
        Month::try_from(month.parse::<u8>().ok()?).ok()?,
        day.parse().ok()?,
    )
    .ok()?;
    let start = date.midnight().assume_utc().unix_timestamp() * 1_000 - JAKARTA_OFFSET_MS;
    let end = start + DAY_MS;
    Some(
        timestamp
            .filter(|timestamp| (start..end).contains(timestamp))
            .unwrap_or(end),
    )
}

pub fn expired(date: &str, timestamp: Option<i64>, now_ms: i64) -> bool {
    creation_ms(date, timestamp).is_some_and(|created| now_ms >= created + RETENTION_MS)
}

/// Can any timestamp on the set's date have reached the retention limit?
pub fn date_may_be_expired(date: &str, now_ms: i64) -> bool {
    creation_ms(date, None).is_some_and(|end| now_ms >= end - DAY_MS + RETENTION_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expires_at_the_same_time_on_day_thirty() {
        let date = "2026-06-02";
        let created = creation_ms(date, None).unwrap() - DAY_MS / 2;
        assert!(!expired(date, Some(created), created + 29 * DAY_MS));
        assert!(!expired(date, Some(created), created + RETENTION_MS - 1));
        assert!(expired(date, Some(created), created + RETENTION_MS));
        assert!(expired(date, Some(created), created + 31 * DAY_MS));
    }

    #[test]
    fn date_only_manifest_waits_until_the_whole_day_is_expired() {
        let date = "2026-06-02";
        let end = creation_ms(date, None).unwrap();
        assert!(!expired(date, None, end + RETENTION_MS - 1));
        assert!(expired(date, None, end + RETENTION_MS));
        assert!(!expired(date, Some(end + DAY_MS), end + RETENTION_MS - 1));
        assert!(expired(date, Some(end + DAY_MS), end + RETENTION_MS));
        assert!(expired(date, Some(end - DAY_MS - 1), end + RETENTION_MS));
        assert!(!expired("2026-02-30", None, i64::MAX));
    }
}
