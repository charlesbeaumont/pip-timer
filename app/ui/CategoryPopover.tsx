import { useState } from 'react'
import { CategoryIcon, COLORS, ICONS } from './icons.tsx'
import { pip } from './native.ts'
import { Popover } from './overlays.tsx'
import { Switch } from './parts.tsx'
import type { Category } from './stats.ts'

type Props = {
  /** Without one it makes a new category. */
  category?: Category
  categories: Category[]
  anchor: HTMLElement
  reload: () => Promise<void>
  close: () => void
}

export const CategoryPopover = ({ category, categories, anchor, reload, close }: Props) => {
  const choices = categories.filter((c) => !c.removed)
  const unused = (options: string[], key: 'icon' | 'color') => options.find((o) => choices.every((c) => c[key] !== o)) ?? options[0]!
  const [name, setName] = useState(category?.name ?? '')
  const [icon, setIcon] = useState(category?.icon ?? unused(Object.keys(ICONS), 'icon'))
  const [color, setColor] = useState(category?.color ?? unused(Object.keys(COLORS), 'color'))
  const [wellSpent, setWellSpent] = useState(category?.wellSpent ?? true)
  const [isRemoving, setIsRemoving] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)

  const save = async () => {
    try {
      if (!(await pip.saveCategory({ id: category?.id ?? null, name, icon, color, wellSpent }))) return setProblem('Name already in use')
      await reload()
      close()
    } catch (e) {
      setProblem(String(e))
    }
  }
  const remove = async () => {
    try {
      await pip.removeCategory(category!.id)
      await reload()
      close()
    } catch (e) {
      setProblem(String(e))
    }
  }

  return (
    <Popover anchor={anchor} label={category ? `Edit ${category.name}` : 'New category'} close={close}>
      <form
        onSubmit={(event) => {
          event.preventDefault()
          if (name.trim()) void save()
        }}
      >
        <input
          className="bare"
          autoFocus
          aria-label="Name"
          placeholder="Name"
          maxLength={40}
          value={name}
          onChange={(event) => {
            setName(event.target.value)
            setProblem(null)
          }}
        />
        <div className="picker" role="group" aria-label="Icon">
          {Object.entries(ICONS).map(([id, { label }]) => (
            <button key={id} type="button" aria-label={label} title={label} aria-pressed={icon === id} onClick={() => setIcon(id)}><CategoryIcon icon={id} /></button>
          ))}
        </div>
        <div className="picker" role="group" aria-label="Color">
          {Object.entries(COLORS).map(([id, { label, value }]) => (
            <button key={id} type="button" aria-label={label} title={label} aria-pressed={color === id} onClick={() => setColor(id)}><span className="swatch" style={{ background: value }} /></button>
          ))}
        </div>
        <Switch label="Well spent" on={wellSpent} change={setWellSpent} />
        {problem && <p className="danger" role="status">{problem}</p>}
        {isRemoving ? (
          <div className="buttons">
            <span className="secondary">Past time stays</span>
            <button type="button" className="soft last" onClick={() => setIsRemoving(false)}>Cancel</button>
            <button type="button" className="soft danger" onClick={remove}>Remove</button>
          </div>
        ) : (
          <div className="buttons">
            {category && choices.length > 1 && <button type="button" className="soft first" onClick={() => setIsRemoving(true)}>Remove</button>}
            <button type="button" className="soft last" onClick={close}>Cancel</button>
            <button type="submit" className="soft accent" disabled={!name.trim()}>{category ? 'Save' : 'Create'}</button>
          </div>
        )}
      </form>
    </Popover>
  )
}
