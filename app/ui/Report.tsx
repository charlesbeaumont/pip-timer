import { Pencil, X } from 'lucide-react'
import type { CSSProperties, ReactNode } from 'react'
import { Bars, type Bar } from './charts.tsx'
import { addDays, dayOfMonth, daysBetween, duration, firstOfMonth, firstOfWeek, monthName, shortDate, shortMonth, shortWeekday, signed, weekdayName, year, type DateText } from './dates.ts'
import { colorOf, Dot, tint } from './icons.tsx'
import type { View } from './native.ts'
import { Segments } from './parts.tsx'
import { all, calendar, hourly, periodBefore, range, scale, share, sum, usualDay, usualShare, well, wellSpent, withTime, type Category, type Totals } from './stats.ts'
import { Breakdown, tip } from './tips.tsx'

export type Period = 'day' | 'week' | 'month'
/** What the charts show: all hours, how well they were spent, or the hours of one category. */
export type Lens = { kind: 'hours' } | { kind: 'well' } | { kind: 'only'; id: string }

type Props = { view: View; period: Period; day: DateText; lens: Lens; setLens: (lens: Lens) => void; goTo: (day: DateText, period?: Period) => void; track: () => void }

const MINUTE = 60_000
const HOUR = 60 * MINUTE

export const Report = ({ view, period, day, lens, setLens, goTo, track }: Props) => {
  const { days, byNow, today, weekStarts, categories } = view
  const counts = wellSpent(categories)
  const only = lens.kind === 'only' ? categories.find((c) => c.id === lens.id) : undefined
  const isWell = lens.kind === 'well'

  const starts = (date: DateText, plus = 0) => ({ day: addDays(date, plus), week: addDays(firstOfWeek(date, weekStarts), 7 * plus), month: firstOfMonth(date, plus) })[period]
  const [first, next, before] = [starts(day), starts(day, 1), starts(day, -1)]
  const isNow = today >= first && today < next
  const here = range(days, first, daysBetween(first, next))
  const now = sum(here)
  const then = period === 'day' ? usualDay(days, day, isNow ? byNow : undefined) : sum(periodBefore(days, byNow, [before, first, next], today))
  const than = {
    day: isNow ? 'usual by now' : 'usual',
    week: isNow ? 'last week by now' : 'the week before',
    month: isNow ? 'last month by now' : 'the month before',
  }[period]

  const shownTime = (t: Totals) => (only ? (t[only.id] ?? 0) : all(t))
  const shownValue = (t: Totals) => (isWell ? percent(share(t, counts)) : shownTime(t) ? duration(shownTime(t)) : '')
  const parts = (t: Totals) =>
    isWell
      ? [{ color: 'var(--ink)', value: well(t, counts) }, { color: 'var(--rest)', value: all(t) - well(t, counts) }]
      : withTime(categories, t).map((c) => ({ color: colorOf(c), value: t[c.id] ?? 0, isFaded: only && only.id !== c.id }))
  const breakdown = (title: string, totals: Totals) => () => <Breakdown title={title} totals={totals} categories={categories} counts={counts} />

  return (
    <>
      <Heading day={day} first={first} period={period} isNow={isNow} today={today}>
        {period === 'day' && <button type="button" className="soft" title="Track (e)" onClick={track}><Pencil size={13} strokeWidth={1.75} />Edit entries</button>}
      </Heading>
      <Figures {...{ period, now, then, than }} usual={period === 'day' ? all(usualDay(days, day)) : null} daysWithTime={here.filter((d) => all(d.totals)).length} shares={[share(now, counts), usualShare(days, first, counts)]} />

      <div className="section-head">
        <h2>{period === 'day' ? (isWell ? 'Well spent per hour' : 'Minutes per hour') : isWell ? 'Well spent per day' : 'Hours per day'}</h2>
        {only && <button type="button" className="soft" title="Show everything" onClick={() => setLens({ kind: 'hours' })}>{only.name} only<X size={11} strokeWidth={2} /></button>}
        <Segments label="Show" className="small" options={[{ id: 'hours', label: 'Hours', title: 'Hours (h)' }, { id: 'well', label: 'Well spent', title: 'Well spent (h)' }]} chosen={isWell ? 'well' : 'hours'} choose={(kind) => setLens({ kind })} />
      </div>
      <div className="chart">
        {period === 'day' && hoursChart()}
        {period === 'week' && weekChart()}
        {period === 'month' && monthChart()}
      </div>

      <div className="columns">
        <section>
          <div className="section-head">
            <h2>Per category</h2>
            <span className="dim last">{all(then) > 0 && `vs ${than}`}</span>
          </div>
          {withTime(categories, now).map((c) => row(c))}
        </section>
        <section>
          <div className="section-head"><h2>{only ? `${only.name}, last` : 'Last'} {{ day: '14 days', week: '12 weeks', month: '12 months' }[period]}</h2></div>
          <div className="trend">{trendChart()}</div>
        </section>
      </div>
    </>
  )

  function hoursChart() {
    const list = hourly(view.blocks)
    const hour = isNow ? new Date().getHours() : null
    const text = (h: number) => String(h).padStart(2, '0')
    return (
      <Bars
        gap={6} head={6} unit={(v) => `${v / MINUTE}m`} ticks={[0, 30 * MINUTE, HOUR]}
        max={Math.max(HOUR, ...list.map((h) => all(h.totals)))}
        bars={list.map(({ hour: h, totals }) => ({
          id: `${h}`, label: text(h), name: `${text(h)}:00, ${duration(all(totals))}`, parts: parts(totals), isNow: h === hour, press: track,
          tip: breakdown(`${text(h)}:00 – ${text(h + 1)}:00`, totals),
        }))}
      />
    )
  }

  function weekChart() {
    return (
      <Bars
        gap={10} head={20} unit={hours} {...scale(Math.max(8 * HOUR, ...here.map((d) => all(d.totals))))}
        bars={here.map(({ date, totals }) => ({
          id: date, label: shortWeekday(date), value: shownValue(totals), name: `${weekdayName(date)} ${shortDate(date)}, ${shownValue(totals) || 'nothing tracked'}`,
          parts: parts(totals), isNow: date === today, isDisabled: date > today, press: () => goTo(date, 'day'),
          tip: breakdown(`${weekdayName(date)} ${shortDate(date)}`, totals),
        }))}
      />
    )
  }

  function monthChart() {
    const dates = calendar(firstOfWeek(first, weekStarts))
    const weeks = Array.from({ length: 6 }, (_, i) => dates.slice(i * 7, i * 7 + 7))
    const on = new Map(here.map((d) => [d.date, d.totals]))
    const most = Math.max(1, ...here.map((d) => shownTime(d.totals)))
    const strength = (t: Totals) => (!shownTime(t) ? 0 : isWell ? Math.max(5, (share(t, counts)! - 20) * 0.7) : 8 + (38 * shownTime(t)) / most)
    const style = { '--c': only ? colorOf(only) : isWell ? 'var(--ink)' : 'var(--rest)' } as CSSProperties
    return (
      <div className="month" style={style}>
        <span />
        {dates.slice(0, 7).map((d) => <span key={d}>{shortWeekday(d)}</span>)}
        <span className="total dim">Week</span>
        {weeks.filter((w) => w.some((d) => on.has(d))).map((week) => {
          const inside = week.filter((d) => on.has(d))
          return [
            <span key="label" className="week">{shortDate(week[0]!)}</span>,
            ...week.map((date) => {
              const totals = on.get(date)
              if (!totals) return <span key={date} />
              if (date > today) return <span key={date}>·</span>
              const time = shownTime(totals)
              return (
                <button key={date} type="button" className={date === today ? 'cell now' : 'cell'} aria-label={`${shortDate(date)}, ${shownValue(totals) || 'nothing tracked'}`} style={{ '--strength': `${strength(totals)}%` } as CSSProperties} onClick={() => goTo(date, 'day')} {...tip(breakdown(`${weekdayName(date)} ${shortDate(date)}`, totals))}>
                  {isWell ? shownValue(totals) : time >= HOUR ? duration(time).slice(0, -1) : time ? duration(time) : ''}
                </button>
              )
            }),
            <span key="total" className="total">{inside[0]! <= today && shownValue(sum(inside.map((date) => ({ date, totals: on.get(date)! }))))}</span>,
          ]
        })}
      </div>
    )
  }

  function row(c: Category) {
    const time = now[c.id] ?? 0
    const change = Math.trunc(time / MINUTE) - Math.trunc((then[c.id] ?? 0) / MINUTE)
    return (
      <button key={c.id} type="button" className="category-row" aria-pressed={only?.id === c.id} title={only?.id === c.id ? 'Show everything' : `Show only ${c.name}`} style={tint(c)} onClick={() => setLens(only?.id === c.id ? { kind: 'hours' } : { kind: 'only', id: c.id })}>
        <Dot category={c} />
        <span className="category-name">{c.name}</span>
        <b>{duration(time)}</b>
        <span className="percent">{all(now) ? Math.round((100 * time) / all(now)) : 0}%</span>
        <span className="change">{all(then) > 0 && signed(change * MINUTE)}</span>
      </button>
    )
  }

  function trendChart() {
    const count = period === 'day' ? 14 : 12
    const list = Array.from({ length: count }, (_, i) => {
      const from = starts(day, i - count + 1)
      const until = starts(from, 1)
      const totals = sum(range(days, from, daysBetween(from, until)))
      return { from, totals, isNow: today >= from && today < until, value: isWell ? (share(totals, counts) ?? 0) : shownTime(totals) }
    })
    const color = only ? colorOf(only) : 'var(--rest)'
    const axis = isWell ? { max: 100, ticks: [0, 50, 100] } : scale(Math.max(...list.map((p) => p.value)))
    const title = (p: (typeof list)[number]) =>
      ({ day: `${weekdayName(p.from)} ${shortDate(p.from)}`, week: `Week of ${shortDate(p.from)}`, month: `${monthName(p.from)} ${year(p.from)}` })[period] + (p.isNow ? ', so far' : '')
    const label = (from: DateText, i: number) => (period === 'month' ? shortMonth(from).slice(0, 1) : (count - 1 - i) % (period === 'day' ? 3 : 4) === 0 ? shortDate(from) : '')
    return (
      <Bars
        gap={2} head={6} unit={isWell ? (v) => `${v}%` : hours} {...axis}
        bars={list.map((p, i): Bar => {
          const isShown = i === count - 1
          return {
            id: p.from, label: label(p.from, i), name: `${title(p)}, ${shownValue(p.totals) || 'nothing tracked'}`, isNow: isShown, press: () => goTo(p.from),
            parts: [{ color: !isShown ? (only ? `color-mix(in srgb, ${color} 55%, transparent)` : color) : only ? color : isWell ? 'var(--ink)' : 'var(--secondary)', value: p.value }],
            tip: breakdown(title(p), p.totals),
          }
        })}
      />
    )
  }
}

