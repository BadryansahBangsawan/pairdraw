import { bootWithWatch, startBootWatch } from '@/app/shell/support/boot/watch'
import { reportBootFailure, runSupportGate } from '@/app/shell/support/gate'
import { noticeLanguage, slowLoadText } from '@/app/shell/support/load-failure'
import { hideSlowLoadNotice, showSlowLoadNotice } from '@/app/shell/support/slow-notice'

// Keep this module free of the app bundle: it must evaluate on engines that
// cannot run the app so it can explain why (see src/app/shell/support/).
//
// 120 s: a first load at 1 Mbit/s needs ~55 s for the 6.9 MB CanvasKit wasm, ~5.5 s for the
// 0.67 MB HarfBuzz subset, and tens of seconds for app JS and bundled fonts before parsing. The
// margin keeps a normal slow load below the notice; the notice only says it is slow, never failed.
const BOOT_SLOW_MS = 120_000

async function start(): Promise<void> {
  const locale = noticeLanguage(navigator.language)
  const watch = startBootWatch({
    deadline: BOOT_SLOW_MS,
    showSlow: () => showSlowLoadNotice(slowLoadText(locale)),
    hideSlow: () => hideSlowLoadNotice(),
    report: (error) => {
      void reportBootFailure(error)
    }
  })
  try {
    if (!(await runSupportGate())) {
      watch.settle()
      return
    }
    // The timer starts before these imports so a chunk that never arrives is covered too.
    await bootWithWatch(async () => {
      // A Cloud server's root welcomes visitors who are not signed in before loading the editor.
      if (__PAIRDRAW_CLOUD_SITE__) {
        const { enterCloudSite } = await import('@/app/cloud-portal/site')
        if (!(await enterCloudSite())) return
      }
      const { boot } = await import('./boot')
      await boot()
    }, watch)
  } catch (error) {
    // The watch already showed the final notice; keep the rejection diagnosable.
    console.error('[support] boot failed', error)
  }
}

void start()
