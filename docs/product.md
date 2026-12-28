# Pip: product decisions

What Pip does and why. Keep this current: change the text when a decision changes, git keeps the history. How it is built is in [`docs/adr/`](./adr/README.md).

## Principles

- **Ambient.** Pip never interrupts, except to ask what to do with time you were away while tracking.
- **Instant.** A click shows its result right away, always under 300 ms, with or without a connection.
- **One person, several devices.** Every device shows the same entries and the same running timer.

## Category definitions (source of truth)

When in doubt about which category a session is, fall back to these. They're meaningful, not arbitrary — Reactive is usually 2–3× what people guess, and distinguishing it from Manager is the whole point.

- **Maker** — building, writing, designing, sketching, deep solo work that produces an artifact.
- **Manager** — 1:1s, team meetings, coaching, reviews, hiring, planning with others.
- **Reactive** — Slack catch-up, email triage, ad-hoc threads, async reviews. The "inbox" bucket.
- **Learning** — deliberate reading, watching, courses, research with intent to grow. Not Slack-as-reading.

## Tracking

- **One timer runs at a time**, across all devices. Starting another one ends it, wherever it was started.
- If two devices each start a timer while offline, the later one keeps running and the earlier one ends where it began.
- **Entries can be edited and deleted on any device.** The last edit counts.
- Pip only asks about idle time, sleep or a crash on the Mac where the timer was started, and quitting only stops a timer started there.
- A timer ended within 30 seconds is not kept, so a wrong click leaves nothing behind.
- An entry keeps the clock times of the place where it was recorded, also after travelling.

## Out of scope

- Notifications other than the idle, sleep and crash prompts
- A history of standup resets
- Auto-tracking by frontmost app
- Statistics, aggregation views, charts, CSV export. The entry editor is corrective: it shows one day's entries and edits them, nothing more.
- Pomodoro modes, work hours, DND integration
- More than four categories (dilutes the signal)
- Keyboard shortcuts, URL schemes, onboarding
- A settings window — the menu has everything
