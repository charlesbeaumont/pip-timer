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
  category('maker', 'Maker', 'hammer.fill', '#3A8FB7', true), category('learning', 'Learning', 'book.fill', '#86A697', true),
  category('manager', 'Manager', 'person.2.fill', '#6E75A4', false), category('reactive', 'Reactive', 'tray.fill', '#BF6766', false),
]
const preferences: Preferences = { launchAtLogin: false, standUpAfter: 1800, breakAfter: 600, idleAfter: 300, version: 'Sample 2.0.0' }

const saveCategory = ({ id, ...edit }: CategoryEdit) => {
  if (categories.some((c) => !c.removed && c.id !== id && c.name.toLowerCase() === edit.name.trim().toLowerCase())) return false
  categories = id ? categories.map((c) => (c.id === id ? { ...c, ...edit } : c)) : [...categories, { ...edit, id: edit.name, removed: false }]
  return true
}

export const answer = (command: string, args: Record<string, unknown> = {}): unknown => {
  const edit = args as unknown as Edit
  setTimeout(addUp)
  switch (command) {
    case 'view': {
      const day = (args.day as string | null) ?? today
      const from = firstOfMonth(day, -12)
      return {
        today, weekStarts: 0, active, lastCategory: 'maker', categories,
        sync: { connected, lastSyncedAt: Date.now(), problem: null },
        days: days.filter((d) => d.date >= from), blocks: days.find((d) => d.date === day)?.totals.maker ? (day === today ? blocks : blocks.slice(0, 7)) : [],
      } satisfies View
    }
    case 'start': active = { category: edit.category, startedAt: Date.now() }; return
    case 'stop': active = null; return
    case 'add_entry': if (edit.end <= edit.start) return false; blocks = [...blocks, block(edit.category, edit.start, edit.end)]; return true
    case 'edit_entry': if (edit.end <= edit.start) return false; blocks = blocks.map((b) => (b.id === args.id ? { ...block(edit.category, edit.start, edit.end), id: b.id } : b)); return true
    case 'delete_entry': blocks = blocks.filter((b) => b.id !== args.id); return true
    case 'save_category': return saveCategory(args.edit as CategoryEdit)
    case 'order_categories': { const ids = args.ids as string[]; categories = categories.toSorted((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id)); return true }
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
