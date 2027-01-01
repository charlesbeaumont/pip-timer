import type { CSSProperties, ReactNode } from 'react'
import { tip } from './tips.tsx'

export type Part = { color: string; value: number; isFaded?: boolean }
export type Bar = { id: string; name: string; label: string; value?: string; parts: Part[]; isNow?: boolean; isDisabled?: boolean; press: () => void; tip: () => ReactNode }
type Props = { bars: Bar[]; max: number; ticks: number[]; unit: (value: number) => string; gap: number; /** Room for the values on top. */ head: number }

const FOOT = 22

/** Stacked bars. Fills the box it is in, so the same chart is equally tall everywhere. */
export const Bars = ({ bars, max, ticks, unit, gap, head }: Props) => (
  <div className="bars" style={{ gap }}>
    {ticks.map((t) => <div key={t} className="grid-line" style={{ bottom: `calc(${FOOT}px + (100% - ${FOOT + head}px) * ${t / max})` }}><span>{unit(t)}</span></div>)}
    {bars.map((b) => (
      <button key={b.id} type="button" aria-label={b.name} disabled={b.isDisabled} onClick={b.press} {...(b.isDisabled ? {} : tip(b.tip))}>
        {b.value && <span className="value">{b.value}</span>}
        <span className="stack" style={{ height: `calc((100% - ${head}px) * ${b.parts.reduce((n, p) => n + p.value, 0) / max})` }}>
          {b.parts.map((p, i) => p.value > 0 && <i key={i} className={p.isFaded ? 'faded' : undefined} style={{ '--c': p.color, flex: `${p.value} 0 0` } as CSSProperties} />)}
        </span>
        <span className={b.isNow ? 'name now' : 'name'}>{b.label}</span>
      </button>
    ))}
  </div>
)
