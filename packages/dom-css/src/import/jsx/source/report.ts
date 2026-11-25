import type { DesignNode } from '#dom-css/types'

/** Pasted source that a reader cannot turn into layers. */
export class CodeSourceError extends Error {
  constructor(message: string) {
    super(message)
    this.name = 'CodeSourceError'
  }
}

/** What a paste could not keep, so the caller can tell the user in one toast. */
export interface CodeReport {
  /** Expressions rendered as their own source text. */
  placeholders: number
  /** Components with no definition in the paste, drawn as frames under their name. */
  componentsAsFrames: number
  /** Attributes an element has no layer property for, and props no component could take. */
  droppedProps: number
  /** Branches and values read from one possibility rather than known exactly. */
  approximations: number
  /** Images whose source a paste cannot load, drawn at their box size. */
  imagesAsPlaceholders: number
}

export interface CodeTree {
  children: DesignNode[]
  report: CodeReport
}

export function emptyReport(): CodeReport {
  return {
    placeholders: 0,
    componentsAsFrames: 0,
    droppedProps: 0,
    approximations: 0,
    imagesAsPlaceholders: 0
  }
}
