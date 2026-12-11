/**
 * Writes the recording inputs of `twirlwind-rs` (`rust/parity/dom-css/twirl.ts`) as JSON lines on
 * stdout: hand-written cases per branch and error path, then fixed-seed random declarations of the
 * kind dom-css's HTML projection builds (`serializeStyle` joins `<property>: <value>` with `; `).
 *
 *     bun rust/parity/dom-css/twirl/build-inputs.ts > rust/twirlwind-rs/inputs.jsonl
 */
const rows: string[] = []
const op = (fn: 'twirl' | 'convert', css: string, options?: unknown) =>
  rows.push(JSON.stringify({ fn: 'runTwirlScript', args: [JSON.stringify({ fn, css, options })] }))

// ---- hand cases: every convert branch -------------------------------------------------------
const css = [
  // exact utilities and aliases
  'display: flex',
  'position: absolute',
  'visibility: hidden',
  'fill: currentColor',
  'stroke: transparent',
  'justify-content: space-between',
  'align-items: last baseline',
  'flex-direction: column-reverse',
  'flex-wrap: wrap-reverse',
  'flex: 1 1 0%',
  'width: 50%',
  'border-top-left-radius: 8px',
  'border-top-left-radius: 9999px',
  'border-radius: 0.375rem',
  // line-clamp, content, z-index
  'line-clamp: 2',
  '-webkit-line-clamp: 0',
  'line-clamp: none',
  'content: "hi"',
  "content: 'it\\'s'",
  'content: "a b"',
  'content: none',
  'z-index: -10',
  // numeric utilities
  'tab-size: 4',
  'zoom: 150%',
  'zoom: 1.5',
  'order: -2',
  'columns: 3',
  'column-count: 0',
  'aspect-ratio: 16 / 9',
  'aspect-ratio: 1 / 1',
  'aspect-ratio: 4 / 3',
  'grid-column-start: -1',
  'grid-row: 1 / -1',
  'grid-column: span 3 / span 3',
  'grid-template-columns: repeat(3, minmax(0, 1fr))',
  'flex-grow: 1',
  'flex-grow: 0',
  'flex-shrink: 1',
  'stroke-width: 2',
  'transition-duration: 200ms',
  'transition-delay: 1.5s',
  // border width and opacity
  'border-width: 1px',
  'border-width: 0',
  'border-top-width: 4px',
  'border-left-width: 8px',
  'border-bottom-width: 3px',
  'border-inline-start-width: 2px',
  'opacity: 0.5',
  'opacity: 50%',
  'opacity: 120%',
  // spacing
  'width: 0',
  'width: 0px',
  'width: 1rem',
  'width: 12.5rem',
  'width: 25%',
  'width: -16px',
  'width: 37px',
  'margin: 4px 8px',
  'padding: 12px',
  'gap: 16px',
  // colors
  'background-color: #ff0000',
  'background-color: #fafafa',
  'color: #ABCDEF',
  'color: rgb(0 0 0 / 50%)',
  'color: rgba(255, 0, 0, 0.5)',
  'color: oklch(62.3% 0.214 259.815)',
  'color: oklch(62.3% 0.214 259.815 / 40%)',
  'color: transparent',
  'color: inherit',
  'color: currentColor',
  'border-color: rgb(255 255 255)',
  'outline-color: #000000',
  'text-decoration-color: red',
  'caret-color: blue',
  'accent-color: #0000ff',
  // transforms
  'rotate: 45deg',
  'rotate: -1.5deg',
  'scale: 1.5',
  'scale: 150%',
  'scale: -0.5',
  'translate: 4px',
  'translate: 4px 4px',
  'translate: 4px 8px',
  'translate-x: -16px',
  'translate-y: 37px',
  'skew: 10deg',
  'transform: translateX(4px) rotate(45deg) scale(1.5)',
  'transform: rotate(45deg) translateX(4px)',
  'transform: skewX(10deg) skewY(5deg)',
  'transform: scaleX(1.2) scaleY(0.8)',
  // snap, filter, shadow
  'scroll-snap-type: both mandatory',
  'scroll-snap-type: inline proximity',
  'scroll-snap-type: none',
  'filter: blur(8px) brightness(120%)',
  'filter: blur(3px)',
  'filter: grayscale(100%) invert(50%) sepia(0%)',
  'filter: hue-rotate(90deg) opacity(0.5)',
  'filter: drop-shadow(0 1px 1px rgb(0 0 0 / 0.05))',
  'backdrop-filter: blur(8px) opacity(50%)',
  'box-shadow: 0 1px 2px 0 rgb(0 0 0 / 0.05)',
  'box-shadow: inset 0 2px 4px 0 rgb(0 0 0 / 0.05)',
  // gradients
  'background-image: linear-gradient(to right, red, blue)',
  'background-image: linear-gradient(to top left, #ff0000, rgb(0 0 255), transparent)',
  'background-image: linear-gradient(45deg, #fafafa, #000000)',
  'background: linear-gradient(to bottom, var(--brand), white)',
  // theme variables and var references
  'background-color: var(--color-mint-500)',
  'padding: var(--spacing-gutter)',
  'color: var(--brand-outline)',
  'color: var(--color-mint-500, #ff0000)',
  // arbitrary values and properties
  'width: 33.3vw',
  'scroll-behavior: smooth',
  'some-unknown: 3px',
  // important, shorthand families
  'width: 16px !important',
  'opacity: 50% ! important',
  'overflow: hidden auto',
  'place-items: center start',
  'place-content: space-between center',
  'inset-block: 4px 8px',
  'margin-inline: 4px 8px',
  'overscroll-behavior: contain none',
  'scroll-margin: 4px 8px',
  'list-style: inside url(icon.svg) disc',
  'outline: 2px dashed red',
  'text-decoration: underline wavy red 2px',
  'transition: opacity 200ms ease',
  'transition: all 1s',
  'transition: none',
  'border: 1px solid #000000',
  'border-top: 2px dashed red',
  'border-inline-start: 1px solid blue',
  'border-block: 4px solid green',
  'column-rule: 1px dotted red',
  'size: 16px 32px',
  'size: 16px',
  'font: italic 600 16px/1.5 Geist, sans-serif',
  'font: bold 2rem Inter',
  'font: 12px/1.2 "Helvetica Neue", sans-serif',
  'background: url(a.png) center / cover no-repeat fixed red',
  'background: #ff0000',
  // four-sided boxes and compression
  'padding-top: 12px; padding-right: 12px; padding-bottom: 12px; padding-left: 12px',
  'padding-top: 12px; padding-right: 8px; padding-bottom: 12px; padding-left: 8px',
  'padding-top: 12px; padding-right: 8px; padding-bottom: 4px; padding-left: 8px',
  'row-gap: 16px; column-gap: 16px',
  'row-gap: 16px; column-gap: 8px',
  'border-top-left-radius: 8px; border-top-right-radius: 8px; border-bottom-right-radius: 8px; border-bottom-left-radius: 8px',
  'border-top-left-radius: 8px; border-top-right-radius: 4px; border-bottom-right-radius: 8px; border-bottom-left-radius: 4px',
  'border-top-left-radius: 8px; border-top-right-radius: 4px; border-bottom-right-radius: 2px; border-bottom-left-radius: 2px',
  // empty and odd text
  '',
  '   ',
  ';;;',
  'width:',
  ': 4px',
  'width: calc(100% - 4px)',
  'width: 16px; width: 32px',
  'color: color(display-p3 1 0 0)',
  'margin: var(--m)',
  'font-family: Geist, sans-serif',
  'font-size: 16px',
  'line-height: 1.5',
  'letter-spacing: 0.05em',
  'font-weight: 600',
  'text-align: center',
  'box-sizing: border-box',
  'object-fit: cover',
  'white-space: nowrap',
  'cursor: pointer',
  'pointer-events: none',
  'user-select: none',
  'overflow-x: auto',
  'inset: 0 auto auto 0',
  'transform: translateY(-50%) translateX(50%)',
  'filter: contrast(75%)',
  'backdrop-filter: saturate(180%)',
  'background: linear-gradient(180deg, transparent, black)',
  'clip-path: inset(4px)',
  'grid-template-rows: repeat(2, minmax(0, 1fr))',
  'aspect-ratio: 0 / 1',
  'content: "\\2014"',
  'color: var(--unknown)',
  'width: -0px',
  'opacity: 0',
  'scale: 0',
  'translate: 0 0',
  'padding: 0 0 0 0',
  'margin: 1px 1px 2px 2px'
]
for (const text of css) op('twirl', text)

