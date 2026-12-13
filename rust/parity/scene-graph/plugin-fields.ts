/**
 * Parity driver for the agent-note model and the script schema
 * (`packages/scene-graph/src/agent-notes/`, `packages/scene-graph/src/script/schema.ts`): the
 * values the plugin-data table validates and the model helpers around them.
 */
import * as v from 'valibot'

import {
  agentNotesFromDraft,
  clampAgentNote,
  readAgentNotes,
  withAgentNotes
} from '../../../packages/scene-graph/src/agent-notes/model.ts'
import {
  resolveScriptInputs,
  scriptInputAccepts,
  scriptNodeSchema,
  type ScriptInputKind,
  type ScriptInputValue
} from '../../../packages/scene-graph/src/script/schema.ts'

type Entry = { pluginId: string; key: string; value: string }
type Draft = { context?: string; prompt?: string }

/** `readAgentNotes({ pluginData })`, with null for absent or unreadable notes. */
export function readAgentNotesOf(pluginData: Entry[] | undefined): unknown {
  return readAgentNotes({ pluginData: pluginData as never }) ?? null
}

/** `clampAgentNote(text)`. */
export function clampAgentNoteText(text: string): string {
  return clampAgentNote(text)
}

/** `agentNotesFromDraft(draft)`, with null for an all-blank draft. */
export function agentNotesFromDraftOf(draft: Draft): unknown {
  return agentNotesFromDraft(draft)
}

/** `withAgentNotes({ pluginData }, draft)`. */
export function withAgentNotesOf(pluginData: Entry[], draft: Draft | null): unknown {
  return withAgentNotes({ pluginData: pluginData as never }, draft)
}

/** `v.safeParse(scriptNodeSchema, value)` without the issues the port does not carry. */
export function parseScriptNode(value: unknown): unknown {
  const parsed = v.safeParse(scriptNodeSchema, value)
  return parsed.success ? { success: true, output: parsed.output } : { success: false }
}

/** `resolveScriptInputs(data, (id) => table.get(id))`. */
export function resolveScriptInputsWith(
  data: { inputs?: Record<string, ScriptInputValue>; bindings?: Record<string, string> },
  table: Array<[string, ScriptInputValue]>
): unknown {
  const values = new Map(table)
  return resolveScriptInputs(data, (id) => values.get(id))
}

/** `scriptInputAccepts(kind, value)`. */
export function scriptInputAcceptsKind(kind: ScriptInputKind, value: unknown): boolean {
  return scriptInputAccepts(kind, value as ScriptInputValue)
}
