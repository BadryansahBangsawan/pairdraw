/**
 * Parity driver for `listCommentThreads` (`packages/scene-graph/src/comments/list.ts:35`).
 */
import {
  listCommentThreads,
  type CommentListOptions
} from '../../../packages/scene-graph/src/comments/list.ts'

export function listCommentThreadsDriver(
  threads: readonly unknown[],
  options: Record<string, unknown>
): unknown[] {
  return listCommentThreads(
    threads as Parameters<typeof listCommentThreads>[0],
    options as unknown as CommentListOptions
  )
}
