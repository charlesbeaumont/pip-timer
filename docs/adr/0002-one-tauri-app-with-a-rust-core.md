# ADR-0002: One Tauri app with a Rust core and a React window

- **Status:** Accepted
- **Date:** 2026-12-28
- **Scope:** Architecture

## Context

Pip is getting a window with charts for the day, week and month, in the style of Second Brain, whose desktop app is a Tauri shell around a React UI. Pip itself is a Swift menu bar app. Keeping both would mean two apps, two languages and two owners of the same timer.

## Decision

- **Tauri v2 replaces the Swift app.** One app holds the menu bar item and the window.
- **Rust owns everything that has to work with the window closed:** the database, the running timer, sync, idle and sleep detection, prompts and the menu.
- **React only draws the window.** It asks Rust for data and sends edits to it. It has no copy of the rules and never touches the database or the sync token.
- **No background helper and no local server.** Second Brain needs those for its database. Pip's is one SQLite file that Rust opens directly.
- **The menu bar item and its menu are native macOS ones, made from Rust.** Starting a timer never waits for a web page. Tauri's own menu has no system symbols or right-aligned totals, and does not tell when it opens.
- **Data stays as it is:** the same SQLite file and table, the same Worker and `POST /sync` (ADR-0001), the same bundle id and Keychain item.
- **macOS features without a suitable Tauri plugin are called from Rust** through Apple's own frameworks. That includes the prompts, because Tauri's notification plugin has no action buttons on the Mac.
- **Colours and spacing are copied from Second Brain** into Pip, not shared as a package.

## Consequences

- The window is built with the same tools as Second Brain, and its styles can be reused.
- All of today's behaviour is written again in Rust. The existing app and sync checks have to be ported and pass before the Swift app goes.
- Building Pip needs Rust and Node instead of only Xcode, and the app gets larger.
- With the window never opened, it uses as much memory and CPU as the Swift app (16 against 17 MB, about 1% CPU, measured 2026-12-28). Once opened, the window adds about 60 MB until Pip quits.
- Pip gets runtime dependencies, which it did not have before.
- Style changes in Second Brain have to be carried over by hand.

## Revisit when

- The iPhone app starts. Tauri can run on iOS too, so choose then between reusing this window and a native app.
- Pip becomes noticeably slower or heavier in the background than the Swift app.
