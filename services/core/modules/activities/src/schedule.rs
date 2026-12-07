use jiff::{Timestamp, Zoned, civil::DateTime, tz::TimeZone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleError {
    InvalidTimeZone,
    InvalidLocalTime,
    EndBeforeStart,
}

/// Stores the scheduled instants together with the Activity's named time zone.
#[derive(Clone, Debug, PartialEq, Eq)]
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

    /// Read client input. A value without an offset (`2027-01-02T00:30`) is wall time in
    /// `zone`. A value with an offset or `Z` is an exact instant, which is how an
    /// organizer settles an hour that a DST change skips or repeats. The two ends may
    /// use either form.
    pub fn parse(start: &str, end: Option<&str>, zone: &str) -> Result<Self, ScheduleError> {
        let named = named_zone(zone)?;
        let start = parse_instant(start, Some(zone))?;
        let end = end.map(|end| parse_instant(end, Some(zone))).transpose()?;
        Self::checked(start.to_zoned(named), end)
    }

    pub fn start(&self) -> &Zoned {
        &self.start
    }

    pub fn end(&self) -> Option<Zoned> {
        self.end
            .map(|end| end.to_zoned(self.start.time_zone().clone()))
    }

    pub fn start_instant(&self) -> Timestamp {
        self.start.timestamp()
    }

    pub fn end_instant(&self) -> Option<Timestamp> {
        self.end
    }

    /// The IANA name, which `named_zone` guarantees exists.
    pub fn zone_name(&self) -> &str {
        self.start.time_zone().iana_name().unwrap_or("UTC")
    }

    fn checked(start: Zoned, end: Option<Timestamp>) -> Result<Self, ScheduleError> {
        if end.is_some_and(|end| end < start.timestamp()) {
            return Err(ScheduleError::EndBeforeStart);
        }
        Ok(Self { start, end })
    }
}

/// One moment from client text: an exact instant (offset or `Z`), or wall time in `zone`
/// when one is given. An hour a DST change skips or repeats is refused.
pub fn parse_instant(text: &str, zone: Option<&str>) -> Result<Timestamp, ScheduleError> {
    if let Ok(timestamp) = text.parse::<Timestamp>() {
        return Ok(timestamp);
    }
    let zone = named_zone(zone.ok_or(ScheduleError::InvalidLocalTime)?)?;
    // A date alone is not a start time.
    if !text.contains(':') {
        return Err(ScheduleError::InvalidLocalTime);
    }
    let local: DateTime = text.parse().map_err(|_| ScheduleError::InvalidLocalTime)?;
    zone.to_ambiguous_zoned(local)
        .unambiguous()
        .map(|zoned| zoned.timestamp())
        .map_err(|_| ScheduleError::InvalidLocalTime)
}

fn named_zone(name: &str) -> Result<TimeZone, ScheduleError> {
    let zone = TimeZone::get(name).map_err(|_| ScheduleError::InvalidTimeZone)?;
    if zone.iana_name().is_none() {
        return Err(ScheduleError::InvalidTimeZone);
    }
    Ok(zone)
}
