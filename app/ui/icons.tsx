import { Book, Briefcase, Calendar, ChartColumn, Code, Coffee, Hammer, Inbox, Lightbulb, Mail, MessageSquare, Pencil, Phone, Search, Star, Users, type LucideIcon } from 'lucide-react'
import type { CSSProperties } from 'react'

/** The menu draws the SF Symbol, the window its closest relative. */
export const ICONS: Record<string, { label: string; Icon: LucideIcon }> = {
  'hammer.fill': { label: 'Hammer', Icon: Hammer },
  'pencil': { label: 'Pencil', Icon: Pencil },
  'chevron.left.forwardslash.chevron.right': { label: 'Code', Icon: Code },
  'lightbulb.fill': { label: 'Idea', Icon: Lightbulb },
  'book.fill': { label: 'Book', Icon: Book },
  'magnifyingglass': { label: 'Search', Icon: Search },
  'chart.bar.fill': { label: 'Chart', Icon: ChartColumn },
  'briefcase.fill': { label: 'Briefcase', Icon: Briefcase },
  'person.2.fill': { label: 'People', Icon: Users },
  'calendar': { label: 'Calendar', Icon: Calendar },
  'phone.fill': { label: 'Phone', Icon: Phone },
  'bubble.left.fill': { label: 'Chat', Icon: MessageSquare },
  'envelope.fill': { label: 'Mail', Icon: Mail },
  'tray.fill': { label: 'Inbox', Icon: Inbox },
  'cup.and.saucer.fill': { label: 'Coffee', Icon: Coffee },
  'star.fill': { label: 'Star', Icon: Star },
}

/** What is saved for each colour of the scheme, see `category.rs`. The window draws its light or dark version. */
export const COLORS: Record<string, { label: string; value: string }> = {
  '#6C85B7': { label: 'Blue', value: 'var(--blue)' },
  '#C3844B': { label: 'Ochre', value: 'var(--ochre)' },
  '#9478AA': { label: 'Violet', value: 'var(--violet)' },
  '#C57185': { label: 'Rose', value: 'var(--rose)' },
  '#91A4C9': { label: 'Soft blue', value: 'var(--soft-blue)' },
  '#D2A378': { label: 'Soft ochre', value: 'var(--soft-ochre)' },
  '#AF9ABF': { label: 'Soft violet', value: 'var(--soft-violet)' },
  '#D494A4': { label: 'Soft rose', value: 'var(--soft-rose)' },
}

export const colorOf = ({ color }: { color: string }) => COLORS[color]?.value ?? (color || 'var(--rest)')

/** In its own colour, unless told otherwise. */
export const CategoryIcon = ({ icon, color, size = 15 }: { icon: string; color?: string; size?: number }) => {
  const { Icon } = ICONS[icon] ?? ICONS['star.fill']!
  return <Icon size={size} strokeWidth={1.75} color={color && colorOf({ color })} aria-hidden />
}

/** Filled means the time counts as well spent, everywhere in the window. */
export const Dot = ({ category }: { category: { color: string; wellSpent: boolean } }) => (
  <span className={category.wellSpent ? 'dot on' : 'dot'} style={tint(category)} />
)

export const tint = (category: { color: string }) => ({ '--c': colorOf(category) }) as CSSProperties
