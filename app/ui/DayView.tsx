import type { ViewProps } from './App.tsx'
import { clock, duration } from './dates.ts'
import { Entries } from './Entries.tsx'
import { Axis, CategoryName, Trend } from './parts.tsx'
import { throughDay, withTime, type Block } from './stats.ts'

type Props = ViewProps & { adding: boolean; setAdding: (on: boolean) => void; reload: () => Promise<void> }

const WORKDAY = [8 * 60, 18 * 60] as const
const STEP = 120

/** The working day, or more when something was tracked outside it. */
const hours = (blocks: Block[]) => {
  const from = Math.floor(Math.min(WORKDAY[0], ...blocks.map((b) => b.from)) / STEP) * STEP
  const to = Math.ceil(Math.max(WORKDAY[1], ...blocks.map((b) => b.to)) / STEP) * STEP
  return { from, to }
}

export const DayView = ({ view, day, counts, usual, edit, hint, adding, setAdding, reload }: Props) => {
  const { blocks, categories } = view
  const { from, to } = hours(blocks)
  const totals = Object.fromEntries(blocks.map((b) => [b.category, b.time]))
  const x = (minute: number) => (100 * (minute - from)) / (to - from)
  const labels = Array.from({ length: (to - from) / STEP + 1 }, (_, i) => from + i * STEP)
    .filter((_, i, all) => all.length <= 8 || i % 2 === 0)
    .map((minute) => ({ x: x(minute), text: minute === 1440 ? '24' : clock(minute).slice(0, 2) }))

  return (
    <>
      <div className="lanes">
        {withTime(categories, totals).map((c) => {
          const mine = blocks.filter((b) => b.category === c.id)
          return (
            <div key={c.id} className="row">
              <CategoryName category={c} edit={edit} />
              <div className="lane">
                {mine.map((b) => {
                  const text = `${clock(b.from)} – ${b.end === null ? 'now' : clock(b.to)}  ${duration(b.time)}`
                  return (
                    <div
                      key={b.id}
                      role="img"
                      aria-label={`${c.name} ${text}`}
                      className={c.wellSpent ? 'block on' : 'block'}
                      style={{ left: `${x(b.from)}%`, width: `max(2px, calc(${x(b.to) - x(b.from)}% - 2px))` }}
                      onMouseEnter={() => hint(text)}
                      onMouseLeave={() => hint(null)}
                    />
                  )
                })}
              </div>
              <span className="time">{duration(mine.reduce((n, b) => n + b.time, 0))}</span>
            </div>
          )
        })}
        <Axis labels={labels} />
      </div>
      <div className="columns">
        <Entries blocks={blocks} day={day} categories={categories} category={view.lastCategory} adding={adding} setAdding={setAdding} reload={reload} />
        <Trend
          title="Through the day"
          usual={usual}
          labels={labels}
          hint={hint}
          points={throughDay(blocks, counts).map((p) => ({ x: x(p.minute), share: p.share, hint: `${clock(p.minute)}  ${Math.round(p.share)}%` }))}
        />
      </div>
    </>
  )
}
