/** The viewer's words, in every language of the site; `en` is the source. */
export interface ViewerWords {
  viewer: string
  canvas: string
  canvasHelp: string
  layers: string
  page: string
  counts: (pages: number, layers: number) => string
  reading: string
  nothingUploaded: string
  missing: (fonts: string) => string
  looking: string
  openInApp: string
  back: string
  corners: string
  copyCss: string
  copied: string
  png: string
  noName: string
  refused: string
  big: string
  bigText: (size: string) => string
  heavyText: (size: string) => string
  getApp: string
  torn: string
  tornText: string
  empty: string
  emptyText: string
  another: string
  type: (type: string) => string
  typeText: string
}

const plural = (
  language: string,
  forms: Partial<Record<Intl.LDMLPluralRule, string>> & { other: string }
) => {
  const rules = new Intl.PluralRules(language)
  return (count: number): string =>
    `${count.toLocaleString(language)} ${forms[rules.select(count)] ?? forms.other}`
}

const counts = (
  language: string,
  pages: Parameters<typeof plural>[1],
  layers: Parameters<typeof plural>[1]
) => {
  const page = plural(language, pages)
  const layer = plural(language, layers)
  return (p: number, l: number): string => `${page(p)}, ${layer(l)}`
}

const en: ViewerWords = {
  viewer: 'Opened file',
  canvas: 'Page',
  canvasHelp: 'Arrow keys move, plus and minus zoom, zero shows everything.',
  layers: 'Layers',
  page: 'Page',
  counts: counts('en', { one: 'page', other: 'pages' }, { one: 'layer', other: 'layers' }),
  reading: 'Reading the file',
  nothingUploaded: 'Nothing was uploaded. Try it offline.',
  missing: (fonts) => `Not in the file: ${fonts}. Drawn in Inter.`,
  looking: 'You are looking. Drawing needs the app.',
  openInApp: 'Open in the app',
  back: 'Back to the site',
  corners: 'Corners',
  copyCss: 'Copy CSS',
  copied: 'Copied',
  png: 'PNG',
  noName: 'Layer without a name',
  refused: 'Not that one.',
  big: 'Too big for a tab',
  bigText: (size) => `This one is ${size}. A tab takes up to 200 MB, the app takes all of it.`,
  heavyText: (size) =>
    `This one is ${size} and needs more memory than a tab has. The app takes all of it.`,
  getApp: 'Get the app',
  torn: 'It is torn',
  tornText: 'The file ends too early. It may not have finished downloading.',
  empty: 'It is empty',
  emptyText: 'There is nothing in this file. It may not have finished downloading.',
  another: 'Drop another',
  type: (type) => `We do not read ${type}`,
  typeText: 'Bring a .fig, .pen or .svg. A PNG works too, as a picture.'
}

const de: ViewerWords = {
  viewer: 'Geöffnete Datei',
  canvas: 'Seite',
  canvasHelp: 'Pfeiltasten bewegen, Plus und Minus zoomen, Null zeigt alles.',
  layers: 'Ebenen',
  page: 'Seite',
  counts: counts('de', { one: 'Seite', other: 'Seiten' }, { one: 'Ebene', other: 'Ebenen' }),
  reading: 'Datei wird gelesen',
  nothingUploaded: 'Nichts wurde hochgeladen. Probier es offline.',
  missing: (fonts) => `Nicht in der Datei: ${fonts}. In Inter gezeichnet.`,
  looking: 'Du schaust nur. Zum Zeichnen brauchst du die App.',
  openInApp: 'In der App öffnen',
  back: 'Zurück zur Seite',
  corners: 'Ecken',
  copyCss: 'CSS kopieren',
  copied: 'Kopiert',
  png: 'PNG',
  noName: 'Ebene ohne Namen',
  refused: 'Die nicht.',
  big: 'Zu groß für einen Tab',
  bigText: (size) =>
    `Diese Datei hat ${size}. Ein Tab schafft bis zu 200 MB, die App schafft alles.`,
  heavyText: (size) =>
    `Diese hat ${size} und braucht mehr Speicher, als ein Tab hat. Die App nimmt sie ganz.`,
  getApp: 'App holen',
  torn: 'Sie ist zerrissen',
  tornText: 'Die Datei endet zu früh. Vielleicht war der Download nicht fertig.',
  empty: 'Sie ist leer',
  emptyText: 'In dieser Datei ist nichts. Vielleicht war der Download nicht fertig.',
  another: 'Andere ablegen',
  type: (type) => `${type} lesen wir nicht`,
  typeText: 'Nimm eine .fig, .pen oder .svg. Ein PNG geht auch, als Bild.'
}

