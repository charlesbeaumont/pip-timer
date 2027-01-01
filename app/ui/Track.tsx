import { ChartColumn, Check, ChevronDown, Clock, Plus, Square, Undo2, X } from 'lucide-react'
import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { clock, duration, lengthOf, minuteOf, type DateText } from './dates.ts'
import { CategoryIcon, colorOf, Dot, tint } from './icons.tsx'
import { pip, type Edit, type View } from './native.ts'
import { Popover } from './overlays.tsx'
import { Heading } from './Report.tsx'
import { freeTime, holes, type Block, type Category } from './stats.ts'
import { tip } from './tips.tsx'

type Props = { view: View; day: DateText; /** Asked for with a shortcut. */ adding: boolean; setAdding: (on: boolean) => void; toggleTimer: () => void; report: () => void; undo: () => void; reload: () => Promise<void> }

type Time = { start: number; end: number }
/** A menu to give an entry, or time without one, its category. */
type Picking = { anchor: HTMLElement; for: Block | Time }

/** Where a new entry on an empty earlier day ends. */
const MORNING = 10 * 60
const WORKDAY = [8 * 60, 18 * 60] as const
const STEP_ON_LINE = 120

const isBlock = (target: Block | Time): target is Block => 'id' in target
const minuteNow = () => new Date().getHours() * 60 + new Date().getMinutes()
const entryText = (b: Block) => `${clock(b.from)} – ${b.end === null ? 'now' : clock(b.to)}`

export const Track = ({ view, day, adding, setAdding, toggleTimer, report, undo, reload }: Props) => {
  const { active, blocks, categories, canUndo, lastCategory, today } = view
  const [problem, setProblem] = useState<string | null>(null)
  /** Gets the focus once it is in the list, and Esc takes it away again. */
  const [added, setAdded] = useState<string | null>(null)
  const [picking, setPicking] = useState<Picking | null>(null)
  /** The entry or hole under the pointer, on the line and in the list. */
  const [lit, setLit] = useState<string | null>(null)

  const choices = categories.filter((c) => !c.removed)
  const last = lastCategory ?? choices[0]!.id
  const categoryOf = (id: string): Category => categories.find((c) => c.id === id) ?? { id, name: id, icon: '', color: '', wellSpent: false, removed: true }
  const free = holes(blocks, day === today && !active ? minuteNow() : null)
  const light = (id: string) => ({ 'data-lit': lit === id || undefined, onMouseEnter: () => setLit(id), onMouseLeave: () => setLit(null) })

  const run = async (work: () => Promise<string | null>) => {
    setProblem(await work().catch(String))
    await reload()
  }
  const save = (id: string, edit: Edit) => run(async () => ((await pip.edit(id, edit)) ? null : edit.end === undefined ? 'Time not possible' : 'The end must be after the start'))
  const remove = (id: string) => run(() => pip.delete(id).then(() => null))
  const add = () => {
    const until = day === today ? minuteNow() : Math.min(1439, Math.max(MORNING, (blocks.at(-1)?.to ?? 0) + 60))
    return run(async () => {
      setAdded(await pip.add(day, last, freeTime(blocks, until)))
      return null
    })
  }
  const pick = async (category: string) => {
    const target = picking!.for
    setPicking(null)
    if (isBlock(target)) return save(target.id, { category })
    await run(async () => ((await pip.add(day, category, target)) ? null : 'Time not possible'))
  }
  const openMenu = (target: Block | Time, anchor: HTMLElement) => setPicking((open) => (open?.anchor === anchor ? null : { anchor, for: target }))
  useEffect(() => {
    if (!adding) return
    setAdding(false)
    void add()
  }, [adding])

  const rows = [...blocks, ...free].toSorted((a, b) => (isBlock(a) ? a.from : a.start) - (isBlock(b) ? b.from : b.start))
  return (
    <>
      <Timer view={view} choices={choices} categoryOf={categoryOf} toggle={toggleTimer} start={(id) => run(() => pip.start(id).then(() => null))} />
      <Heading day={day} first={day} period="day" isNow={day === today} today={today}>
        <span className="secondary"><b className="tracked">{duration(blocks.reduce((n, b) => n + b.time, 0))}</b> tracked</span>
        <button type="button" className="soft" title="Report (1)" onClick={report}><ChartColumn size={13} strokeWidth={1.75} />Report</button>
      </Heading>
      <Line blocks={blocks} free={free} now={day === today ? minuteNow() : null} categoryOf={categoryOf} light={light} fill={openMenu} />

      <div className="section-head">
        <h2>Entries</h2>
        <span className="danger" role="status">{problem}</span>
        <span className="last" />
        {canUndo && <button type="button" className="soft" title="Undo (⌘Z)" onClick={undo}><Undo2 size={13} strokeWidth={1.75} />Undo</button>}
        <button type="button" className="soft add-entry" title="New entry (c)" onClick={add}><Plus size={13} strokeWidth={1.75} />Add entry</button>
      </div>
      {blocks.length === 0 && <p className="empty">Nothing tracked on this day. Start a timer, or add an entry.</p>}
      <ul className="entries">
        {rows.map((row) =>
          isBlock(row) ? (
            <Row
              key={row.id}
              block={row}
              category={categoryOf(row.category)}
              overlaps={blocks.some((o) => o !== row && o.from < row.to && row.from < o.to)}
              isNew={added === row.id}
              isPicking={picking !== null && isBlock(picking.for) && picking.for.id === row.id}
              light={light(row.id)}
              save={(edit) => save(row.id, edit)}
              pick={(anchor) => openMenu(row, anchor)}
              settle={() => setAdded(null)}
              remove={() => remove(row.id)}
            />
          ) : (
            <li key={`hole-${row.start}`} className="hole-row" {...light(`hole-${row.start}`)}>
              <span className="still">{clock(row.start)}</span>
              <span className="dash">–</span>
              <span className="still">{clock(row.end)}</span>
              <span className="not-tracked">Not tracked</span>
              <span className="last">{duration((row.end - row.start) * 60_000)}</span>
              <button type="button" className="soft" aria-haspopup="menu" onClick={(event) => openMenu(row, event.currentTarget)}><Plus size={13} strokeWidth={1.75} />Fill</button>
            </li>
          ),
        )}
      </ul>
      {picking && <CategoryMenu anchor={picking.anchor} chosen={isBlock(picking.for) ? picking.for.category : last} categories={choices} pick={pick} close={() => setPicking(null)} />}
    </>
  )
}

