CREATE TABLE IF NOT EXISTS entries (
  id         TEXT PRIMARY KEY,
  category   TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  ended_at   INTEGER,           -- NULL while the timer is running
  time_zone  TEXT NOT NULL,
  deleted    INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,  -- when it was last edited; the latest edit wins
  rev        INTEGER NOT NULL   -- set here on every write; devices ask for rows after the last rev they have
);

CREATE INDEX IF NOT EXISTS entries_rev ON entries(rev);