const es: ViewerWords = {
  viewer: 'Archivo abierto',
  canvas: 'Página',
  canvasHelp: 'Las flechas mueven, más y menos acercan y alejan, cero lo muestra todo.',
  layers: 'Capas',
  page: 'Página',
  counts: counts('es', { one: 'página', other: 'páginas' }, { one: 'capa', other: 'capas' }),
  reading: 'Leyendo el archivo',
  nothingUploaded: 'No se ha subido nada. Pruébalo sin conexión.',
  missing: (fonts) => `No están en el archivo: ${fonts}. Dibujado en Inter.`,
  looking: 'Estás mirando. Para dibujar necesitas la app.',
  openInApp: 'Abrir en la app',
  back: 'Volver al sitio',
  corners: 'Esquinas',
  copyCss: 'Copiar CSS',
  copied: 'Copiado',
  png: 'PNG',
  noName: 'Capa sin nombre',
  refused: 'Ese no.',
  big: 'Demasiado grande para una pestaña',
  bigText: (size) => `Este pesa ${size}. Una pestaña admite hasta 200 MB, la app lo admite entero.`,
  heavyText: (size) =>
    `Este ocupa ${size} y necesita más memoria de la que tiene una pestaña. La app lo abre entero.`,
  getApp: 'Consigue la app',
  torn: 'Está roto',
  tornText: 'El archivo termina antes de tiempo. Quizá no acabó de descargarse.',
  empty: 'Está vacío',
  emptyText: 'No hay nada en este archivo. Quizá no acabó de descargarse.',
  another: 'Suelta otro',
  type: (type) => `No leemos ${type}`,
  typeText: 'Trae un .fig, .pen o .svg. Un PNG también vale, como imagen.'
}

const fr: ViewerWords = {
  viewer: 'Fichier ouvert',
  canvas: 'Page',
  canvasHelp: 'Les flèches déplacent, plus et moins zooment, zéro montre tout.',
  layers: 'Calques',
  page: 'Page',
  counts: counts('fr', { one: 'page', other: 'pages' }, { one: 'calque', other: 'calques' }),
  reading: 'Lecture du fichier',
  nothingUploaded: 'Rien n’a été envoyé. Essayez hors ligne.',
  missing: (fonts) => `Absentes du fichier : ${fonts}. Dessiné en Inter.`,
  looking: 'Vous regardez. Pour dessiner, il faut l’app.',
  openInApp: 'Ouvrir dans l’app',
  back: 'Retour au site',
  corners: 'Coins',
  copyCss: 'Copier le CSS',
  copied: 'Copié',
  png: 'PNG',
  noName: 'Calque sans nom',
  refused: 'Pas celui-là.',
  big: 'Trop gros pour un onglet',
  bigText: (size) =>
    `Celui-ci pèse ${size}. Un onglet va jusqu’à 200 Mo, l’app le prend en entier.`,
  heavyText: (size) =>
    `Celui-ci fait ${size} et demande plus de mémoire qu’un onglet n’en a. L’app le prend en entier.`,
  getApp: 'Obtenir l’app',
  torn: 'Il est déchiré',
  tornText: 'Le fichier s’arrête trop tôt. Le téléchargement n’était peut-être pas fini.',
  empty: 'Il est vide',
  emptyText: 'Il n’y a rien dans ce fichier. Le téléchargement n’était peut-être pas fini.',
  another: 'En déposer un autre',
  type: (type) => `Nous ne lisons pas ${type}`,
  typeText: 'Apportez un .fig, .pen ou .svg. Un PNG va aussi, comme image.'
}

const it: ViewerWords = {
  viewer: 'File aperto',
  canvas: 'Pagina',
  canvasHelp: 'Le frecce spostano, più e meno ingrandiscono e riducono, zero mostra tutto.',
  layers: 'Livelli',
  page: 'Pagina',
  counts: counts('it', { one: 'pagina', other: 'pagine' }, { one: 'livello', other: 'livelli' }),
  reading: 'Lettura del file',
  nothingUploaded: 'Niente è stato caricato. Provalo offline.',
  missing: (fonts) => `Non sono nel file: ${fonts}. Disegnato in Inter.`,
  looking: 'Stai guardando. Per disegnare serve l’app.',
  openInApp: 'Apri nell’app',
  back: 'Torna al sito',
  corners: 'Angoli',
  copyCss: 'Copia CSS',
  copied: 'Copiato',
  png: 'PNG',
  noName: 'Livello senza nome',
  refused: 'Quello no.',
  big: 'Troppo grande per una scheda',
  bigText: (size) => `Questo pesa ${size}. Una scheda arriva a 200 MB, l’app lo prende tutto.`,
  heavyText: (size) =>
    `Questo è di ${size} e richiede più memoria di quanta ne abbia una scheda. L’app lo apre tutto.`,
  getApp: 'Scarica l’app',
  torn: 'È strappato',
  tornText: 'Il file finisce troppo presto. Forse il download non era terminato.',
  empty: 'È vuoto',
  emptyText: 'In questo file non c’è niente. Forse il download non era terminato.',
  another: 'Lasciane un altro',
  type: (type) => `Non leggiamo ${type}`,
  typeText: 'Porta un .fig, .pen o .svg. Va bene anche un PNG, come immagine.'
}

