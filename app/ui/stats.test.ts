import assert from 'node:assert/strict'
import { test } from 'node:test'
import { addDays, clock, duration, firstOfMonth, firstOfWeek, lengthOf, minuteOf, series } from './dates.ts'
import { calendar, freeTime, holes, hourly, periodBefore, range, scale, share, sum, usualDay, wellSpent, withTime, type Block, type Category, type Day } from './stats.ts'

const category = (id: string, wellSpent: boolean, removed = false): Category => ({ id, name: id, icon: '', color: '', wellSpent, removed })
const categories = [category('old', true, true), category('maker', true), category('reactive', false)]
const counts = wellSpent(categories)
const MINUTE = 60_000
const days: Day[] = series('2026-11-20', 60).map((date) => ({ date, totals: {} }))

test('weeks and months follow the calendar', () => {
  assert.equal(firstOfWeek('2026-12-28', 0), '2026-12-28')
  assert.equal(firstOfWeek('2026-12-28', 6), '2026-12-27')
  assert.equal(firstOfMonth('2026-01-31', -1), '2025-12-01')
  assert.equal(addDays('2026-12-31', 1), '2027-01-01')
  // The longest: 31 days from the last day of a week.
  assert.ok(calendar('2027-05-01').length === 42 && calendar(firstOfWeek('2027-05-01', 0)).includes('2027-05-31'))
})

test('the share counts chosen categories only', () => {
  assert.equal(share({ maker: 3, reactive: 1 }, counts), 75)
  assert.equal(share({ maker: 3, reactive: 1 }, new Set(['reactive'])), 25)
  assert.equal(share({}, counts), null)
})

test('removed categories only show where they have time', () => {
  const ids = (totals: Record<string, number>) => withTime(categories, totals).map((c) => c.id)
  assert.deepEqual(ids({ maker: 1 }), ['maker', 'reactive'])
  assert.deepEqual(ids({ old: 1, elsewhere: 1 }), ['maker', 'reactive', 'old', 'elsewhere'])
  assert.equal(share({ old: 1, reactive: 1 }, counts), 50)
})

test('a range outside the known days is empty, not shifted', () => {
  assert.equal(range(days, '2026-10-01', 7).length, 0)
  assert.equal(range(days, '2026-11-18', 7).length, 5)
})

test('clock and duration', () => {
  assert.equal(clock(1440), '00:00')
  assert.deepEqual(['09:05', '905', '9:05', '9', '0905', '24:00', '9:70', 'x', ''].map(minuteOf), [545, 545, 545, 540, 545, null, null, null, null])
  assert.equal(duration(65 * MINUTE), '1h 05m')
  assert.equal(duration(59_999), '0m')
})

test('a length can be typed in many ways', () => {
  assert.deepEqual(['45', '45m', '1h', '1:30', '1h 30m', '1h05', '1.5h', '1,5', '90'].map(lengthOf), [45, 45, 60, 90, 90, 65, 90, 90, 90])
  assert.deepEqual(['', 'x', '1:75', '-5'].map(lengthOf), [null, null, null, null])
  assert.equal(lengthOf(duration(95 * MINUTE)), 95)
})

test('a new entry fills the last free time', () => {
  const block = (from: number, to: number): Block => ({ id: `${from}`, category: 'maker', start: from, end: to, from, to, time: 0 })
  assert.deepEqual(freeTime([], 600), { start: 540, end: 600 })
  assert.deepEqual(freeTime([block(500, 580)], 600), { start: 580, end: 600 })
  assert.deepEqual(freeTime([block(480, 500), block(530, 600)], 600), { start: 500, end: 530 }, 'before a running timer')
  assert.deepEqual(freeTime([block(0, 600)], 600), { start: 540, end: 600 })
})

test('a period that is not over is compared up to the same moment', () => {
  const full = (from: string, count: number): Day[] => series(from, count).map((date) => ({ date, totals: { maker: 60 * MINUTE } }))
  const half = full('2026-11-20', 42).map((d) => ({ ...d, totals: { maker: 30 * MINUTE } }))
  const known = full('2026-11-20', 60)
  const time = (before: string, first: string, next: string, today: string) => sum(periodBefore(known, half, [before, first, next], today)).maker! / MINUTE
  assert.equal(time('2026-12-21', '2026-12-28', '2027-01-04', '2026-12-30'), 2 * 60 + 30)
  assert.equal(time('2026-12-21', '2026-12-28', '2027-01-04', '2027-01-09'), 7 * 60, 'a past week in full')
  assert.equal(time('2026-12-28', '2027-01-04', '2027-01-11', '2027-01-01'), 7 * 60, 'not started')
  // 31 December against a November of 30 days.
  assert.equal(periodBefore(full('2026-11-01', 61), half, ['2026-11-01', '2026-12-01', '2027-01-01'], '2026-12-31').length, 30)
})

test('a usual day leaves out days without time', () => {
  const known = series('2026-11-20', 60).map((date, i): Day => ({ date, totals: i === 30 ? { maker: 60 * MINUTE } : i === 31 ? { maker: 30 * MINUTE, reactive: 30 * MINUTE } : {} }))
  assert.deepEqual(usualDay(known, '2027-01-01'), { maker: 45 * MINUTE, reactive: 15 * MINUTE })
  assert.deepEqual(usualDay(known, '2026-11-25'), {})
})

const block = (category: string, from: number, to: number): Block => ({ id: `${from}`, category, start: from, end: to, from, to, time: (to - from) * MINUTE })

test('hours split an entry and cover the working day', () => {
  const list = hourly([block('maker', 545, 630), block('reactive', 600, 615), block('maker', 1100, 1439)])
  assert.deepEqual([list[0]!.hour, list.at(-1)!.hour], [8, 23])
  assert.deepEqual(list.slice(0, 3).map((h) => h.totals), [{}, { maker: 55 * MINUTE }, { maker: 30 * MINUTE, reactive: 15 * MINUTE }])
  assert.equal(hourly([]).length, 10)
})

test('holes are the time between entries', () => {
  assert.deepEqual(holes([], 900), [])
  assert.deepEqual(holes([block('a', 480, 600), block('b', 500, 520), block('c', 609, 620), block('d', 650, 700)], null), [{ start: 620, end: 650 }])
  assert.deepEqual(holes([block('a', 480, 600)], 640), [{ start: 600, end: 640 }])
})

test('the scale has round hours that fit', () => {
  for (const hours of [0, 1, 3, 4, 8.2, 13, 44, 190, 900]) {
    const { max, ticks } = scale(hours * 60 * MINUTE)
    assert.ok(max >= hours * 60 * MINUTE && ticks.length >= 2 && ticks.length <= 5, `${hours}`)
  }
})
