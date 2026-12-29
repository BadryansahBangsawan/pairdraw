import type { LandingMessages } from './types'

export const fr: LandingMessages = {
  stops: ['Dessiner', 'Rembobiner', 'Couleur', 'Brancher', 'Fichiers', 'Obtenir'],
  map: 'Carte du canevas',
  dock: {
    label: 'Outils',
    move: 'Déplacer',
    box: 'Cadre',
    text: 'Texte',
    colour: 'Couleur',
    note: 'Note',
    previous: 'Étape précédente',
    next: 'Étape suivante',
    writeText: 'Écrivez quelque chose',
    writeNote: 'Écrivez une note',
    remove: 'Retirer'
  },
  agents: 'Choisissez un agent',
  draw: {
    title: 'Dessinez un cadre. Votre agent le remplit.',
    lede: 'Pairdraw est un éditeur de design pour vous et l’agent de code que vous utilisez déjà. Essayez-le ici même.',
    scripted: 'Cette démo suit un script. Dans l’app, c’est votre propre agent qui dessine.',
    draw: 'Dessiner un cadre pour moi',
    idea: 'a une idée',
    drawing: 'dessine',
    done: 'terminé',
    you: 'Vous',
    take: 'Prendre le .fig',
    again: 'Encore',
    failed: 'Le fichier n’a pas pu être créé. Réessayez.'
  },
  rewind: {
    title: 'Remontez le temps.',
    steps: ['panier et boissons', 'heure de retrait', 'note et total', 'bouton de paiement'],
    at: '{step} sur {total} : {name}',
    count: '{step} sur {total}',
    knob: 'Étape de l’agent'
  },
  colour: {
    title: 'Lancez-lui une couleur.',
    lede: 'Tout ce qui utilise la couleur suit. Une couleur hors de vos règles rebondit.',
    names: {
      cream: 'crème',
      caramel: 'caramel',
      lamp: 'lampe',
      matcha: 'matcha',
      night: 'nuit',
      chili: 'piment',
      sky: 'ciel',
      sand: 'sable'
    },
    where: 'Lancer {colour} sur',
    roles: {
      main: 'le vert',
      button: 'les boutons',
      paper: 'le papier'
    },
    changed: '{colour} : c’est maintenant {role}.',
    refused: '{colour} a rebondi : le texte n’y atteindrait que {ratio}:1.'
  },
  plug: {
    title: 'Branchez l’agent que vous avez.',
    cable: 'Fiche',
    file: 'dans {file}',
    copy: 'Copier',
    copied: 'Copié',
    connected: 'Connecté. 3 fichiers ouverts.'
  },
  files: {
    title: 'Déposez un fichier. Rien ne sort.',
    lede: 'Il s’ouvre dans cet onglet et n’est jamais envoyé.',
    pick: 'Choisir un fichier',
    notLoaded: 'La visionneuse ne s’est pas chargée. Vérifiez votre connexion et réessayez.',
    getApp: 'Obtenir l’app',
    notes: [
      {
        question: 'Ouvre-t-il les fichiers Figma ?',
        answer: 'Il lit et enregistre les .fig, et ouvre les .pen.'
      },
      {
        question: 'Qu’envoie-t-il chez lui ?',
        answer: 'Rien sur votre utilisation. Ni statistiques, ni ping quotidien.'
      },
      {
        question: 'Est-ce gratuit ?',
        answer: 'Oui, et open source sous licence MIT.'
      },
      {
        question: 'Me faut-il une clé API ?',
        answer: 'Non. Votre agent apporte la sienne.'
      },
      {
        question: 'Puis-je annuler ce qu’il a fait ?',
        answer: 'Oui. Chaque modification d’un agent s’annule en une étape.'
      }
    ]
  },
  get: {
    title: 'Un canevas. Vous deux.',
    action: 'Obtenir',
    needs: {
      mac: 'Gratuit pour Mac, macOS 13 ou ultérieur.',
      windows: 'Gratuit pour Windows 10 ou ultérieur.',
      linux: 'Gratuit pour Linux, Ubuntu 22.04 ou aussi récent.',
      any: 'Gratuit pour Mac, Windows et Linux.'
    },
    bend: 'Pliez le logo tant que vous êtes là.',
    handle: 'Plier le logo',
    send: 'Envoyer à mon ordinateur',
    sent: 'Lien copié'
  },
  footer: {
    label: 'Site',
    privacy: 'Confidentialité',
    changelog: 'Nouveautés',
    licence: 'Licence MIT',
    language: 'Langue'
  },
  download: {
    title: 'Emportez-le chez vous.',
    lede: '{version} est gratuit, open source et ne demande aucun compte.',
    needs: {
      mac: 'macOS 13 ou ultérieur',
      windows: 'Windows 10 ou ultérieur',
      linux: 'Ubuntu 22.04 ou aussi récent, WebKitGTK 2.38'
    },
    yours: 'Votre {platform}',
    arch: {
      appleSilicon: 'Apple silicon',
      intel: 'Intel',
      x64: 'x64',
      arm: 'ARM64'
    },
    get: 'Télécharger {file} pour {platform}',
    fromSource: 'Compiler depuis les sources',
    beta: 'Montrez-moi la bêta',
    noBeta: 'Pas de bêta pour le moment',
    betaNote: 'Une app stable ne passe pas à une bêta. Installez la bêta pour l’essayer.',
    notes: 'Nouveautés',
    checksums: 'Sommes de contrôle',
    allFiles: 'Tous les fichiers',
    unavailable:
      'La liste des téléchargements n’a pas pu être chargée. Tous les fichiers sont sur GitHub.',
    onGitHub: 'Ouvrir les versions',
    phone: {
      title: 'Il vit sur votre ordinateur.',
      send: 'Envoyez-vous le lien',
      share: 'Partager',
      copy: 'Copier le lien',
      copied: 'Copié'
    }
  }
}
