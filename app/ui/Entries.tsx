import { X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { clock, duration, lengthOf, minuteOf, type DateText } from './dates.ts'
import { CategoryIcon } from './icons.tsx'
import { pip, type Edit, type View } from './native.ts'
import { Popover } from './overlays.tsx'
import { Section } from './parts.tsx'
import { freeTime, type Block, type Category } from './stats.ts'

type Props = { view: View; day: DateText; /** Asked for with a shortcut. */ adding: boolean; setAdding: (on: boolean) => void; undo: () => void; reload: () => Promise<void> }

/** Where a new entry on an empty earlier day ends. */
const MORNING = 10 * 60

export const Entries = ({ view, day, adding, setAdding, undo, reload }: Props) => {
  const { blocks, categories, canUndo, lastCategory, today } = view
  const [problem, setProblem] = useState<string | null>(null)
  /** Gets the focus once it is in the list, and Esc takes it away again. */
  const [added, setAdded] = useState<string | null>(null)
  const [changed, setChanged] = useState<string | null>(null)
  const [picking, setPicking] = useState<{ block: Block; anchor: HTMLElement } | null>(null)

  const run = async (id: string | null, work: () => Promise<string | null>) => {
    setChanged(id)
    setProblem(await work().catch(String))
    await reload()
  }
  const save = (id: string, edit: Edit) => run(id, async () => ((await pip.edit(id, edit)) ? null : edit.end === undefined ? 'Time not possible' : 'The end must be after the start'))
  const remove = (id: string) => run(null, () => pip.delete(id).then(() => null))
  const add = () => {
    const now = new Date()
    const until = day === today ? now.getHours() * 60 + now.getMinutes() : Math.min(1439, Math.max(MORNING, (blocks.at(-1)?.to ?? 0) + 60))
    return run(null, async () => {
      const category = lastCategory ?? categories.find((c) => !c.removed)!.id
      setAdded(await pip.add(day, category, freeTime(blocks, until)))
      return null
    })
  }
  useEffect(() => {
    if (!adding) return
    setAdding(false)
    void add()
  }, [adding])

  const last = blocks.find((b) => b.id === changed)
  const overlaps = last && blocks.some((o) => o !== last && o.from < last.to && last.from < o.to)
  return (
    <Section
      title="Entries"
      action={
        <>
          <span className={problem ? 'danger' : 'dim'} role="status">{problem ?? (overlaps ? 'Overlaps another entry' : '')}</span>
          {canUndo && <button type="button" className="quiet" title="Undo (⌘Z)" onClick={undo}>Undo</button>}
          <button type="button" className="quiet" title="New entry (c)" onClick={add}>Add</button>
        </>
      }
    >
      {blocks.length === 0 && <p className="empty">Nothing tracked on this day</p>}
      <ul className="entries">
        {blocks.map((b) => (
          <Row
            key={b.id}
            block={b}
            name={categories.find((c) => c.id === b.category)?.name ?? b.category}
            isNew={added === b.id}
            isPicking={picking?.block.id === b.id}
            save={(edit) => save(b.id, edit)}
            pick={(anchor) => setPicking(picking ? null : { block: b, anchor })}
            settle={() => setAdded(null)}
            remove={() => remove(b.id)}
          />
        ))}
      </ul>
      {picking && (
        <CategoryMenu
          {...picking}
          categories={categories.filter((c) => !c.removed)}
          pick={(category) => {
            setPicking(null)
            void save(picking.block.id, { category })
          }}
          close={() => setPicking(null)}
        />
      )}
    </Section>
  )
}

type RowProps = { block: Block; name: string; isNew: boolean; isPicking: boolean; save: (edit: Edit) => Promise<void>; pick: (anchor: HTMLElement) => void; settle: () => void; remove: () => void }

const Row = ({ block, name, isNew, isPicking, save, pick, settle, remove }: RowProps) => {
  const { start, end, from, to, time } = block
  /** Then the time here is only a part of it. */
  const crossesMidnight = from !== start || (end !== null && to % 1440 !== end)
  return (
    <li className="entry">
      <Field label="Start" text={clock(start)} read={minuteOf} save={(start) => save({ start })} step={(minute, by) => clock((minute + by + 1440) % 1440)} autoFocus={isNew} blurred={settle} escaped={isNew ? remove : undefined} />
      <span className="dim">–</span>
      {end === null
        ? <span className="field">now</span>
        : <Field label="End" text={clock(end)} read={minuteOf} save={(end) => save({ end })} step={(minute, by) => clock((minute + by + 1440) % 1440)} />}
      <button type="button" className="field category-name" aria-label={`Category: ${name}`} aria-expanded={isPicking} onClick={(event) => pick(event.currentTarget)}>{name}</button>
      {end !== null && <button type="button" className="remove" aria-label="Delete" title="Delete" onClick={remove}><X size={12} strokeWidth={1.75} /></button>}
      {crossesMidnight
        ? <span className="time" title="The part on this day">{duration(time)}</span>
        : <Field label="Duration" className="length" text={duration(time)} read={lengthOf} save={(minutes) => save({ minutes })} step={(minutes, by) => duration(Math.max(5, minutes + by) * 60_000)} />}
    </li>
  )
}

type FieldProps = {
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

/** Looks like text. Saves on Enter, Tab or a click elsewhere, Esc puts the old value back. */
const Field = ({ label, text, className = '', autoFocus, read, step, save, blurred, escaped }: FieldProps) => {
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

const CategoryMenu = ({ block, anchor, categories, pick, close }: { block: Block; anchor: HTMLElement; categories: Category[]; pick: (id: string) => void; close: () => void }) => (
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
        <button key={c.id} type="button" role="menuitemradio" aria-checked={c.id === block.category} autoFocus={c.id === block.category || (i === 0 && categories.every((o) => o.id !== block.category))} onClick={() => pick(c.id)}>
          <CategoryIcon icon={c.icon} color={c.color} />
          <span className="category-name">{c.name}</span>
        </button>
      ))}
    </div>
  </Popover>
)
