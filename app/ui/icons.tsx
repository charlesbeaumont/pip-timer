import { Book, Briefcase, Calendar, ChartColumn, Code, Coffee, Hammer, Inbox, Lightbulb, Mail, MessageSquare, Pencil, Phone, Search, Star, Users, type LucideIcon } from 'lucide-react'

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

/** Traditional Japanese colours that read on light and dark menu bars. */
export const COLORS: Record<string, string> = {
  '#3A8FB7': 'Blue',
  '#69B0AC': 'Teal',
  '#86A697': 'Sage',
  '#B68E55': 'Ochre',
  '#B9887D': 'Clay',
  '#BF6766': 'Rose',
  '#72636E': 'Plum',
  '#6E75A4': 'Violet',
}

export const CategoryIcon = ({ icon, color }: { icon: string; color?: string }) => {
  const { Icon } = ICONS[icon] ?? ICONS['star.fill']!
  return <Icon size={15} strokeWidth={1.75} color={color} aria-hidden />
}
