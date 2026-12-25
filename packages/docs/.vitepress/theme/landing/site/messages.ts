/**
 * The words around every page: the header, the page that does not exist, and the examples in
 * the docs. English is the source; every other language has the same keys.
 */
const en = {
  stops: ['Draw', 'Rewind', 'Colour', 'Plug in', 'Files', 'Get it'],
  contents: 'Contents',
  next: 'Next',
  docs: 'Docs',
  download: 'Download',
  github: 'GitHub',
  menu: 'Menu',
  close: 'Close',
  home: 'Pairdraw, home',
  appearance: 'Light or dark',
  language: 'Language',
  search: 'Search',
  site: 'Site',
  notFound: {
    title: 'Nobody drew this page.',
    back: 'Back to the canvas',
    looking: 'looking'
  },
  play: {
    label: 'Try it',
    say: 'Say it to your agent',
    agent: 'Agent',
    copy: 'Copy',
    copied: 'Copied',
    pull: 'Pull the gap',
    code: 'Code',
    sliders: {
      gap: 'Gap',
      radius: 'Corners',
      size: 'Size'
    },
    choices: {
      row: 'Row',
      column: 'Column',
      wrap: 'Wrap',
      rectangle: 'Rectangle',
      ellipse: 'Ellipse',
      left: 'Left',
      center: 'Centre',
      right: 'Right'
    },
    ask: {
      'auto-layout': {
        row: 'Put these three cards in a row with a gap of {value}',
        column: 'Stack these three cards with a gap of {value}',
        wrap: 'Let these three cards wrap with a gap of {value}'
      },
      shapes: {
        rectangle: 'Draw a green rectangle with corners of {value}',
        ellipse: 'Draw a green ellipse of 240 by 180'
      },
      text: {
        left: 'Set this title in {value} pixels, aligned left',
        center: 'Set this title in {value} pixels, centred',
        right: 'Set this title in {value} pixels, aligned right'
      }
    }
  }
}

export type SiteMessages = typeof en

