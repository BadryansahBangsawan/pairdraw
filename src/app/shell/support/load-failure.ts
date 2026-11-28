/**
 * Why an app load failed, in the terms the notice speaks: the browser cannot run the editor, a
 * file it needs did not arrive, or something else broke before the first screen.
 */
export type LoadFailureReason = 'unsupported' | 'blocked' | 'unknown'

/** Words a failed module, wasm, or asset load leaves in its error message. */
const BLOCKED_LOAD =
  /failed to fetch|load failed|network ?error|dynamically imported module|importing a module script failed|webassembly|wasm|csp|content security policy|blocked|abort/i

/**
 * The reason class a boot failure belongs to, from its message and the missing engine facts.
 * This only labels the notice: a message that happens to contain “blocked” or “abort” as an
 * ordinary word can read as a download problem, but the boot has failed either way.
 */
export function classifyLoadFailure(
  message: string,
  missingSupport: readonly string[]
): LoadFailureReason {
  if (missingSupport.length > 0) return 'unsupported'
  return BLOCKED_LOAD.test(message) ? 'blocked' : 'unknown'
}

export type NoticeLocale = 'en' | 'id' | 'de' | 'es' | 'fr' | 'it' | 'ja' | 'pl' | 'ru' | 'zh-cn'

export interface NoticeText {
  heading: string
  blocked: string
  unsupported: string
  unknown: string
  slowHeading: string
  slowBody: string
  /** Browser hint, with {chrome}, {edge}, {firefox}, {safari} replaced by the baseline. */
  hintBrowser: string
  hintMac: string
  hintDesktop: string
  keep: string
  details: string
  requirements: string
  report: string
  reload: string
}

