type Env = {
  DB: D1Database
  PIP_TOKEN: string
  PIP_TOKEN_PREVIOUS?: string
}

type Entry = {
  id: string
  category: string
  startedAt: number
  endedAt?: number | null
  timeZone: string
  deleted: boolean
  updatedAt: number
}

type Category = {
  id: string
  name: string
  icon: string
  color: string
  wellSpent: boolean
  position: number
  removed: boolean
  updatedAt: number
}

const MAX_POST_BYTES = 256 * 1024
const MAX_ENTRIES = 200
const MAX_CATEGORIES = 200

const json = (data: unknown, status = 200): Response =>
  new Response(JSON.stringify(data), {
    status,
    headers: {
      'content-type': 'application/json; charset=utf-8',
      'cache-control': 'no-store',
      'x-content-type-options': 'nosniff',
      'strict-transport-security': 'max-age=31536000; includeSubDomains',
    },
  })

const sha256 = async (value: string): Promise<Uint8Array> =>
  new Uint8Array(
    await crypto.subtle.digest('SHA-256', new TextEncoder().encode(value)),
  )

const constantTimeMatch = async (a: string, b: string): Promise<boolean> => {
  const [da, db] = await Promise.all([sha256(a), sha256(b)])
  let diff = 0
  for (let i = 0; i < da.length; i++) diff |= da[i]! ^ db[i]!
  return diff === 0
}

const isAuthorized = async (req: Request, env: Env): Promise<boolean> => {
  const header = req.headers.get('authorization') ?? ''
  const given = header.startsWith('Bearer ') ? header.slice(7).trim() : ''
  if (!given) return false
  for (const secret of [env.PIP_TOKEN, env.PIP_TOKEN_PREVIOUS]) {
    const expected = secret?.trim()
    if (expected && (await constantTimeMatch(given, expected))) return true
  }
  return false
}

const isText = (value: unknown): value is string =>
  typeof value === 'string' && value.length > 0 && value.length <= 64

const isEntry = (e: Partial<Entry> | null): e is Entry =>
  isText(e?.id) &&
  isText(e.category) &&
  isText(e.timeZone) &&
  typeof e.deleted === 'boolean' &&
  Number.isSafeInteger(e.startedAt) &&
  Number.isSafeInteger(e.updatedAt) &&
  (e.endedAt == null || Number.isSafeInteger(e.endedAt))

const isCategory = (c: Partial<Category> | null): c is Category =>
  isText(c?.id) &&
  isText(c.name) &&
  isText(c.icon) &&
  isText(c.color) &&
  typeof c.wellSpent === 'boolean' &&
  typeof c.removed === 'boolean' &&
  Number.isSafeInteger(c.position) &&
  Number.isSafeInteger(c.updatedAt)

const UPSERT = `
  INSERT INTO entries
  SELECT value ->> 'id', value ->> 'category', value ->> 'startedAt', value ->> 'endedAt',
         value ->> 'timeZone', value ->> 'deleted', value ->> 'updatedAt',
         (SELECT COALESCE(MAX(rev), 0) + 1 FROM entries)
  FROM json_each(?) WHERE true
  ON CONFLICT(id) DO UPDATE SET
    category = excluded.category, started_at = excluded.started_at, ended_at = excluded.ended_at,
    time_zone = excluded.time_zone, deleted = excluded.deleted, updated_at = excluded.updated_at,
    rev = excluded.rev
  WHERE excluded.updated_at > entries.updated_at`

const CHANGED = `
  SELECT id, category, started_at AS startedAt, ended_at AS endedAt, time_zone AS timeZone,
         deleted, updated_at AS updatedAt
  FROM entries WHERE rev > ?`

const UPSERT_CATEGORIES = `
  INSERT INTO categories
  SELECT value ->> 'id', value ->> 'name', value ->> 'icon', value ->> 'color', value ->> 'wellSpent',
         value ->> 'position', value ->> 'removed', value ->> 'updatedAt'
  FROM json_each(?) WHERE true
  ON CONFLICT(id) DO UPDATE SET
    name = excluded.name, icon = excluded.icon, color = excluded.color, well_spent = excluded.well_spent,
    position = excluded.position, removed = excluded.removed, updated_at = excluded.updated_at
  WHERE excluded.updated_at > categories.updated_at`

const ALL_CATEGORIES = `
  SELECT id, name, icon, color, well_spent AS wellSpent, position, removed, updated_at AS updatedAt
  FROM categories`

const sync = async (request: Request, db: D1Database): Promise<Response> => {
  const raw = await request.arrayBuffer()
  if (raw.byteLength > MAX_POST_BYTES) {
    return json({ error: 'Payload too large' }, 413)
  }
  let body: { since?: unknown; entries?: unknown; categories?: unknown } | null
  try {
    body = JSON.parse(new TextDecoder().decode(raw))
  } catch {
    return json({ error: 'Invalid JSON body' }, 400)
  }
  // A Pip from before categories could be edited sends none.
  const { since, entries, categories = [] } = body ?? {}
  if (
    !Number.isSafeInteger(since) ||
    !Array.isArray(entries) ||
    entries.length > MAX_ENTRIES ||
    !entries.every(isEntry) ||
    !Array.isArray(categories) ||
    categories.length > MAX_CATEGORIES ||
    !categories.every(isCategory)
  ) {
    return json({ error: 'Invalid sync request' }, 400)
  }

  // One batch is one transaction, so `rev` matches exactly the rows returned.
  const writes = [
    ...(entries.length > 0 ? [db.prepare(UPSERT).bind(JSON.stringify(entries))] : []),
    ...(categories.length > 0 ? [db.prepare(UPSERT_CATEGORIES).bind(JSON.stringify(categories))] : []),
  ]
  const reads = [
    db.prepare(CHANGED).bind(since),
    db.prepare('SELECT COALESCE(MAX(rev), 0) AS rev FROM entries'),
    db.prepare(ALL_CATEGORIES),
  ]
  const results = await db.batch<Record<string, unknown>>([...writes, ...reads])
  const [changed, latest, list] = results.slice(-3)
  return json({
    rev: latest!.results[0]!.rev,
    entries: changed!.results.map((e) => ({ ...e, deleted: e.deleted === 1 })),
    categories: list!.results.map((c) => ({ ...c, wellSpent: c.wellSpent === 1, removed: c.removed === 1 })),
  })
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (!(await isAuthorized(request, env))) {
      return json({ error: 'Unauthorized' }, 401)
    }
    if (request.method === 'POST' && new URL(request.url).pathname === '/sync') {
      return sync(request, env.DB)
    }
    return json({ error: 'Not found' }, 404)
  },
} satisfies ExportedHandler<Env>
