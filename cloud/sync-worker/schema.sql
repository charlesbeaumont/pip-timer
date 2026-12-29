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

-- Few rows, so every sync exchanges all of them and they need no rev.
CREATE TABLE IF NOT EXISTS categories (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  icon       TEXT NOT NULL,     -- SF Symbol
  color      TEXT NOT NULL,
  well_spent INTEGER NOT NULL,
  position   INTEGER NOT NULL,
  removed    INTEGER NOT NULL,  -- can no longer be picked, still names old entries
  updated_at INTEGER NOT NULL   -- the latest edit wins
);
