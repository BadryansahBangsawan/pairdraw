/**
 * Parity driver root for slice E1b of the Rust Core engine (`MAP.md` row 2.1): every E1
 * operation (`editor/ops.ts`, whose file comment lists them) on a real headless TS `Editor`, with
 * the E1b inputs in `e1b/inputs.jsonl`. The Rust counterpart is `rust/core-editor-e1b-rs` on
 * `rust/shared/core-editor`.
 */
import { runEditorScriptWith } from './editor/ops.ts'

/** Runs `script` with the E1 editor operations on a fresh graph. */
export function runEditorE1bScript(script: string): string {
  return runEditorScriptWith(script)
}