// ---- options branches -----------------------------------------------------------------------
const spaced = 'padding-top: 12px; padding-right: 12px; padding-bottom: 12px; padding-left: 12px'
op('twirl', spaced, { compression: 'none' })
op('twirl', 'width: 16px; height: 32px', { sort: 'input' })
op('twirl', 'background-color: #ff0000', { colorMatch: 'none' })
op('twirl', 'width: 12.5rem', { numericMultipliers: 'all' })
op('twirl', 'width: 12.5rem', { numericMultipliers: 'integer' })
op('twirl', 'scroll-behavior: smooth', { allowArbitraryProperties: false })
op('twirl', 'width: 33.3vw', { allowArbitraryValues: false })
op('twirl', 'background-color: #ff0000', { theme: { colors: { brand: '#ff0000' } } })
op('twirl', 'background-color: var(--color-mint-500)', { theme: { variables: ['--color-mint-500'] } })
op('twirl', 'background-color: var(--color-mint-500)', { theme: { variables: [] } })
op('convert', 'width: 16px; scroll-behavior: smooth')
op('convert', 'background-color: #ff0000')
op('convert', 'padding: 4px')

// ---- option and script errors ---------------------------------------------------------------
const badOptions: unknown[] = [null, 4, 'x', [], { theme: 4 }, { theme: { colors: [] } }, { theme: { colors: { a: 4 } } }, { theme: { variables: 'x' } }, { theme: { variables: [4] } }, { compression: 'full' }, { sort: 'given' }, { colorMatch: 'loose' }, { numericMultipliers: 'some' }, { allowArbitraryValues: 'yes' }, { allowArbitraryProperties: 1 }]
for (const options of badOptions) op('twirl', 'width: 16px', options)
for (const script of ['[]', '"x"', 'null', '4', '{}', '{"fn":"twirl"}', '{"fn":"twirl","css":4}', '{"fn":"other","css":""}', '{"fn":"convert","css":"width:1px"}']) {
  rows.push(JSON.stringify({ fn: 'runTwirlScript', args: [script] }))
}

