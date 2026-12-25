/**
 * The examples in the docs that can be played with: a drawing with one choice and one number.
 * What it looks like is `PlayCanvas.vue`; this says the same in CSS, JSX, and words.
 */
export const PLAYS = {
  'auto-layout': { choices: ['row', 'column', 'wrap'], min: 0, max: 72, start: 36, unit: 'px' },
  shapes: { choices: ['rectangle', 'ellipse'], min: 0, max: 80, start: 24, unit: 'px' },
  text: { choices: ['left', 'center', 'right'], min: 14, max: 64, start: 40, unit: 'px' }
} as const
export type PlayKind = keyof typeof PLAYS

/** Whether a page's `play` names an example. */
export function isPlayKind(value: unknown): value is PlayKind {
  return typeof value === 'string' && value in PLAYS
}

export interface PlayValues {
  choice: string
  value: number
}

export function playStart(kind: PlayKind): PlayValues {
  return { choice: PLAYS[kind].choices[0], value: PLAYS[kind].start }
}

/** A line of code; `live` marks the one the number changes. */
export interface CodeLine {
  text: string
  live?: boolean
}

function layoutLines({ choice, value }: PlayValues): { css: CodeLine[]; jsx: CodeLine[] } {
  const direction = choice === 'column' ? 'column' : 'row'
  const wraps = choice === 'wrap'
  return {
    css: [
      { text: 'display: flex;' },
      { text: `flex-direction: ${direction};` },
      ...(wraps ? [{ text: 'flex-wrap: wrap;' }] : []),
      { text: `gap: ${value}px;`, live: true },
      { text: 'padding: 24px;' }
    ],
    jsx: [
      { text: '<Frame' },
      { text: `  flex="${choice === 'column' ? 'col' : 'row'}"` },
      ...(wraps ? [{ text: '  wrap' }] : []),
      { text: `  gap={${value}}`, live: true },
      { text: '  p={24}' },
      { text: '>' }
    ]
  }
}

function shapeLines({ choice, value }: PlayValues): { css: CodeLine[]; jsx: CodeLine[] } {
  const round = choice === 'ellipse'
  return {
    css: [
      { text: 'width: 240px;' },
      { text: 'height: 180px;' },
      { text: `border-radius: ${round ? '50%' : `${value}px`};`, live: true }
    ],
    jsx: round
      ? [{ text: '<Ellipse' }, { text: '  w={240}' }, { text: '  h={180}' }, { text: '/>' }]
      : [
          { text: '<Rectangle' },
          { text: '  w={240}' },
          { text: '  h={180}' },
          { text: `  rounded={${value}}`, live: true },
          { text: '/>' }
        ]
  }
}

function textLines({ choice, value }: PlayValues): { css: CodeLine[]; jsx: CodeLine[] } {
  return {
    css: [
      { text: `font-size: ${value}px;`, live: true },
      { text: 'font-weight: 700;' },
      { text: `text-align: ${choice};` }
    ],
    jsx: [
      { text: '<Text' },
      { text: `  size={${value}}`, live: true },
      { text: '  weight={700}' },
      { text: `  textAlign="${choice}"` },
      { text: '>' }
    ]
  }
}

const LINES = { 'auto-layout': layoutLines, shapes: shapeLines, text: textLines }

export interface PlayCode {
  css: CodeLine[]
  jsx: CodeLine[]
  /** The sentence for an agent, from the language's sentence for each choice. */
  ask: (sentences: Readonly<Record<string, string>>) => string
}

export function playCode(kind: PlayKind, values: PlayValues): PlayCode {
  return {
    ...LINES[kind](values),
    ask: (sentences) => (sentences[values.choice] ?? '').replace('{value}', String(values.value))
  }
}
