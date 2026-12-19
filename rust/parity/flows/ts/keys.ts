/**
 * GPUI Kit keystroke spelling to Playwright keyboard input.
 *
 * `secondary` is ⌘ on macOS and Ctrl elsewhere, which Playwright spells `ControlOrMeta`.
 * Punctuation is named by physical key (`equal`, `minus`, ...) as GPUI names it; `plus` is
 * Shift+Equal.
 */

const MODIFIER_NAMES: Record<string, string> = {
  secondary: 'ControlOrMeta',
  ctrl: 'Control',
  control: 'Control',
  shift: 'Shift',
  alt: 'Alt'
}

const KEY_NAMES: Record<string, string> = {
  space: 'Space',
  escape: 'Escape',
  enter: 'Enter',
  return: 'Enter',
  tab: 'Tab',
  backspace: 'Backspace',
  delete: 'Delete',
  insert: 'Insert',
  home: 'Home',
  end: 'End',
  pageup: 'PageUp',
  pagedown: 'PageDown',
  up: 'ArrowUp',
  down: 'ArrowDown',
  left: 'ArrowLeft',
  right: 'ArrowRight',
  equal: 'Equal',
  minus: 'Minus',
  comma: 'Comma',
  period: 'Period',
  slash: 'Slash',
  backslash: 'Backslash',
  bracketleft: 'BracketLeft',
  bracketright: 'BracketRight',
  semicolon: 'Semicolon',
  quote: 'Quote',
  grave: 'Backquote'
}

const MODIFIER_ORDER = ['ControlOrMeta', 'Control', 'Alt', 'Shift']

/** A modifier name held during a pointer action, as Playwright names it. */
export function playwrightModifier(modifier: 'shift' | 'alt' | 'ctrl' | 'secondary' | 'space'): string {
  if (modifier === 'space') return 'Space'
  return MODIFIER_NAMES[modifier]
}

/** Translates `secondary-shift-z` to `ControlOrMeta+Shift+z`. */
export function toPlaywrightKey(spelling: string): string {
  const parts = spelling.split('-')
  const modifiers = new Set<string>()
  let key = ''
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i]
    if (part === '') {
      // A trailing empty segment is a literal minus, as in `secondary--`.
      key = 'Minus'
      continue
    }
    if (part in MODIFIER_NAMES && i < parts.length - 1) {
      modifiers.add(MODIFIER_NAMES[part])
      continue
    }
    if (i !== parts.length - 1) {
      throw new Error(`Unknown key modifier or key in "${spelling}": "${part}"`)
    }
    key = translateKeyName(part, spelling, modifiers)
  }
  if (!key) throw new Error(`No key in "${spelling}"`)
  const ordered = MODIFIER_ORDER.filter((m) => modifiers.has(m))
  if (ordered.includes('ControlOrMeta') && ordered.includes('Control')) {
    throw new Error(`"${spelling}" names both secondary and ctrl`)
  }
  return [...ordered, key].join('+')
}

/**
 * Translates a tinykeys binding from `editorCommandMetadata` (`$mod+Shift+KeyZ`) to Playwright
 * (`ControlOrMeta+Shift+z`), so a `command` step presses the keys the app itself binds.
 */
export function tinykeysToPlaywright(binding: string): string {
  const modifiers = new Set<string>()
  let key = ''
  for (const token of binding.split('+')) {
    if (token === '$mod') modifiers.add('ControlOrMeta')
    else if (token === 'Control') modifiers.add('Control')
    else if (token === 'Meta' || token === 'Cmd') modifiers.add('Meta')
    else if (token === 'Alt' || token === 'Option') modifiers.add('Alt')
    else if (token === 'Shift') modifiers.add('Shift')
    else if (/^Key[A-Z]$/.test(token)) key = token.slice(3).toLowerCase()
    else if (/^Digit[0-9]$/.test(token)) key = token.slice(5)
    else if (token === 'Space') key = 'Space'
    else key = token
  }
  if (!key) throw new Error(`No key in command binding "${binding}"`)
  return [...MODIFIER_ORDER.filter((m) => modifiers.has(m)), key].join('+')
}

function translateKeyName(part: string, spelling: string, modifiers: Set<string>): string {
  if (part === 'plus') {
    modifiers.add('Shift')
    return 'Equal'
  }
  if (/^[a-z0-9]$/i.test(part)) return part
  const named = KEY_NAMES[part]
  if (named) return named
  throw new Error(`Unknown key "${part}" in "${spelling}"`)
}
