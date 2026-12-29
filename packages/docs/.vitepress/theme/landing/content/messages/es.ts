import type { LandingMessages } from './types'

export const es: LandingMessages = {
  stops: ['Dibuja', 'Rebobina', 'Color', 'Conecta', 'Archivos', 'Consíguelo'],
  map: 'Mapa del lienzo',
  dock: {
    label: 'Herramientas',
    move: 'Mover',
    box: 'Marco',
    text: 'Texto',
    colour: 'Color',
    note: 'Nota',
    previous: 'Parada anterior',
    next: 'Parada siguiente',
    writeText: 'Escribe algo',
    writeNote: 'Escribe una nota',
    remove: 'Quitar'
  },
  agents: 'Elige un agente',
  draw: {
    title: 'Dibuja un marco. Tu agente lo llena.',
    lede: 'Pairdraw es un editor de diseño para ti y el agente de programación que ya usas. Pruébalo aquí mismo.',
    scripted: 'Esta demo sigue un guion. En la app dibuja tu propio agente.',
    draw: 'Dibuja un marco por mí',
    idea: 'tiene una idea',
    drawing: 'dibujando',
    done: 'listo',
    you: 'Tú',
    take: 'Llévate el .fig',
    again: 'Otra vez',
    failed: 'No se pudo crear el archivo. Inténtalo de nuevo.'
  },
  rewind: {
    title: 'Vuelve atrás en el tiempo.',
    steps: ['bolsa y bebidas', 'hora de recogida', 'nota y total', 'botón de pago'],
    at: '{step} de {total}: {name}',
    count: '{step} de {total}',
    knob: 'Paso del agente'
  },
  colour: {
    title: 'Lánzale un color.',
    lede: 'Todo lo que usa el color cambia con él. Un color fuera de tus reglas rebota.',
    names: {
      cream: 'crema',
      caramel: 'caramelo',
      lamp: 'lámpara',
      matcha: 'matcha',
      night: 'noche',
      chili: 'chile',
      sky: 'cielo',
      sand: 'arena'
    },
    where: 'Lanzar {colour} a',
    roles: {
      main: 'el verde',
      button: 'los botones',
      paper: 'el papel'
    },
    changed: '{colour} es ahora {role}.',
    refused: '{colour} rebotó: el texto encima solo llegaría a {ratio}:1.'
  },
  plug: {
    title: 'Conecta el agente que tienes.',
    cable: 'Enchufe',
    file: 'en {file}',
    copy: 'Copiar',
    copied: 'Copiado',
    connected: 'Conectado. 3 archivos abiertos.'
  },
  files: {
    title: 'Suelta un archivo. Nada sale de aquí.',
    lede: 'Se abre en esta pestaña y nunca se sube.',
    pick: 'Elegir un archivo',
    notLoaded: 'El visor no se ha cargado. Revisa tu conexión e inténtalo de nuevo.',
    getApp: 'Conseguir la app',
    notes: [
      {
        question: '¿Abre archivos de Figma?',
        answer: 'Lee y guarda .fig, y abre .pen.'
      },
      {
        question: '¿Qué envía?',
        answer: 'Nada sobre cómo lo usas. Sin analíticas ni ping diario.'
      },
      {
        question: '¿Es gratis?',
        answer: 'Sí, y de código abierto con licencia MIT.'
      },
      {
        question: '¿Necesito una clave de API?',
        answer: 'No. Tu agente trae la suya.'
      },
      {
        question: '¿Puedo deshacer lo que hizo?',
        answer: 'Sí. Cada cambio de un agente es un paso que puedes deshacer.'
      }
    ]
  },
  get: {
    title: 'Un lienzo. Los dos.',
    action: 'Consíguelo',
    needs: {
      mac: 'Gratis para Mac, macOS 13 o posterior.',
      windows: 'Gratis para Windows 10 o posterior.',
      linux: 'Gratis para Linux, Ubuntu 22.04 o igual de reciente.',
      any: 'Gratis para Mac, Windows y Linux.'
    },
    bend: 'Dobla el logo ya que estás aquí.',
    handle: 'Doblar el logo',
    send: 'Enviar a mi ordenador',
    sent: 'Enlace copiado'
  },
  footer: {
    label: 'Sitio',
    privacy: 'Privacidad',
    changelog: 'Cambios',
    licence: 'Licencia MIT',
    language: 'Idioma'
  },
  download: {
    title: 'Llévatelo a casa.',
    lede: '{version} es gratis, de código abierto y no pide cuenta.',
    needs: {
      mac: 'macOS 13 o posterior',
      windows: 'Windows 10 o posterior',
      linux: 'Ubuntu 22.04 o igual de reciente, WebKitGTK 2.38'
    },
    yours: 'Tu {platform}',
    arch: {
      appleSilicon: 'Apple silicon',
      intel: 'Intel',
      x64: 'x64',
      arm: 'ARM64'
    },
    get: 'Descargar {file} para {platform}',
    fromSource: 'Compilar desde el código',
    beta: 'Muéstrame la beta',
    noBeta: 'Ahora no hay beta',
    betaNote: 'Una app estable no se actualiza a una beta. Instala la beta para probarla.',
    notes: 'Novedades',
    checksums: 'Sumas de verificación',
    allFiles: 'Todos los archivos',
    unavailable: 'No se pudo cargar la lista de descargas. Todos los archivos están en GitHub.',
    onGitHub: 'Abrir las versiones',
    phone: {
      title: 'Vive en tu ordenador.',
      send: 'Envíate el enlace',
      share: 'Compartir',
      copy: 'Copiar enlace',
      copied: 'Copiado'
    }
  }
}
