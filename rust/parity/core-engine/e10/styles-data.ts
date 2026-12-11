/**
 * Writes `rust/shared/core-editor/src/e10/styles.json`: the curated style directions `get_style`
 * serves (`tools/styles/`), each with its written guide in catalog order, and `apply.md`, as the
 * TypeScript tool holds them.
 *
 * Usage (from the worktree root): TSX_TSCONFIG_PATH="$PWD/tsconfig.json" node
 *   --import=<tsx loader> --import=rust/parity/raw/load.mjs --conditions=bun
 *   rust/parity/core-engine/e10/styles-data.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import applyStyle from '../../../../packages/core/src/tools/styles/apply.md?raw'
import {
  getStyleArchetype,
  STYLE_ARCHETYPES
} from '../../../../packages/core/src/tools/styles/catalog.ts'

const styles = STYLE_ARCHETYPES.map((archetype) => getStyleArchetype(archetype.id))
const out = join(import.meta.dirname, '../../../shared/core-editor/src/e10/styles.json')
writeFileSync(out, `${JSON.stringify({ styles, apply: applyStyle.trim() })}\n`)
