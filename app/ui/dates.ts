/** Days are text, like 2026-12-28, so no time zone can shift them. */
export type DateText = string

const DAY = 864e5
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December']
const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']

const parse = (day: DateText) => new Date(`${day}T00:00:00Z`)
const text = (date: Date): DateText => date.toISOString().slice(0, 10)

export const addDays = (day: DateText, n: number) => text(new Date(parse(day).getTime() + n * DAY))
export const firstOfMonth = (day: DateText, plusMonths = 0): DateText => {
  const date = parse(day)
  return text(new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + plusMonths, 1)))
}
/** 0 is Monday. */
const weekday = (day: DateText) => (parse(day).getUTCDay() + 6) % 7
export const firstOfWeek = (day: DateText, weekStarts: number) => addDays(day, -((weekday(day) - weekStarts + 7) % 7))
export const daysBetween = (from: DateText, to: DateText) => Math.round((parse(to).getTime() - parse(from).getTime()) / DAY)
export const series = (from: DateText, count: number) => Array.from({ length: count }, (_, i) => addDays(from, i))

export const monthName = (day: DateText) => MONTHS[parse(day).getUTCMonth()]!
export const shortMonth = (day: DateText) => monthName(day).slice(0, 3)
export const year = (day: DateText) => day.slice(0, 4)
export const weekdayName = (day: DateText) => WEEKDAYS[weekday(day)]!
export const shortWeekday = (day: DateText) => weekdayName(day).slice(0, 3)
export const dayOfMonth = (day: DateText) => parse(day).getUTCDate()
export const shortDate = (day: DateText) => `${shortMonth(day)} ${parse(day).getUTCDate()}`

export const clock = (minute: number) => `${String(Math.floor(minute / 60) % 24).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`
/** Reads 9, 930, 9:30 and 09:30. Null when it is not a time. */
export const minuteOf = (text: string): number | null => {
  const [, hours, minutes = '0'] = text.trim().match(/^(\d{1,2})[:.]?(\d{2})?$/) ?? []
  if (!hours || Number(hours) > 23 || Number(minutes) > 59) return null
  return Number(hours) * 60 + Number(minutes)
}
/** Reads 45, 45m, 1h, 1:30, 1h 30m and 1.5h. A number alone is minutes. Null when it is not a length. */
export const lengthOf = (text: string): number | null => {
  const typed = text.trim().toLowerCase().replace(',', '.')
  const [, only, unit] = typed.match(/^(\d+(?:\.\d+)?)\s*(h|m)?$/) ?? []
  if (only) return Math.round(Number(only) * (unit === 'h' || (!unit && only.includes('.')) ? 60 : 1))
  const [, hours, minutes] = typed.match(/^(\d+)\s*[h:]\s*(\d{1,2})\s*m?$/) ?? []
  return hours && Number(minutes) < 60 ? Number(hours) * 60 + Number(minutes) : null
}
export const duration = (ms: number) => {
  const minutes = Math.floor(ms / 60_000)
  const hours = Math.floor(minutes / 60)
  return hours ? `${hours}h ${String(minutes % 60).padStart(2, '0')}m` : `${minutes}m`
}
export const signed = (ms: number) => (Math.abs(ms) < 60_000 ? '–' : `${ms > 0 ? '+' : '−'}${duration(Math.abs(ms))}`)
