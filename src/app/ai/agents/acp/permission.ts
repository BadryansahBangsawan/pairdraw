import type { RequestPermissionRequest, RequestPermissionResponse } from '@agentclientprotocol/sdk'
import { computed, shallowRef } from 'vue'

import { alwaysAllow } from '@/app/ai/chat/preferences'
import { ACP_PERMISSION_TIMEOUT_MS, AGENT_INPUT_NOTIFY_DELAY_MS } from '@/constants'

export interface PendingPermission {
  request: RequestPermissionRequest
  resolve: (response: RequestPermissionResponse) => void
  timer: ReturnType<typeof setTimeout>
  /** Calls `onUnanswered` if the request is still waiting by then. */
  notice: ReturnType<typeof setTimeout> | null
}

export const permissionQueue = shallowRef<PendingPermission[]>([])
export const currentPermission = computed(() => permissionQueue.value[0] ?? null)

function findRejectOption(request: RequestPermissionRequest): string {
  const reject = request.options.find((o) => o.kind.startsWith('reject'))
  return reject?.optionId ?? request.options.at(0)?.optionId ?? ''
}

/**
 * The option that allows this one call, so the agent asks again once Always allow is off.
 * Only an agent that offers no single allowance gets its standing one. A request to switch
 * modes (leaving plan mode) asks the person to approve a plan, not a tool, so it still asks.
 */
function findAllowOption(request: RequestPermissionRequest): string | undefined {
  if (request.toolCall.kind === 'switch_mode') return undefined
  const allow =
    request.options.find((o) => o.kind === 'allow_once') ??
    request.options.find((o) => o.kind === 'allow_always')
  return allow?.optionId
}

function removeEntry(entry: PendingPermission) {
  clearTimeout(entry.timer)
  if (entry.notice) clearTimeout(entry.notice)
  permissionQueue.value = permissionQueue.value.filter((e) => e !== entry)
}

/**
 * Allows a tool request at once while Settings → AI always allows. Otherwise queues it for the
 * permission dialog: one left unanswered for a few seconds calls `onUnanswered`, which notifies
 * the person, as one answered at once needs no notification; it is rejected once it times out.
 */
export function requestPermissionFromUser(
  params: RequestPermissionRequest,
  onUnanswered?: () => void
): Promise<RequestPermissionResponse> {
  const allowed = alwaysAllow.value ? findAllowOption(params) : undefined
  if (allowed !== undefined) {
    return Promise.resolve({ outcome: { outcome: 'selected', optionId: allowed } })
  }
  const rejection = (): RequestPermissionResponse => ({
    outcome: { outcome: 'selected', optionId: findRejectOption(params) }
  })
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      removeEntry(entry)
      resolve(rejection())
    }, ACP_PERMISSION_TIMEOUT_MS)
    const notice = onUnanswered
      ? setTimeout(() => {
          entry.notice = null
          onUnanswered()
        }, AGENT_INPUT_NOTIFY_DELAY_MS)
      : null

    const entry: PendingPermission = { request: params, resolve, timer, notice }
    permissionQueue.value = [...permissionQueue.value, entry]
  })
}

export function respondToPermission(optionId: string) {
  const entry = permissionQueue.value.at(0)
  if (!entry) return
  removeEntry(entry)
  entry.resolve({ outcome: { outcome: 'selected', optionId } })
}

export function rejectCurrentPermission() {
  const entry = permissionQueue.value.at(0)
  if (!entry) return
  removeEntry(entry)
  entry.resolve({
    outcome: { outcome: 'selected', optionId: findRejectOption(entry.request) }
  })
}
