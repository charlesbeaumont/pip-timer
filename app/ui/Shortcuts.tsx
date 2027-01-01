import { Dialog } from './overlays.tsx'

const SHORTCUTS = [
  ['e', 'Track'],
  ['1 2 3', 'Report per day, week, month'],
  ['← →', 'Earlier / later'],
  ['t', 'Now'],
  ['s', 'Start / stop'],
  ['c', 'New entry'],
  ['h', 'Hours / well spent'],
  ['⌘Z', 'Undo'],
  ['m', 'Settings'],
  ['?', 'Shortcuts'],
  ['Esc', 'Close'],
] as const

export const Shortcuts = ({ close }: { close: () => void }) => (
  <Dialog label="Shortcuts" className="small" header={<h2>Shortcuts</h2>} close={close}>
    <dl>
      {SHORTCUTS.map(([keys, label]) => (
        <div key={keys} className="line">
          <dt>{label}</dt>
          <dd><kbd>{keys}</kbd></dd>
        </div>
      ))}
    </dl>
  </Dialog>
)