const percent = (n: number | null) => (n === null ? '' : `${n}%`)
const hours = (ms: number) => `${ms / HOUR}h`

type HeadingProps = { day: DateText; first: DateText; period: Period; isNow: boolean; today: DateText; children?: ReactNode }

export const Heading = ({ day, first, period, isNow, today, children }: HeadingProps) => {
  const elsewhere = year(day) === year(today) ? '' : year(day)
  return (
    <div className="section-head">
      <h1>{{ day: `${weekdayName(day)}, ${monthName(day)} ${dayOfMonth(day)}`, week: `${shortDate(first)} – ${shortDate(addDays(first, 6))}`, month: `${monthName(first)} ${year(first)}` }[period]}</h1>
      <span className="dim">{isNow ? { day: 'Today', week: 'This week', month: 'This month' }[period] : period === 'month' ? '' : elsewhere}</span>
      <span className="last" />
      {children}
    </div>
  )
}

type FiguresProps = { period: Period; now: Totals; then: Totals; than: string; /** Time on a usual day, for the day. */ usual: number | null; daysWithTime: number; shares: [now: number | null, usual: number | null] }

/** Every figure keeps its second line, also without text, so nothing below moves. */
const Figures = ({ period, now, then, than, usual, daysWithTime, shares: [here, before] }: FiguresProps) => {
  const more = all(now) - all(then)
  const points = here === null || before === null ? null : here - before
  const perDay = period === 'day' ? usual! : daysWithTime ? all(now) / daysWithTime : 0
  const figures = [
    { value: duration(all(now)), label: 'Tracked', note: !all(then) ? '' : Math.abs(more) < MINUTE ? `Same as ${than}` : `${duration(Math.abs(more))} ${more > 0 ? 'more' : 'less'} than ${than}` },
    { value: perDay ? duration(perDay) : '–', label: period === 'day' ? 'On a usual day' : 'Per day', note: !perDay ? '' : period === 'day' ? 'Average of the last 8 weeks' : `Over ${daysWithTime} ${daysWithTime === 1 ? 'day' : 'days'} with time` },
    { value: percent(here) || '–', label: 'Well spent', note: points === null ? '' : points === 0 ? 'Same as usual' : `${Math.abs(points)} ${Math.abs(points) === 1 ? 'point' : 'points'} ${points > 0 ? 'above' : 'below'} usual` },
  ]
  return <div className="figures">{figures.map((f) => <div key={f.label}><b>{f.value}</b><p>{f.label}</p><small>{f.note}</small></div>)}</div>
}