type TimerProps = { view: View; choices: Category[]; categoryOf: (id: string) => Category; toggle: () => void; start: (id: string) => void }

const Timer = ({ view: { active }, choices, categoryOf, toggle, start }: TimerProps) => {
  const category = active && categoryOf(active.category)
  return (
    <section className="timer" aria-label="Timer">
      <div className="running">
        <span className="badge" style={category ? tint(category) : undefined}>{category ? <CategoryIcon icon={category.icon} size={19} /> : <Clock size={19} strokeWidth={1.75} />}</span>
        {category ? (
          <>
            <span className="secondary category-name">{category.name}</span>
            <b>{duration(Math.max(0, Date.now() - active.startedAt))}</b>
            <button type="button" className="solid last" title="Stop (s)" onClick={toggle}><Square size={10} fill="currentColor" />Stop</button>
          </>
        ) : (
          <div>
            <p className="strong">Nothing is being tracked</p>
            <p className="dim">Pick what you are working on</p>
          </div>
        )}
      </div>
      <div className="choices">
        {choices.map((c) => (
          <button key={c.id} type="button" aria-pressed={active?.category === c.id} title={active?.category === c.id ? undefined : active ? `Switch to ${c.name}` : `Start ${c.name}`} style={tint(c)} onClick={() => active?.category !== c.id && start(c.id)}>
            <CategoryIcon icon={c.icon} />
            {c.name}
          </button>
        ))}
      </div>
    </section>
  )
}