export const siteMessages: Record<'en' | 'de' | 'es' | 'fr' | 'it' | 'pl' | 'ru', SiteMessages> = {
  en,
  de: {
    stops: ['Zeichnen', 'Zurück', 'Farbe', 'Anstecken', 'Dateien', 'Holen'],
    contents: 'Inhalt',
    next: 'Weiter',
    docs: 'Doku',
    download: 'Herunterladen',
    github: 'GitHub',
    menu: 'Menü',
    close: 'Schließen',
    home: 'Pairdraw, Startseite',
    appearance: 'Hell oder dunkel',
    language: 'Sprache',
    search: 'Suchen',
    site: 'Website',
    notFound: {
      title: 'Diese Seite hat niemand gezeichnet.',
      back: 'Zurück zur Leinwand',
      looking: 'sucht'
    },
    play: {
      label: 'Ausprobieren',
      say: 'Sag es deinem Agenten',
      agent: 'Agent',
      copy: 'Kopieren',
      copied: 'Kopiert',
      pull: 'Zieh am Abstand',
      code: 'Code',
      sliders: {
        gap: 'Abstand',
        radius: 'Ecken',
        size: 'Größe'
      },
      choices: {
        row: 'Zeile',
        column: 'Spalte',
        wrap: 'Umbruch',
        rectangle: 'Rechteck',
        ellipse: 'Ellipse',
        left: 'Links',
        center: 'Mitte',
        right: 'Rechts'
      },
      ask: {
        'auto-layout': {
          row: 'Setze diese drei Karten in eine Zeile mit {value} Abstand',
          column: 'Staple diese drei Karten mit {value} Abstand',
          wrap: 'Lass diese drei Karten umbrechen, mit {value} Abstand'
        },
        shapes: {
          rectangle: 'Zeichne ein grünes Rechteck mit Eckenradius {value}',
          ellipse: 'Zeichne eine grüne Ellipse von 240 mal 180'
        },
        text: {
          left: 'Setze diesen Titel in {value} Pixeln, linksbündig',
          center: 'Setze diesen Titel in {value} Pixeln, zentriert',
          right: 'Setze diesen Titel in {value} Pixeln, rechtsbündig'
        }
      }
    }
  },
  es: {
    stops: ['Dibuja', 'Rebobina', 'Color', 'Conecta', 'Archivos', 'Consíguelo'],
    contents: 'Contenido',
    next: 'Siguiente',
    docs: 'Docs',
    download: 'Descargar',
    github: 'GitHub',
    menu: 'Menú',
    close: 'Cerrar',
    home: 'Pairdraw, inicio',
    appearance: 'Claro u oscuro',
    language: 'Idioma',
    search: 'Buscar',
    site: 'Sitio',
    notFound: {
      title: 'Nadie dibujó esta página.',
      back: 'Volver al lienzo',
      looking: 'buscando'
    },
    play: {
      label: 'Pruébalo',
      say: 'Díselo a tu agente',
      agent: 'Agente',
      copy: 'Copiar',
      copied: 'Copiado',
      pull: 'Tira del espacio',
      code: 'Código',
      sliders: {
        gap: 'Espacio',
        radius: 'Esquinas',
        size: 'Tamaño'
      },
      choices: {
        row: 'Fila',
        column: 'Columna',
        wrap: 'Ajuste',
        rectangle: 'Rectángulo',
        ellipse: 'Elipse',
        left: 'Izquierda',
        center: 'Centro',
        right: 'Derecha'
      },
      ask: {
        'auto-layout': {
          row: 'Pon estas tres tarjetas en fila con un espacio de {value}',
          column: 'Apila estas tres tarjetas con un espacio de {value}',
          wrap: 'Deja que estas tres tarjetas salten de línea con un espacio de {value}'
        },
        shapes: {
          rectangle: 'Dibuja un rectángulo verde con esquinas de {value}',
          ellipse: 'Dibuja una elipse verde de 240 por 180'
        },
        text: {
          left: 'Pon este título a {value} píxeles, alineado a la izquierda',
          center: 'Pon este título a {value} píxeles, centrado',
          right: 'Pon este título a {value} píxeles, alineado a la derecha'
        }
      }
    }
  },
  fr: {
    stops: ['Dessiner', 'Rembobiner', 'Couleur', 'Brancher', 'Fichiers', 'Obtenir'],
    contents: 'Sommaire',
    next: 'Suivant',
    docs: 'Docs',
    download: 'Télécharger',
    github: 'GitHub',
    menu: 'Menu',
    close: 'Fermer',
    home: 'Pairdraw, accueil',
    appearance: 'Clair ou sombre',
    language: 'Langue',
    search: 'Rechercher',
    site: 'Site',
    notFound: {
      title: 'Personne n’a dessiné cette page.',
      back: 'Retour au canevas',
      looking: 'cherche'
    },
    play: {
      label: 'Essayez',
      say: 'Dites-le à votre agent',
      agent: 'Agent',
      copy: 'Copier',
      copied: 'Copié',
      pull: 'Tirez l’espace',
      code: 'Code',
      sliders: {
        gap: 'Espace',
        radius: 'Coins',
        size: 'Taille'
      },
      choices: {
        row: 'Ligne',
        column: 'Colonne',
        wrap: 'Retour',
        rectangle: 'Rectangle',
        ellipse: 'Ellipse',
        left: 'Gauche',
        center: 'Centre',
        right: 'Droite'
      },
      ask: {
        'auto-layout': {
          row: 'Mets ces trois cartes en ligne avec un espace de {value}',
          column: 'Empile ces trois cartes avec un espace de {value}',
          wrap: 'Laisse ces trois cartes passer à la ligne avec un espace de {value}'
        },
        shapes: {
          rectangle: 'Dessine un rectangle vert avec des coins de {value}',
          ellipse: 'Dessine une ellipse verte de 240 sur 180'
        },
        text: {
          left: 'Mets ce titre en {value} pixels, aligné à gauche',
          center: 'Mets ce titre en {value} pixels, centré',
          right: 'Mets ce titre en {value} pixels, aligné à droite'
        }
      }
    }
  },
  it: {
    stops: ['Disegna', 'Riavvolgi', 'Colore', 'Collega', 'File', 'Prendilo'],
    contents: 'Indice',
    next: 'Avanti',
    docs: 'Docs',
    download: 'Scarica',
    github: 'GitHub',
    menu: 'Menu',
    close: 'Chiudi',
    home: 'Pairdraw, inizio',
    appearance: 'Chiaro o scuro',
    language: 'Lingua',
    search: 'Cerca',
    site: 'Sito',
    notFound: {
      title: 'Nessuno ha disegnato questa pagina.',
      back: 'Torna alla tela',
      looking: 'cerca'
    },
    play: {
      label: 'Provalo',
      say: 'Dillo al tuo agente',
      agent: 'Agente',
      copy: 'Copia',
      copied: 'Copiato',
      pull: 'Tira lo spazio',
      code: 'Codice',
      sliders: {
        gap: 'Spazio',
        radius: 'Angoli',
        size: 'Dimensione'
      },
      choices: {
        row: 'Riga',
        column: 'Colonna',
        wrap: 'A capo',
        rectangle: 'Rettangolo',
        ellipse: 'Ellisse',
        left: 'Sinistra',
        center: 'Centro',
        right: 'Destra'
      },
      ask: {
        'auto-layout': {
          row: 'Metti queste tre schede in riga con uno spazio di {value}',
          column: 'Impila queste tre schede con uno spazio di {value}',
          wrap: 'Manda a capo queste tre schede con uno spazio di {value}'
        },
        shapes: {
          rectangle: 'Disegna un rettangolo verde con angoli di {value}',
          ellipse: 'Disegna un’ellisse verde di 240 per 180'
        },
        text: {
          left: 'Imposta questo titolo a {value} pixel, allineato a sinistra',
          center: 'Imposta questo titolo a {value} pixel, centrato',
          right: 'Imposta questo titolo a {value} pixel, allineato a destra'
        }
      }
    }
  },
  pl: {
    stops: ['Rysuj', 'Cofnij', 'Kolor', 'Podłącz', 'Pliki', 'Pobierz'],
    contents: 'Spis treści',
    next: 'Dalej',
    docs: 'Dokumentacja',
    download: 'Pobierz',
    github: 'GitHub',
    menu: 'Menu',
    close: 'Zamknij',
    home: 'Pairdraw, start',
    appearance: 'Jasny lub ciemny',
    language: 'Język',
    search: 'Szukaj',
    site: 'Strona',
    notFound: {
      title: 'Nikt nie narysował tej strony.',
      back: 'Wróć na płótno',
      looking: 'szuka'
    },
    play: {
      label: 'Wypróbuj',
      say: 'Powiedz to agentowi',
      agent: 'Agent',
      copy: 'Kopiuj',
      copied: 'Skopiowano',
      pull: 'Pociągnij odstęp',
      code: 'Kod',
      sliders: {
        gap: 'Odstęp',
        radius: 'Rogi',
        size: 'Rozmiar'
      },
      choices: {
        row: 'Rząd',
        column: 'Kolumna',
        wrap: 'Zawijanie',
        rectangle: 'Prostokąt',
        ellipse: 'Elipsa',
        left: 'Do lewej',
        center: 'Środek',
        right: 'Do prawej'
      },
      ask: {
        'auto-layout': {
          row: 'Ustaw te trzy karty w rzędzie z odstępem {value}',
          column: 'Ułóż te trzy karty w kolumnie z odstępem {value}',
          wrap: 'Zawijaj te trzy karty z odstępem {value}'
        },
        shapes: {
          rectangle: 'Narysuj zielony prostokąt z rogami {value}',
          ellipse: 'Narysuj zieloną elipsę 240 na 180'
        },
        text: {
          left: 'Ustaw ten tytuł na {value} pikseli, do lewej',
          center: 'Ustaw ten tytuł na {value} pikseli, na środku',
          right: 'Ustaw ten tytuł na {value} pikseli, do prawej'
        }
      }
    }
  },
  ru: {
    stops: ['Рисуйте', 'Назад', 'Цвет', 'Агент', 'Файлы', 'Скачать'],
    contents: 'Содержание',
    next: 'Дальше',
    docs: 'Документация',
    download: 'Скачать',
    github: 'GitHub',
    menu: 'Меню',
    close: 'Закрыть',
    home: 'Pairdraw, на главную',
    appearance: 'Светлая или тёмная',
    language: 'Язык',
    search: 'Поиск',
    site: 'Сайт',
    notFound: {
      title: 'Эту страницу никто не нарисовал.',
      back: 'Назад на холст',
      looking: 'ищет'
    },
    play: {
      label: 'Попробуйте',
      say: 'Скажите это агенту',
      agent: 'Агент',
      copy: 'Копировать',
      copied: 'Скопировано',
      pull: 'Потяните отступ',
      code: 'Код',
      sliders: {
        gap: 'Отступ',
        radius: 'Углы',
        size: 'Размер'
      },
      choices: {
        row: 'Строка',
        column: 'Столбец',
        wrap: 'Перенос',
        rectangle: 'Прямоугольник',
        ellipse: 'Эллипс',
        left: 'Слева',
        center: 'По центру',
        right: 'Справа'
      },
      ask: {
        'auto-layout': {
          row: 'Поставь эти три карточки в ряд с отступом {value}',
          column: 'Поставь эти три карточки в столбец с отступом {value}',
          wrap: 'Переноси эти три карточки с отступом {value}'
        },
        shapes: {
          rectangle: 'Нарисуй зелёный прямоугольник с углами {value}',
          ellipse: 'Нарисуй зелёный эллипс 240 на 180'
        },
        text: {
          left: 'Сделай этот заголовок {value} пикселей, слева',
          center: 'Сделай этот заголовок {value} пикселей, по центру',
          right: 'Сделай этот заголовок {value} пикселей, справа'
        }
      }
    }
  }
}

export function siteMessagesFor(lang: string): SiteMessages {
  return Object.entries(siteMessages).find(([key]) => key === lang)?.[1] ?? en
}
