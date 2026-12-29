# Architecture Decision Records (ADRs)

Lightweight record of durable technical decisions: how Pip is built and why. What Pip does and why is in [`docs/product.md`](../product.md). Keep each ADR short (one screen), concrete, and explicit about when to revisit.

## Index

| ID | Decision | Status | Date | Scope |
| -- | -------- | ------ | ---- | ----- |
| [ADR-0001](./0001-local-first-entries-synced-through-a-worker.md) | Entries live in local SQLite and sync through one Worker endpoint, last edit wins | Proposed | 2026-12-28 | Architecture |
| [ADR-0002](./0002-one-tauri-app-with-a-rust-core.md) | One Tauri app with a Rust core and a React window replaces the Swift app | Accepted | 2026-12-28 | Architecture |
| [ADR-0003](./0003-categories-are-synced-data.md) | Categories are rows that every sync exchanges in full | Proposed | 2026-12-29 | Architecture |

## How we track ADRs

1. **Check before changing:** Before altering architecture or data format, scan the index above.
2. **Respect `Accepted` ADRs:** Never silently override one. If a decision no longer holds, propose a new ADR that supersedes it and get Charles's sign-off.
3. **Add in the same commit:**
   - Copy [`template.md`](./template.md) to `docs/adr/NNNN-short-slug.md` (next 4-digit number).
   - Add a row to the index.
   - If it supersedes an older ADR, set that one's status to `Superseded by ADR-NNNN`, in the file and in the index.
   - If only part of an older ADR changes, keep it `Accepted` and add an `Amended by` line under its metadata.
4. **Validate:** Run `node scripts/check-adrs.mjs`.

## Valid statuses

- `Proposed`: drafted for discussion, not yet approved.
- `Accepted`: active decision; follow it unless superseded.
- `Superseded by ADR-NNNN`: replaced by a newer decision, kept for history.
- `Deprecated`: no longer relevant.
