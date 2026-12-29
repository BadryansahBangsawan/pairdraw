/**
 * Parity driver for `jsxSourceToTree` (`packages/dom-css/src/import/jsx/source/index.ts`), the
 * static JSX/TSX reader behind `import` and the code paste. The Rust port runs the same reader in
 * the QuickJS sandbox (ADR-019); a source the reader refuses answers `{"error":"source error"}`.
 */
import { jsxSourceToTree } from '../../../../packages/dom-css/src/import/jsx/source/index.ts'

export function runJsxSource(source: string): string {
  try {
    return JSON.stringify(jsxSourceToTree(source))
  } catch {
    return '{"error":"source error"}'
  }
}
