// Made-up data for working on the page in a normal browser with `pnpm ui`.
import { firstOfMonth, series, daysBetween, addDays } from './dates.ts'
import type { Block, Category, Day } from './stats.ts'
import type { CategoryEdit, Edit, Preferences, View } from './native.ts'

const now = new Date()
const today = new Date(now.getTime() - now.getTimezoneOffset() * 60_000).toISOString().slice(0, 10)
const empty = new URLSearchParams(location.search).has('empty')
const MINUTE = 60_000

let seed = 7
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647

const days: Day[] = series(firstOfMonth(today, -26), 830).map((date): Day => {
  const weekend = [0, 6].includes(new Date(`${date}T00:00:00Z`).getUTCDay())
  if (empty || date > today || weekend || random() < 0.06) return { date, totals: {} }
  const total = 380 + random() * 130
  const reactive = 0.36 - (0.14 * daysBetween(addDays(today, -365), date)) / 365 + (random() - 0.5) * 0.2
  const rest = total * (1 - reactive)
  const [maker, manager] = [0.5 + random() * 0.2, 0.2 + random() * 0.1]
  const ms = (minutes: number) => Math.round(minutes) * MINUTE
  return { date, totals: { maker: ms(rest * maker), manager: ms(rest * manager), learning: ms(rest * (1 - maker - manager)), reactive: ms(total * reactive) } }
})

const block = (category: string, start: number, end: number, running = false): Block => ({
  id: `${category}-${start}`, category, start, end: running ? null : end, from: start, to: end, time: (end - start) * MINUTE,
})
let blocks: Block[] = empty ? [] : [
  block('learning', 485, 520), block('maker', 525, 630), block('reactive', 630, 660), block('manager', 660, 720), block('reactive', 770, 805),
  block('maker', 805, 910), block('manager', 915, 960), block('reactive', 960, 995), block('maker', 995, 1025, true),
]
const todays = days.find((d) => d.date === today)!
const addUp = () => {
  todays.totals = {}
  for (const b of blocks) todays.totals[b.category] = (todays.totals[b.category] ?? 0) + b.time
}
addUp()
let active: View['active'] = empty ? null : { category: 'maker', startedAt: Date.now() - 30 * MINUTE }
let connected = !empty
const category = (id: string, name: string, icon: string, color: string, wellSpent: boolean): Category => ({ id, name, icon, color, wellSpent, removed: false })
let categories = [
  category('maker', 'Maker', 'hammer.fill', '#6C85B7', true), category('learning', 'Learning', 'book.fill', '#C3844B', true),
  category('manager', 'Manager', 'person.2.fill', '#9478AA', false), category('reactive', 'Reactive', 'tray.fill', '#C57185', false),
]
if (new URLSearchParams(location.search).has('busy')) {
  categories.splice(1, 0, category('design', 'Design and sketching', 'pencil', '#91A4C9', true))
  categories.push(category('hiring', 'Hiring', 'phone.fill', '#AF9ABF', false), category('admin', 'Admin', 'briefcase.fill', '#D494A4', false))
  for (const { totals } of days) if (totals.maker) Object.assign(totals, { maker: totals.maker * 0.7, design: totals.maker * 0.3, hiring: totals.manager! * 0.4, admin: 20 * MINUTE })
}
const preferences: Preferences = { launchAtLogin: false, standUpAfter: 1800, breakAfter: 600, idleAfter: 300, notifications: 'disappear', version: 'Sample 2.0.0' }

const saveCategory = ({ id, ...edit }: CategoryEdit) => {
  if (categories.some((c) => !c.removed && c.id !== id && c.name.toLowerCase() === edit.name.trim().toLowerCase())) return false
  categories = id ? categories.map((c) => (c.id === id ? { ...c, ...edit } : c)) : [...categories, { ...edit, id: edit.name, removed: false }]
  return true
}

const past: Block[][] = []
const change = (next: Block[]) => {
  past.push(blocks)
  blocks = next.toSorted((a, b) => a.start - b.start)
}
const editEntry = (id: string, { category, start, end, minutes }: Edit) => {
  const b = blocks.find((b) => b.id === id)!
  const from = start ?? (minutes && b.end === null ? b.to - minutes : b.start)
  const to = end ?? (minutes && b.end !== null ? from + minutes : start && b.end !== null && start >= b.to ? start + b.to - b.start : b.to)
  if (to <= from) return false
  change(blocks.map((o) => (o === b ? { ...block(category ?? b.category, from, to, b.end === null), id } : o)))
  return true
}

export const answer = (command: string, args: Record<string, unknown> = {}): unknown => {
  setTimeout(addUp)
  switch (command) {
    case 'view': {
      const day = (args.day as string | null) ?? today
      const from = firstOfMonth(day, -12)
      return {
        today, weekStarts: 0, active, lastCategory: 'maker', categories,
        sync: { connected, lastSyncedAt: Date.now(), problem: null },
        days: days.filter((d) => d.date >= from),
        byNow: days.filter((d) => d.date >= addDays(today, -62) && d.date < today).map((d) => ({ ...d, totals: Object.fromEntries(Object.entries(d.totals).map(([id, time]) => [id, time * 0.8])) })),
        blocks: days.find((d) => d.date === day)?.totals.maker ? (day === today ? blocks : blocks.slice(0, 7)) : [],
        canUndo: past.length > 0,
      } satisfies View
    }
    case 'start': active = { category: args.category as string, startedAt: Date.now() }; return
    case 'stop': active = null; return
    case 'add_entry': { const added = { ...block(args.category as string, args.start as number, args.end as number), id: `new-${past.length}` }; change([...blocks, added]); return added.id }
    case 'edit_entry': return editEntry(args.id as string, args.edit as Edit)
    case 'delete_entry': change(blocks.filter((b) => b.id !== args.id)); return
    case 'undo': if (!past.length) return null; blocks = past.pop()!; return today
    case 'save_category': return saveCategory(args.edit as CategoryEdit)
    case 'order_categories': { const ids = args.ids as string[]; categories = categories.toSorted((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id)); return }
    case 'remove_category': categories = categories.map((c) => (c.id === args.id ? { ...c, removed: true } : c)); return true
    case 'preferences': return { ...preferences }
    case 'set_launch_at_login': preferences.launchAtLogin = args.on as boolean; return
    case 'set_after': preferences[`${args.what as 'break'}After`] = args.seconds as number; return
    case 'connect': connected = true; return
    case 'disconnect': connected = false; return
    case 'copy_code': return true
    default: return null
  }
}
