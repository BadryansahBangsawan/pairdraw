import { normalizedFilename } from '#lint/support/context.ts'
import type { RuleDefinition } from '#lint/support/types.ts'
import { sourceLineCount } from '#lint/support/vue.ts'

const PROPERTY_SECTION_LINE_ALLOWLIST = new Set([
  '/src/components/properties/layout/size/SizeControls.vue',
  // The Prototype section holds the trigger, action, destination, transition, and variable
  // editors together; it was over the limit before the variable actions were added.
  '/src/components/properties/prototype/PrototypeSection.vue'
])

const noLargePropertySectionComponents = {
  meta: {
    docs: {
      description: 'Disallow oversized property-section Vue components'
    }
  },
  create(context) {
    const file = normalizedFilename(context)
    if (!file.endsWith('.vue') || !file.includes('/src/components/properties/')) return {}
    if ([...PROPERTY_SECTION_LINE_ALLOWLIST].some((suffix) => file.endsWith(suffix))) return {}

    return {
      Program(node) {
        const lineCount = sourceLineCount(context.sourceCode.getText())
        if (lineCount <= 250) return
        context.report({
          node,
          message:
            'Split property-section components over 250 lines into focused controls or document an explicit allowlist.'
        })
      }
    }
  }
} satisfies RuleDefinition

export { noLargePropertySectionComponents }
