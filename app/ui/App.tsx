import { ChevronLeft, ChevronRight, CircleHelp, RefreshCw, SlidersHorizontal, Square } from 'lucide-react'
import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { addDays, duration, firstOfMonth, firstOfWeek, type DateText } from './dates.ts'
import { Dot } from './icons.tsx'
import { pip, type View } from './native.ts'
import { isOverlayOpen } from './overlays.tsx'
import { Segments } from './parts.tsx'
import { Report, type Lens, type Period } from './Report.tsx'
import { Settings, syncText, type Tab } from './Settings.tsx'
import { Shortcuts } from './Shortcuts.tsx'
import { TipLayer } from './tips.tsx'
import { Track } from './Track.tsx'

const PLACES = [{ id: 'track', label: 'Track', title: 'Track (e)' }, { id: 'report', label: 'Report', title: 'Report (1)' }] as const
const PERIODS = [{ id: 'day', label: 'Day', title: 'Day (1)' }, { id: 'week', label: 'Week', title: 'Week (2)' }, { id: 'month', label: 'Month', title: 'Month (3)' }] as const

/** Without a day it follows today, also past midnight. */
type Where = { place: 'track' | 'report'; period: Period; picked: DateText | null }

const isTyping = (target: EventTarget | null) => target instanceof HTMLElement && target.matches('input, select, textarea')

export const App = () => {
  const [where, setWhere] = useState<Where>({ place: 'track', period: 'week', picked: null })
  /** Changes together with its figures, so a new date never shows old ones. */
  const [shown, setShown] = useState<(Where & { view: View }) | null>(null)
  const [adding, setAdding] = useState(false)
  const [settings, setSettings] = useState<Tab | null>(null)
  const [helping, setHelping] = useState(false)
  const [lens, setLens] = useState<Lens>({ kind: 'hours' })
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

  const { view, place } = shown
  const { today, weekStarts, categories } = view
  const day = shown.picked ?? today
  const period = place === 'track' ? 'day' : shown.period

  /** Adds to the latest click or key, which can be ahead of what is on screen. */
  const go = (next: (from: Where) => Partial<Where>) => {
    setAdding(false)
    setWhere((from) => ({ ...from, ...next(from) }))
  }
  const track = () => go(() => ({ place: 'track' }))
  const report = (period: Period) => go(() => ({ place: 'report', period }))
  const showNow = () => go(() => ({ picked: null }))
  const goTo = (date: DateText, period?: Period) => go((from) => ({ period: period ?? from.period, picked: date === today ? null : date }))
  const firstDay = (date: DateText, of = period) => ({ day: date, week: firstOfWeek(date, weekStarts), month: firstOfMonth(date) })[of]
  const step = (n: 1 | -1) =>
    go(({ place, period: last, picked }) => {
      const period = place === 'track' ? 'day' : last
      const from = picked ?? today
      const next = { day: addDays(from, n), week: addDays(from, 7 * n), month: firstOfMonth(from, n) }[period]
      return { picked: firstDay(next, period) >= firstDay(today, period) ? null : next }
    })
  const addEntry = () => {
    track()
    setAdding(true)
  }
  const undo = async () => {
    const changed = await pip.undo()
    if (!changed) return
    const picked = changed === today ? null : changed
    if (place === 'track' && picked === shown.picked) await load()
    else go(() => ({ place: 'track', picked }))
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
      e: track,
      1: () => report('day'),
      2: () => report('week'),
      3: () => report('month'),
      ArrowLeft: () => step(-1),
      ArrowRight: () => step(1),
      t: showNow,
      c: addEntry,
      s: toggleTimer,
      h: () => place === 'report' && setLens(({ kind }) => ({ kind: kind === 'well' ? 'hours' : 'well' })),
      m: () => setSettings('Categories'),
      '?': () => setHelping(true),
    }[event.key]
    if (!action) return
    event.preventDefault()
    void action()
  }

  const isNow = firstDay(day) === firstDay(today)
  return (
    <div className="app">
      <header className="toolbar" data-tauri-drag-region>
        <Segments label="Place" className="glass" options={PLACES} chosen={place} choose={(place) => go(() => ({ place }))} />
        {place === 'report' && <Segments label="Period" className="glass" options={PERIODS} chosen={period} choose={report} />}
        <span className="last" data-tauri-drag-region />
        {place === 'report' && <Running view={view} stop={toggleTimer} />}
        <div className="segments glass" role="group" aria-label="Date">
          <button type="button" className="arrow" aria-label="Earlier" title="Earlier (←)" onClick={() => step(-1)}><ChevronLeft size={15} strokeWidth={2} /></button>
          <button type="button" className={`now ${period}`} disabled={isNow} title="Now (t)" onClick={showNow}>{{ day: 'Today', week: 'This week', month: 'This month' }[period]}</button>
          <button type="button" className="arrow" aria-label="Later" title="Later (→)" disabled={isNow} onClick={() => step(1)}><ChevronRight size={15} strokeWidth={2} /></button>
        </div>
      </header>
      <main key={place === 'track' ? place : period} className={place}>
        {error && <p className="error">{error}</p>}
        {place === 'track'
          ? <Track key={day} view={view} day={day} adding={adding} setAdding={setAdding} toggleTimer={toggleTimer} report={() => report('day')} undo={undo} reload={load} />
          : <Report view={view} period={period} day={day} lens={lens} setLens={setLens} goTo={goTo} track={track} />}
      </main>
      <footer>
        <span className={view.sync.problem ? 'danger' : undefined} role="status">{syncText(view.sync)}</span>
        <SyncButton connected={view.sync.connected} connect={() => setSettings('Sync')} reload={load} />
        <FooterButton label="Settings" shortcut="m" press={() => setSettings('Categories')}><SlidersHorizontal size={15} strokeWidth={1.75} /></FooterButton>
        <FooterButton label="Shortcuts" shortcut="?" press={() => setHelping(true)}><CircleHelp size={15} strokeWidth={1.75} /></FooterButton>
      </footer>
      {settings && <Settings initial={settings} view={view} reload={load} close={() => setSettings(null)} />}
      {helping && <Shortcuts close={() => setHelping(false)} />}
      <TipLayer />
    </div>
  )
}

/** In the report, where the timer itself is out of sight. */
const Running = ({ view: { active, categories }, stop }: { view: View; stop: () => void }) => {
  if (!active) return null
  const category = categories.find((c) => c.id === active.category)
  return (
    <div className="running-chip glass">
      <Dot category={category ?? { color: '', wellSpent: false }} />
      <span className="category-name">{category?.name ?? active.category}</span>
      <span className="secondary">{duration(Math.max(0, Date.now() - active.startedAt))}</span>
      <button type="button" aria-label="Stop" title="Stop (s)" onClick={stop}><Square size={9} fill="currentColor" /></button>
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