type Light = { 'data-lit': true | undefined; onMouseEnter: () => void; onMouseLeave: () => void }
type LineProps = { blocks: Block[]; free: Time[]; now: number | null; categoryOf: (id: string) => Category; light: (id: string) => Light; fill: (time: Time, anchor: HTMLElement) => void }

/** The working day, or more when something was tracked outside it. */
const Line = ({ blocks, free, now, categoryOf, light, fill }: LineProps) => {
  const from = Math.floor(Math.min(WORKDAY[0], ...blocks.map((b) => b.from)) / STEP_ON_LINE) * STEP_ON_LINE
  const to = Math.ceil(Math.max(WORKDAY[1], ...blocks.map((b) => b.to)) / STEP_ON_LINE) * STEP_ON_LINE
  const x = (minute: number) => (100 * (minute - from)) / (to - from)
  const hours = Array.from({ length: (to - from) / STEP_ON_LINE + 1 }, (_, i) => from + i * STEP_ON_LINE)
  return (
    <>
      <div className="day-line">
        {free.map((time) => (
          <button
            key={time.start}
            type="button"
            className="hole"
            aria-label={`Fill ${clock(time.start)} to ${clock(time.end)}`}
            style={{ left: `${x(time.start)}%`, width: `${x(time.end) - x(time.start)}%` }}
            {...light(`hole-${time.start}`)}
            {...tip(() => <><p className="title">Not tracked</p><p><span>{clock(time.start)} – {clock(time.end)}</span><b>{duration((time.end - time.start) * 60_000)}</b></p><p className="dim">Click to fill</p></>)}
            onClick={(event) => fill(time, event.currentTarget)}
          >
            <Plus size={13} strokeWidth={1.75} />
          </button>
        ))}
        {blocks.map((b) => {
          const category = categoryOf(b.category)
          return (
            <button
              key={b.id}
              type="button"
              className="block"
              aria-label={`${category.name} ${entryText(b)}`}
              style={{ '--c': colorOf(category), left: `${x(b.from)}%`, width: `max(3px, calc(${x(b.to) - x(b.from)}% - 2px))` } as CSSProperties}
              {...light(b.id)}
              {...tip(() => <><p className="title"><Dot category={category} /><span>{category.name}</span></p><p><span>{entryText(b)}</span><b>{duration(b.time)}</b></p></>)}
              onClick={() => document.getElementById(`start-${b.id}`)?.focus()}
            />
          )
        })}
        {now !== null && now >= from && now <= to && <span className="now-line" style={{ left: `${x(now)}%` }} />}
      </div>
      <div className="axis">{hours.filter((_, i) => hours.length <= 8 || i % 2 === 0).map((m) => <span key={m} style={{ left: `${x(m)}%` }}>{m === 1440 ? '24' : clock(m).slice(0, 2)}</span>)}</div>
    </>
  )
}

type RowProps = { block: Block; category: Category; overlaps: boolean; isNew: boolean; isPicking: boolean; light: Light; save: (edit: Edit) => Promise<void>; pick: (anchor: HTMLElement) => void; settle: () => void; remove: () => void }

const Row = ({ block, category, overlaps, isNew, isPicking, light, save, pick, settle, remove }: RowProps) => {
  const { id, start, end, from, to, time } = block
  /** Then the time here is only a part of it. */
  const crossesMidnight = from !== start || (end !== null && to % 1440 !== end)
  return (
    <li className="entry" {...light}>
      <Field id={`start-${id}`} label="Start" text={clock(start)} read={minuteOf} save={(start) => save({ start })} step={(minute, by) => clock((minute + by + 1440) % 1440)} autoFocus={isNew} blurred={settle} escaped={isNew ? remove : undefined} />
      <span className="dash">–</span>
      {end === null
        ? <span className="still">now</span>
        : <Field label="End" text={clock(end)} read={minuteOf} save={(end) => save({ end })} step={(minute, by) => clock((minute + by + 1440) % 1440)} />}
      <button type="button" className="category-field" aria-label={`Category: ${category.name}`} aria-haspopup="menu" aria-expanded={isPicking} style={tint(category)} onClick={(event) => pick(event.currentTarget)}>
        <CategoryIcon icon={category.icon} size={14} />
        <span className="category-name">{category.name}</span>
        <ChevronDown size={12} strokeWidth={1.75} />
      </button>
      {overlaps && <span className="overlaps">Overlaps</span>}
      <span className="last" />
      {crossesMidnight
        ? <span className="still length" title="The part on this day">{duration(time)}</span>
        : <Field label="Duration" className="length" text={duration(time)} read={lengthOf} save={(minutes) => save({ minutes })} step={(minutes, by) => duration(Math.max(5, minutes + by) * 60_000)} />}
      {end === null
        ? <span className="no-remove" />
        : <button type="button" className="icon remove" aria-label="Delete" title="Delete" onClick={remove}><X size={13} strokeWidth={1.75} /></button>}
    </li>
  )
}

