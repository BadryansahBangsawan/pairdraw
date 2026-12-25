import { useEventListener, useMediaQuery, usePreferredReducedMotion } from '@vueuse/core'
import {
  computed,
  inject,
  onMounted,
  onUnmounted,
  provide,
  shallowRef,
  watch,
  type InjectionKey,
  type Ref,
  type ShallowRef
} from 'vue'

import type { AgentId } from '../agents/agents'
import type { Swatch } from '../demo/palette'
import { liveTone } from '../site/useSite'
import {
  cameraTransform,
  flight,
  nearestStop,
  restCamera,
  settle,
  type Camera,
  type View
} from './camera'
import { clampStop, stopFromHash, stopHash, STOPS, type Tool } from './stops'
import { createWheelStepper } from './wheel'
import { stageScale, TOUR_WINDOW } from './window'

export interface Tour {
  /** Whether the stops lie on one canvas under a camera, or below each other. */
  onCanvas: Readonly<Ref<boolean>>
  /** The stop in view, by its place in `STOPS`. */
  at: Readonly<ShallowRef<number>>
  flying: Readonly<ShallowRef<boolean>>
  /** Window pixels per pixel of a stage. */
  scale: Readonly<ShallowRef<number>>
  still: Readonly<Ref<boolean>>
  tool: ShallowRef<Tool>
  swatch: ShallowRef<Swatch>
  agent: ShallowRef<AgentId>
  go: (stop: number) => void
  /** Follows a pointer that drags the canvas itself. */
  pan: (event: PointerEvent) => void
}

const TOUR: InjectionKey<Tour> = Symbol('tour')

export function useTour(): Tour {
  const tour = inject(TOUR)
  if (!tour) throw new Error('useTour() needs the landing around it')
  return tour
}

/** Milliseconds of a flight to the next stop, and of a longer one. */
const NEXT_MS = 950
const FAR_MS = 1350
const SETTLE_MS = 520
/** Keys on these belong to the control, not to the camera. */
const OWN_KEYS =
  'input, textarea, select, dialog, [contenteditable], [role="slider"], [role="radiogroup"], [data-own-keys]'

const STEP_KEYS: Readonly<Record<string, number>> = {
  ArrowDown: 1,
  ArrowRight: 1,
  PageDown: 1,
  ArrowUp: -1,
  ArrowLeft: -1,
  PageUp: -1
}

