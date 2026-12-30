import assert from 'node:assert/strict'
import { test } from 'node:test'
import { addDays, clock, duration, firstOfMonth, firstOfWeek, lengthOf, minuteOf, series } from './dates.ts'
import { calendar, freeTime, monthDays, range, share, sum, throughDay, weekly, wellSpent, withTime, type Block, type Category, type Day } from './stats.ts'

const category = (id: string, wellSpent: boolean, removed = false): Category => ({ id, name: id, icon: '', color: '', wellSpent, removed })
const categories = [category('old', true, true), category('maker', true), category('reactive', false)]
const counts = wellSpent(categories)
const MINUTE = 60_000
const days: Day[] = series('2026-11-20', 60).map((date) => ({ date, totals: {} }))
const on = (date: string) => days.find((d) => d.date === date)!

test('weeks and months follow the calendar', () => {
  assert.equal(firstOfWeek('2026-12-28', 0), '2026-12-28')
  assert.equal(firstOfWeek('2026-12-28', 6), '2026-12-27')
  assert.equal(firstOfMonth('2026-01-31', -1), '2025-12-01')
  assert.equal(addDays('2026-12-31', 1), '2027-01-01')
  // The longest: 31 days from the last day of a week.
  assert.ok(calendar('2027-05-01').length === 42 && calendar(firstOfWeek('2027-05-01', 0)).includes('2027-05-31'))
  assert.equal(monthDays(days, '2026-12-01').length, 31)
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

test('weeks without time stay empty in the trend', () => {
  on('2026-12-22').totals = { maker: 60 * MINUTE, reactive: 60 * MINUTE }
  on('2026-12-28').totals = { maker: 60 * MINUTE }
  assert.deepEqual(weekly(days, '2026-12-28', 3, counts), [
    { label: '2026-12-14', share: null },
    { label: '2026-12-21', share: 50 },
    { label: '2026-12-28', share: 100 },
  ])
  assert.deepEqual(sum(range(days, '2026-12-21', 8)), { maker: 120 * MINUTE, reactive: 60 * MINUTE })
})

test('the day so far starts after half an hour', () => {
  const block = (category: string, from: number, to: number) => ({ id: category, category, start: from, end: to, from, to, time: 0 })
  const points = throughDay([block('maker', 540, 570), block('reactive', 600, 627)], counts)
  assert.deepEqual(points[0], { minute: 570, share: 100 })
  assert.deepEqual(points.at(-1), { minute: 627, share: 3000 / 57 })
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

test('the line through a day with overlapping entries only goes forward', () => {
  const block = (category: string, from: number, to: number): Block => ({ id: `${from}`, category, start: from, end: to, from, to, time: 0 })
  const points = throughDay([block('maker', 480, 600), block('reactive', 540, 580)], counts)
  assert.ok(points.every((p, i) => i === 0 || p.minute > points[i - 1]!.minute))
  assert.deepEqual(points.at(-1), { minute: 600, share: 75 })
})
