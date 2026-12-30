import { addDays, daysBetween, firstOfMonth, series, type DateText } from './dates.ts'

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

export type Point = { label: DateText; share: number | null }

export const weekly = (days: Day[], lastWeek: DateText, weeks: number, counts: WellSpent): Point[] =>
  Array.from({ length: weeks }, (_, i) => {
    const label = addDays(lastWeek, (i - weeks + 1) * 7)
    return { label, share: share(sum(range(days, label, 7)), counts) }
  })

export const monthDays = (days: Day[], month: DateText) => range(days, month, daysBetween(month, firstOfMonth(month, 1)))

export const monthly = (days: Day[], lastMonth: DateText, months: number, counts: WellSpent): Point[] =>
  Array.from({ length: months }, (_, i) => {
    const label = firstOfMonth(lastMonth, i - months + 1)
    return { label, share: share(sum(monthDays(days, label)), counts) }
  })

/** The share over the day so far, after every five minutes of tracked time. Not rounded, or the line gets steps. */
export const throughDay = (blocks: Block[], counts: WellSpent): { minute: number; share: number }[] => {
  const steps = []
  for (const block of blocks) {
    let from = block.from
    while (from < block.to) {
      const to = Math.min(from - (from % 5) + 5, block.to)
      steps.push({ to, length: to - from, isGood: counts.has(block.category) })
      from = to
    }
  }
  // Entries can overlap, and the line may not go back in time or jump within a minute.
  steps.sort((a, b) => a.to - b.to)
  const points: { minute: number; share: number }[] = []
  let [tracked, good] = [0, 0]
  for (const { to, length, isGood } of steps) {
    tracked += length
    if (isGood) good += length
    // The first minutes jump between 0 and 100 and say nothing.
    if (tracked < 30) continue
    if (points.at(-1)?.minute === to) points.pop()
    points.push({ minute: to, share: (100 * good) / tracked })
  }
  return points
}

/** Six weeks, as many as the longest month needs, so every month is equally tall. */
export const calendar = (firstWeek: DateText) => series(firstWeek, 42)
