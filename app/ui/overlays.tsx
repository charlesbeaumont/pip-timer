import { X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react'
import { createPortal } from 'react-dom'

/** While one is open, the shortcuts of the window behind it rest. */
export const isOverlayOpen = () => document.querySelector('dialog[open], .popover') !== null

type DialogProps = { label: string; header: ReactNode; className?: string; close: () => void; onKeyDown?: (event: KeyboardEvent) => void; children: ReactNode }

export const Dialog = ({ label, header, className, close, onKeyDown, children }: DialogProps) => {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    dialog.current?.showModal()
    // Not the first button, which would open with a focus ring.
    dialog.current?.focus()
  }, [])
  return (
    <dialog
      ref={dialog}
      tabIndex={-1}
      aria-label={label}
      className={className}
      onClose={close}
      // Esc closes the popover on top first.
      onCancel={(event) => dialog.current?.querySelector('.popover') && event.preventDefault()}
      onMouseDown={(event) => event.target === dialog.current && !dialog.current.querySelector('.popover') && dialog.current.close()}
      onKeyDown={onKeyDown}
    >
      <div className="panel">
        <header>
          {header}
          <button type="button" className="icon last" aria-label={`Close ${label.toLowerCase()}`} onClick={() => dialog.current?.close()}><X size={14} strokeWidth={1.75} /></button>
        </header>
        {children}
      </div>
    </dialog>
  )
}

const GAP = 6
const EDGE = 8

/** Opens below its anchor, or above when there is no room. Transparent until then, because hidden fields cannot take the focus. */
export const Popover = ({ anchor, label, className = '', close, children }: { anchor: HTMLElement; label: string; className?: string; close: () => void; children: ReactNode }) => {
  const root = useRef<HTMLDivElement>(null)
  const closeRef = useRef(close)
  closeRef.current = close
  const [place, setPlace] = useState<CSSProperties>({ opacity: 0 })

  useLayoutEffect(() => {
    const update = () => {
      const [from, { width, height }] = [anchor.getBoundingClientRect(), root.current!.getBoundingClientRect()]
      const below = from.bottom + GAP
      const top = below + height <= innerHeight - EDGE ? below : Math.max(EDGE, from.top - GAP - height)
      setPlace({ left: Math.max(EDGE, Math.min(from.left, innerWidth - EDGE - width)), top })
    }
    update()
    window.addEventListener('resize', update)
    window.addEventListener('scroll', update, true)
    return () => {
      window.removeEventListener('resize', update)
      window.removeEventListener('scroll', update, true)
    }
  }, [anchor])

  useEffect(() => {
    // Asked now, because removing a category takes its row away.
    const dialog = anchor.closest('dialog')
    const onMouseDown = ({ target }: MouseEvent) => {
      if (!root.current?.contains(target as Node) && !anchor.contains(target as Node)) closeRef.current()
    }
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      event.stopPropagation()
      closeRef.current()
    }
    document.addEventListener('mousedown', onMouseDown)
    window.addEventListener('keydown', onKeyDown, true)
    return () => {
      document.removeEventListener('mousedown', onMouseDown)
      window.removeEventListener('keydown', onKeyDown, true)
      // The focus was in the popover, and the keys of the dialog below need it back.
      dialog?.focus()
    }
  }, [anchor])

  // Out of the page, which fades at its edges and would take the popover along.
  return createPortal(
    <div ref={root} role="dialog" aria-label={label} className={`popover ${className}`} style={place}>{children}</div>,
    anchor.closest('dialog') ?? document.body,
  )
}
