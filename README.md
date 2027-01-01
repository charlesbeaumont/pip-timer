<p align="center">
  <img src="docs/icon.png" alt="Pip" width="160" />
</p>

<h1 align="center">Pip</h1>

<p align="center">
  <a href="#install"><img src="https://img.shields.io/badge/platform-macOS%2013%2B-lightgrey" alt="Platform: macOS 13+" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT" /></a>
</p>

Pip is a small time tracker in the macOS menu bar.

- **Track in one click.** Open the menu, pick what you are working on. Pick something else to switch.
- **See where your hours go**, per day, week and month, how much of it is well spent, and whether that is changing.
- **Notice when you have been sitting too long.** A coloured stick in the menu bar goes from green to amber to rust.

It works offline, needs no account, and can sync between your Macs through your own Cloudflare Worker.

## Install

There is no download of this version yet, so you build it yourself. The [releases](https://github.com/charlesbeaumont/pip-timer/releases) up to v1.2.0 are the previous app. It keeps its logs in Markdown files, which this version does not import.

You need macOS 13 or later, the Xcode Command Line Tools (`xcode-select --install`), [Rust](https://rustup.rs) 1.94+, Node 24 and pnpm 11.

```bash
git clone https://github.com/charlesbeaumont/pip-timer.git
cd pip-timer/app
pnpm install
pnpm release
open target/release/bundle/macos
```

Drag `Pip.app` to `/Applications` and open it. There is no Dock icon, look in the menu bar.

Then:

1. **Allow notifications** when macOS asks. They are meant to stay until you close them. If they disappear by themselves, set the alert style to **Persistent** in **System Settings → Notifications → Pip**. A Focus mode silences Pip unless you allow Pip in it.
2. Turn on **Launch at login** in Pip's settings, under **General**.

To update, pull, build again, quit Pip and replace the app. Your entries are kept.

## The menu bar

The icon is a pair of *hyoshigi*, the wooden clappers struck to mark time in Japan.

- The **left** stick shows how long you have been sitting.
- The **right** stick has the colour of what you are tracking, and is grey when nothing is.
- The **time** next to it is the running timer, or the time since you last stood up when nothing is tracked.

A click opens the menu: stop or start the timer, reset the standing-up time, open the window, or pick a category.

## Categories

Pip starts with four. You can add, rename, reorder and remove them in the settings, and choose for each whether it counts as well spent.

| Category | Well spent | What it is for |
| -------- | ---------- | -------------- |
| Maker    | Yes | Building, writing, designing: deep work that produces something |
| Learning | Yes | Deliberate reading, watching, courses, research |
| Manager  | No  | 1:1s, team meetings, coaching, reviews, planning with others |
| Reactive | No  | Slack, email, ad-hoc threads |

Removing a category keeps its past entries.

## The window

**Open Pip…** in the menu opens a window with two places:

- **Track** has the timer, your day on one line and its entries. Click a time, duration or category to change it, or fill time that was not tracked.
- **Report** shows the hours of a day, week or month, per category and compared with before. Click a category to see only that one, or switch the charts to time well spent.

To correct an entry, click its start, end, duration or category in the day view and change it there. `⌘Z` takes back any add, edit or delete made since Pip started.

| Key | Does |
| --- | ---- |
| `e` | Track |
| `1` `2` `3` | Report per day, week, month |
| `h` | Hours or well spent |
| `←` `→` | Earlier, later |
| `t` | Back to now |
| `s` | Start or stop |
| `c` | New entry |
| `⌘Z` | Undo |
| `m` | Settings |
| `?` | All shortcuts |

There are three themes, each light and dark: Matcha, Washi and Nami.

## When Pip speaks up

Pip is meant to stay in the background. It only sends a notification when:

- **You were away while tracking**, for 5 minutes or more, or the Mac slept that long. Stop the timer at the moment you left, continue, or stop there and start again now.
- **Pip did not quit properly** while tracking. It asks the same about the time since.
- **You have been active for 5 minutes and nothing is tracked.** It says so once, with a button for each category.

Standing up has no notification, only the colour: green for the first 30 minutes, amber up to an hour, then rust. It starts again after a break of 10 minutes, when the Mac wakes, or with **Reset Timer**.

How long you can sit, what counts as a break and when Pip asks about time away can be changed under **General** in the settings.

A timer stopped within 30 seconds is not kept, so a wrong click leaves nothing behind. Quitting Pip stops a timer that was started on that Mac.

## Sync between Macs

Sync is optional and runs on your own Cloudflare account.

1. Set up the [sync Worker](cloud/sync-worker/README.md) and connect the first Mac.
2. On that Mac, open Pip's settings, go to **Sync** and choose **Copy code**. The code gives access to your entries, so treat it like a password.
3. On the next Mac, copy that code to the clipboard and choose **Paste code** in the same place.

Every Mac then shows the same entries, categories and running timer. Start on one, stop on another. If an entry is edited in two places, the last edit counts. Changes are sent right away, and other Macs pick them up within about a minute, or as soon as you open the menu.

## Your data

Entries are in a SQLite database on your Mac, at `~/Library/Application Support/Pip/pip.sqlite`. Without sync, they stay there. The sync address and token are in the Keychain. macOS may ask for access to it again after an update.

## Pip is not in the menu bar

Menu bar managers such as Bartender, Barbee and Ice can miss apps that start after them. Quit the manager, make sure Pip runs, and open the manager again. **Launch at login** helps to avoid this.

## Development

The app is in `app/`: the rules in Rust (`core`), the Mac app with [Tauri](https://tauri.app) (`desktop`) and the window in React (`ui`). The sync Worker is in `cloud/sync-worker`. `Sources/` and `Tests/` hold the previous app in Swift. Don't run it next to the new one, they use the same data.

In `app/`:

```bash
pnpm ui                    # the window in a browser, with made-up data
pnpm test                  # the figures in the window
cargo test -p pip-core     # the rules
```

In the root:

```bash
scripts/test-app.sh        # builds a copy of Pip that tests its own menu and window
scripts/test-sync.sh       # several devices against a local Worker, first run pnpm install in cloud/sync-worker
```

What Pip does and why is in [docs/product.md](docs/product.md), the technical decisions are in [docs/adr](docs/adr/README.md), and [CLAUDE.md](CLAUDE.md) has notes for working on the code.

## Contributing

Pip is a personal app, shared as it is. Issues and pull requests are welcome, but there is no roadmap. Look at what is [out of scope](docs/product.md#out-of-scope) first.

## License

[MIT](LICENSE)
