import { CircleHelp, RefreshCw, SlidersHorizontal } from 'lucide-react'
import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { CategoryPopover } from './CategoryPopover.tsx'
import { DayView } from './DayView.tsx'
import { addDays, duration, firstOfMonth, firstOfWeek, monthName, shortDate, weekdayName, year, type DateText } from './dates.ts'
import { MonthView } from './MonthView.tsx'
import { pip, type View } from './native.ts'
import { isOverlayOpen } from './overlays.tsx'
import { Settings, syncText, type Tab } from './Settings.tsx'
import { Shortcuts } from './Shortcuts.tsx'
import { all, monthDays, range, share, sum, well, wellSpent, type Category, type Totals, type WellSpent } from './stats.ts'
import { WeekView } from './WeekView.tsx'

const PERIODS = ['day', 'week', 'month'] as const
type Period = (typeof PERIODS)[number]

/** Without a day it follows today, also past midnight. */
type Where = { period: Period; picked: DateText | null }

/** What every view gets. `hint` explains what is under the pointer. */
export type ViewProps = {
  view: View
  day: DateText
  counts: WellSpent
  usual: number | null
  edit: (category: Category, anchor: HTMLElement) => void
  hint: (text: string | null) => void
  goTo: (day: DateText) => void
}

const isTyping = (target: EventTarget | null) => target instanceof HTMLElement && target.matches('input, select, textarea')

