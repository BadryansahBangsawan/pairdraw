/** The colours of the coffee shop in the demos that a visitor can change. */
export const ROLES = ['main', 'button', 'paper'] as const
export type Role = (typeof ROLES)[number]
export type Palette = Record<Role, string>

export const BRAND: Palette = { main: '#1F3D2E', button: '#C98A4B', paper: '#F6EFE2' }

/** Text colours, which stay: a colour that hides them is against the rules. */
export const INK = '#22201C'
export const SOFT = '#6A6458'

export const SWATCHES = {
  cream: '#F6EFE2',
  caramel: '#C98A4B',
  lamp: '#FFC94D',
  matcha: '#7E9B4E',
  night: '#2B2A6B',
  chili: '#D9482B',
  sky: '#3186FF',
  sand: '#F0C987'
} as const
export type Swatch = keyof typeof SWATCHES

/** Text this small needs at least this contrast (WCAG 2.2, 1.4.3). */
export const READABLE = 4.5

function luminance(hex: string): number {
  const channel = (at: number): number => {
    const value = Number.parseInt(hex.slice(at, at + 2), 16) / 255
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

export function contrast(a: string, b: string): number {
  const [low, high] = [luminance(a), luminance(b)].toSorted((x, y) => x - y)
  return (high + 0.05) / (low + 0.05)
}

/** Every pair of text and ground a role takes part in. */
function pairs(palette: Palette, role: Role): [string, string][] {
  if (role === 'button') return [[INK, palette.button]]
  if (role === 'main') return [[palette.paper, palette.main]]
  return [
    [INK, palette.paper],
    [SOFT, palette.paper],
    [palette.main, palette.paper]
  ]
}

export type Verdict = { ok: true; palette: Palette } | { ok: false; ratio: number }

/** Puts a colour in a role, unless some text there could no longer be read. */
export function tryPaint(palette: Palette, role: Role, hex: string): Verdict {
  const next = { ...palette, [role]: hex }
  const ratio = Math.min(...pairs(next, role).map(([text, ground]) => contrast(text, ground)))
  return ratio >= READABLE ? { ok: true, palette: next } : { ok: false, ratio }
}

/** The custom properties a demo's parts take their colours from. */
export function paletteStyle(palette: Palette): Record<string, string> {
  return {
    '--demo-main': palette.main,
    '--demo-button': palette.button,
    '--demo-paper': palette.paper
  }
}