/** Every string the pre-boot screen can show, per language; no catalogs are loaded this early. */
const NOTICE_TEXT: Record<NoticeLocale, NoticeText> = {
  en: {
    heading: 'Pairdraw could not load',
    blocked:
      'A file the editor needs did not arrive. A network problem, a proxy, or an extension blocking the site can cause this; check your connection and reload.',
    unsupported:
      'This browser cannot run the editor. Update it, or use a current Chrome, Edge, Firefox, or Safari.',
    unknown: 'Something failed while the app was loading, so nothing could be shown.',
    slowHeading: 'Still loading…',
    slowBody:
      'This is taking longer than usual. A slow connection can do this; you can keep waiting or reload.',
    hintBrowser:
      'Pairdraw needs Chrome {chrome}, Edge {edge}, Firefox {firefox}, or Safari {safari} or later.',
    hintMac:
      'Pairdraw renders with the WebKit engine that ships with macOS. If this Mac has pending macOS or Safari updates, install them first.',
    hintDesktop:
      'Pairdraw renders with the system WebView engine. If your operating system has pending updates, install them first.',
    keep: 'If it keeps happening, report the problem and include the details below.',
    details: 'Details',
    requirements: 'System requirements',
    report: 'Report a problem',
    reload: 'Reload'
  },
  id: {
    heading: 'Pairdraw tidak bisa dimuat',
    blocked:
      'Ada berkas yang dibutuhkan editor tidak sampai. Masalah jaringan, proxy, atau ekstensi yang memblokir situs bisa jadi penyebabnya; periksa koneksi lalu muat ulang.',
    unsupported:
      'Browser ini tidak bisa menjalankan editor. Perbarui, atau pakai Chrome, Edge, Firefox, atau Safari versi terbaru.',
    unknown: 'Ada yang gagal saat aplikasi dimuat, jadi tidak ada yang bisa ditampilkan.',
    slowHeading: 'Masih memuat…',
    slowBody:
      'Ini lebih lama dari biasanya. Koneksi lambat bisa menyebabkan ini; tunggu saja atau muat ulang.',
    hintBrowser:
      'Pairdraw membutuhkan Chrome {chrome}, Edge {edge}, Firefox {firefox}, atau Safari {safari} atau lebih baru.',
    hintMac:
      'Pairdraw menggambar dengan mesin WebKit bawaan macOS. Kalau Mac ini punya pembaruan macOS atau Safari, pasang dulu.',
    hintDesktop:
      'Pairdraw menggambar dengan mesin WebView sistem. Kalau sistem operasi punya pembaruan, pasang dulu.',
    keep: 'Kalau terus terjadi, laporkan masalahnya dan sertakan detail di bawah.',
    details: 'Detail',
    requirements: 'Persyaratan sistem',
    report: 'Laporkan masalah',
    reload: 'Muat ulang'
  },
  de: {
    heading: 'Pairdraw konnte nicht geladen werden',
    blocked:
      'Eine benötigte Datei ist nicht angekommen. Ein Netzwerkproblem, ein Proxy oder eine Erweiterung, die die Seite blockiert, kann die Ursache sein; prüfe die Verbindung und lade neu.',
    unsupported:
      'Dieser Browser kann den Editor nicht ausführen. Aktualisiere ihn oder nutze ein aktuelles Chrome, Edge, Firefox oder Safari.',
    unknown: 'Beim Laden der App ist etwas fehlgeschlagen, daher konnte nichts angezeigt werden.',
    slowHeading: 'Lädt noch …',
    slowBody:
      'Das dauert länger als üblich. Eine langsame Verbindung kann der Grund sein; warte weiter oder lade neu.',
    hintBrowser:
      'Pairdraw benötigt Chrome {chrome}, Edge {edge}, Firefox {firefox} oder Safari {safari} oder neuer.',
    hintMac:
      'Pairdraw zeichnet mit dem WebKit, das macOS mitbringt. Falls macOS- oder Safari-Updates ausstehen, installiere sie zuerst.',
    hintDesktop:
      'Pairdraw zeichnet mit der WebView des Systems. Falls Systemupdates ausstehen, installiere sie zuerst.',
    keep: 'Wenn das weiter passiert, melde das Problem und füge die Details unten bei.',
    details: 'Details',
    requirements: 'Systemanforderungen',
    report: 'Problem melden',
    reload: 'Neu laden'
  },
  es: {
    heading: 'Pairdraw no pudo cargarse',
    blocked:
      'No llegó un archivo que el editor necesita. Un problema de red, un proxy o una extensión que bloquea el sitio puede causarlo; revisa la conexión y recarga.',
    unsupported:
      'Este navegador no puede ejecutar el editor. Actualízalo o usa una versión actual de Chrome, Edge, Firefox o Safari.',
    unknown: 'Algo falló mientras se cargaba la aplicación, así que no se pudo mostrar nada.',
    slowHeading: 'Aún cargando…',
    slowBody:
      'Esto tarda más de lo normal. Una conexión lenta puede causarlo; puedes seguir esperando o recargar.',
    hintBrowser:
      'Pairdraw necesita Chrome {chrome}, Edge {edge}, Firefox {firefox} o Safari {safari} o posterior.',
    hintMac:
      'Pairdraw dibuja con WebKit, el motor que incluye macOS. Si este Mac tiene actualizaciones pendientes de macOS o Safari, instálalas primero.',
    hintDesktop:
      'Pairdraw dibuja con el motor WebView del sistema. Si tu sistema operativo tiene actualizaciones pendientes, instálalas primero.',
    keep: 'Si sigue ocurriendo, informa del problema e incluye los detalles de abajo.',
    details: 'Detalles',
    requirements: 'Requisitos del sistema',
    report: 'Informar de un problema',
    reload: 'Recargar'
  },
  fr: {
    heading: 'Pairdraw n’a pas pu se charger',
    blocked:
      'Un fichier nécessaire à l’éditeur n’est pas arrivé. Un problème réseau, un proxy ou une extension bloquant le site peut en être la cause ; vérifiez la connexion et rechargez.',
    unsupported:
      'Ce navigateur ne peut pas exécuter l’éditeur. Mettez-le à jour ou utilisez une version récente de Chrome, Edge, Firefox ou Safari.',
    unknown:
      'Une erreur est survenue pendant le chargement de l’application ; rien n’a pu être affiché.',
    slowHeading: 'Chargement en cours…',
    slowBody:
      'Cela prend plus de temps que d’habitude. Une connexion lente peut en être la cause ; patientez ou rechargez.',
    hintBrowser:
      'Pairdraw nécessite Chrome {chrome}, Edge {edge}, Firefox {firefox} ou Safari {safari} ou version ultérieure.',
    hintMac:
      'Pairdraw dessine avec WebKit, le moteur fourni avec macOS. Si ce Mac a des mises à jour macOS ou Safari en attente, installez-les d’abord.',
    hintDesktop:
      'Pairdraw dessine avec le moteur WebView du système. Si votre système a des mises à jour en attente, installez-les d’abord.',
    keep: 'Si cela se reproduit, signalez le problème en incluant les détails ci-dessous.',
    details: 'Détails',
    requirements: 'Configuration requise',
    report: 'Signaler un problème',
    reload: 'Recharger'
  },
  it: {
    heading: 'Impossibile caricare Pairdraw',
    blocked:
      'Un file necessario all’editor non è arrivato. Un problema di rete, un proxy o un’estensione che blocca il sito può esserne la causa; controlla la connessione e ricarica.',
    unsupported:
      'Questo browser non può eseguire l’editor. Aggiornalo oppure usa una versione recente di Chrome, Edge, Firefox o Safari.',
    unknown:
      'Qualcosa è fallito durante il caricamento dell’app, quindi non è stato possibile mostrare nulla.',
    slowHeading: 'Caricamento in corso…',
    slowBody:
      'Sta richiedendo più tempo del solito. Una connessione lenta può causarlo; puoi aspettare o ricaricare.',
    hintBrowser:
      'Pairdraw richiede Chrome {chrome}, Edge {edge}, Firefox {firefox} o Safari {safari} o successivo.',
    hintMac:
      'Pairdraw disegna con WebKit, il motore incluso in macOS. Se questo Mac ha aggiornamenti di macOS o Safari in sospeso, installali prima.',
    hintDesktop:
      'Pairdraw disegna con il motore WebView di sistema. Se il sistema operativo ha aggiornamenti in sospeso, installali prima.',
    keep: 'Se continua a succedere, segnala il problema includendo i dettagli qui sotto.',
    details: 'Dettagli',
    requirements: 'Requisiti di sistema',
    report: 'Segnala un problema',
    reload: 'Ricarica'
  },
  ja: {
    heading: 'Pairdraw を読み込めませんでした',
    blocked:
      'エディターに必要なファイルが届きませんでした。ネットワークの問題、プロキシ、サイトをブロックする拡張機能が原因の可能性があります。接続を確認して再読み込みしてください。',
    unsupported:
      'このブラウザではエディターを実行できません。更新するか、最新の Chrome、Edge、Firefox、Safari を使用してください。',
    unknown: 'アプリの読み込み中に問題が発生したため、表示できませんでした。',
    slowHeading: 'まだ読み込み中です…',
    slowBody:
      '通常より時間がかかっています。接続が遅いと起こります。待つか再読み込みしてください。',
    hintBrowser:
      'Pairdraw には Chrome {chrome}、Edge {edge}、Firefox {firefox}、Safari {safari} 以降が必要です。',
    hintMac:
      'Pairdraw は macOS に付属する WebKit で描画します。macOS や Safari の更新がある場合は先にインストールしてください。',
    hintDesktop:
      'Pairdraw はシステムの WebView で描画します。OS の更新がある場合は先にインストールしてください。',
    keep: '繰り返す場合は、下の詳細を添えて問題を報告してください。',
    details: '詳細',
    requirements: 'システム要件',
    report: '問題を報告',
    reload: '再読み込み'
  },
  pl: {
    heading: 'Nie udało się wczytać Pairdraw',
    blocked:
      'Nie dotarł plik potrzebny edytorowi. Przyczyną może być problem z siecią, proxy lub rozszerzenie blokujące stronę; sprawdź połączenie i odśwież.',
    unsupported:
      'Ta przeglądarka nie może uruchomić edytora. Zaktualizuj ją lub użyj aktualnej wersji Chrome, Edge, Firefoksa albo Safari.',
    unknown: 'Coś poszło nie tak podczas wczytywania aplikacji, więc nic nie można było pokazać.',
    slowHeading: 'Nadal wczytuję…',
    slowBody:
      'To trwa dłużej niż zwykle. Wolne połączenie może być przyczyną; możesz czekać dalej albo odświeżyć.',
    hintBrowser:
      'Pairdraw wymaga Chrome {chrome}, Edge {edge}, Firefoksa {firefox} lub Safari {safari} albo nowszego.',
    hintMac:
      'Pairdraw rysuje za pomocą WebKit dostarczanego z macOS. Jeśli ten Mac ma oczekujące aktualizacje macOS lub Safari, zainstaluj je najpierw.',
    hintDesktop:
      'Pairdraw rysuje za pomocą systemowego WebView. Jeśli system ma oczekujące aktualizacje, zainstaluj je najpierw.',
    keep: 'Jeśli to się powtarza, zgłoś problem i dołącz szczegóły poniżej.',
    details: 'Szczegóły',
    requirements: 'Wymagania systemowe',
    report: 'Zgłoś problem',
    reload: 'Odśwież'
  },
  ru: {
    heading: 'Не удалось загрузить Pairdraw',
    blocked:
      'Не пришёл файл, нужный редактору. Причиной может быть проблема с сетью, прокси или расширение, блокирующее сайт; проверьте соединение и перезагрузите.',
    unsupported:
      'Этот браузер не может запустить редактор. Обновите его или используйте актуальные Chrome, Edge, Firefox или Safari.',
    unknown: 'При загрузке приложения произошла ошибка, поэтому показать ничего не удалось.',
    slowHeading: 'Всё ещё загружается…',
    slowBody:
      'Это занимает больше времени, чем обычно. Причиной может быть медленное соединение; можно подождать или перезагрузить.',
    hintBrowser:
      'Pairdraw требует Chrome {chrome}, Edge {edge}, Firefox {firefox} или Safari {safari} или новее.',
    hintMac:
      'Pairdraw рисует через WebKit, поставляемый с macOS. Если на этом Mac есть обновления macOS или Safari, установите их сначала.',
    hintDesktop:
      'Pairdraw рисует через системный WebView. Если в системе есть обновления, установите их сначала.',
    keep: 'Если это повторяется, сообщите о проблеме и приложите детали ниже.',
    details: 'Подробности',
    requirements: 'Системные требования',
    report: 'Сообщить о проблеме',
    reload: 'Перезагрузить'
  },
  'zh-cn': {
    heading: 'Pairdraw 无法加载',
    blocked:
      '编辑器需要的文件没有到达。网络问题、代理或拦截网站的扩展都可能导致；请检查连接并重新加载。',
    unsupported: '此浏览器无法运行编辑器。请更新，或使用最新版 Chrome、Edge、Firefox 或 Safari。',
    unknown: '应用加载时出现问题，因此无法显示任何内容。',
    slowHeading: '仍在加载…',
    slowBody: '这比平时更久。网络较慢可能导致；你可以继续等待或重新加载。',
    hintBrowser:
      'Pairdraw 需要 Chrome {chrome}、Edge {edge}、Firefox {firefox} 或 Safari {safari} 或更高版本。',
    hintMac:
      'Pairdraw 使用 macOS 自带的 WebKit 绘制。如果这台 Mac 有待安装的 macOS 或 Safari 更新，请先安装。',
    hintDesktop: 'Pairdraw 使用系统 WebView 绘制。如果操作系统有待安装的更新，请先安装。',
    keep: '如果问题持续出现，请报告问题并附上下方的详细信息。',
    details: '详细信息',
    requirements: '系统要求',
    report: '报告问题',
    reload: '重新加载'
  }
}

