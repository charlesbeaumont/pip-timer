import type { ViewProps } from './App.tsx'
import { duration, firstOfMonth, firstOfWeek, shortDate, shortMonth, weekdayName } from './dates.ts'
import { Trend, WhereItWent } from './parts.tsx'
import { all, calendar, monthDays, monthly, range, share, sum } from './stats.ts'

const MONTHS = 12

/** Differences between good and very good days show best, below 40% all look alike. */
const strength = (percent: number) => 6 + 50 * Math.max(0, (percent - 40) / 60) ** 1.3

export const MonthView = ({ view, day, counts, usual, edit, hint, goTo }: ViewProps) => {
  const { days, today, weekStarts, categories } = view
  const month = firstOfMonth(day)
  const dates = calendar(firstOfWeek(month, weekStarts))
  const weeks = Array.from({ length: dates.length / 7 }, (_, i) => dates.slice(i * 7, i * 7 + 7))
  const totalsOn = (date: string) => range(days, date, 1)[0]?.totals ?? {}
  const trend = monthly(days, month, MONTHS, counts)

  return (
    <>
      <div className="month">
        <div className="names">{dates.slice(0, 7).map((d) => <span key={d}>{weekdayName(d)}</span>)}</div>
        {weeks.map((week) => {
          const inMonth = week.filter((d) => firstOfMonth(d) === month)
          const total = share(sum(inMonth.map((date) => ({ date, totals: totalsOn(date) }))), counts)
          return (
            <div key={week[0]} className="weeks">
              <span className="label">{inMonth.length > 0 && shortDate(week[0]!)}</span>
              {week.map((date) => {
                if (firstOfMonth(date) !== month) return <span key={date} className="cell" />
                const totals = totalsOn(date)
                const percent = share(totals, counts)
                const text = percent === null ? `${shortDate(date)}  nothing tracked` : `${shortDate(date)}  ${percent}% of ${duration(all(totals))}`
                return (
                  <button
                    key={date}
                    type="button"
                    className={date === today ? 'cell now' : 'cell'}
                    disabled={date > today}
                    aria-label={text}
                    style={percent === null ? undefined : { background: `color-mix(in srgb, var(--ink) ${strength(percent)}%, var(--bg))` }}
                    onClick={() => goTo(date)}
                    onMouseEnter={() => hint(text)}
                    onMouseLeave={() => hint(null)}
                  >
                    {percent ?? <span className="speck" />}
                  </button>
                )
              })}
              <span className="total">{total === null ? '' : `${total}%`}</span>
            </div>
          )
        })}
      </div>
      <div className="columns">
        <WhereItWent now={sum(monthDays(days, month))} before={sum(monthDays(days, firstOfMonth(day, -1)))} than={shortMonth(firstOfMonth(day, -1))} categories={categories} edit={edit} />
        <Trend
          title={`Last ${MONTHS} months`}
          usual={usual}
          hint={hint}
          labels={[0, 5, MONTHS - 1].map((i) => ({ x: (100 * i) / (MONTHS - 1), text: shortMonth(trend[i]!.label) }))}
          points={trend.flatMap((p, i) => (p.share === null ? [] : { x: (100 * i) / (MONTHS - 1), share: p.share, hint: `${shortMonth(p.label)}  ${p.share}%` }))}
        />
      </div>
    </>
  )
}
