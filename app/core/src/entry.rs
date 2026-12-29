use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use serde::{Deserialize, Serialize};

/// Longest an end before the start is read as "the next day" instead of a typing mistake.
const LONGEST_NIGHT_MS: i64 = 12 * 3_600_000;

/// One tracked stretch of time. Without `ended_at` its timer is still running.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    /// The id of a `Category`.
    pub category: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub time_zone: String,
    pub deleted: bool,
    pub updated_at: i64,
}

impl Entry {
    pub fn new(category: &str, started_at: i64, ended_at: Option<i64>, zone: &TimeZone) -> Self {
        Entry {
            id: uuid::Uuid::new_v4().to_string(),
            category: category.into(),
            started_at,
            ended_at,
            time_zone: zone.iana_name().unwrap_or("UTC").into(),
            deleted: false,
            updated_at: 0,
        }
    }

    pub(crate) fn zone(&self) -> TimeZone {
        TimeZone::get(&self.time_zone).unwrap_or_else(|_| TimeZone::system())
    }

    /// A finished entry from clock times. None when it would end before it starts.
    pub fn on(day: Date, category: &str, start_minute: u16, end_minute: u16, zone: &TimeZone) -> Option<Entry> {
        let started_at = at_minute(day, start_minute, zone)?;
        let ended_at = first_after(started_at, end_minute, zone)?;
        Some(Entry::new(category, started_at, Some(ended_at), zone))
    }

    /// Applies what the editor shows, in whole minutes. A time the user did not
    /// touch keeps its seconds and its day. None when it would end before it starts.
    pub fn edited(&self, category: &str, start_minute: u16, end_minute: u16) -> Option<Entry> {
        let zone = self.zone();
        let started = zoned(self.started_at, &zone);
        let ended = zoned(self.ended_at?, &zone);
        let mut entry = self.clone();
        entry.category = category.into();
        if start_minute != minute_of_day(&started) {
            entry.started_at = at_minute(started.date(), start_minute, &zone)?;
        }
        if end_minute != minute_of_day(&ended) {
            entry.ended_at = Some(first_after(entry.started_at, end_minute, &zone)?);
        }
        (entry.ended_at? > entry.started_at).then_some(entry)
    }
}

pub(crate) fn zoned(ms: i64, zone: &TimeZone) -> ZonedDateTime {
    Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH).to_zoned_datetime(zone.clone())
}

pub(crate) fn minute_of_day(at: &ZonedDateTime) -> u16 {
    at.hour() as u16 * 60 + at.minute() as u16
}

fn at_minute(day: Date, minute: u16, zone: &TimeZone) -> Option<i64> {
    let time = Time::new((minute / 60) as i8, (minute % 60) as i8, 0, 0).ok()?;
    Some(day.to_datetime(time).to_zoned_datetime(zone.clone()).ok()?.timestamp().as_millisecond())
}

/// The first time after `start` that the clock shows this minute.
fn first_after(start: i64, minute: u16, zone: &TimeZone) -> Option<i64> {
    let day = zoned(start, zone).date();
    let end = at_minute(day, minute, zone)?;
    if end > start {
        return Some(end);
    }
    let end = at_minute(day.checked_add(1.day()).ok()?, minute, zone)?;
    (minute == 0 || end - start <= LONGEST_NIGHT_MS).then_some(end)
}