// ---- fixed-seed random style objects (mulberry32) -------------------------------------------
let seed = 0x51ed270b
function random(): number {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
const chance = (p: number) => random() < p
const PROPERTIES = [
  'display', 'position', 'width', 'height', 'min-width', 'max-width', 'padding', 'padding-top',
  'margin', 'margin-left', 'gap', 'row-gap', 'column-gap', 'background-color', 'color',
  'border-color', 'border-top-width', 'border-width', 'border-radius', 'border-top-left-radius',
  'opacity', 'box-shadow', 'transform', 'rotate', 'scale', 'translate', 'filter', 'background-image',
  'font-size', 'font-weight', 'font-family', 'line-height', 'letter-spacing', 'text-align',
  'overflow', 'z-index', 'aspect-ratio', 'grid-column', 'flex-grow', 'transition',
  'transition-duration', 'content', 'inset', 'outline', 'text-decoration', 'scroll-snap-type'
]
const COLORS = ['#ff0000', '#000000', '#ffffff', '#fafafa', 'rgb(0 0 0 / 0.1)', 'oklch(62.3% 0.214 259.815)', 'transparent', 'currentColor', 'var(--brand)', 'var(--color-mint-500)']
const LENGTHS = ['0', '1px', '2px', '4px', '8px', '12px', '16px', '32px', '100%', '50%', '1rem', '0.25rem', '12.5rem', '33.3vw', 'auto', '-4px']
const VALUES: Record<string, readonly string[]> = {
  display: ['block', 'inline', 'flex', 'grid', 'contents', 'none'],
  position: ['static', 'relative', 'absolute', 'fixed', 'sticky'],
  'background-color': COLORS,
  color: COLORS,
  'border-color': COLORS,
  rotate: ['0deg', '45deg', '-90deg', '1.5deg'],
  scale: ['1', '1.5', '150%', '-0.5'],
  translate: ['4px', '4px 8px', '-16px'],
  opacity: ['0', '0.5', '50%', '100%'],
  'z-index': ['-1', '0', '10'],
  'flex-grow': ['0', '1'],
  'font-weight': ['400', '600', 'bold'],
  'font-size': ['12px', '16px', '32px'],
  'text-align': ['left', 'center', 'right'],
  overflow: ['hidden', 'auto', 'hidden auto', 'scroll'],
  'aspect-ratio': ['1 / 1', '16 / 9', '4 / 3'],
  'grid-column': ['1 / -1', 'span 2 / span 2'],
  content: ['"hi"', "'a'", 'none'],
  'scroll-snap-type': ['both mandatory', 'x proximity', 'none'],
  filter: ['blur(8px)', 'blur(3px) brightness(120%)', 'grayscale(100%)'],
  transform: ['translateX(4px) rotate(45deg)', 'rotate(45deg) translateX(4px)', 'scale(1.5)'],
  'transition-duration': ['200ms', '1.5s'],
  'transition': ['opacity 200ms ease', 'all 1s', 'none'],
  outline: ['2px dashed red', 'none'],
  'text-decoration': ['underline', 'line-through wavy red'],
  'box-shadow': ['0 1px 2px 0 rgb(0 0 0 / 0.05)', 'inset 0 2px 4px 0 rgb(0 0 0 / 0.05)'],
  'background-image': ['linear-gradient(to right, red, blue)', 'linear-gradient(45deg, #fafafa, #000000)'],
  'font-family': ['Geist, sans-serif', '"Helvetica Neue", sans-serif'],
  'line-height': ['1', '1.5', '24px'],
  'letter-spacing': ['0.05em', '-1px'],
  'border-radius': ['4px', '8px', '50%', '9999px']
}
const one = (property: string): string => {
  const pool = VALUES[property] ?? LENGTHS
  return `${property}: ${pick(pool)}`
}
for (let i = 0; i < 300; i++) {
  const count = 1 + Math.floor(random() * 4)
  const parts: string[] = []
  for (let at = 0; at < count; at++) parts.push(one(pick(PROPERTIES)))
  if (chance(0.1)) parts[0] = `${parts[0]} !important`
  if (chance(0.15)) parts.push('scroll-behavior: smooth')
  op(chance(0.2) ? 'convert' : 'twirl', parts.join('; '), chance(0.2) ? { compression: chance(0.5) ? 'none' : 'safe' } : undefined)
}
for (const row of rows) console.log(row)
