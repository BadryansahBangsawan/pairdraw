import type { Role, Swatch } from '#docs/theme/landing/demo/palette'
import type { Platform } from '#docs/theme/landing/download/releases'

/** A question pinned to the canvas, and the answer it opens to. */
export interface NoteMessages {
  question: string
  answer: string
}

/**
 * Everything the landing and the download page say. English (`en.ts`) is the source; every
 * other catalog is typed against this interface, so a missing or extra string fails
 * type-checking. Words in braces are replaced by the page.
 */
export interface LandingMessages {
  /** The stops' short names, on the map and in the phone's menu. */
  stops: [string, string, string, string, string, string]
  /** Accessible name of the small map. */
  map: string
  dock: {
    /** Accessible name of the row of tools. */
    label: string
    move: string
    box: string
    text: string
    colour: string
    note: string
    previous: string
    next: string
    /** What a new text, and a new note, ask for. */
    writeText: string
    writeNote: string
    remove: string
  }
  /** Accessible name of the row of agents. */
  agents: string
  draw: {
    title: string
    lede: string
    /** Says that no real agent works in the page. */
    scripted: string
    /** The button that draws a box without dragging. */
    draw: string
    /** What the agent's pointer says: before, while, and after it draws. */
    idea: string
    drawing: string
    done: string
    you: string
    take: string
    again: string
    failed: string
  }
  rewind: {
    title: string
    /** What the agent added in each of its four steps. */
    steps: [string, string, string, string]
    /** `{step}`, `{total}` and `{name}` are replaced. */
    at: string
    /** The same without the name, where the name stands beside it. */
    count: string
    /** Accessible name of the knob. */
    knob: string
  }
  colour: {
    title: string
    lede: string
    names: Record<Swatch, string>
    /** Names the choice of where a colour goes; `{colour}` is replaced. */
    where: string
    roles: Record<Role, string>
    /** `{colour}` and `{role}` are replaced. */
    changed: string
    /** `{colour}` and `{ratio}` are replaced. */
    refused: string
  }
  plug: {
    title: string
    /** Accessible name of the plug at the end of the cable. */
    cable: string
    /** `{file}` is replaced. */
    file: string
    copy: string
    copied: string
    connected: string
  }
  files: {
    title: string
    lede: string
    /** The button that opens the file picker. */
    pick: string
    /** Under the button, while files cannot be opened in the page. */
    notYet: string
    getApp: string
    notes: [NoteMessages, NoteMessages, NoteMessages, NoteMessages, NoteMessages]
  }
  get: {
    title: string
    action: string
    /** What the visitor's system needs; `any` when the browser does not say which it is. */
    needs: Record<Platform | 'any', string>
    bend: string
    /** Accessible name of the logo's handle. */
    handle: string
    /** On a phone, which cannot run the app. */
    send: string
    sent: string
  }
  footer: {
    label: string
    privacy: string
    changelog: string
    licence: string
    language: string
  }
  download: {
    title: string
    /** `{version}` is replaced. */
    lede: string
    needs: Record<Platform, string>
    /** The visitor's own system, by its name; `{platform}` is replaced. */
    yours: string
    arch: Record<'appleSilicon' | 'intel' | 'x64' | 'arm', string>
    /** `{file}` and `{platform}` are replaced. */
    get: string
    /** A system without a file in the release. */
    fromSource: string
    beta: string
    /** There is no beta newer than the stable release. */
    noBeta: string
    /** The beta's caveat. */
    betaNote: string
    notes: string
    checksums: string
    allFiles: string
    unavailable: string
    onGitHub: string
    phone: {
      title: string
      send: string
      share: string
      copy: string
      copied: string
    }
  }
}