const pl: ViewerWords = {
  viewer: 'Otwarty plik',
  canvas: 'Strona',
  canvasHelp: 'Strzałki przesuwają, plus i minus zmieniają powiększenie, zero pokazuje wszystko.',
  layers: 'Warstwy',
  page: 'Strona',
  counts: counts(
    'pl',
    { one: 'strona', few: 'strony', other: 'stron' },
    { one: 'warstwa', few: 'warstwy', other: 'warstw' }
  ),
  reading: 'Czytanie pliku',
  nothingUploaded: 'Nic nie zostało wysłane. Sprawdź bez sieci.',
  missing: (fonts) => `Nie ma w pliku: ${fonts}. Narysowano krojem Inter.`,
  looking: 'Oglądasz. Do rysowania potrzebna jest aplikacja.',
  openInApp: 'Otwórz w aplikacji',
  back: 'Wróć do strony',
  corners: 'Rogi',
  copyCss: 'Kopiuj CSS',
  copied: 'Skopiowano',
  png: 'PNG',
  noName: 'Warstwa bez nazwy',
  refused: 'Nie ten.',
  big: 'Za duży na kartę',
  bigText: (size) => `Ten ma ${size}. Karta przyjmie do 200 MB, aplikacja przyjmie całość.`,
  heavyText: (size) =>
    `Ten ma ${size} i potrzebuje więcej pamięci, niż ma karta. Aplikacja otworzy go w całości.`,
  getApp: 'Pobierz aplikację',
  torn: 'Jest rozdarty',
  tornText: 'Plik kończy się za wcześnie. Może nie pobrał się do końca.',
  empty: 'Jest pusty',
  emptyText: 'W tym pliku nic nie ma. Może nie pobrał się do końca.',
  another: 'Upuść inny',
  type: (type) => `Nie czytamy ${type}`,
  typeText: 'Przynieś .fig, .pen albo .svg. PNG też zadziała, jako obraz.'
}

const ru: ViewerWords = {
  viewer: 'Открытый файл',
  canvas: 'Страница',
  canvasHelp: 'Стрелки двигают, плюс и минус меняют масштаб, ноль показывает всё.',
  layers: 'Слои',
  page: 'Страница',
  counts: counts(
    'ru',
    { one: 'страница', few: 'страницы', other: 'страниц' },
    { one: 'слой', few: 'слоя', other: 'слоёв' }
  ),
  reading: 'Чтение файла',
  nothingUploaded: 'Ничего не отправлено. Проверьте без сети.',
  missing: (fonts) => `Нет в файле: ${fonts}. Нарисовано шрифтом Inter.`,
  looking: 'Вы смотрите. Чтобы рисовать, нужно приложение.',
  openInApp: 'Открыть в приложении',
  back: 'Назад на сайт',
  corners: 'Углы',
  copyCss: 'Копировать CSS',
  copied: 'Скопировано',
  png: 'PNG',
  noName: 'Слой без имени',
  refused: 'Не этот.',
  big: 'Слишком большой для вкладки',
  bigText: (size) => `В нём ${size}. Вкладка берёт до 200 МБ, приложение берёт целиком.`,
  heavyText: (size) =>
    `Этот весит ${size} и требует больше памяти, чем есть у вкладки. Приложение откроет его целиком.`,
  getApp: 'Скачать приложение',
  torn: 'Он порван',
  tornText: 'Файл обрывается раньше времени. Возможно, он скачался не до конца.',
  empty: 'Он пуст',
  emptyText: 'В этом файле ничего нет. Возможно, он скачался не до конца.',
  another: 'Бросить другой',
  type: (type) => `Мы не читаем ${type}`,
  typeText: 'Принесите .fig, .pen или .svg. PNG тоже подойдёт, как картинка.'
}

const WORDS: Record<string, ViewerWords> = { en, de, es, fr, it, pl, ru }

/** The words for a page's language, by its first part. */
export function viewerWords(language: string): ViewerWords {
  return WORDS[language.slice(0, 2)] ?? en
}

export const VIEWER_LANGUAGES = Object.keys(WORDS)
