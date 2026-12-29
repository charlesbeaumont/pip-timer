# Pip: product decisions

What Pip does and why. Keep this current: change the text when a decision changes, git keeps the history. How it is built is in [`docs/adr/`](./adr/README.md).

## Principles

- **Ambient.** Pip never interrupts, except to ask what to do with time you were away while tracking.
- **Instant.** A click shows its result right away, always under 300 ms, with or without a connection.
- **One person, several devices.** Every device shows the same entries and the same running timer.

## Categories

- **The user picks them:** add, rename, reorder and remove, on any device. Each has an icon, a colour for the menu bar, and whether it counts as well spent.
- The order is the user's and is the same everywhere. A new one goes below its own kind, so what is not well spent stays at the bottom.
- **Removing keeps the past.** Old entries keep the name and still count. The category only shows in days, weeks and months where it has time. Adding the same name again brings it back.

Pip starts with these four. Reactive is usually 2–3× what people guess, and telling it apart from Manager is the whole point. Maker and Learning count as well spent.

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

## The window

One window, opened from the menu, about one question: how much of my time is well spent, and is that changing?

- **Well spent** is the share of tracked time in categories that count as well spent. Changing that changes past figures too. Clicking a category in the window opens it for editing.
- **Day, week and month** each show that share, where the time went, and how it develops: through the day, over 12 weeks, over 12 months.
- **Usual** is the share over the 8 weeks before. It is a comparison, not a goal: Pip sets no targets and gives no advice.
- Entries are added, edited and deleted in the day view. Changes save by themselves.
- **Calm.** Going to another day, week or month moves nothing: every part keeps its place and size, also when nothing was tracked.
- **Shortcuts** follow Second Brain: `1` `2` `3` switch views, `m` opens settings, `?` lists them all.
- **Settings** has categories, preferences and sync. The menu bar only has what is needed while working: the timer, the categories and the window.
- It never opens by itself.

## Out of scope

- Notifications other than the idle, sleep and crash prompts
- A history of standup resets
- Auto-tracking by frontmost app
- Goals, streaks, scores, reports and CSV export
- Pomodoro modes, work hours, DND integration
- Global keyboard shortcuts, URL schemes, onboarding
