//! Pilot work calendar shared by organizer verification and refund funding.

use std::collections::BTreeSet;

use time::{Date, OffsetDateTime, UtcOffset, Weekday};

pub const WIB_TIME_ZONE: &str = "Asia/Jakarta";

const WIB: UtcOffset = match UtcOffset::from_hms(7, 0, 0) {
    Ok(offset) => offset,
    Err(_) => panic!("invalid WIB offset"),
};

#[derive(Debug, Clone)]
pub struct PilotWorkCalendar {
    holidays: BTreeSet<Date>,
}

impl PilotWorkCalendar {
    /// Supply national holidays and collective leave as local WIB dates.
    pub fn new(holidays: impl IntoIterator<Item = Date>) -> Self {
        Self {
            holidays: holidays.into_iter().collect(),
        }
    }

    pub fn is_business_day(&self, date: Date) -> bool {
        !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
            && !self.holidays.contains(&date)
    }

    /// Staff serve from 09:00 inclusive to 17:00 exclusive on business days.
    pub fn is_service_open(&self, at: OffsetDateTime) -> bool {
        at.checked_to_offset(WIB).is_some_and(|local| {
            self.is_business_day(local.date()) && (9..17).contains(&local.hour())
        })
    }

    /// Count business dates after the event's WIB date and preserve its local time.
    /// Returns the deadline in WIB, or `None` if the date exceeds the supported range.
    pub fn due_at(&self, event_at: OffsetDateTime, business_days: u32) -> Option<OffsetDateTime> {
        let event = event_at.checked_to_offset(WIB)?;
        let mut date = event.date();
        let mut remaining = business_days;
        while remaining > 0 {
            date = date.next_day()?;
            if self.is_business_day(date) {
                remaining -= 1;
            }
        }
        Some(event.replace_date(date))
    }
}

#[cfg(test)]
mod tests {
    use time::Month;

    use super::*;

    fn july(day: u8) -> Date {
        Date::from_calendar_date(2026, Month::July, day).unwrap()
    }

    fn at(day: u8, hour: u8, minute: u8) -> OffsetDateTime {
        july(day)
            .with_hms(hour, minute, 0)
            .unwrap()
            .assume_offset(WIB)
    }

    fn assert_due(
        calendar: &PilotWorkCalendar,
        event: OffsetDateTime,
        days: u32,
        expected: OffsetDateTime,
    ) {
        let actual = calendar.due_at(event, days).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.offset(), WIB);
    }

    #[test]
    fn preserves_actual_time_on_the_third_workday() {
        let calendar = PilotWorkCalendar::new([]);
        assert_due(&calendar, at(3, 15, 0), 3, at(8, 15, 0));
        assert_due(&calendar, at(4, 7, 30), 3, at(8, 7, 30));
    }

    #[test]
    fn skips_national_holidays_and_collective_leave() {
        let monday_closure = PilotWorkCalendar::new([july(6)]);
        assert_due(&monday_closure, at(3, 20, 0), 3, at(9, 20, 0));
        assert_due(&monday_closure, at(3, 20, 0), 1, at(7, 20, 0));

        let consecutive_closures = PilotWorkCalendar::new([july(6), july(7)]);
        assert_due(&consecutive_closures, at(3, 20, 0), 3, at(10, 20, 0));
    }

    #[test]
    fn counts_from_the_wib_date_across_utc_midnight_boundary() {
        let calendar = PilotWorkCalendar::new([]);
        let before_midnight = at(5, 23, 59).replace_millisecond(999).unwrap();
        let expected = at(8, 23, 59).replace_millisecond(999).unwrap();
        assert_due(
            &calendar,
            before_midnight.to_offset(UtcOffset::UTC),
            3,
            expected,
        );
        assert_due(
            &calendar,
            at(6, 0, 0).to_offset(UtcOffset::UTC),
            3,
            at(9, 0, 0),
        );
    }

    #[test]
    fn service_hours_follow_the_same_work_calendar() {
        let calendar = PilotWorkCalendar::new([july(6)]);
        assert!(!calendar.is_service_open(at(3, 8, 59)));
        assert!(calendar.is_service_open(at(3, 9, 0).to_offset(UtcOffset::UTC)));
        assert!(calendar.is_service_open(at(3, 16, 59)));
        assert!(!calendar.is_service_open(at(3, 17, 0)));
        assert!(!calendar.is_service_open(at(4, 10, 0)));
        assert!(!calendar.is_service_open(at(6, 10, 0)));
    }

    #[test]
    fn handles_year_rollover_and_date_overflow() {
        let last_day = Date::from_calendar_date(2026, Month::December, 31).unwrap();
        let new_year = Date::from_calendar_date(2027, Month::January, 1).unwrap();
        let calendar = PilotWorkCalendar::new([new_year]);
        let event = last_day.midnight().assume_offset(WIB);
        let expected = Date::from_calendar_date(2027, Month::January, 4)
            .unwrap()
            .midnight()
            .assume_offset(WIB);
        assert_due(&calendar, event, 1, expected);
        assert_eq!(
            calendar.due_at(Date::MAX.midnight().assume_offset(WIB), 1),
            None
        );
    }
}
