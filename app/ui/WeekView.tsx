import type { ViewProps } from './App.tsx'
import { addDays, duration, firstOfWeek, shortDate, weekdayName } from './dates.ts'
import { Trend, WhereItWent } from './parts.tsx'
import { all, range, share, sum, weekly, well } from './stats.ts'

const WEEKS = 12

export const WeekView = ({ view, day, counts, usual, edit, hint, goTo }: ViewProps) => {
  const { days, today, weekStarts, categories } = view
  const week = firstOfWeek(day, weekStarts)
  const here = range(days, week, 7)
  const most = Math.max(1, ...here.map((d) => all(d.totals)))
  const height = (ms: number) => `${(84 * ms) / most}%`
  const trend = weekly(days, week, WEEKS, counts)

  return (
    <>
      <div className="week">
        {here.map(({ date, totals }) => {
          const percent = share(totals, counts)
          const name = weekdayName(date)
          const text = percent === null ? `${name}  nothing tracked` : `${name}  ${percent}% of ${duration(all(totals))}`
          return (
            <button key={date} type="button" disabled={date > today} aria-label={text} onClick={() => goTo(date)} onMouseEnter={() => hint(text)} onMouseLeave={() => hint(null)}>
              <span className="column">
                <span className="value">{percent === null ? '' : `${percent}%`}</span>
                <span className="rest" style={{ height: height(all(totals) - well(totals, counts)) }} />
                <span className="well" style={{ height: height(well(totals, counts)) }} />
              </span>
              <span className={date === today ? 'name now' : 'name'}>{name}</span>
            </button>
          )
        })}
      </div>
      <div className="columns">
        <WhereItWent now={sum(here)} before={sum(range(days, addDays(week, -7), 7))} than="the week before" categories={categories} edit={edit} />
        <Trend
          title={`Last ${WEEKS} weeks`}
          usual={usual}
          hint={hint}
          labels={[0, 5, WEEKS - 1].map((i) => ({ x: (100 * i) / (WEEKS - 1), text: shortDate(trend[i]!.label) }))}
          points={trend.flatMap((p, i) => (p.share === null ? [] : { x: (100 * i) / (WEEKS - 1), share: p.share, hint: `Week of ${shortDate(p.label)}  ${p.share}%` }))}
        />
      </div>
    </>
  )
}
