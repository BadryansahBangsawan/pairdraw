import skill0 from "@/app/ai/skills/builtin/frontend-design/SKILL.md?raw"
import skill1 from "@/app/ai/skills/builtin/design-system/SKILL.md?raw"
import skill2 from "@/app/ai/skills/builtin/brand/SKILL.md?raw"
import skill3 from "@/app/ai/skills/builtin/emil-design-eng/SKILL.md?raw"
import skill4 from "@/app/ai/skills/builtin/break-ui/SKILL.md?raw"
import skill5 from "@/app/ai/skills/builtin/learn-taste/SKILL.md?raw"
import skill6 from "@/app/ai/skills/builtin/mobile-native/SKILL.md?raw"

// The skill folders embedded at build time. Generated from src/app/ai/skills/builtin.
// Do not edit: add or remove a file from a skill folder and rerun `bun run generate:builtin-skills`.
export interface BuiltinSkillFolder {
  skillFile: string
  files: readonly string[]
  loadFiles: () => Promise<{ default: Readonly<Record<string, string>> }>
}

export const BUILTIN_SKILL_FOLDERS = {
  "frontend-design": {
    skillFile: skill0,
    files: ["LICENSE.txt", "SOURCE", "THIRD_PARTY_NOTICES.md", "references/craft-floor-LICENSE", "references/craft-floor-SOURCE", "references/craft-floor.md"],
    loadFiles: () => import('../builtin-loaders/frontend-design')
  },
  "design-system": {
    skillFile: skill1,
    files: ["LICENSE", "SOURCE", "references/component-specs.md", "references/component-tokens.md", "references/primitive-tokens.md", "references/semantic-tokens.md", "references/states-and-variants.md", "references/tailwind-integration.md", "references/token-architecture.md", "scripts/embed-tokens.cjs", "scripts/generate-tokens.cjs", "scripts/tests/test_validate_tokens.py", "scripts/validate-tokens.cjs", "templates/design-tokens-starter.json"],
    loadFiles: () => import('../builtin-loaders/design-system')
  },
  "brand": {
    skillFile: skill2,
    files: ["LICENSE", "SOURCE", "references/approval-checklist.md", "references/asset-organization.md", "references/banner-sizes-and-styles-LICENSE", "references/banner-sizes-and-styles-SOURCE", "references/banner-sizes-and-styles.md", "references/brand-guideline-template.md", "references/color-palette-management.md", "references/consistency-checklist.md", "references/logo-usage-rules.md", "references/messaging-framework.md", "references/typography-specifications.md", "references/update.md", "references/visual-identity.md", "references/voice-framework.md", "scripts/extract-colors.cjs", "scripts/inject-brand-context.cjs", "scripts/sync-brand-to-tokens.cjs", "scripts/tests/test_sync_brand_to_tokens.py", "scripts/validate-asset.cjs", "templates/brand-guidelines-starter.md"],
    loadFiles: () => import('../builtin-loaders/brand')
  },
  "emil-design-eng": {
    skillFile: skill3,
    files: ["LICENSE", "SOURCE", "references/review-standards-LICENSE", "references/review-standards-SOURCE", "references/review-standards.md", "references/spring-values-LICENSE", "references/spring-values-SOURCE", "references/spring-values.md"],
    loadFiles: () => import('../builtin-loaders/emil-design-eng')
  },
  "break-ui": {
    skillFile: skill4,
    files: ["CATALOG.md", "LICENSE", "SOURCE"],
    loadFiles: () => import('../builtin-loaders/break-ui')
  },
  "learn-taste": {
    skillFile: skill5,
    files: ["LICENSE", "SOURCE"],
    loadFiles: () => import('../builtin-loaders/learn-taste')
  },
  "mobile-native": {
    skillFile: skill6,
    files: ["LICENSE", "SOURCE"],
    loadFiles: () => import('../builtin-loaders/mobile-native')
  }
} as const satisfies Record<string, BuiltinSkillFolder>
