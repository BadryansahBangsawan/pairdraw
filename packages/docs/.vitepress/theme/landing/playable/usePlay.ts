import {
  computed,
  inject,
  provide,
  shallowRef,
  watch,
  type ComputedRef,
  type InjectionKey,
  type Ref,
  type ShallowRef
} from 'vue'

import { playCode, playStart, type PlayCode, type PlayKind, type PlayValues } from './play'

interface Play {
  kind: Readonly<Ref<PlayKind | null>>
  values: ShallowRef<PlayValues>
  code: ComputedRef<PlayCode>
}

const PLAY: InjectionKey<Play> = Symbol('play')

/** Shares the example of a page between its canvas in the text and its code beside it. */
export function providePlay(kind: Readonly<Ref<PlayKind | null>>): void {
  const values = shallowRef(playStart(kind.value ?? 'auto-layout'))
  watch(kind, (now) => (values.value = playStart(now ?? 'auto-layout')))
  provide(PLAY, {
    kind,
    values,
    code: computed(() => playCode(kind.value ?? 'auto-layout', values.value))
  })
}

export function usePlay(): Play {
  const play = inject(PLAY)
  if (!play) throw new Error('usePlay() needs the site layout around it')
  return play
}