/** Drives the landing: the camera, the address, the wheel, the keys, and the tool in hand. */
export function provideTour(
  viewport: Readonly<ShallowRef<HTMLElement | null>>,
  canvas: Readonly<ShallowRef<HTMLElement | null>>
): Tour {
  const fits = useMediaQuery(TOUR_WINDOW)
  const mounted = shallowRef(false)
  const onCanvas = computed(() => mounted.value && fits.value)
  const motion = usePreferredReducedMotion()
  const still = computed(() => motion.value === 'reduce')
  const at = shallowRef(0)
  const flying = shallowRef(false)
  const scale = shallowRef(1)
  const tool = shallowRef<Tool>(STOPS[0].tool)

  let view: View = { width: 1440, height: 900 }
  let camera: Camera = restCamera(0, view)
  let frame = 0

  function show(next: Camera): void {
    camera = next
    if (canvas.value) canvas.value.style.transform = cameraTransform(next, view)
  }

  function play(milliseconds: number, path: (t: number) => Camera): void {
    cancelAnimationFrame(frame)
    if (still.value) {
      show(path(1))
      flying.value = false
      return
    }
    flying.value = true
    let start: number | null = null
    const step = (now: number): void => {
      start ??= now
      const t = Math.min((now - start) / milliseconds, 1)
      show(path(t))
      if (t < 1) frame = requestAnimationFrame(step)
      else flying.value = false
    }
    frame = requestAnimationFrame(step)
  }

  /** Whether the camera rests on the stop it is at, so a drawn route can start there. */
  function rests(): boolean {
    const rest = restCamera(at.value, view)
    return Math.abs(rest.x - camera.x) < 1 && Math.abs(rest.y - camera.y) < 1 && camera.zoom === 1
  }

  function arrive(stop: number): void {
    at.value = stop
    tool.value = STOPS[stop].tool
    liveTone.value = STOPS[stop].tone
  }

  function fly(stop: number): void {
    const from = at.value
    const start = camera
    const straight = rests()
    arrive(stop)
    if (straight && stop !== from) {
      play(Math.abs(stop - from) === 1 ? NEXT_MS : FAR_MS, (t) => flight(from, stop, t, view))
    } else play(SETTLE_MS, (t) => settle(start, stop, t, view))
  }

  function scrollTo(stop: number): void {
    document
      .getElementById(STOPS[stop].id)
      ?.scrollIntoView({ behavior: still.value ? 'instant' : 'smooth' })
  }

  function go(next: number): void {
    const stop = clampStop(next)
    if (!onCanvas.value) {
      scrollTo(stop)
      return
    }
    if (stop === at.value) return
    // VitePress takes an entry without a state for one of its own and would load the page again.
    window.history.pushState({ scrollPosition: 0 }, '', stopHash(stop))
    fly(stop)
  }

  function pan(event: PointerEvent): void {
    if (!onCanvas.value || !viewport.value) return
    cancelAnimationFrame(frame)
    const start = { x: event.clientX, y: event.clientY, camera }
    const { pointerId } = event
    let last = { x: event.clientX, y: event.clientY, at: event.timeStamp }
    let speed = { x: 0, y: 0 }
    const stop = new AbortController()
    const options = { signal: stop.signal }
    viewport.value.dataset.panning = ''
    window.addEventListener(
      'pointermove',
      (move) => {
        if (move.pointerId !== pointerId) return
        const passed = Math.max(move.timeStamp - last.at, 1)
        speed = { x: (move.clientX - last.x) / passed, y: (move.clientY - last.y) / passed }
        last = { x: move.clientX, y: move.clientY, at: move.timeStamp }
        show({
          ...start.camera,
          x: start.camera.x - (move.clientX - start.x) / start.camera.zoom,
          y: start.camera.y - (move.clientY - start.y) / start.camera.zoom
        })
      },
      options
    )
    const release = (): void => {
      stop.abort()
      delete viewport.value?.dataset.panning
      // A flick carries on for a moment, so it reaches the stop it points at.
      const thrown = { ...camera, x: camera.x - speed.x * 420, y: camera.y - speed.y * 420 }
      const nearest = nearestStop(thrown, view)
      if (nearest === at.value) {
        const from = camera
        play(SETTLE_MS, (t) => settle(from, nearest, t, view))
      } else go(nearest)
    }
    window.addEventListener('pointerup', release, options)
    window.addEventListener('pointercancel', release, options)
  }

  function measure(): void {
    view = { width: window.innerWidth, height: window.innerHeight }
    scale.value = onCanvas.value ? stageScale(view.width, view.height) : 1
    const root = document.documentElement
    root.classList.toggle('tour', onCanvas.value)
    if (onCanvas.value) {
      root.style.setProperty('--s', String(scale.value))
      cancelAnimationFrame(frame)
      flying.value = false
      show(restCamera(at.value, view))
    } else {
      root.style.removeProperty('--s')
      if (canvas.value) canvas.value.style.transform = ''
    }
  }

  onMounted(() => {
    arrive(stopFromHash(window.location.hash))
    mounted.value = true
    measure()
    // The browser looked for the stop before the page had its height.
    const linked = window.location.hash && document.getElementById(STOPS[at.value].id)
    if (!onCanvas.value && linked) requestAnimationFrame(() => linked.scrollIntoView())
  })
  watch(onCanvas, (now, before) => {
    measure()
    if (before && !now) document.getElementById(STOPS[at.value].id)?.scrollIntoView()
  })
  useEventListener('resize', measure)

  const step = createWheelStepper()
  useEventListener(
    viewport,
    'wheel',
    (event: WheelEvent) => {
      if (!onCanvas.value || event.ctrlKey) return
      event.preventDefault()
      const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 32 : 1
      const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY
      const way = step(delta * lines, event.timeStamp)
      if (way !== 0 && !flying.value) go(at.value + way)
    },
    { passive: false }
  )

  useEventListener('keydown', (event: KeyboardEvent) => {
    if (!onCanvas.value || event.defaultPrevented) return
    if (event.metaKey || event.ctrlKey || event.altKey) return
    if (event.target instanceof Element && event.target.closest(OWN_KEYS)) return
    const way = STEP_KEYS[event.key]
    if (event.key === 'Home') go(0)
    else if (event.key === 'End') go(STOPS.length - 1)
    else if (way) go(at.value + way)
    else return
    event.preventDefault()
  })

  useEventListener('popstate', () => {
    const stop = stopFromHash(window.location.hash)
    if (onCanvas.value && stop !== at.value) fly(stop)
  })
  // Links to a stop, such as those of the phone's menu, and addresses typed by hand.
  useEventListener('hashchange', () => {
    const stop = stopFromHash(window.location.hash)
    if (onCanvas.value && stop !== at.value) fly(stop)
  })

  // Tabbing into another stop brings the camera along.
  useEventListener(viewport, 'focusin', (event: FocusEvent) => {
    if (!onCanvas.value || !(event.target instanceof Element)) return
    const section = event.target.closest('section[data-stop]')
    const stop = section instanceof HTMLElement ? Number(section.dataset.stop) : at.value
    if (stop !== at.value) go(stop)
  })

  // Below each other, the address and the header follow the stop that fills the window.
  let seen: IntersectionObserver | null = null
  onMounted(() => {
    seen = new IntersectionObserver(
      (entries) => {
        if (onCanvas.value) return
        for (const { target, isIntersecting } of entries) {
          if (!isIntersecting || !(target instanceof HTMLElement)) continue
          const stop = Number(target.dataset.stop)
          if (stop === at.value) continue
          arrive(stop)
          window.history.replaceState(window.history.state, '', stopHash(stop))
        }
      },
      { rootMargin: '-45% 0px -54% 0px' }
    )
    for (const { id } of STOPS) {
      const section = document.getElementById(id)
      if (section) seen.observe(section)
    }
  })

  onUnmounted(() => {
    cancelAnimationFrame(frame)
    seen?.disconnect()
    liveTone.value = null
    document.documentElement.classList.remove('tour')
    document.documentElement.style.removeProperty('--s')
  })

  const tour: Tour = {
    onCanvas,
    at,
    flying,
    scale,
    still,
    tool,
    swatch: shallowRef('caramel'),
    agent: shallowRef('claude'),
    go,
    pan
  }
  provide(TOUR, tour)
  return tour
}
