type SwitchProps = { label: string; on: boolean; change: (on: boolean) => void }

export const Switch = ({ label, on, change }: SwitchProps) => (
  <label className="line">
    {label}
    <input type="checkbox" role="switch" checked={on} onChange={(event) => change(event.target.checked)} />
  </label>
)

type SegmentsProps<T extends string> = { label: string; options: readonly { id: T; label: string; title?: string }[]; chosen: T; choose: (id: T) => void; className?: string }

export const Segments = <T extends string>({ label, options, chosen, choose, className = '' }: SegmentsProps<T>) => (
  <div className={`segments ${className}`} role="group" aria-label={label}>
    {options.map((o) => (
      <button key={o.id} type="button" title={o.title} aria-pressed={o.id === chosen} onClick={() => choose(o.id)}>{o.label}</button>
    ))}
  </div>
)