export function noticeLanguages(): NoticeLocale[] {
  return Object.keys(NOTICE_TEXT) as NoticeLocale[]
}

/** The notice language for a browser tag, without loading the app's i18n catalogs. */
export function noticeLanguage(language: string | undefined): NoticeLocale {
  const tag = language?.toLowerCase().replaceAll('_', '-') ?? ''
  if (tag.startsWith('zh')) return 'zh-cn'
  const base = tag.split('-')[0] as NoticeLocale
  return base in NOTICE_TEXT ? base : 'en'
}

export function noticeText(locale: NoticeLocale): NoticeText {
  return NOTICE_TEXT[locale]
}

export interface LoadFailureText {
  heading: string
  body: string
  reload: string
}

/** The notice row each reason reads its sentence from. */
const REASON_BODY: Record<LoadFailureReason, 'unsupported' | 'blocked' | 'unknown'> = {
  unsupported: 'unsupported',
  blocked: 'blocked',
  unknown: 'unknown'
}

export function loadFailureText(reason: LoadFailureReason, locale: NoticeLocale): LoadFailureText {
  const text = NOTICE_TEXT[locale]
  return {
    heading: text.heading,
    body: text[REASON_BODY[reason]],
    reload: text.reload
  }
}

export function slowLoadText(locale: NoticeLocale): LoadFailureText {
  const text = NOTICE_TEXT[locale]
  return { heading: text.slowHeading, body: text.slowBody, reload: text.reload }
}
