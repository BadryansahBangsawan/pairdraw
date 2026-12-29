import type { LandingMessages } from './types'

export const it: LandingMessages = {
  stops: ['Disegna', 'Riavvolgi', 'Colore', 'Collega', 'File', 'Prendilo'],
  map: 'Mappa della tela',
  dock: {
    label: 'Strumenti',
    move: 'Sposta',
    box: 'Riquadro',
    text: 'Testo',
    colour: 'Colore',
    note: 'Nota',
    previous: 'Tappa precedente',
    next: 'Tappa successiva',
    writeText: 'Scrivi qualcosa',
    writeNote: 'Scrivi una nota',
    remove: 'Rimuovi'
  },
  agents: 'Scegli un agente',
  draw: {
    title: 'Disegna un riquadro. Il tuo agente lo riempie.',
    lede: 'Pairdraw è un editor di design per te e per l’agente di programmazione che usi già. Provalo qui.',
    scripted: 'Questa demo segue un copione. Nell’app disegna il tuo agente.',
    draw: 'Disegna un riquadro per me',
    idea: 'ha un’idea',
    drawing: 'disegna',
    done: 'fatto',
    you: 'Tu',
    take: 'Prendi il .fig',
    again: 'Ancora',
    failed: 'Non è stato possibile creare il file. Riprova.'
  },
  rewind: {
    title: 'Riportalo indietro nel tempo.',
    steps: ['borsa e bevande', 'orario di ritiro', 'nota e totale', 'pulsante di pagamento'],
    at: '{step} di {total}: {name}',
    count: '{step} di {total}',
    knob: 'Passo dell’agente'
  },
  colour: {
    title: 'Lanciagli un colore.',
    lede: 'Tutto ciò che usa il colore lo segue. Un colore fuori dalle tue regole rimbalza.',
    names: {
      cream: 'crema',
      caramel: 'caramello',
      lamp: 'lampada',
      matcha: 'matcha',
      night: 'notte',
      chili: 'peperoncino',
      sky: 'cielo',
      sand: 'sabbia'
    },
    where: 'Lancia {colour} su',
    roles: {
      main: 'il verde',
      button: 'i pulsanti',
      paper: 'la carta'
    },
    changed: '{colour} ora è {role}.',
    refused: '{colour} è rimbalzato: il testo sopra arriverebbe solo a {ratio}:1.'
  },
  plug: {
    title: 'Collega l’agente che hai.',
    cable: 'Spina',
    file: 'in {file}',
    copy: 'Copia',
    copied: 'Copiato',
    connected: 'Connesso. 3 file aperti.'
  },
  files: {
    title: 'Lascia un file. Non esce niente.',
    lede: 'Si apre in questa scheda e non viene mai caricato.',
    pick: 'Scegli un file',
    notLoaded: 'Il visualizzatore non si è caricato. Controlla la connessione e riprova.',
    getApp: 'Prendi l’app',
    notes: [
      {
        question: 'Apre i file di Figma?',
        answer: 'Legge e salva i .fig e apre i .pen.'
      },
      {
        question: 'Che cosa invia?',
        answer: 'Niente su come lo usi. Nessuna analisi, nessun ping quotidiano.'
      },
      {
        question: 'È gratuito?',
        answer: 'Sì, e open source con licenza MIT.'
      },
      {
        question: 'Mi serve una chiave API?',
        answer: 'No. Il tuo agente porta la sua.'
      },
      {
        question: 'Posso annullare quello che ha fatto?',
        answer: 'Sì. Ogni modifica di un agente è un solo passo da annullare.'
      }
    ]
  },
  get: {
    title: 'Una tela. Tutti e due.',
    action: 'Prendilo',
    needs: {
      mac: 'Gratis per Mac, macOS 13 o successivo.',
      windows: 'Gratis per Windows 10 o successivo.',
      linux: 'Gratis per Linux, Ubuntu 22.04 o altrettanto recente.',
      any: 'Gratis per Mac, Windows e Linux.'
    },
    bend: 'Piega il logo già che ci sei.',
    handle: 'Piega il logo',
    send: 'Invia al mio computer',
    sent: 'Link copiato'
  },
  footer: {
    label: 'Sito',
    privacy: 'Privacy',
    changelog: 'Novità',
    licence: 'Licenza MIT',
    language: 'Lingua'
  },
  download: {
    title: 'Portalo a casa.',
    lede: '{version} è gratuito, open source e non chiede un account.',
    needs: {
      mac: 'macOS 13 o successivo',
      windows: 'Windows 10 o successivo',
      linux: 'Ubuntu 22.04 o altrettanto recente, WebKitGTK 2.38'
    },
    yours: 'Il tuo {platform}',
    arch: {
      appleSilicon: 'Apple silicon',
      intel: 'Intel',
      x64: 'x64',
      arm: 'ARM64'
    },
    get: 'Scarica {file} per {platform}',
    fromSource: 'Compila dal sorgente',
    beta: 'Mostrami la beta',
    noBeta: 'Nessuna beta al momento',
    betaNote: 'Un’app stabile non passa a una beta. Installa la beta per provarla.',
    notes: 'Novità',
    checksums: 'Checksum',
    allFiles: 'Tutti i file',
    unavailable:
      'Non è stato possibile caricare l’elenco dei download. Tutti i file sono su GitHub.',
    onGitHub: 'Apri le versioni',
    phone: {
      title: 'Vive sul tuo computer.',
      send: 'Mandati il link',
      share: 'Condividi',
      copy: 'Copia link',
      copied: 'Copiato'
    }
  }
}
