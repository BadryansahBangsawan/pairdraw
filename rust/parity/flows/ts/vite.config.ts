import { mergeConfig, type UserConfigFnPromise } from 'vite'

import base from '../../../../vite.config'

/**
 * The app's own Vite config for flow recording, with the Rust tree ignored by the watcher.
 *
 * Flow recordings run in the shared worktree while other lanes edit `rust/**`; the app config
 * watches the whole repository, so a lane writing a Rust file reloads every open page mid-flow.
 */
const config: UserConfigFnPromise = async (env) => {
  const baseConfig = await base(env)
  return mergeConfig(baseConfig, {
    server: { watch: { ignored: ['**/rust/**'] } }
  })
}

export default config
