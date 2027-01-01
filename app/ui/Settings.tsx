import { GripVertical } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { CategoryPopover } from './CategoryPopover.tsx'
import { CategoryIcon } from './icons.tsx'
import { pip, type Preferences, type Sync, type View } from './native.ts'
import { Dialog } from './overlays.tsx'
import { Segments, Switch } from './parts.tsx'
import type { Category } from './stats.ts'
import { FAMILIES, MODES, savedLook, setLook, THEMES, type Look } from './themes.ts'

const TABS = ['Categories', 'Appearance', 'General', 'Sync'] as const
export type Tab = (typeof TABS)[number]

export const Settings = ({ initial, view, reload, close }: { initial: Tab; view: View; reload: () => Promise<void>; close: () => void }) => {
  const [tab, setTab] = useState<Tab>(initial)
  return (
    <Dialog
      label="Settings"
      close={close}
      onKeyDown={(event) => {
        const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
        if (!step || (event.target as HTMLElement).closest('input, select, .popover')) return
        setTab(TABS[Math.max(0, Math.min(TABS.indexOf(tab) + step, TABS.length - 1))]!)
      }}
      header={<Segments label="Settings" options={TABS.map((id) => ({ id, label: id }))} chosen={tab} choose={setTab} />}
    >
      {tab === 'Categories' && <Categories categories={view.categories} reload={reload} />}
      {tab === 'Appearance' && <Appearance />}
      {tab === 'General' && <General />}
      {tab === 'Sync' && <SyncSettings sync={view.sync} reload={reload} />}
    </Dialog>
  )
}

const ROW_HEIGHT = 34

const Categories = ({ categories, reload }: { categories: Category[]; reload: () => Promise<void> }) => {
  const saved = categories.filter((c) => !c.removed).map((c) => c.id)
  /** The order while it changes, until it is saved. */
  const [moving, setMoving] = useState<string[] | null>(null)
  const [dragged, setDragged] = useState<string | null>(null)
  const [open, setOpen] = useState<{ category?: Category; anchor: HTMLElement } | null>(null)
  const list = useRef<HTMLUListElement>(null)
  const order = useRef(saved)
  order.current = moving ?? saved

  const move = (id: string, to: number) => {
    const next = order.current.filter((o) => o !== id)
    next.splice(Math.max(0, Math.min(to, next.length)), 0, id)
    order.current = next
    setMoving(next)
  }
  const save = async () => {
    await pip.orderCategories(order.current)
    await reload()
    setMoving(null)
  }
  const saveRef = useRef(save)
  saveRef.current = save

  useEffect(() => {
    if (!dragged) return
    const onMove = (event: PointerEvent) => move(dragged, Math.floor((event.clientY - list.current!.getBoundingClientRect().top) / ROW_HEIGHT))
    const onEnd = () => {
      setDragged(null)
      void saveRef.current()
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onEnd)
    window.addEventListener('pointercancel', onEnd)
    return () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onEnd)
      window.removeEventListener('pointercancel', onEnd)
    }
  }, [dragged])

  return (
    <div className="content">
      <p className="columns-head"><span>Category</span><span>Well spent</span></p>
      <ul ref={list} className={dragged ? 'categories dragging' : 'categories'}>
        {order.current.map((id, index) => {
          const category = categories.find((c) => c.id === id)
          if (!category) return null
          return (
            <li key={id} className={dragged === id ? 'dragged' : undefined} style={{ height: ROW_HEIGHT }}>
              <button
                type="button"
                className="grip"
                aria-label={`Move ${category.name}`}
                title="Drag to move"
                onPointerDown={(event) => {
                  if (event.button !== 0) return
                  event.preventDefault()
                  setOpen(null)
                  setDragged(id)
                }}
                onKeyDown={(event) => {
                  const step = { ArrowUp: -1, ArrowDown: 1 }[event.key]
                  if (!step) return
                  event.preventDefault()
                  const grip = event.currentTarget
                  move(id, index + step)
                  // Moving a row in the page takes the focus away.
                  void save().then(() => grip.focus())
                }}
              >
                <GripVertical size={13} strokeWidth={1.75} />
              </button>
              <button type="button" className="category" onClick={(event) => setOpen(open?.category?.id === id ? null : { category, anchor: event.currentTarget })}>
                <CategoryIcon icon={category.icon} color={category.color} />
                <span className="category-name">{category.name}</span>
              </button>
              <input type="checkbox" role="switch" aria-label={`${category.name} is well spent`} checked={category.wellSpent} onChange={(event) => void pip.saveCategory({ ...category, wellSpent: event.target.checked }).then(reload)} />
            </li>
          )
        })}
      </ul>
      <button type="button" className="soft add" onClick={(event) => setOpen(open && !open.category ? null : { anchor: event.currentTarget })}>+ New</button>
      {open && <CategoryPopover key={open.category?.id ?? 'new'} {...open} categories={categories} reload={reload} close={() => setOpen(null)} />}
    </div>
  )
}

