// The clipboard conflict helpers `paste/import-prompt.ts` takes from `@pairdraw/core`. The plan
// computation (`planClipboardImport` in packages/core) is a seam: the parity script supplies the
// plan, and the Rust port returns the same plan from `ClipboardHost::plan_clipboard_import`.
let planOverride = { collections: [], styles: [] }

export function setPlanOverride(plan) {
  planOverride = plan === undefined ? { collections: [], styles: [] } : plan
}

export function planClipboardImport() {
  return planOverride
}

export function clipboardImportHasDependencies(plan) {
  if (!plan || typeof plan !== 'object' || Array.isArray(plan)) return false
  const collections = Array.isArray(plan.collections) && plan.collections.length > 0
  const styles = Array.isArray(plan.styles) && plan.styles.length > 0
  return collections || styles
}
