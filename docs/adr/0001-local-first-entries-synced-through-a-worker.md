# ADR-0001: Entries live in local SQLite and sync through one Worker endpoint, last edit wins

- **Status:** Proposed
- **Date:** 2026-12-28
- **Scope:** Architecture
- **Amended by:** ADR-0003, which adds a table for categories

## Context

Pip runs on several devices, used by one person, one device at a time. Every click has to feel instant, also without a connection. Real edit conflicts are rare, so the setup should be the simplest one that never loses a change.

## Decision

- **Local first.** Each device keeps all entries in one SQLite file. The UI only reads and writes that file and never waits for the network.
- **One table, one row per entry**, the same locally and in Cloudflare D1: `id, category, started_at, ended_at, time_zone, deleted, updated_at`. An entry without `ended_at` is the running timer, so there is no separate flag.
- **Last edit wins, per entry.** The version with the latest `updated_at` replaces the other one as a whole. Deleting is an edit that sets `deleted`.
- **One request does everything.** `POST /sync` sends local edits and returns every entry changed since the last sync.
- **The cloud numbers its writes (`rev`)**, and devices ask for changes by that number. Asking by `updated_at` would miss an edit made offline at 10:00 and synced at 11:00 by a device that last synced at 10:30.
- **A Worker sits in front of D1.** Its token only allows syncing Pip. Calling D1 directly needs a Cloudflare API token, which the docs only describe as account-wide, on every device. It is also slower: about 210 ms to reach the API against about 50 ms for a Worker (measured 2026-12-28).
- **When to sync:** after every local change, on launch, on wake, when the menu opens, before quitting, and every 60 seconds so a timer started elsewhere shows up.

## Consequences

- A click is typically saved and drawn in under 1 ms, and in about 50 ms at worst, with ten years of entries in the database.
- If two devices edit the same entry before syncing, the earlier edit is lost, also when it touched another field.
- The cloud can be rebuilt from any device, and any device from the cloud.
- `deleted` rows stay in the table so other devices learn about them.

## Revisit when

- Edits get lost in practice, or more than one person uses the same data.
- A change has to appear on other devices within a second or two (then push over a WebSocket).
