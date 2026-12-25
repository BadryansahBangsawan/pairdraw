import type { Vector } from '@pairdraw/scene-graph/primitives'

/** The colours a stop puts under the header, the tools, and its own words. */
export type StopTone = 'paper' | 'clay' | 'forest' | 'white' | 'night' | 'orange'

/** The tools of the dock, which work on every stop. */
export const TOOLS = ['move', 'box', 'text', 'colour', 'note'] as const
export type Tool = (typeof TOOLS)[number]

export interface Stop {
  id: 'draw' | 'rewind' | 'colour' | 'plug-in' | 'files' | 'get-it'
  /** Its corner on the map of the site, which is 1440 by 900 with stops of 240 by 150. */
  map: Vector
  tone: StopTone
  /** The tool in hand on arrival. */
  tool: Tool
}

/** The site is one canvas: six pieces of it, in the order the camera visits them. */
export const STOPS: readonly Stop[] = [
  { id: 'draw', map: { x: 70, y: 520 }, tone: 'paper', tool: 'box' },
  { id: 'rewind', map: { x: 330, y: 130 }, tone: 'clay', tool: 'move' },
  { id: 'colour', map: { x: 590, y: 470 }, tone: 'forest', tool: 'colour' },
  { id: 'plug-in', map: { x: 850, y: 110 }, tone: 'white', tool: 'move' },
  { id: 'files', map: { x: 1010, y: 500 }, tone: 'night', tool: 'note' },
  { id: 'get-it', map: { x: 1140, y: 150 }, tone: 'orange', tool: 'move' }
]

export const STOP_ON_MAP = { width: 240, height: 150 }

/** The way the camera takes, through the middle of every stop. */
export const ROUTE =
  'M190 595C230 330 330 205 450 205S600 560 710 545S860 200 970 185S1060 560 1130 575S1200 300 1260 225'

export function clampStop(index: number): number {
  return Math.min(Math.max(index, 0), STOPS.length - 1)
}

export function stopHash(index: number): string {
  return `#${STOPS[clampStop(index)].id}`
}

/** The stop an address names; the first when it names none. */
export function stopFromHash(hash: string): number {
  const name = hash.replace(/^#/, '')
  return Math.max(
    STOPS.findIndex((stop) => stop.id === name),
    0
  )
}