export const App = () => {
  const [where, setWhere] = useState<Where>({ period: 'day', picked: null })
  /** Changes together with its figures, so a new date never shows old ones. */
  const [shown, setShown] = useState<(Where & { view: View }) | null>(null)
  const [adding, setAdding] = useState(false)
  const [settings, setSettings] = useState<Tab | null>(null)
  const [helping, setHelping] = useState(false)
  const [editing, setEditing] = useState<{ category: Category; anchor: HTMLElement } | null>(null)
  const [hint, setHint] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const request = useRef(0)

  const load = useCallback(async () => {
    const mine = ++request.current
    try {
      const view = await pip.view(where.picked)
      if (mine === request.current) setShown({ ...where, view })
      setError(null)
    } catch (e) {
      setError(String(e))
    }
  }, [where])

  useEffect(() => {
    void load()
    const reload = () => void (document.visibilityState === 'visible' && load())
    const stopListening = pip.onChange(reload)
    document.addEventListener('visibilitychange', reload)
    // The running timer grows, and today becomes yesterday.
    const timer = setInterval(reload, 15_000)
    return () => {
      stopListening()
      document.removeEventListener('visibilitychange', reload)
      clearInterval(timer)
    }
  }, [load])

  const isReady = shown !== null
  useEffect(() => {
    if (isReady) void pip.drawn()
  }, [isReady])

  const onKey = useRef<(event: KeyboardEvent) => void>(() => {})
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey.current(event)
    window.addEventListener('keydown', listen)
    return () => window.removeEventListener('keydown', listen)
  }, [])

  if (!shown) return error && <p className="error">{error}</p>

  const { view, period } = shown
  const { today, weekStarts, days, categories } = view
  const day = shown.picked ?? today

  /** Adds to the latest click or key, which can be ahead of what is on screen. */
  const go = (next: (from: Where) => Partial<Where>) => {
    setHint(null)
    setAdding(false)
    setEditing(null)
    setWhere((from) => ({ ...from, ...next(from) }))
  }
  const show = (next: Period) => go(() => ({ period: next }))
  const showNow = () => go(() => ({ picked: null }))
  const firstDay = (date: DateText, of = period) => ({ day: date, week: firstOfWeek(date, weekStarts), month: firstOfMonth(date) })[of]
  const step = (n: 1 | -1) =>
    go(({ period, picked }) => {
      const from = picked ?? today
      const next = { day: addDays(from, n), week: addDays(from, 7 * n), month: firstOfMonth(from, n) }[period]
      return { picked: firstDay(next, period) >= firstDay(today, period) ? null : next }
    })
  const addEntry = () => {
    show('day')
    setAdding(true)
  }
  const undo = async () => {
    const changed = await pip.undo()
    if (!changed) return
    const picked = changed === today ? null : changed
    if (period === 'day' && picked === shown.picked) await load()
    else go(() => ({ period: 'day', picked }))
  }
  const toggleTimer = async () => {
    const category = view.lastCategory ?? categories.find((c) => !c.removed)!.id
    await (view.active ? pip.stop() : pip.start(category))
    await load()
  }

  onKey.current = (event) => {
    if (event.metaKey && event.key === ',') {
      event.preventDefault()
      if (!isOverlayOpen()) setSettings('Categories')
      return
    }
    if (event.metaKey && event.key === 'z' && !event.shiftKey && !isTyping(event.target) && !isOverlayOpen()) {
      event.preventDefault()
      return void undo()
    }
    if (event.metaKey || event.ctrlKey || event.altKey || event.repeat && !event.key.startsWith('Arrow') || isTyping(event.target) || isOverlayOpen()) return
    const action = {
      1: () => show('day'),
      2: () => show('week'),
      3: () => show('month'),
      ArrowLeft: () => step(-1),
      ArrowRight: () => step(1),
      t: showNow,
      c: addEntry,
      s: toggleTimer,
      m: () => setSettings('Categories'),
      '?': () => setHelping(true),
    }[event.key]
    if (!action) return
    event.preventDefault()
    void action()
  }

  const counts = wellSpent(categories)
  const first = firstDay(day)
  const isNow = first === firstDay(today)
  const usual = share(sum(range(days, addDays(day, -56), 56)), counts)
  const here = { day: range(days, day, 1), week: range(days, first, 7), month: monthDays(days, first) }[period]
  const before = {
    day: usual,
    week: share(sum(range(days, addDays(first, -7), 7)), counts),
    month: share(sum(monthDays(days, firstOfMonth(day, -1))), counts),
  }[period]
  const heading = {
    day: { date: `${weekdayName(day)} ${shortDate(day)}`, now: 'Today', than: 'usual' },
    week: { date: `${shortDate(first)} – ${shortDate(addDays(first, 6))}`, now: 'This week', than: 'the week before' },
    month: { date: monthName(first), now: 'This month', than: monthName(firstOfMonth(day, -1)) },
  }[period]

  const shared: ViewProps = {
    view, day, counts, usual, hint: setHint,
    edit: (category, anchor) => setEditing((open) => (open?.category.id === category.id ? null : { category, anchor })),
    goTo: (next) => go(() => ({ period: 'day', picked: next === today ? null : next })),
  }

  return (
    <div className="app">
      <div className="titlebar" data-tauri-drag-region />
      <main>
        <header className="top">
          <nav aria-label="Period">
            {PERIODS.map((p, i) => (
              <button key={p} type="button" title={`${p[0]!.toUpperCase()}${p.slice(1)} (${i + 1})`} aria-current={p === period ? 'page' : undefined} onClick={() => show(p)}>
                {p[0]!.toUpperCase() + p.slice(1)}
              </button>
            ))}
          </nav>
          <Timer view={view} toggle={toggleTimer} />
        </header>

        <div className="heading">
          <h1>{heading.date}</h1>
          <span className="dim">{isNow ? heading.now : year(day) === year(today) ? '' : year(day)}</span>
          <span className="hint" aria-live="polite">{hint}</span>
          <button type="button" className="quiet now" disabled={isNow} title="Now (t)" onClick={showNow}>Now</button>
          <button type="button" className="arrow" aria-label="Earlier" title="Earlier (←)" onClick={() => step(-1)}>‹</button>
          <button type="button" className="arrow" aria-label="Later" title="Later (→)" disabled={isNow} onClick={() => step(1)}>›</button>
        </div>
        <Hero totals={sum(here)} counts={counts} before={before} than={heading.than} />

        {error && <p className="error">{error}</p>}
        {period === 'day' && <DayView key={day} {...shared} adding={adding} setAdding={setAdding} undo={undo} reload={load} />}
        {period === 'week' && <WeekView {...shared} />}
        {period === 'month' && <MonthView {...shared} />}
      </main>
      <footer>
        <span className={view.sync.problem ? 'danger' : undefined} role="status">{syncText(view.sync)}</span>
        <SyncButton connected={view.sync.connected} connect={() => setSettings('Sync')} reload={load} />
        <FooterButton label="Settings" shortcut="m" press={() => setSettings('Categories')}><SlidersHorizontal size={15} strokeWidth={1.75} /></FooterButton>
        <FooterButton label="Shortcuts" shortcut="?" press={() => setHelping(true)}><CircleHelp size={15} strokeWidth={1.75} /></FooterButton>
      </footer>
      {editing && <CategoryPopover key={editing.category.id} {...editing} categories={categories} reload={load} close={() => setEditing(null)} />}
      {settings && <Settings initial={settings} view={view} reload={load} close={() => setSettings(null)} />}
      {helping && <Shortcuts close={() => setHelping(false)} />}
    </div>
  )
}

