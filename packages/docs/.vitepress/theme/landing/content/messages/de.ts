import type { LandingMessages } from './types'

export const de: LandingMessages = {
  stops: ['Zeichnen', 'Zurück', 'Farbe', 'Anstecken', 'Dateien', 'Holen'],
  map: 'Karte der Leinwand',
  dock: {
    label: 'Werkzeuge',
    move: 'Bewegen',
    box: 'Rahmen',
    text: 'Text',
    colour: 'Farbe',
    note: 'Notiz',
    previous: 'Vorige Station',
    next: 'Nächste Station',
    writeText: 'Schreib etwas',
    writeNote: 'Schreib eine Notiz',
    remove: 'Entfernen'
  },
  agents: 'Wähle einen Agenten',
  draw: {
    title: 'Zeichne einen Rahmen. Dein Agent füllt ihn.',
    lede: 'Pairdraw ist ein Design-Editor für dich und den Coding-Agenten, den du schon nutzt. Probier es gleich hier aus.',
    scripted: 'Diese Demo folgt einem Skript. In der App zeichnet dein eigener Agent.',
    draw: 'Zeichne einen Rahmen für mich',
    idea: 'hat eine Idee',
    drawing: 'zeichnet',
    done: 'fertig',
    you: 'Du',
    take: '.fig mitnehmen',
    again: 'Noch mal',
    failed: 'Die Datei konnte nicht erstellt werden. Versuch es noch einmal.'
  },
  rewind: {
    title: 'Dreh die Zeit zurück.',
    steps: ['Tasche und Getränke', 'Abholzeit', 'Notiz und Summe', 'Bezahlen-Button'],
    at: '{step} von {total}: {name}',
    count: '{step} von {total}',
    knob: 'Schritt des Agenten'
  },
  colour: {
    title: 'Wirf eine Farbe drauf.',
    lede: 'Alles, was die Farbe nutzt, zieht mit. Eine Farbe gegen deine Regeln prallt ab.',
    names: {
      cream: 'Creme',
      caramel: 'Karamell',
      lamp: 'Lampe',
      matcha: 'Matcha',
      night: 'Nacht',
      chili: 'Chili',
      sky: 'Himmel',
      sand: 'Sand'
    },
    where: '{colour} werfen auf',
    roles: {
      main: 'das Grün',
      button: 'die Buttons',
      paper: 'das Papier'
    },
    changed: '{colour} ist jetzt {role}.',
    refused: '{colour} ist abgeprallt: Text darauf käme nur auf {ratio}:1.'
  },
  plug: {
    title: 'Steck deinen Agenten an.',
    cable: 'Stecker',
    file: 'in {file}',
    copy: 'Kopieren',
    copied: 'Kopiert',
    connected: 'Verbunden. 3 Dateien offen.'
  },
  files: {
    title: 'Leg eine Datei ab. Nichts geht raus.',
    lede: 'Sie öffnet sich in diesem Tab und wird nie hochgeladen.',
    pick: 'Datei wählen',
    notLoaded:
      'Der Betrachter wurde nicht geladen. Prüfe deine Verbindung und versuche es noch einmal.',
    getApp: 'App holen',
    notes: [
      {
        question: 'Öffnet es Figma-Dateien?',
        answer: 'Es liest und speichert .fig und öffnet .pen.'
      },
      {
        question: 'Was sendet es nach Hause?',
        answer: 'Nichts darüber, wie du es nutzt. Keine Analytics, kein täglicher Ping.'
      },
      {
        question: 'Ist es kostenlos?',
        answer: 'Ja, und quelloffen unter der MIT-Lizenz.'
      },
      {
        question: 'Brauche ich einen API-Schlüssel?',
        answer: 'Nein. Dein Agent bringt seinen eigenen mit.'
      },
      {
        question: 'Kann ich rückgängig machen, was er getan hat?',
        answer: 'Ja. Jede Änderung eines Agenten ist ein Schritt zum Rückgängigmachen.'
      }
    ]
  },
  get: {
    title: 'Eine Leinwand. Für euch beide.',
    action: 'Holen',
    needs: {
      mac: 'Kostenlos für den Mac, ab macOS 13.',
      windows: 'Kostenlos für Windows ab Version 10.',
      linux: 'Kostenlos für Linux, ab Ubuntu 22.04 oder ähnlich neu.',
      any: 'Kostenlos für Mac, Windows und Linux.'
    },
    bend: 'Verbieg das Logo, wenn du schon hier bist.',
    handle: 'Logo verbiegen',
    send: 'An meinen Computer senden',
    sent: 'Link kopiert'
  },
  footer: {
    label: 'Website',
    privacy: 'Datenschutz',
    changelog: 'Änderungen',
    licence: 'MIT-Lizenz',
    language: 'Sprache'
  },
  download: {
    title: 'Nimm es mit nach Hause.',
    lede: '{version} ist kostenlos, quelloffen und braucht kein Konto.',
    needs: {
      mac: 'macOS 13 oder neuer',
      windows: 'Windows 10 oder neuer',
      linux: 'Ubuntu 22.04 oder ähnlich neu, WebKitGTK 2.38'
    },
    yours: 'Dein {platform}',
    arch: {
      appleSilicon: 'Apple silicon',
      intel: 'Intel',
      x64: 'x64',
      arm: 'ARM64'
    },
    get: '{file} für {platform} herunterladen',
    fromSource: 'Aus dem Quellcode bauen',
    beta: 'Zeig mir die Beta',
    noBeta: 'Gerade keine Beta',
    betaNote:
      'Eine stabile App aktualisiert sich nicht auf eine Beta. Installiere die Beta, um sie zu testen.',
    notes: 'Was ist neu',
    checksums: 'Prüfsummen',
    allFiles: 'Alle Dateien',
    unavailable:
      'Die Liste der Downloads konnte nicht geladen werden. Alle Dateien liegen auf GitHub.',
    onGitHub: 'Releases öffnen',
    phone: {
      title: 'Es lebt auf deinem Computer.',
      send: 'Schick dir den Link',
      share: 'Teilen',
      copy: 'Link kopieren',
      copied: 'Kopiert'
    }
  }
}
