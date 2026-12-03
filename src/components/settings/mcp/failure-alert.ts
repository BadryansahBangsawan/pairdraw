import type { CompanionUpdateState } from '@/app/ai/agents/setup/update'
import type { MCPFailure } from '@/app/automation/mcp/failure'

/**
 * How the MCP failure alert presents its reason. An outdated server that the app is updating, or
 * failed to update, says so instead of reporting a mismatch the update is already fixing.
 */
export type MCPFailureAlertMode = 'error' | 'updating' | 'update-failed'

export function mcpFailureAlertMode(
  failure: MCPFailure,
  updateState: CompanionUpdateState
): MCPFailureAlertMode {
  // Automatic updates only update companions already installed, so a missing server stays an error.
  if (failure.code !== 'outdated') return 'error'
  if (updateState === 'updating') return 'updating'
  if (updateState === 'failed') return 'update-failed'
  return 'error'
}

/**
 * Whether the alert shows the manual install fallback. While an automatic update runs, the
 * problem and its terminal command describe the state the update is already fixing.
 */
export function mcpFailureAlertShowsManualInstall(mode: MCPFailureAlertMode): boolean {
  return mode !== 'updating'
}
