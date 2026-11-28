import { reportBootFailure, runSupportGate } from '@/app/shell/support/gate'

// Keep this module free of the app bundle: it must evaluate on engines that
// cannot run the app so it can explain why (see src/app/shell/support/).
const BOOT_TIMEOUT_MS = 20_000

async function start(): Promise<void> {
  if (!(await runSupportGate())) return
  try {
    // A Cloud server's root welcomes visitors who are not signed in before loading the editor.
    if (__PAIRDRAW_CLOUD_SITE__) {
      const { enterCloudSite } = await import('@/app/cloud-portal/site')
      if (!(await enterCloudSite())) return
    }
    const { boot } = await import('./boot')
    // A rejected import is caught below; a load that never settles needs a clock of its own.
    const timeout = setTimeout(() => {
      void reportBootFailure(new Error('The app did not finish loading in time.'))
    }, BOOT_TIMEOUT_MS)
    try {
      await boot()
    } finally {
      clearTimeout(timeout)
    }
  } catch (error) {
    await reportBootFailure(error)
  }
}

void start()
