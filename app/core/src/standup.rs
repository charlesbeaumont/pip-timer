#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandupColor {
    Green,
    Amber,
    Red,
}

/// How long since the user last stood up.
#[derive(Clone, Copy, Debug)]
pub struct Standup {
    pub started_at: i64,
    pub interval_s: i64,
}

impl Standup {
    /// A start from before the last break is old, for example after a night.
    pub fn restored(started_at: Option<i64>, interval_s: i64, break_s: i64, now: i64) -> Self {
        let started_at = started_at.filter(|at| now - at <= break_s * 1000).unwrap_or(now);
        Standup { started_at, interval_s }
    }

    pub fn color(&self, now: i64) -> StandupColor {
        match (now - self.started_at) / 1000 {
            s if s < self.interval_s => StandupColor::Green,
            s if s < 2 * self.interval_s => StandupColor::Amber,
            _ => StandupColor::Red,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleEvent {
    /// Away long enough to ask about the tracked time.
    Away,
    /// Away long enough to count as standing up.
    Break,
    BackFromBreak,
}

/// Turns polled idle time into events that each happen once per absence.
#[derive(Default)]
pub struct Idle {
    away: bool,
    on_break: bool,
}

impl Idle {
    pub fn update(&mut self, idle_s: i64, away_after_s: i64, break_after_s: i64) -> Vec<IdleEvent> {
        let mut events = Vec::new();
        if std::mem::replace(&mut self.away, idle_s >= away_after_s) != self.away && self.away {
            events.push(IdleEvent::Away);
        }
        if std::mem::replace(&mut self.on_break, idle_s >= break_after_s) != self.on_break {
            events.push(if self.on_break { IdleEvent::Break } else { IdleEvent::BackFromBreak });
        }
        events
    }

    /// The user answered, so a new absence can be asked about.
    pub fn answered(&mut self) {
        self.away = false;
    }
}

/// How long the user works without a timer before Pip says so.
pub const UNTRACKED_AFTER_MS: i64 = 5 * 60_000;
/// Reading or thinking for this long still counts as being active.
const PAUSE_MS: i64 = 2 * 60_000;

/// Notices that the user is active while nothing is tracked, once until they
/// have been away or have tracked something.
#[derive(Default)]
pub struct Untracked {
    since: Option<i64>,
    polled_at: i64,
    told: bool,
}

impl Untracked {
    /// True when it is time to tell the user.
    pub fn update(&mut self, tracking: bool, idle_s: i64, now: i64) -> bool {
        // No polls means the Mac was asleep.
        let quiet = (idle_s * 1000).max(now - std::mem::replace(&mut self.polled_at, now));
        if tracking || quiet >= UNTRACKED_AFTER_MS {
            self.told = false;
        }
        if tracking || quiet >= PAUSE_MS {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        !self.told && now - since >= UNTRACKED_AFTER_MS && {
            self.told = true;
            true
        }
    }
}
