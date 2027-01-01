import { invoke as tauriInvoke, isTauri } from '@tauri-apps/api/core'
import { listen as tauriListen } from '@tauri-apps/api/event'
import type { DateText } from './dates.ts'
import type { Block, Category, Day } from './stats.ts'

export type Sync = { connected: boolean; lastSyncedAt: number | null; problem: string | null }
export type View = {
  today: DateText
  /** 0 is Monday. */
  weekStarts: number
  active: { category: string; startedAt: number } | null
  lastCategory: string | null
  categories: Category[]
  sync: Sync
  days: Day[]
  /** The two months before today, each day only up to the time it is now. */
  byNow: Day[]
  blocks: Block[]
  canUndo: boolean
}
/** Only what changed. Times are minutes since midnight, `minutes` is how long it took. */
export type Edit = { category?: string; start?: number; end?: number; minutes?: number }
export type CategoryEdit = Pick<Category, 'name' | 'icon' | 'color' | 'wellSpent'> & { id: string | null }
/** Times in seconds. What macOS does with notifications is null when it does not say. */
export type Preferences = { notifications: 'stay' | 'disappear' | 'off' | null; launchAtLogin: boolean; standUpAfter: number; breakAfter: number; idleAfter: number; version: string }

const invoke = async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
  if (import.meta.env.DEV && !isTauri()) return (await import('./sample.ts')).answer(command, args) as T
  return tauriInvoke<T>(command, args)
}

const listen = <T>(event: string, handler: (payload: T) => void) => {
  if (!isTauri()) return () => {}
  const stop = tauriListen<T>(event, ({ payload }) => handler(payload))
  return () => void stop.then((s) => s())
}

/** The Rust side: everything that touches entries, the timer or macOS. */
export const pip = {
  view: (day: DateText | null) => invoke<View>('view', { day }),
  start: (category: string) => invoke<void>('start', { category }),
  stop: () => invoke<void>('stop'),
  /** Returns its id. */
  add: (day: DateText, category: string, time: { start: number; end: number }) => invoke<string | null>('add_entry', { day, category, ...time }),
  /** False when the times are not possible. */
  edit: (id: string, edit: Edit) => invoke<boolean>('edit_entry', { id, edit }),
  delete: (id: string) => invoke<void>('delete_entry', { id }),
  /** Returns the day of the entry it changed back. */
  undo: () => invoke<DateText | null>('undo'),
  /** False when the name is in use. */
  saveCategory: (edit: CategoryEdit) => invoke<boolean>('save_category', { edit }),
  orderCategories: (ids: string[]) => invoke<void>('order_categories', { ids }),
  removeCategory: (id: string) => invoke<boolean>('remove_category', { id }),
  preferences: () => invoke<Preferences>('preferences'),
  setLaunchAtLogin: (on: boolean) => invoke<void>('set_launch_at_login', { on }),
  setAfter: (what: 'standUp' | 'break' | 'idle', seconds: number) => invoke<void>('set_after', { what, seconds }),
  openNotificationSettings: () => invoke<void>('open_notification_settings'),
  /** Null follows macOS. */
  setAppearance: (dark: boolean | null) => invoke<void>('set_appearance', { dark }),
  syncNow: () => invoke<void>('sync_now'),
  connect: () => invoke<void>('connect'),
  copyCode: () => invoke<boolean>('copy_code'),
  disconnect: () => invoke<void>('disconnect'),
  drawn: () => invoke<void>('drawn'),
  onChange: (handler: () => void) => listen<null>('changed', handler),
}
