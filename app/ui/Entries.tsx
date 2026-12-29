import { useEffect, useRef, useState } from 'react'
import { clock, duration, minuteOf, type DateText } from './dates.ts'
import { pip, type Edit } from './native.ts'
import { isOverlayOpen } from './overlays.tsx'
import { Section } from './parts.tsx'
import type { Block, Category } from './stats.ts'

type Props = { blocks: Block[]; day: DateText; categories: Category[]; /** The last one used. */ category: string | null; adding: boolean; setAdding: (on: boolean) => void; reload: () => Promise<void> }

const OVERLAP = 'Overlaps another entry'
const WRONG_TIMES = 'The end must be after the start'

/** The hour before now, or after the last entry on an earlier day. */
const suggestion = (blocks: Block[], category: string): Edit => {
  const now = new Date()
  const last = blocks.at(-1)?.to ?? 9 * 60
  const end = Math.min(1439, Math.max(last, now.getHours() * 60 + now.getMinutes()))
  return { category, start: Math.max(0, Math.min(end - 1, Math.max(blocks.length ? last : 0, end - 60))), end }
}

export const Entries = ({ blocks, day, categories, category, adding, setAdding, reload }: Props) => {
  const [open, setOpen] = useState<string | null>(null)
  const choices = categories.filter((c) => !c.removed)
  const nameOf = (id: string) => categories.find((c) => c.id === id)?.name ?? id

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || isOverlayOpen()) return
      setOpen(null)
      setAdding(false)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [setAdding])

  const add = async (edit: Edit) => {
    if (!(await pip.add(day, edit))) return WRONG_TIMES
    setAdding(false)
    await reload()
    return null
  }
  const save = (id: string) => async (edit: Edit) => {
    const saved = await pip.edit(id, edit)
    await reload()
    return saved ? null : WRONG_TIMES
  }
  const remove = async (id: string) => {
    setOpen(null)
    await pip.delete(id)
    await reload()
  }

  return (
    <Section title="Entries" action={<button type="button" className="quiet" onClick={() => setAdding(!adding)}>{adding ? 'Cancel' : 'Add'}</button>}>
      {adding && <NewEntry initial={suggestion(blocks, category ?? choices[0]!.id)} choices={choices} add={add} />}
      {blocks.length === 0 && !adding && <p className="empty">Nothing tracked on this day</p>}
      <ul className="entries">
        {blocks.map((b) => {
          const isOpen = open === b.id && b.end !== null
          return (
            <li key={b.id}>
              <button type="button" className="entry" aria-expanded={isOpen} disabled={b.end === null} title={b.end === null ? 'Stop the timer to edit it' : undefined} onClick={() => setOpen(isOpen ? null : b.id)}>
                <span className="clock">{clock(b.start)} – {b.end === null ? 'now' : clock(b.end)}</span>
                <span className="category-name">{nameOf(b.category)}</span>
                <span className="time">{duration(b.time)}</span>
              </button>
              {isOpen && <OpenEntry block={b} choices={categories.filter((c) => !c.removed || c.id === b.category)} overlaps={blocks.some((o) => o !== b && o.from < b.to && b.from < o.to)} save={save(b.id)} remove={() => remove(b.id)} />}
            </li>
          )
        })}
      </ul>
    </Section>
  )
}

const NewEntry = ({ initial, choices, add }: { initial: Edit; choices: Category[]; add: (edit: Edit) => Promise<string | null> }) => {
  const [edit, setEdit] = useState(initial)
  const [problem, setProblem] = useState<string | null>(null)
  return (
    <form
      className="editor"
      onSubmit={(event) => {
        event.preventDefault()
        void add(edit).then(setProblem, (e) => setProblem(String(e)))
      }}
    >
      <Fields edit={edit} choices={choices} change={setEdit} />
      <div className="buttons">
        <button type="submit" className="solid">Add entry</button>
        <span className="danger" role="status">{problem}</span>
      </div>
    </form>
  )
}

/** Saves by itself, shortly after the last change. */
const OpenEntry = ({ block, choices, overlaps, save, remove }: { block: Block; choices: Category[]; overlaps: boolean; save: (edit: Edit) => Promise<string | null>; remove: () => void }) => {
  const [edit, setEdit] = useState<Edit>({ category: block.category, start: block.start, end: block.end! })
  const [problem, setProblem] = useState<string | null>(null)
  const waiting = useRef<{ edit: Edit; timer: number } | null>(null)
  const saveRef = useRef(save)
  saveRef.current = save

  const flush = () => {
    if (!waiting.current) return
    clearTimeout(waiting.current.timer)
    const { edit } = waiting.current
    waiting.current = null
    void saveRef.current(edit).then(setProblem, (e) => setProblem(String(e)))
  }
  const change = (next: Edit) => {
    setEdit(next)
    if (waiting.current) clearTimeout(waiting.current.timer)
    waiting.current = { edit: next, timer: window.setTimeout(flush, 350) }
  }
  // Closing the row or the window must not lose the last change.
  useEffect(() => flush, [])

  return (
    <div className="editor">
      <Fields edit={edit} choices={choices} change={change} />
      <div className="buttons">
        <button
          type="button"
          className="quiet danger"
          onClick={() => {
            if (waiting.current) clearTimeout(waiting.current.timer)
            waiting.current = null
            remove()
          }}
        >
          Delete
        </button>
        <span className={problem ? 'danger' : 'dim'} role="status">{problem ?? (overlaps && OVERLAP)}</span>
      </div>
    </div>
  )
}

const Fields = ({ edit, choices, change }: { edit: Edit; choices: Category[]; change: (edit: Edit) => void }) => {
  return (
    <>
      <div className="choice" role="group" aria-label="Category">
        {choices.map((c) => (
          <button key={c.id} type="button" aria-pressed={edit.category === c.id} onClick={() => change({ ...edit, category: c.id })}>{c.name}</button>
        ))}
      </div>
      <div className="times">
        <TimeField label="Start" minute={edit.start} change={(start) => change({ ...edit, start })} />
        <span className="dim">–</span>
        <TimeField label="End" minute={edit.end} change={(end) => change({ ...edit, end })} />
      </div>
    </>
  )
}

const COMPLETE = /^\d{2}:\d{2}$/

/** A 24-hour time. The browser's own field follows a locale the app cannot set. */
const TimeField = ({ label, minute, change }: { label: string; minute: number; change: (minute: number) => void }) => {
  const [text, setText] = useState(clock(minute))
  const use = (typed: string) => {
    const next = minuteOf(typed)
    if (next !== null && next !== minute) change(next)
    return next ?? minute
  }
  const step = (by: number) => setText(clock(use(clock((use(text) + by + 1440) % 1440))))
  return (
    <input
      aria-label={label}
      inputMode="numeric"
      value={text}
      onFocus={(event) => event.target.select()}
      onChange={(event) => {
        setText(event.target.value)
        if (COMPLETE.test(event.target.value)) use(event.target.value)
      }}
      onBlur={() => setText(clock(use(text)))}
      onKeyDown={(event) => {
        if (event.key === 'Enter') setText(clock(use(text)))
        if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return
        event.preventDefault()
        step(event.key === 'ArrowUp' ? 5 : -5)
      }}
    />
  )
}
