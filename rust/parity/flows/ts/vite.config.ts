import { mergeConfig, type UserConfigFnPromise } from 'vite'

import base from '../../../../vite.config'

/**
 * The app's own Vite config for flow recording, with the Rust tree ignored by the watcher.
 *
 * Flow recordings run in the shared worktree while other lanes edit `rust/**`; the app config
 * watches the whole repository, so a lane writing a Rust file reloads every open page mid-flow.
 */
/** Pins the scene-graph id session before the app builds its first document. */
const flowIdSessionPlugin = {
  name: 'flow-id-session',
  transform(code: string, id: string) {
    if (!id.split('?')[0]?.endsWith('/packages/scene-graph/src/ids.ts')) return null
    return {
      code: `${code}\nif (typeof window !== 'undefined' && typeof window.__pairdrawFlowIdSession === 'number') setIdSession(window.__pairdrawFlowIdSession)\n`,
      map: null
    }
  }
}

const config: UserConfigFnPromise = async (env) => {
  const baseConfig = await base(env)
  return mergeConfig(baseConfig, {
    plugins: [flowIdSessionPlugin],
    server: { watch: { ignored: ['**/rust/**'] } }
  })
}

export default config
