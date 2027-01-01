# ADR-0003: Categories are rows that every sync exchanges in full

- **Status:** Proposed
- **Date:** 2026-12-29
- **Scope:** Architecture

## Context

The four categories were fixed in the code. Now the user can add, rename, reorder and remove them, and every device has to show the same ones. There will be about ten.

## Decision

- **A `categories` table**, the same locally and in D1: `id, name, icon, color, well_spent, position, removed, updated_at`. The last edit wins per row, as for entries.
- **Every sync sends and returns all of them.** They have no `rev` and no `unsynced`, so there is nothing to keep track of and nothing to get out of step.
- **`entries.category` holds the category id**, made from the first name (`deep-work`). It never changes, so a rename touches no entries, and the old ids `maker`, `manager`, `reactive` and `learning` stay valid.
- **Removing sets `removed`.** The row stays, to name old entries.
- **The four defaults have `updated_at` 0**, so an edit on any device wins from a fresh install.
- `icon` is an SF Symbol name, `color` a hex value. The window draws the closest Lucide icon, and the light or dark version of that colour from the theme. Colours saved before they came from the themes are replaced when read (`category.rs`), not in the database.

## Consequences

- Each sync carries about 1.5 KB more.
- Reordering edits every row that moved. Two devices that reorder before syncing can end up with a mix of both orders.
- The Worker and the app can be updated in any order. Without the new Worker, entries sync and categories stay on the device.

## Revisit when

- There are more than about a hundred categories, or other settings have to sync too.
