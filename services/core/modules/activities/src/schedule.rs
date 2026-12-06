use jiff::{Timestamp, Zoned, civil::DateTime, tz::TimeZone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleError {
    InvalidTimeZone,
    InvalidLocalTime,
    EndBeforeStart,
}

/// Stores the scheduled instants together with the Activity's named time zone.
pub struct Schedule {
    start: Zoned,
    end: Option<Timestamp>,
}

impl Schedule {
    /// Resolve wall-clock input using the Activity's zone. DST gaps and overlaps
    /// require a more precise input from the organizer.
    pub fn from_local(
        start: DateTime,
        end: Option<DateTime>,
        zone: &str,
    ) -> Result<Self, ScheduleError> {
        let zone = named_zone(zone)?;
        let resolve = |local| {
            zone.to_ambiguous_zoned(local)
                .unambiguous()
                .map_err(|_| ScheduleError::InvalidLocalTime)
        };
        let start = resolve(start)?;
        let end = end
            .map(|end| resolve(end).map(|end| end.timestamp()))
            .transpose()?;
        Self::checked(start, end)
    }

    /// Restore stored instants or accept input with an explicit offset already resolved.
    pub fn from_instants(
        start: Timestamp,
        end: Option<Timestamp>,
        zone: &str,
    ) -> Result<Self, ScheduleError> {
        let zone = named_zone(zone)?;
        Self::checked(start.to_zoned(zone), end)
    }

    pub fn start(&self) -> &Zoned {
        &self.start
    }

    pub fn end(&self) -> Option<Zoned> {
        self.end
            .map(|end| end.to_zoned(self.start.time_zone().clone()))
    }

    fn checked(start: Zoned, end: Option<Timestamp>) -> Result<Self, ScheduleError> {
        if end.is_some_and(|end| end < start.timestamp()) {
            return Err(ScheduleError::EndBeforeStart);
        }
        Ok(Self { start, end })
    }
}

fn named_zone(name: &str) -> Result<TimeZone, ScheduleError> {
    let zone = TimeZone::get(name).map_err(|_| ScheduleError::InvalidTimeZone)?;
    if zone.iana_name().is_none() {
        return Err(ScheduleError::InvalidTimeZone);
    }
    Ok(zone)
}
