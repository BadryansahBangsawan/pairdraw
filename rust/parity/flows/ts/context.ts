/** Playwright context options shared by the flows config and the flow spec. */

export const FLOW_PREFERENCES_KEY = 'pairdraw:preferences:v1'

/** The dev server port for flows: `PAIRDRAW_FLOWS_PORT`, else `PAIRDRAW_TEST_PORT`, else 1420. */
export function flowsPort(): string {
  return process.env.PAIRDRAW_FLOWS_PORT ?? process.env.PAIRDRAW_TEST_PORT ?? '1420'
}

export function flowsOrigin(): string {
  return `http://localhost:${flowsPort()}`
}

/**
 * The storage state `playwright.config.ts` gives the app suite: blue accent, AI setup done, no
 * canvas prompt, no edit motion, layers panel open. Same defaults on both sides
 * (`research/ui-parity.md` trap 5).
 */
export function flowStorageState(origin: string) {
  return {
    cookies: [],
    origins: [
      {
        origin,
        localStorage: [
          {
            name: FLOW_PREFERENCES_KEY,
            value: JSON.stringify({
              version: 1,
              appearance: { accent: { kind: 'preset', preset: 'blue' } },
              onboarding: { aiSetup: 'done' },
              chat: { canvasPrompt: false, animateEdits: false },
              workspace: { layersOpen: true }
            })
          },
          // `FileApiBanner` is shown only in plain browsers without File System Access
          // (`!IS_TAURI && !supportsFileSystemAccess()`); Tauri/WKWebView desktop never shows it.
          {
            name: 'safari-banner-dismissed',
            value: 'true'
          }
        ]
      }
    ]
  }
}