const FooterButton = ({ label, shortcut, press, children }: { label: string; shortcut?: string; press: () => void; children: ReactNode }) => (
  <button type="button" className="icon" aria-label={label} title={shortcut ? `${label} (${shortcut})` : label} onClick={press}>{children}</button>
)

const ONE_TURN_MS = 900

const SyncButton = ({ connected, connect, reload }: { connected: boolean; connect: () => void; reload: () => Promise<void> }) => {
  const [isSyncing, setIsSyncing] = useState(false)
  const press = async () => {
    if (!connected) return connect()
    if (isSyncing) return
    setIsSyncing(true)
    await Promise.all([pip.syncNow(), new Promise((done) => setTimeout(done, ONE_TURN_MS))])
    await reload()
    setIsSyncing(false)
  }
  return (
    <FooterButton label={connected ? 'Sync now' : 'Set up sync'} press={press}>
      <RefreshCw size={14} strokeWidth={1.75} className={isSyncing ? 'spinning' : undefined} />
    </FooterButton>
  )
}

/** Has the same size with and without time, so nothing below it moves. */
const Hero = ({ totals, counts, before, than }: { totals: Totals; counts: WellSpent; before: number | null; than: string }) => {
  const now = share(totals, counts)
  const points = now === null || before === null ? null : now - before
  return (
    <div className="hero">
      <p className={now === null ? 'big none' : 'big'}>{now ?? '–'}{now !== null && <span>%</span>}</p>
      <div>
        <p>{now === null ? <span className="dim">Nothing tracked</span> : <>well spent <span className="secondary">{duration(well(totals, counts))} of {duration(all(totals))}</span></>}</p>
        <p className="secondary">
          {points === null ? '\u00a0' : points === 0 ? `Same as ${than}` : `${Math.abs(points)} ${Math.abs(points) === 1 ? 'point' : 'points'} ${points > 0 ? 'above' : 'below'} ${than}`}
        </p>
      </div>
    </div>
  )
}

const Timer = ({ view: { active, lastCategory, categories }, toggle }: { view: View; toggle: () => void }) => {
  const id = active ? active.category : lastCategory
  const category = categories.find((c) => c.id === id) ?? (active ? null : categories.find((c) => !c.removed))
  return (
    <div className="timer">
      <span className={active ? 'dot on' : 'dot'} />
      <span className="category-name">{category?.name ?? id}</span>
      {active && <span className="secondary">{duration(Math.max(0, Date.now() - active.startedAt))}</span>}
      <button type="button" className="quiet" title={active ? 'Stop (s)' : 'Start (s)'} onClick={toggle}>{active ? 'Stop' : 'Start'}</button>
    </div>
  )
}