const Appearance = () => {
  const [look, setLookState] = useState(savedLook)
  const choose = (change: Partial<Look>) => {
    const next = { ...savedLook(), ...change }
    setLook(next)
    setLookState(next)
  }
  return (
    <div className="content lines">
      <div className="themes" role="group" aria-label="Theme">
        {FAMILIES.map((family) => (
          <button key={family} type="button" aria-pressed={look.family === family} onClick={() => choose({ family })}>
            <span className="preview">
              {[THEMES[family].light, THEMES[family].dark].map((colors) => (
                <span key={colors.bg} style={{ background: colors.bg }}>
                  <i style={{ width: '72%', background: colors.fg }} />
                  <i style={{ width: '54%', background: colors.ink }} />
                  <i style={{ width: '32%', background: colors.rest }} />
                </span>
              ))}
            </span>
            {family}
          </button>
        ))}
      </div>
      <div className="modes" role="group" aria-label="Light or dark">
        {MODES.map((mode) => (
          <button key={mode} type="button" className="soft" aria-pressed={look.mode === mode} onClick={() => choose({ mode })}>{mode[0]!.toUpperCase() + mode.slice(1)}</button>
        ))}
      </div>
    </div>
  )
}

const AFTER = [
  { what: 'standUp', key: 'standUpAfter', label: 'Stand up after', options: [10, 900, 1200, 1500, 1800, 2700, 3600] },
  { what: 'break', key: 'breakAfter', label: 'Counts as a break after', options: [300, 600, 900, 1200, 1800] },
  { what: 'idle', key: 'idleAfter', label: 'Ask about time away after', options: [10, 180, 300, 600, 900] },
] as const

const NOTIFICATIONS = {
  stay: { title: 'Notifications stay until you close them', text: 'Set in macOS' },
  disappear: { title: 'Notifications disappear by themselves', text: 'Choose Persistent to keep them' },
  off: { title: 'Notifications are off', text: 'Pip cannot ask about time away or remind you to track' },
}

const length = (seconds: number) => (seconds < 60 ? `${seconds} seconds` : `${seconds / 60} minutes`)

const General = () => {
  const [preferences, setPreferences] = useState<Preferences | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const load = () => pip.preferences().then(setPreferences)
  useEffect(() => {
    void load()
    // Back from System Settings.
    const reload = () => void load()
    window.addEventListener('focus', reload)
    return () => window.removeEventListener('focus', reload)
  }, [])
  if (!preferences) return null

  const change = async (work: Promise<void>) => {
    setProblem(null)
    await work.catch((e) => setProblem(String(e)))
    await load()
  }
  return (
    <div className="content lines">
      <Switch label="Launch at login" on={preferences.launchAtLogin} change={(on) => change(pip.setLaunchAtLogin(on))} />
      {problem && <p className="danger" role="status">{problem}</p>}
      {preferences.notifications && (
        <div className="line">
          <div>
            <p>{NOTIFICATIONS[preferences.notifications].title}</p>
            <p className="dim">{NOTIFICATIONS[preferences.notifications].text}</p>
          </div>
          {preferences.notifications !== 'stay' && <button type="button" className="soft" onClick={() => void pip.openNotificationSettings()}>Change in macOS…</button>}
        </div>
      )}
      {AFTER.map(({ what, key, label, options }) => (
        <label key={what} className="line">
          {label}
          <select value={preferences[key]} onChange={(event) => change(pip.setAfter(what, Number(event.target.value)))}>
            {options.map((s) => <option key={s} value={s}>{length(s)}</option>)}
          </select>
        </label>
      ))}
      <p className="dim version">{preferences.version}</p>
    </div>
  )
}

export const syncText = ({ connected, lastSyncedAt, problem }: Sync) => {
  if (!connected) return 'Sync is off'
  if (problem) return 'Sync is not working'
  if (!lastSyncedAt) return 'Not synced yet'
  const minutes = Math.floor((Date.now() - lastSyncedAt) / 60_000)
  if (minutes < 2) return 'Synced just now'
  return minutes < 120 ? `Synced ${minutes} minutes ago` : `Synced ${Math.floor(minutes / 60)} hours ago`
}

const SyncSettings = ({ sync, reload }: { sync: Sync; reload: () => Promise<void> }) => {
  const [message, setMessage] = useState<string | null>(null)
  const [isBusy, setIsBusy] = useState(false)

  const run = async (work: () => Promise<string | null>) => {
    setIsBusy(true)
    setMessage(null)
    setMessage(await work().catch(String))
    await reload()
    setIsBusy(false)
  }
  return (
    <div className="content lines">
      <div className="line">
        Cloud sync
        <span className="dim">{!sync.connected ? 'Off' : isBusy ? 'Syncing…' : sync.problem ? 'Failed' : 'On'}</span>
      </div>
      {sync.problem && <p className="danger">{sync.problem}</p>}
      {sync.connected ? (
        <div className="line">
          <span className="dim">{syncText(sync)}</span>
          <button type="button" className="soft last" disabled={isBusy} onClick={() => run(async () => (await pip.syncNow(), null))}>Sync now</button>
        </div>
      ) : (
        <p className="secondary">Copy the code in Settings on a connected device, then paste it here.</p>
      )}
      <div className="buttons">
        {sync.connected ? (
          <>
            <button type="button" className="soft" onClick={() => run(async () => ((await pip.copyCode()) ? 'Copied. Treat it like a password.' : null))}>Copy code</button>
            <button type="button" className="soft" disabled={isBusy} onClick={() => run(async () => (await pip.disconnect(), null))}>Disconnect</button>
          </>
        ) : (
          <button type="button" className="solid" disabled={isBusy} onClick={() => run(async () => (await pip.connect(), null))}>{isBusy ? 'Connecting…' : 'Paste code'}</button>
        )}
      </div>
      {message && <p className="secondary" role="status">{message}</p>}
    </div>
  )
}
