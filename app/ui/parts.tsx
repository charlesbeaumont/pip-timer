import type { ReactNode } from 'react'
import { duration } from './dates.ts'
import { all, withTime, type Category, type Totals } from './stats.ts'

export const Section = ({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) => (
  <section>
    <div className="heading">
      <h2>{title}</h2>
      {action && <span className="action">{action}</span>}
    </div>
    {children}
  </section>
)

type NameProps = { category: Category; edit: (category: Category, anchor: HTMLElement) => void }

/** Filled means the time counts as well spent, everywhere in the window. */
export const CategoryName = ({ category, edit }: NameProps) => (
  <button type="button" className="category-label" disabled={category.removed} title={category.removed ? 'Removed' : `Edit ${category.name}`} onClick={(event) => edit(category, event.currentTarget)}>
    <span className={category.wellSpent ? 'dot on' : 'dot'} />
    <span className="category-name">{category.name}</span>
  </button>
)

export const Switch = ({ label, on, change }: { label: string; on: boolean; change: (on: boolean) => void }) => (
  <label className="line">
    {label}
    <input type="checkbox" role="switch" checked={on} onChange={(event) => change(event.target.checked)} />
  </label>
)

type WhereProps = { now: Totals; before: Totals; than: string; categories: Category[]; edit: NameProps['edit'] }

export const WhereItWent = ({ now, before, than, categories, edit }: WhereProps) => {
  const most = Math.max(1, ...Object.values(now))
  const percent = (t: Totals, id: string) => (all(t) ? Math.round((100 * (t[id] ?? 0)) / all(t)) : 0)
  return (
    <Section title="Where it went" action={all(before) > 0 && <span className="dim">vs {than}</span>}>
      {withTime(categories, now).map((c) => {
        const change = percent(now, c.id) - percent(before, c.id)
        return (
          <div key={c.id} className="row">
            <CategoryName category={c} edit={edit} />
            <div className="track"><div className={c.wellSpent ? 'bar on' : 'bar'} style={{ width: `${(100 * (now[c.id] ?? 0)) / most}%` }} /></div>
            <span className="time">{duration(now[c.id] ?? 0)}</span>
            <span className="percent">{percent(now, c.id)}%</span>
            <span className="change">{all(before) === 0 ? '' : change === 0 ? '–' : `${change > 0 ? '+' : '−'}${Math.abs(change)}`}</span>
          </div>
        )
      })}
    </Section>
  )
}

export type TrendPoint = { x: number; share: number; hint: string }
type TrendProps = { title: string; points: TrendPoint[]; usual: number | null; labels: { x: number; text: string }[]; hint: (text: string | null) => void }

/** x runs from 0 to 100. The grey line is what is usual for the user. */
export const Trend = ({ title, points, usual, labels, hint }: TrendProps) => {
  const shares = [...points.map((p) => p.share), ...(usual === null ? [] : [usual])]
  const last = points.at(-1)
  const low = !last ? 0 : Math.max(0, Math.floor((Math.min(...shares) - 4) / 10) * 10)
  const high = !last ? 100 : Math.min(100, Math.max(low + 10, Math.ceil((Math.max(...shares) + 4) / 10) * 10))
  const y = (n: number) => 100 - (100 * (n - low)) / (high - low)
  const path = points.map((p, i) => `${i ? 'L' : 'M'}${p.x.toFixed(2)} ${y(p.share).toFixed(2)}`).join(' ')
  return (
    <Section title={title}>
      <div className="trend">
        <div className="scale"><span>{high}%</span><span>{low}%</span></div>
        <div className="plot-area">
          <div className="plot">
            {usual !== null && <div className="usual" style={{ top: `${y(usual)}%` }} />}
            {!last && <p className="empty">Not enough tracked yet</p>}
            <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label={`${title}: ${points.map((p) => p.hint).join(', ')}`}>
              <path d={path} />
            </svg>
            {last && (
              <>
                <span className="end" style={{ left: `${last.x}%`, top: `${y(last.share)}%` }} />
                <span className="end-label" style={{ left: `${last.x}%`, top: `${y(last.share)}%` }}>{Math.round(last.share)}%</span>
              </>
            )}
            {points.map((p, i) => {
              const from = i ? (points[i - 1]!.x + p.x) / 2 : 0
              const to = i < points.length - 1 ? (points[i + 1]!.x + p.x) / 2 : 100
              return <div key={p.x} className="hit" style={{ left: `${from}%`, width: `${to - from}%` }} onMouseEnter={() => hint(p.hint)} onMouseLeave={() => hint(null)} />
            })}
          </div>
          <Axis labels={labels} />
        </div>
      </div>
      <p className="note">{usual === null ? '\u00a0' : `Grey line: usual ${usual}%, over the 8 weeks before`}</p>
    </Section>
  )
}

export const Axis = ({ labels }: { labels: { x: number; text: string }[] }) => (
  <div className="axis">{labels.map((l) => <span key={l.x} style={{ left: `${l.x}%` }}>{l.text}</span>)}</div>
)
