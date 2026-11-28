/**
 * Why an app load failed, in the terms the notice speaks: the browser cannot run the editor, a
 * file it needs did not arrive, or something else broke before the first screen.
 */
export type LoadFailureReason = 'unsupported' | 'blocked' | 'unknown'

/** Words a failed module, wasm, or asset load leaves in its error message. */
const BLOCKED_LOAD =
  /failed to fetch|network ?error|dynamically imported module|importing a module script failed|webassembly|wasm|csp|content security policy|blocked|abort/i

/** The reason class a boot failure belongs to, from its message and the missing engine facts. */
export function classifyLoadFailure(
  message: string,
  missingSupport: readonly string[]
): LoadFailureReason {
  if (missingSupport.length > 0) return 'unsupported'
  return BLOCKED_LOAD.test(message) ? 'blocked' : 'unknown'
}

/** The notice's two languages, chosen without loading the i18n catalogs a failed boot never reaches. */
export function noticeLanguage(language: string | undefined): 'en' | 'id' {
  return language?.toLowerCase().startsWith('id') ? 'id' : 'en'
}

export interface LoadFailureText {
  heading: string
  body: string
  reload: string
}

export function loadFailureText(reason: LoadFailureReason, locale: 'en' | 'id'): LoadFailureText {
  if (locale === 'id') {
    return {
      heading: 'Pairdraw tidak bisa dimuat',
      body:
        reason === 'unsupported'
          ? 'Browser ini tidak bisa menjalankan editor. Perbarui, atau pakai Chrome, Edge, Firefox, atau Safari versi terbaru.'
          : reason === 'blocked'
            ? 'Ada berkas yang dibutuhkan editor tidak sampai. Masalah jaringan, proxy, atau ekstensi yang memblokir situs bisa jadi penyebabnya; periksa koneksi lalu muat ulang.'
            : 'Ada yang gagal saat aplikasi dimuat, jadi tidak ada yang bisa ditampilkan.',
      reload: 'Muat ulang'
    }
  }
  return {
    heading: 'Pairdraw could not load',
    body:
      reason === 'unsupported'
        ? 'This browser cannot run the editor. Update it, or use a current Chrome, Edge, Firefox, or Safari.'
        : reason === 'blocked'
          ? 'A file the editor needs did not arrive. A network problem, a proxy, or an extension blocking the site can cause this; check your connection and reload.'
          : 'Something failed while the app was loading, so nothing could be shown.',
    reload: 'Reload'
  }
}
