<p align="center">
  <img src="docs/icon.png" alt="Pip" width="160" />
</p>

<h1 align="center">Pip</h1>

<p align="center">
  <a href="#install"><img src="https://img.shields.io/badge/platform-macOS%2013%2B-lightgrey" alt="Platform" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License" /></a>
  <a href="https://github.com/charlesbeaumont/pip-timer/releases"><img src="https://img.shields.io/github/v/release/charlesbeaumont/pip-timer?include_prereleases&sort=semver" alt="Release" /></a>
</p>

A macOS menu-bar app that does two things in one click target:

1. **Ambient standup signal.** A colored stick (moss green → amber brown → rust) counts up since your last reset, so you notice when it's been a while and should stand up.
2. **Simple time tracker** across four work modes — Maker, Manager, Reactive, Learning. Works offline and syncs between your Macs through your own free Cloudflare Worker.

No notifications other than the idle prompt, no main window, no Dock icon. Lives entirely in the menu bar.

## Install

### Download (recommended)

1. Grab the latest `Pip-vX.Y.Z.zip` from [Releases](https://github.com/charlesbeaumont/pip-timer/releases).
2. Unzip and drag `Pip.app` to `/Applications`.
3. First launch: **right-click → Open**, then confirm. Pip is ad-hoc signed (no paid Apple Developer account behind it), so Gatekeeper asks once. After that it opens normally.

To enable auto-launch on login: click the menu bar item → Configure → Launch at Login. Move `Pip.app` to `/Applications` first — `SMAppService` needs a stable location to survive reboots.

### Build from source

Requirements: macOS 13 Ventura+, Xcode 15+, [XcodeGen](https://github.com/yonaskolb/XcodeGen).

```bash
brew install xcodegen
xcodegen generate
open Pip.xcodeproj
```

Then ⌘R in Xcode. No Dock icon — look in the menu bar.

For tight iteration without Xcode, `./scripts/dev.sh` watches `Sources/` and `project.yml` and rebuilds + relaunches Pip on every save (needs `brew install fswatch`).

## Menu bar display

A single composite glyph + elapsed time.

- **Not tracking:** left stick in the standup-state color, right stick grey + standup elapsed.
- **Tracking:** left stick in the standup-state color, right stick in the category color + active session elapsed.

The icon is a pair of *hyoshigi*, the wooden clappers struck to mark time in Japan. The left one always shows how long you've been sitting, the right one what you're working on. All colors are traditional Japanese ones, listed on [nipponcolors.com](https://nipponcolors.com).

## Standup

- **Moss green** (Yanagizome 柳染) while elapsed < interval. **Amber brown** (Biwacha 枇杷茶) between 1× and 2× interval. **Rust** (Kakishibu 柿渋) past 2×.
- Default interval 30 minutes. Configurable (10 sec for testing, then 15 / 20 / 25 / 30 / 45 / 60 min).
- Resets automatically when the Mac wakes from sleep.
- Resets automatically after a configurable "break threshold" of inactivity (default 10 min). The idea: if you've been away long enough to count as a real break, the clock should start fresh when you return.

## Time tracking

Four fixed categories:

| Category | Color  | What counts |
|----------|--------|-------------|
| Maker    | Chigusa 千草, soft blue | Building, writing, designing, deep solo work that produces an artifact |
| Manager  | Fujinezumi 藤鼠, grey violet | 1:1s, team meetings, coaching, reviews, planning sessions with others |
| Reactive | Cyohsyun 長春, old rose | Slack catch-up, email triage, ad-hoc threads, async reviews |
| Learning | Sabiseiji 錆青磁, grey green | Deliberate reading, watching, courses, exploratory research |

Click the menu bar item, pick a category to start. Pick another to switch (ends the previous one). Pick **Stop Tracker** to pause. **Start Tracker (X)** at the top resumes whatever you tracked most recently.

Sessions under 30 seconds are ignored to filter accidental category switches — except when finalized via the idle prompt, which always commits.

Forgot something? **Add entry…** adds time afterwards, **Edit entries…** changes or deletes what is there, one day at a time.

## Storage and sync

- Entries are kept in `~/Library/Application Support/Pip/pip.sqlite`. Everything works without a connection or an account.
- Today / This week / This month totals are in the menu and include the running timer.
- To use Pip on several Macs, deploy your own [sync worker](cloud/sync-worker/README.md) (free on Cloudflare) and connect the first Mac. On that Mac choose **Configure → Sync… → Copy Code for Another Mac**, then **Paste Code** on the next one.
- All Macs show the same entries and the same running timer. Start on one, stop on another. If an entry is edited in two places, the last edit counts.
- Changes are sent right away. Other Macs pick them up when you open the menu, on wake, and every minute.
- The address and token are stored in the Keychain. macOS asks for permission the first time, and again after an update.

## Idle detection

Two independent inactivity thresholds:

**Idle threshold** (default 5 min) — only while tracking. When you stop touching the keyboard/mouse for this long, a notification appears with three actions:
- **Stop at inactivity time** — finalize the session at the time activity actually stopped.
- **Continue tracking** — you were working (reading, on a call); session continues uninterrupted.
- **Stop and resume now** — finalize at idle-start, start a fresh session of the same category at the current time.

**Break threshold** (default 10 min) — runs at all times. When inactivity passes this, the standup timer silently resets — you've effectively taken a break, so the count starts fresh.

The two are separate by design: idle is for tracking accuracy ("was that 30 minutes really me working?"), break is for standup-count accuracy ("did I really sit for 30 minutes straight?"). Both fire from the same poll.

### macOS notification setup

For the idle prompt to stay visible until you click an action, set **System Settings → Notifications → Pip → Alert style → Persistent** (Banners auto-dismiss after a few seconds; Persistent stays). Pip also sets the notification's interruption level to `.timeSensitive` so Focus modes don't suppress it.

## Click model

Left or right click — both open the menu. There are no other primary actions: Reset Timer lives in the menu under Actions.

## Sleep / wake / quit

- **Wake** → standup timer resets.
- **Sleep** → if you were tracking and slept longer than the idle threshold, Pip asks what to do with the time.
- **Quit** → stops the timer if it was started on this Mac.
- **Crash or force quit** → on the next launch Pip asks whether to stop at the last moment it was alive, continue, or resume now.

## Releases

Binaries live in [GitHub Releases](https://github.com/charlesbeaumont/pip-timer/releases), zipped `Pip.app` bundles, ad-hoc signed. No in-app auto-update — to upgrade, download the new zip and replace `Pip.app` in `/Applications`.

To cut a release locally:

```bash
./scripts/release.sh 1.0.0
gh release create v1.0.0 dist/Pip-v1.0.0.zip --title "Pip v1.0.0"
```

## Menu bar managers (Bartender, Barbee, Ice, etc.)

Menu bar managers enumerate status items at their own startup, so they only see items running when they launched. If you use one and Pip doesn't appear in its list:

1. Quit the menu bar manager.
2. Make sure Pip is running.
3. Relaunch the manager.

Long-term, enable Launch at Login on Pip so it's always up before the manager starts.

See [CLAUDE.md](CLAUDE.md) for the code layout and [docs/adr](docs/adr/README.md) for the technical decisions.

## Contributing

Pip is a personal app shared as-is. Issues and pull requests are welcome, but there's no roadmap and no commitment to expand scope — see [docs/product.md](docs/product.md) for the explicit "out of scope" list. The constraints are the point.

## License

[MIT](LICENSE).
