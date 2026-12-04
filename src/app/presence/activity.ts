import { collaborationMessages, messageDefaults } from '@pairdraw/vue/i18n'

import type { AgentActivity } from './types'

/** Tools whose activity a prefix alone would misread, by the work they do. */
const TOOL_ACTIVITIES: Record<string, AgentActivity> = {
  arrange: 'writing',
  describe: 'reading',
  eval: 'writing',
  fetch_icons: 'placingImage',
  generate_image: 'placingImage',
  insert_icon: 'placingImage',
  insert_library_component: 'placingImage',
  lint: 'reading',
  lint_fix: 'writing',
  node_move: 'writing',
  node_replace_with: 'writing',
  node_resize: 'writing',
  node_to_component: 'writing',
  path_flip: 'writing',
  path_move: 'writing',
  path_scale: 'writing',
  path_set: 'writing',
  pexels: 'placingImage',
  pick_variation: 'writing',
  record_design_decision: 'writing',
  remove_background: 'placingImage',
  rescale: 'writing',
  script: 'writing',
  search_icons: 'placingImage',
  set_image_fill: 'placingImage',
  stock_photo: 'placingImage',
  sync_tokens: 'writing',
  token_drift: 'reading',
  unsplash: 'placingImage',
  vectorize_image: 'placingImage'
}

const WRITING_PREFIXES = [
  'add_',
  'align_',
  'apply_',
  'batch_',
  'bind_',
  'boolean_',
  'clone_',
  'combine_',
  'create_',
  'delete_',
  'detach_',
  'distribute_',
  'duplicate_',
  'expose_',
  'flatten_',
  'flip_',
  'group_',
  'import_',
  'insert_',
  'move_',
  'rename_',
  'remove_',
  'replace_',
  'reorder_',
  'rep_',
  'reset_',
  'resize_',
  'rotate_',
  'select_',
  'set_',
  'switch_',
  'unbind_',
  'ungroup_',
  'update_'
]

const READING_PREFIXES = [
  'analyze_',
  'check_',
  'design_',
  'diff_',
  'export_',
  'find_',
  'get_',
  'list_',
  'node_',
  'page_',
  'path_',
  'query_',
  'read_',
  'search_',
  'viewport_'
]

/** The work a tool call does, as the word its agent's cursor label shows while it runs. */
export function agentActivity(tool: string | undefined): AgentActivity {
  if (!tool) return 'thinking'
  if (Object.hasOwn(TOOL_ACTIVITIES, tool)) return TOOL_ACTIVITIES[tool]
  if (WRITING_PREFIXES.some((prefix) => tool.startsWith(prefix))) return 'writing'
  if (READING_PREFIXES.some((prefix) => tool.startsWith(prefix))) return 'reading'
  return 'thinking'
}

/** The activity's translated word, read when drawn so a locale change reaches a resting cursor. */
export function agentActivityLabel(activity: AgentActivity | undefined): string {
  const messages = collaborationMessages.value ?? messageDefaults.collaboration
  switch (activity) {
    case 'writing':
      return messages.agentWriting
    case 'placingImage':
      return messages.agentPlacingImage
    case 'reading':
      return messages.agentReading
    default:
      return messages.agentThinking
  }
}
