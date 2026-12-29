import type { LandingMessages } from './types'

export const pl: LandingMessages = {
  stops: ['Rysuj', 'Cofnij', 'Kolor', 'Podłącz', 'Pliki', 'Pobierz'],
  map: 'Mapa płótna',
  dock: {
    label: 'Narzędzia',
    move: 'Przesuń',
    box: 'Ramka',
    text: 'Tekst',
    colour: 'Kolor',
    note: 'Notatka',
    previous: 'Poprzedni przystanek',
    next: 'Następny przystanek',
    writeText: 'Napisz coś',
    writeNote: 'Napisz notatkę',
    remove: 'Usuń'
  },
  agents: 'Wybierz agenta',
  draw: {
    title: 'Narysuj ramkę. Agent ją wypełni.',
    lede: 'Pairdraw to edytor graficzny dla Ciebie i agenta kodującego, którego już używasz. Wypróbuj go od razu tutaj.',
    scripted: 'To demo działa według skryptu. W aplikacji rysuje Twój własny agent.',
    draw: 'Narysuj ramkę za mnie',
    idea: 'ma pomysł',
    drawing: 'rysuje',
    done: 'gotowe',
    you: 'Ty',
    take: 'Weź plik .fig',
    again: 'Jeszcze raz',
    failed: 'Nie udało się utworzyć pliku. Spróbuj ponownie.'
  },
  rewind: {
    title: 'Cofnij to w czasie.',
    steps: ['torba i napoje', 'godzina odbioru', 'notatka i suma', 'przycisk płatności'],
    at: '{step} z {total}: {name}',
    count: '{step} z {total}',
    knob: 'Krok agenta'
  },
  colour: {
    title: 'Rzuć w to kolorem.',
    lede: 'Wszystko, co używa koloru, zmienia się razem z nim. Kolor spoza Twoich zasad się odbija.',
    names: {
      cream: 'krem',
      caramel: 'karmel',
      lamp: 'lampa',
      matcha: 'matcha',
      night: 'noc',
      chili: 'chili',
      sky: 'niebo',
      sand: 'piasek'
    },
    where: 'Rzuć: {colour}. Cel:',
    roles: {
      main: 'zieleń',
      button: 'przyciski',
      paper: 'papier'
    },
    changed: '{colour}: teraz to {role}.',
    refused: '{colour}: kolor się odbił, tekst na nim miałby tylko {ratio}:1.'
  },
  plug: {
    title: 'Podłącz agenta, którego masz.',
    cable: 'Wtyczka',
    file: 'w pliku {file}',
    copy: 'Kopiuj',
    copied: 'Skopiowano',
    connected: 'Połączono. Otwarte pliki: 3.'
  },
  files: {
    title: 'Upuść plik. Nic nie wychodzi.',
    lede: 'Otwiera się w tej karcie i nigdy nie jest wysyłany.',
    pick: 'Wybierz plik',
    notLoaded: 'Przeglądarka plików się nie wczytała. Sprawdź połączenie i spróbuj ponownie.',
    getApp: 'Pobierz aplikację',
    notes: [
      {
        question: 'Czy otwiera pliki z Figmy?',
        answer: 'Czyta i zapisuje .fig oraz otwiera .pen.'
      },
      {
        question: 'Co wysyła na zewnątrz?',
        answer: 'Nic o tym, jak go używasz. Bez analityki i codziennego pingu.'
      },
      {
        question: 'Czy jest darmowy?',
        answer: 'Tak, i ma otwarty kod na licencji MIT.'
      },
      {
        question: 'Czy potrzebuję klucza API?',
        answer: 'Nie. Agent ma własny.'
      },
      {
        question: 'Czy mogę cofnąć to, co zrobił?',
        answer: 'Tak. Każdą zmianę agenta cofasz jednym krokiem.'
      }
    ]
  },
  get: {
    title: 'Jedno płótno. Was dwoje.',
    action: 'Pobierz',
    needs: {
      mac: 'Za darmo na Maca, macOS 13 lub nowszy.',
      windows: 'Za darmo na Windows 10 lub nowszy.',
      linux: 'Za darmo na Linuksa, Ubuntu 22.04 lub równie nowy.',
      any: 'Za darmo na Maca, Windows i Linuksa.'
    },
    bend: 'Przy okazji wygnij logo.',
    handle: 'Wygnij logo',
    send: 'Wyślij na mój komputer',
    sent: 'Skopiowano link'
  },
  footer: {
    label: 'Strona',
    privacy: 'Prywatność',
    changelog: 'Zmiany',
    licence: 'Licencja MIT',
    language: 'Język'
  },
  download: {
    title: 'Zabierz go do domu.',
    lede: '{version} jest darmowy, ma otwarty kod i nie wymaga konta.',
    needs: {
      mac: 'macOS 13 lub nowszy',
      windows: 'Windows 10 lub nowszy',
      linux: 'Ubuntu 22.04 lub równie nowy, WebKitGTK 2.38'
    },
    yours: 'Twój {platform}',
    arch: {
      appleSilicon: 'Apple silicon',
      intel: 'Intel',
      x64: 'x64',
      arm: 'ARM64'
    },
    get: 'Pobierz {file} na {platform}',
    fromSource: 'Zbuduj ze źródeł',
    beta: 'Pokaż mi wersję beta',
    noBeta: 'Teraz nie ma wersji beta',
    betaNote:
      'Stabilna aplikacja nie aktualizuje się do wersji beta. Zainstaluj ją, aby wypróbować.',
    notes: 'Co nowego',
    checksums: 'Sumy kontrolne',
    allFiles: 'Wszystkie pliki',
    unavailable: 'Nie udało się wczytać listy plików. Wszystkie są na GitHubie.',
    onGitHub: 'Otwórz wydania',
    phone: {
      title: 'Mieszka na Twoim komputerze.',
      send: 'Wyślij sobie link',
      share: 'Udostępnij',
      copy: 'Kopiuj link',
      copied: 'Skopiowano'
    }
  }
}
