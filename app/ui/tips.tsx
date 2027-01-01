import { useEffect, useLayoutEffect, useRef, useState, type MouseEvent as ReactMouseEvent, type ReactNode } from 'react'
import { duration } from './dates.ts'
import { Dot } from './icons.tsx'
import { isOverlayOpen } from './overlays.tsx'
import { all, share, withTime, type Category, type Totals, type WellSpent } from './stats.ts'

type Tip = { anchor: Element; x: number; y: number; content: ReactNode }
let put: (tip: Tip | null) => void = () => {}

/** Details next to the pointer, for anything that is drawn instead of written. */
export const tip = (content: () => ReactNode) => ({
  onMouseMove: (event: ReactMouseEvent) => put(isOverlayOpen() ? null : { anchor: event.currentTarget, x: event.clientX, y: event.clientY, content: content() }),
})

const AWAY = { x: 14, y: 16 }
const EDGE = 8

export const TipLayer = () => {
  const [shown, setShown] = useState<Tip | null>(null)
  const root = useRef<HTMLDivElement>(null)
  put = setShown

  useEffect(() => {
    const hide = () => setShown(null)
    // What the pointer was on can be gone without saying so.
    const check = ({ target }: MouseEvent) => setShown((now) => (now?.anchor.isConnected && now.anchor.contains(target as Node) ? now : null))
    document.addEventListener('mousemove', check)
    document.documentElement.addEventListener('mouseleave', hide)
    window.addEventListener('scroll', hide, true)
    window.addEventListener('keydown', hide, true)
    window.addEventListener('mousedown', hide, true)
    return () => {
      document.removeEventListener('mousemove', check)
      document.documentElement.removeEventListener('mouseleave', hide)
      window.removeEventListener('scroll', hide, true)
      window.removeEventListener('keydown', hide, true)
      window.removeEventListener('mousedown', hide, true)
    }
  }, [])

  useLayoutEffect(() => {
    if (!shown || !root.current) return
    const { width, height } = root.current.getBoundingClientRect()
    const below = shown.y + AWAY.y
    root.current.style.left = `${Math.max(EDGE, Math.min(shown.x + AWAY.x, innerWidth - width - EDGE))}px`
    root.current.style.top = `${below + height <= innerHeight - EDGE ? below : Math.max(EDGE, shown.y - AWAY.y / 2 - height)}px`
  }, [shown])

  return shown && <div ref={root} className="tip floating" aria-hidden>{shown.content}</div>
}

export const Breakdown = ({ title, totals, categories, counts }: { title: string; totals: Totals; categories: Category[]; counts: WellSpent }) => (
  <>
    <p className="title">{title}</p>
    {all(totals) === 0 ? <p className="dim">Nothing tracked</p> : (
      <>
        {withTime(categories, totals).filter((c) => totals[c.id]).map((c) => <p key={c.id}><Dot category={c} /><span>{c.name}</span><b>{duration(totals[c.id]!)}</b></p>)}
        <hr />
        <p><span>Tracked</span><b>{duration(all(totals))}</b></p>
        <p><span>Well spent</span><b>{share(totals, counts)}%</b></p>
      </>
    )}
  </>
)
