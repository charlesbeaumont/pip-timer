# Pip sync worker

Keeps Pip's entries and categories in Cloudflare D1 so devices can sync. See [ADR-0001](../../docs/adr/0001-local-first-entries-synced-through-a-worker.md) and [ADR-0003](../../docs/adr/0003-categories-are-synced-data.md). After a change to `schema.sql`, run it on the database before deploying.

## First deploy

```bash
pnpm install
pnpm exec wrangler login
pnpm exec wrangler d1 create pip-sync --location weur
cp wrangler.toml wrangler.local.toml   # gitignored; paste the returned database_id here
pnpm db:migrate
pnpm run deploy
openssl rand -hex 32 | tee /dev/tty | pnpm exec wrangler secret put PIP_TOKEN --config wrangler.local.toml
```

Connect the first Mac by copying `https://<worker address>#<token>` and choosing **Paste code** in Pip, under **Sync** in the settings.

## Test

`scripts/test-sync.sh` in the repo root runs several simulated devices against a local copy and measures speed.
