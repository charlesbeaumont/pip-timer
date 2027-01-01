# Pip — agent notes

> **Moving to Tauri** (ADR-0002). `app/` holds the new app, which replaces everything in `Sources/`. It is the Pip in use since 2026-12-30, installed in `/Applications`. Both apps share the bundle id and database, so never run the Swift one next to it. The rest of this file describes the Swift app, except the next section. New work goes in `app/`. Fix bugs in `Sources/` only when asked.

## The new app (`app/`)

```
core/      pip-core: entries, timer rules, prompts, totals, sync. No macOS, no Tauri. Time is passed in as `now`.
desktop/   the Mac app: menu bar item and menu (objc2), prompts, Keychain, UserDefaults, window, commands
ui/        the page in the window (React). Track.tsx and Report.tsx are its two places. stats.ts and dates.ts do the figures, native.ts talks to Rust
```

- Commands, in `app`: `pnpm release` builds Pip.app into `target/release/bundle/macos`, `pnpm ui` runs the page in a browser with made-up data (`?empty` for no data, `?busy` for seven categories), `pnpm test` tests the figures, `cargo test -p pip-core` the rules.
- `scripts/test-app.sh [folder]` builds "Pip Check", which drives its own menu, window and Keychain, and saves pictures of the window in that folder. `scripts/test-sync.sh` runs several devices against a local Worker. For the old app: `scripts/test-app-swift.sh` and `scripts/test-sync.sh swift`.
- Entries and categories are only changed through `Pip::change`, which redraws, tells the window and syncs. `Tracker` lives on the main thread, `BackgroundSync` on its own.
- The page gets everything from one command, `view`, and asks again after a `changed` event. Rust adds up time per day, the page turns that into shares, because what counts as well spent is a click away.
- Categories are data, not code (ADR-0003). Refer to them by id. `Tracker::categories` gives the ones to pick from, `all_categories` also removed ones.
- An icon needs both an SF Symbol for the menu and a Lucide icon for the window, see `ui/icons.tsx`.
- Second Brain (`apps/web`) is the example for how settings, popovers, footer buttons and shortcuts look and behave.
- Colours only come from `ui/themes.ts`, copied from Second Brain's `packages/core/themes.ts`. A new colour needs a value for every theme.
- An edit sends only what changed (`EntryEdit`), so typing a start never rounds the end. Every change to an entry must be undoable in `Tracker::undo`.
- Nothing in the report may move when going to another date, and its charts are equally tall for day, week and month. Keep the space of things that come and go.
- What can be clicked or edited has a fill (`--fill`), information has none.
- The window is see-through (`window.rs`, needs Tauri's `macos-private-api`): macOS blurs what is behind it and `styles.css` tints that. Never give `html` or `body` a solid background. Pictures from `test-app.sh` show the page only, without the blur.
- `Category.color` is an id, not what the window draws. `COLORS` in `ui/icons.tsx` maps it to the theme's light or dark version. A new one goes there, in `ui/themes.ts` and, when it replaces one, in `category.rs`.
- The window is made hidden when the menu opens and is hidden when closed, never destroyed. That keeps opening it instant.
- macOS refuses notifications for an app that runs from `/private/tmp`, and a Focus mode silences them unless Pip is allowed in that Focus.
- Times in the page are text fields, because WebKit's own time field ignores the 24-hour setting.

## What this is

Single-user macOS menu-bar app, two features sharing one menu bar item:

1. **Standup signal** — colored stick (green → amber → red) + elapsed time since last reset. Ambient nudge to stand up. Also auto-resets after a long inactivity stretch ("break threshold", default 10 min).
2. **Time tracker** — four fixed categories (Maker / Manager / Reactive / Learning). Click the menu bar item, pick a category, it starts tracking. Pick another to switch. Pick "Stop Tracker" to pause. Entries live in a local SQLite file and sync between Macs through a personal Cloudflare Worker.

The point is **ambient**: it only interrupts when idle while tracking and, in the new app, once when active for 5 minutes without a timer. Don't add other features that interrupt: no break reminders, no Pomodoro modes.

## Project layout

```
project.yml                                 XcodeGen spec — single source of truth for the Xcode project
Sources/
  main.swift                                opens the database, starts the app
  AppDelegate.swift                         lifecycle, display update, sleep/wake/quit, all @objc menu actions
  AppDelegate+Menu.swift                    every buildMenu / addX function lives here
  AppDelegate+IdleNotifications.swift       UNUserNotificationCenter setup + UN delegate methods
  StatusItemRenderer.swift                  clappers drawing (pure functions) + SF Symbol helper
  TimerController.swift                     standup state (elapsed, persistence, color)
  TimeTracker.swift                         the running timer, its heartbeat, entries per day, totals
  Entry+Editing.swift                       what an edit in the editor does to an entry, day and clock helpers
  AddEntryWindow.swift                      "Add entry…" form (retroactive quick-add, end + duration)
  EditEntriesWindow.swift                   "Edit entries…" day browser + entry editor (corrective UI)
  SyncWindow.swift                          "Sync…": connect with a code, copy it, disconnect
  StateSync.swift                           tells other Pip processes on this Mac that something changed
  IdleWatcher.swift                         polls IOHIDIdleTime, fires onIdleCrossed + onBreakCrossed
  Category.swift                            WorkCategory enum + color + SF Symbol name per category
  Defaults.swift                            UserDefaults key constants (all of them)
  Sync/Entry.swift                          one row: id, category, start, end, zone, deleted, updatedAt
  Sync/EntryStore.swift                     the local SQLite database
  Sync/SyncClient.swift                     one sync with the Worker
  Sync/BackgroundSync.swift                 when to sync, connect, disconnect
  Sync/SyncConfig.swift                     address + token, stored in the Keychain
  Info.plist                                LSUIElement=true, bundle metadata
cloud/sync-worker/                          Cloudflare Worker + D1 table
Tests/App, Tests/Sync                       run with scripts/test-app.sh and scripts/test-sync.sh
README.md                                   user-facing
```

The `.xcodeproj` is generated by XcodeGen and gitignored. Regenerate after editing `project.yml` or adding/removing source files:

```bash
xcodegen generate
```

## Decisions and working notes

- **`docs/product.md`**: what Pip does and why, category definitions, and what is out of scope. Read it before adding or changing behaviour, and update it in the same commit.
- **`docs/adr/`**: how Pip is built and why. Read `docs/adr/README.md` before changing architecture or data format. Check with `node scripts/check-adrs.mjs`.
- **`.context/`** (gitignored): plans, tasks and findings for the feature in progress.

## Build / verify

- Syntax + type check from CLI (no full Xcode needed):
  ```bash
  xcrun -sdk macosx swiftc -typecheck Sources/*.swift Sources/Sync/*.swift
  ```
- Full build: `xcodegen generate && xcodebuild -project Pip.xcodeproj -scheme Pip build`, or open in Xcode and ⌘R.
- Sync tests: `scripts/test-sync.sh swift` runs several simulated devices against a local Worker (first run `pnpm install` in `cloud/sync-worker`).
- App tests: `scripts/test-app-swift.sh` drives menu actions, prompts, totals and editing against a throwaway database.
- App icon: `scripts/icon.sh [variant]` redraws every size from `scripts/icon-pip.swift`. Don't edit the PNGs by hand. The mark is a pair of hyoshigi, wooden clappers struck to mark time in Japan. One mark, one ink, on washi paper, in named traditional Japanese colours, same style as Cassini and Second Brain.
- Notifications, the menu bar item and the windows have no tests. Check those by running the app.

## Hard constraints

- **macOS 13+ only.** `SMAppService`, `NSWorkspace.didWakeNotification` / `.willSleepNotification`, modern AppKit, IOKit `HIDIdleTime`.
- **AppKit `NSStatusItem`**, not SwiftUI `MenuBarExtra` — can't cleanly distinguish left vs right click.
- **No external dependencies at runtime.** Only frameworks that ship with macOS (Foundation, AppKit, ServiceManagement, UserNotifications, IOKit, Security, SQLite3). XcodeGen is build-time.
- **Universal binary** (`ARCHS_STANDARD`, `ONLY_ACTIVE_ARCH = NO`).
- **No Dock icon, no main window.** `LSUIElement = true`; activation policy implicit (no manual `setActivationPolicy`). The utility windows (Add entry…, Edit entries…, Sync…) are fine — they activate via `NSApp.activate(ignoringOtherApps: true)` on present.
- **~2500 lines of Swift** across 20 source files. If a file is heading past 400 lines split it; if total passes 2800 you've overdesigned something.

## Architectural notes worth remembering

- **Click routing**: left or right click both open the menu (v2 design — switching modes is the primary action, must be one click away). Uses `button.sendAction(on: [.leftMouseUp, .rightMouseUp])` plus the `statusItem.menu = menu; performClick(nil); statusItem.menu = nil` dance so we control timing. Don't replace with an embedded custom `NSView` — baseline alignment in the status bar gets weird.
- **Status item rendering**: see `StatusItemRenderer.clappersImage`. Two sticks, the same clappers as the app icon: left is the standup color, right is the category color, grey when not tracking. Colors are named traditional Japanese ones, defined at the top of that file. Keep them soft (the user found brighter ones too loud), don't use system colors or invented ones, and check a new one on both a light and a dark bar. SF Symbols loaded via `StatusItemRenderer.symbol(...)`. Don't use template images here — palette colors won't render.
- **Time rendering**: `NSFont.monospacedDigitSystemFont` on the status item button. Without it, digits jitter horizontally each second.
- **Tick timer** must be added to `RunLoop.main` in `.common` mode — otherwise display freezes while a menu is open.
- **Menu structure**: 4 top-level groups separated by `.separator()`:
  1. Actions (Stop/Start Tracker, Reset Timer, Add entry…, Edit entries…)
  2. Categories (4 rows)
  3. Totals submenu + Configure submenu
  4. Quit
  Section "headers" are not used (separators do the grouping). Inside Totals submenu, the Today section uses tab-stop right-aligned values for tabular feel. Inside Configure submenu: Launch at Login, Idle / Break / Interval threshold submenus, Sync, About.
- **Persistence (standup)**: `startTime` (Date) stored in UserDefaults so timer survives quit/relaunch. The wake handler resets it explicitly. `TimerController.init` also resets it if older than the configured break threshold — avoids "elapsed 14:23" after an overnight quit.
- **Persistence (tracker)**: the running timer is the entry without `endedAt`. UserDefaults only holds `ownTimer` (the id, when this Mac started it) and a `lastAliveAt` heartbeat written every 10s. If our own timer still runs at launch, the previous Pip never got to quit: `lastAliveBeforeCrash` is set and the user gets a UNNotification (category `PIP_CRASH`). Until they answer, the heartbeat stays off, and starting or stopping ends the entry at `lastAliveBeforeCrash`, so no time is made up.
- **Whose timer**: idle, sleep and crash prompts and stop-on-quit only apply when `startedHere`. A timer from another device just shows and can be stopped or switched.
- **Sleep behavior**: `NSWorkspace.willSleepNotification` records `sleepStartedAt` but does **not** stop the tracker. On `didWakeNotification`, if the sleep gap is shorter than the idle threshold we silently resume; if longer, we present a UNNotification (category `PIP_SLEEP`) with the same three actions, applied to `sleepStartedAt` as the gap start. The idle watcher's Timer naturally pauses during sleep. Dismissing the sleep prompt acts as "continue" — no time lost.
- **Quit behavior**: `applicationShouldTerminate` stops our own timer and gives sync two seconds to send it. `kill -9` skips this, which is what the crash prompt is for. It waits for a main-queue task, so never call `NSApp.terminate` from inside a `DispatchQueue.main` block: that queue is then busy and Pip hangs.
- **30-second minimum**: a timer ended within `minimumSessionSeconds` is deleted, unless the user picked the end in a prompt. Don't make the minimum configurable.
- **Midnight**: entries are stored whole. `TimeTracker.totals` counts the part inside the day, week or month. The editor shows an entry on the day it started. Days follow the clock of the entry's own time zone.
- **Syncing**: `EntryStore` never waits for the network. Every edit goes through `TimeTracker.edit`, which refreshes the UI and calls `onEdit` → `BackgroundSync.syncNow()`. After a sync, `TimeTracker.refresh()` picks up remote changes. Being offline is not shown as a problem, a refused token is.
- **Entry editor**: changes save 0.35s after the last input, no Save button. `reload()` runs after every change, also remote ones, and must not refill the pickers while the user is typing. `Entry.edited` works in whole minutes and leaves a time alone when its minutes did not change, so editing the category never shifts an entry. An end before the start means the next day, up to 12 hours.
- **Keychain**: reading it can block on a macOS prompt, so `SyncConfig.load()` runs off the main thread. Pip is ad-hoc signed, so macOS asks again after every update.
- **No ⌘V**: an `LSUIElement` app without an Edit menu has no paste shortcut. That is why the Sync window reads the clipboard with a button.
- **IdleWatcher**: uses IOKit `IOHIDSystem` → `HIDIdleTime` (nanoseconds). More reliable than `CGEventSource.secondsSinceLastEventType` on macOS Tahoe. Polls every 2s when idle threshold is sub-minute, otherwise 5s — anything coarser (30s was the original value) can miss the break-threshold boundary entirely, because the latch only fires when a poll observes `idleSeconds >= threshold`; the user could return between polls and the event is lost. Maintains two latches (`isIdle`, `isBreak`) for two independent thresholds.
- **Idle prompt is a native UNNotification** with three action buttons. Set `.interruptionLevel = .timeSensitive` so Focus modes don't suppress it. The notification needs the user's System Settings → Notifications → Pip → Alert style = **Persistent** to stay visible until clicked. Critical: do NOT auto-dismiss the notification when idle clears — the user moving the mouse to interact with it would race the dismiss and the notification vanishes before they click. This was a real bug, kept around as a comment in `applicationDidFinishLaunching`.
- **Break threshold** is independent from idle threshold and runs at all times (not just during tracking). Two callbacks: `onBreakCrossed` (fires once when `idleSeconds` first crosses the threshold — user walked away long enough to count as a break) and `onBreakCleared` (fires once when they come back). **Both** call `standup.reset()` from AppDelegate. The cleared-edge reset is the one users actually see: it ensures the standup timer reads 00:00 the moment they return, regardless of how long they were gone. Without it, the cross-edge reset would set `startTime` to the moment break detection fired, then no further reset would happen during the absence — meaning a 3-hour break would show 2h 55min when the user returned (gap minus the 5-min threshold).
- **Menu bar manager compatibility**: status item sets `autosaveName = "PipStatusItem"` (unique, not the generic Item-0 slot that macOS Tahoe's Control Center caches as hidden), `isVisible = true` explicitly, plus accessibility label, tooltip, and SF-Symbol description of "Pip". **None of these are decorative** — drop them and the item gets parked off-screen at x≈-8578.

## When making changes

- Prefer editing existing files. There are 20 source files for ~2500 lines — that's already a lot of slicing.
- After editing `project.yml`, regenerate the `.xcodeproj`.
- After adding/removing source files, regenerate (XcodeGen scans `Sources/` automatically).
- After non-trivial Swift edits, run the typecheck command above — it's free and catches API drift.
- Don't write comments explaining what the code does. The identifiers are clear. Comments only for genuinely surprising "why" — there are a few in `AppDelegate.applicationDidFinishLaunching` and they're load-bearing.
- Don't reintroduce things deliberately removed: Display style toggle (always the two clappers), category letters in menu bar (replaced by the right clapper's color), colored SF Symbols in menu items (user explicitly disliked).