type FieldProps = {
  id?: string
  label: string
  text: string
  className?: string
  autoFocus?: boolean
  read: (typed: string) => number | null
  step: (value: number, by: number) => string
  save: (value: number) => Promise<void>
  blurred?: () => void
  escaped?: () => void
}

const STEP = 5

/** Saves on Enter, Tab or a click elsewhere, Esc puts the old value back. */
const Field = ({ id, label, text, className = '', autoFocus, read, step, save, blurred, escaped }: FieldProps) => {
  const [typed, setTyped] = useState<string | null>(null)
  const latest = useRef<string | null>(null)
  const type = (next: string | null) => {
    latest.current = next
    setTyped(next)
  }
  const commit = async () => {
    const mine = latest.current
    const value = mine === null ? null : read(mine)
    if (value !== null && value !== read(text)) await save(value)
    if (latest.current === mine) type(null)
  }
  return (
    <input
      id={id}
      className={`field ${className}`}
      aria-label={label}
      spellCheck={false}
      autoComplete="off"
      autoFocus={autoFocus}
      value={typed ?? text}
      onFocus={(event) => event.target.select()}
      // The click that gives it the focus would undo the selection.
      onMouseDown={(event) => {
        if (document.activeElement === event.currentTarget) return
        event.preventDefault()
        event.currentTarget.focus()
      }}
      onChange={(event) => type(event.target.value)}
      onBlur={() => {
        void commit()
        blurred?.()
      }}
      onKeyDown={(event) => {
        if (event.key === 'Enter') event.currentTarget.blur()
        if (event.key === 'Escape') {
          type(null)
          event.currentTarget.blur()
          escaped?.()
        }
        const by = { ArrowUp: STEP, ArrowDown: -STEP }[event.key]
        const value = by && read(typed ?? text)
        if (!by || value == null) return
        event.preventDefault()
        type(step(value as number, by))
      }}
    />
  )
}

type MenuProps = { anchor: HTMLElement; chosen: string; categories: Category[]; pick: (id: string) => void; close: () => void }

const CategoryMenu = ({ anchor, chosen, categories, pick, close }: MenuProps) => (
  <Popover anchor={anchor} label="Category" className="menu" close={close}>
    <div
      role="menu"
      onKeyDown={(event) => {
        const step = { ArrowUp: 'previousElementSibling', ArrowDown: 'nextElementSibling' }[event.key] as 'nextElementSibling' | undefined
        if (!step) return
        event.preventDefault()
        ;(document.activeElement?.[step] as HTMLElement | null)?.focus()
      }}
    >
      {categories.map((c, i) => (
        <button
          key={c.id}
          type="button"
          role="menuitemradio"
          aria-checked={c.id === chosen}
          autoFocus={c.id === chosen || (i === 0 && categories.every((o) => o.id !== chosen))}
          style={tint(c)}
          onClick={() => {
            pick(c.id)
            anchor.focus()
          }}
        >
          <CategoryIcon icon={c.icon} />
          <span className="category-name">{c.name}</span>
          {c.id === chosen && <Check size={13} strokeWidth={2} className="last" />}
        </button>
      ))}
    </div>
  </Popover>
)
