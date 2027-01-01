use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use serde::{Deserialize, Serialize};

/// Longest an end before the start is read as "the next day" instead of a typing mistake.
const LONGEST_NIGHT_MS: i64 = 12 * 3_600_000;
const MINUTE_MS: i64 = 60_000;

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

/// What the user changed, the rest stays as it is. Times are minutes since midnight.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct EntryEdit {
    pub category: Option<String>,
    pub start: Option<u16>,
    pub end: Option<u16>,
    /// How long it took. Moves the end, or the start while the timer runs.
    pub minutes: Option<i64>,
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

    /// Applies what the user changed. None when it would end before it starts,
    /// or when a running timer would start in the future.
    pub fn edited(&self, edit: &EntryEdit, now: i64) -> Option<Entry> {
        let zone = self.zone();
        let started = zoned(self.started_at, &zone);
        let mut entry = self.clone();
        if let Some(category) = &edit.category {
            entry.category = category.clone();
        }
        // A minute that stays the same keeps its seconds and its day.
        if let Some(start) = edit.start.filter(|m| *m != minute_of_day(&started)) {
            entry.started_at = at_minute(started.date(), start, &zone)?;
            // A start after the end moves the whole entry.
            if let Some(end) = self.ended_at.filter(|end| *end <= entry.started_at) {
                entry.ended_at = Some(entry.started_at + end - self.started_at);
            }
        }
        if let (Some(end), Some(ended_at)) = (edit.end, self.ended_at) {
            if end != minute_of_day(&zoned(ended_at, &zone)) {
                entry.ended_at = Some(first_after(entry.started_at, end, &zone)?);
            }
        }
        let length = |e: &Entry| e.ended_at.unwrap_or(now) - e.started_at;
        if let Some(minutes) = edit.minutes.filter(|m| *m != length(self) / MINUTE_MS) {
            if !(1..=24 * 60).contains(&minutes) {
                return None;
            }
            match entry.ended_at {
                Some(_) => entry.ended_at = Some(entry.started_at + minutes * MINUTE_MS),
                None => entry.started_at = now - minutes * MINUTE_MS,
            }
        }
        (length(&entry) > 0).then_some(entry)
    }
}

pub(crate) fn zoned(ms: i64, zone: &TimeZone) -> ZonedDateTime {
    Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH).to_zoned_datetime(zone.clone())
}

pub(crate) fn minute_of_day(at: &ZonedDateTime) -> u16 {
    at.hour() as u16 * 60 + at.minute() as u16
}

pub(crate) fn at_minute(day: Date, minute: u16, zone: &TimeZone) -> Option<i64> {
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
