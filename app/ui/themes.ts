import { pip } from './native.ts'

/** Second Brain's themes, from its packages/core/themes.ts. `ink` marks what is well spent, `rest` the other time. */
export const THEMES = {
  Matcha: {
    light: { bg: '#f5f6ee', surface: '#fefefa', hover: '#ebede0', active: '#e0e4d3', line: '#e1e4d5', fg: '#232a22', secondary: '#586252', dim: '#6b7365', rest: '#848d7c', ink: '#4d734f', 'on-ink': '#ffffff' },
    dark: { bg: '#121511', surface: '#1a1e18', hover: '#232820', active: '#2d332a', line: '#282e25', fg: '#e9ece2', secondary: '#a3ab99', dim: '#798072', rest: '#6f7768', ink: '#9cb987', 'on-ink': '#121511' },
  },
  Washi: {
    light: { bg: '#f9f5ec', surface: '#fffdf8', hover: '#f0eadd', active: '#e7dfce', line: '#e6dece', fg: '#2b2520', secondary: '#675d52', dim: '#776e62', rest: '#958a7c', ink: '#9a4b34', 'on-ink': '#ffffff' },
    dark: { bg: '#161311', surface: '#1f1b18', hover: '#292420', active: '#342d28', line: '#2e2823', fg: '#efe8de', secondary: '#aea297', dim: '#867c72', rest: '#786d63', ink: '#d0806a', 'on-ink': '#161311' },
  },
  Nami: {
    light: { bg: '#f3f5f8', surface: '#fdfeff', hover: '#e8ecf2', active: '#dce2eb', line: '#dee4ec', fg: '#1f2733', secondary: '#556073', dim: '#677080', rest: '#838d9e', ink: '#3a5a8c', 'on-ink': '#ffffff' },
    dark: { bg: '#11141a', surface: '#191d25', hover: '#222732', active: '#2c3340', line: '#272d39', fg: '#e6e9ef', secondary: '#9ea7b6', dim: '#77808f', rest: '#6b7484', ink: '#85a0d6', 'on-ink': '#11141a' },
  },
}
export type Family = keyof typeof THEMES
export const FAMILIES = Object.keys(THEMES) as Family[]

/**
 * The same in every theme. The categories wear Second Brain's label colours
 * (`chips`), and when those four run out the same ones softened towards `bg`.
 */
const SHARED = {
  light: {
    blue: '#4a6596', ochre: '#b0672f', violet: '#77598c', rose: '#b0566c',
    'soft-blue': '#7f90b0', 'soft-ochre': '#c69268', 'soft-violet': '#9e88a9', 'soft-rose': '#c68692',
    raised: '#ffffff', shine: 'rgb(255 255 255 / 0.8)', danger: '#b3261e', shadow: '0 8px 24px rgb(20 16 12 / 0.12), 0 1px 3px rgb(20 16 12 / 0.08)',
  },
  dark: {
    blue: '#8da5d8', ochre: '#d6a066', violet: '#b096c8', rose: '#d98c9e',
    'soft-blue': '#69799c', 'soft-ochre': '#9c764d', 'soft-violet': '#826f91', 'soft-rose': '#9f6874',
    raised: 'rgb(255 255 255 / 0.16)', shine: 'rgb(255 255 255 / 0.12)', danger: '#f07567', shadow: '0 12px 28px rgb(0 0 0 / 0.5), 0 1px 3px rgb(0 0 0 / 0.35)',
  },
}

export const MODES = ['system', 'light', 'dark'] as const
export type Mode = (typeof MODES)[number]
export type Look = { family: Family; mode: Mode }

const STORED = 'pip:look'

export const savedLook = (): Look => {
  try {
    const { family, mode } = JSON.parse(localStorage.getItem(STORED) ?? '{}') as Partial<Look>
    return { family: FAMILIES.find((f) => f === family) ?? 'Washi', mode: MODES.find((m) => m === mode) ?? 'system' }
  } catch {
    return { family: 'Washi', mode: 'system' }
  }
}

const systemIsDark = matchMedia('(prefers-color-scheme: dark)')

const apply = ({ family, mode }: Look) => {
  const appearance = mode === 'system' ? (systemIsDark.matches ? 'dark' : 'light') : mode
  const root = document.documentElement.style
  root.colorScheme = appearance
  void pip.setAppearance(mode === 'system' ? null : mode === 'dark')
  for (const [name, value] of Object.entries({ ...THEMES[family][appearance], ...SHARED[appearance] })) root.setProperty(`--${name}`, value)
}

export const setLook = (look: Look) => {
  localStorage.setItem(STORED, JSON.stringify(look))
  apply(look)
}

/** Before the first paint, and again when macOS turns light or dark. */
export const startLook = () => {
  apply(savedLook())
  systemIsDark.addEventListener('change', () => apply(savedLook()))
}
