/**
 * Parity driver root for slice E1a of the Rust Core engine (`MAP.md` row 2.1): every E1
 * operation (`editor/ops.ts`, whose file comment lists them) on a real headless TS `Editor`. The
 * Rust counterpart is `rust/core-editor-e1-rs` on `rust/shared/core-editor`; `e1b.ts` runs the same
 * operations for the E1b recording, which would not fit beside this one.
 */
import { runEditorScriptWith } from './editor/ops.ts'

/** Runs `script` with the E1 editor operations on a fresh graph. */
export function runEditorScript(script: string): string {
  return runEditorScriptWith(script)
}
