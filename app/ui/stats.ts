import { addDays, daysBetween, series, type DateText } from './dates.ts'

/** `removed` can no longer be picked, but still names old entries. */
export type Category = { id: string; name: string; icon: string; color: string; wellSpent: boolean; removed: boolean }

/** Time per category id. */
export type Totals = Record<string, number>
export type Day = { date: DateText; totals: Totals }
/** The part of an entry within one day, in minutes since midnight. */
export type Block = { id: string; category: string; start: number; end: number | null; from: number; to: number; time: number }
/** The ids of categories that count as well spent. */
export type WellSpent = ReadonlySet<string>
export const wellSpent = (categories: Category[]): WellSpent => new Set(categories.filter((c) => c.wellSpent).map((c) => c.id))

/** Every category to pick from, and below them removed ones that have time here. */
export const withTime = (categories: Category[], totals: Totals): Category[] => [
  ...categories.filter((c) => !c.removed),
  ...categories.filter((c) => c.removed && totals[c.id]),
  // Synced before its category was.
  ...Object.keys(totals)
    .filter((id) => categories.every((c) => c.id !== id))
    .map((id) => ({ id, name: id, icon: '', color: '', wellSpent: false, removed: true })),
]

export const sum = (days: Day[]): Totals => {
  const total: Totals = {}
  for (const { totals } of days) for (const [id, time] of Object.entries(totals)) total[id] = (total[id] ?? 0) + time
  return total
}
export const all = (t: Totals) => Object.values(t).reduce((n, time) => n + time, 0)
export const well = (t: Totals, counts: WellSpent) => Object.entries(t).reduce((n, [id, time]) => n + (counts.has(id) ? time : 0), 0)

/** Whole percent of tracked time that was well spent, null when nothing was tracked. */
export const share = (t: Totals, counts: WellSpent) => (all(t) ? Math.round((100 * well(t, counts)) / all(t)) : null)

/** Days are complete and in order, so a range is a slice. */
export const range = (days: Day[], from: DateText, count: number): Day[] => {
  if (!days[0]) return []
  const start = daysBetween(days[0].date, from)
  return days.slice(Math.max(0, start), Math.max(0, start + count))
}

const SHORTEST_GAP = 5

/** Where a forgotten entry most likely belongs: the last hour before `until` without one. */
export const freeTime = (blocks: Block[], until: number): { start: number; end: number } => {
  const busy = blocks.filter((b) => b.from < until)
  for (let i = busy.length; i >= 0; i--) {
    const end = busy[i]?.from ?? until
    const start = Math.max(end - 60, 0, ...busy.slice(0, i).map((b) => b.to))
    if (end - start >= SHORTEST_GAP) return { start, end }
  }
  return { start: Math.max(0, until - 60), end: Math.max(1, until) }
}

/**
 * The period before the one that starts on `first`. While that one is not over,
 * only up to the same moment in it, so half a week is not compared with a whole one.
 */
export const periodBefore = (days: Day[], byNow: Day[], [before, first, next]: [DateText, DateText, DateText], today: DateText): Day[] => {
  const length = daysBetween(before, first)
  const passed = daysBetween(first, today)
  if (today < first || today >= next || passed >= length) return range(days, before, length)
  return [...range(days, before, passed), ...range(byNow, addDays(before, passed), 1)]
}

const USUAL_DAYS = 56
export const usualShare = (days: Day[], before: DateText, counts: WellSpent) => share(sum(range(days, addDays(before, -USUAL_DAYS), USUAL_DAYS)), counts)

/** An average day with time in the 8 weeks before. With `byNow` only up to the time it is now. */
export const usualDay = (days: Day[], day: DateText, byNow?: Day[]): Totals => {
  const from = addDays(day, -USUAL_DAYS)
  const count = range(days, from, USUAL_DAYS).filter((d) => all(d.totals)).length
  return Object.fromEntries(Object.entries(sum(range(byNow ?? days, from, USUAL_DAYS))).map(([id, time]) => [id, time / count]))
}

const WORKDAY = [8, 18] as const

/** Time per hour of one day: the working day, or more when something was tracked outside it. */
export const hourly = (blocks: Block[]): { hour: number; totals: Totals }[] => {
  const from = Math.min(WORKDAY[0], ...blocks.map((b) => Math.floor(b.from / 60)))
  const to = Math.max(WORKDAY[1], ...blocks.map((b) => Math.ceil(b.to / 60)))
  return Array.from({ length: to - from }, (_, i) => {
    const hour = from + i
    const totals: Totals = {}
    for (const b of blocks) {
      const minutes = Math.min(b.to, hour * 60 + 60) - Math.max(b.from, hour * 60)
      if (minutes > 0) totals[b.category] = (totals[b.category] ?? 0) + minutes * 60_000
    }
    return { hour, totals }
  })
}

const SHORTEST_HOLE = 10

/** Time between entries that nothing was tracked in, up to `until` when given. */
export const holes = (blocks: Block[], until: number | null): { start: number; end: number }[] => {
  const found = []
  let end = blocks[0]?.from ?? null
  for (const next of [...blocks, ...(until === null ? [] : [{ from: until, to: until }])]) {
    if (end === null) break
    if (next.from - end >= SHORTEST_HOLE) found.push({ start: end, end: next.from })
    end = Math.max(end, next.to)
  }
  return found
}

const HOUR = 3_600_000

/** Round hours for the lines behind a chart, three steps at most. */
export const scale = (most: number): { max: number; ticks: number[] } => {
  const hours = Math.max(1, Math.ceil(most / HOUR))
  const step = [1, 2, 3, 4, 5, 10, 20, 25, 50, 100].find((s) => hours / s <= 3) ?? 250
  const ticks = Array.from({ length: Math.ceil(hours / step) + 1 }, (_, i) => i * step * HOUR)
  return { max: ticks.at(-1)!, ticks }
}

/** Six weeks, as many as the longest month needs, so every month is equally tall. */
export const calendar = (firstWeek: DateText) => series(firstWeek, 42)
