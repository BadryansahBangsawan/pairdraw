/** A stop is drawn on a stage of this size and scaled to the window. */
export const STAGE = { width: 1440, height: 900 }

/** The windows the canvas with its camera fits in; smaller ones get the stops below each other. */
export const TOUR_WINDOW = '(min-width: 960px) and (min-height: 540px)'

export function stageScale(width: number, height: number): number {
  return Math.min(width / STAGE.width, height / STAGE.height)
}

/**
 * Runs in the head of the landing before anything is painted, so a large window never shows the
 * stops below each other first. It does what `useTour` does when it starts; keep the two alike.
 */
export function tourBootScript(places: readonly { id: string; x: number; y: number }[]): string {
  const at = JSON.stringify(Object.fromEntries(places.map(({ id, x, y }) => [id, [x, y]])))
  return [
    `if(matchMedia(${JSON.stringify(TOUR_WINDOW)}).matches){`,
    `var d=document.documentElement,p=${at},a=p[location.hash.slice(1)]||p.${places[0].id};`,
    `d.classList.add('tour');`,
    `d.style.setProperty('--s',Math.min(innerWidth/${STAGE.width},innerHeight/${STAGE.height}));`,
    `d.style.setProperty('--at-x',a[0]);d.style.setProperty('--at-y',a[1])}`
  ].join('')
}
