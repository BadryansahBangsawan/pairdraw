import type { LandingMessages } from './types'

export const en: LandingMessages = {
  stops: ['Draw', 'Rewind', 'Colour', 'Plug in', 'Files', 'Get it'],
  map: 'Map of the canvas',
  dock: {
    label: 'Tools',
    move: 'Move',
    box: 'Box',
    text: 'Text',
    colour: 'Colour',
    note: 'Note',
    previous: 'Previous stop',
    next: 'Next stop',
    writeText: 'Write something',
    writeNote: 'Write a note',
    remove: 'Remove'
  },
  agents: 'Pick an agent',
  draw: {
    title: 'Draw a box. Your agent fills it.',
    lede: 'Pairdraw is a design editor for you and the coding agent you already use. Try it right here.',
    scripted: 'This demo is scripted. In the app, your own agent draws.',
    draw: 'Draw a box for me',
    idea: 'has an idea',
    drawing: 'drawing',
    done: 'done',
    you: 'You',
    take: 'Take the .fig',
    again: 'Again',
    failed: 'The file could not be made. Try again.'
  },
  rewind: {
    title: 'Pull it back in time.',
    steps: ['bag and drinks', 'pick-up time', 'note and total', 'pay button'],
    at: '{step} of {total}: {name}',
    count: '{step} of {total}',
    knob: 'Step of the agent'
  },
  colour: {
    title: 'Throw a colour at it.',
    lede: 'Everything that uses the colour follows. A colour outside your rules bounces back.',
    names: {
      cream: 'cream',
      caramel: 'caramel',
      lamp: 'lamp',
      matcha: 'matcha',
      night: 'night',
      chili: 'chili',
      sky: 'sky',
      sand: 'sand'
    },
    where: 'Throw {colour} at',
    roles: {
      main: 'the green',
      button: 'the buttons',
      paper: 'the paper'
    },
    changed: '{colour} is now {role}.',
    refused: '{colour} bounced back: text on it would only reach {ratio}:1.'
  },
  plug: {
    title: 'Plug in the agent you have.',
    cable: 'Plug',
    file: 'in {file}',
    copy: 'Copy',
    copied: 'Copied',
    connected: 'Connected. 3 files open.'
  },
  files: {
    title: 'Drop a file. Nothing leaves.',
    lede: 'It opens in this tab and is never uploaded.',
    pick: 'Pick a file',
    notLoaded: 'The viewer did not load. Check your connection and try again.',
    getApp: 'Get the app',
    notes: [
      {
        question: 'Does it open Figma files?',
        answer: 'It reads and saves .fig, and opens .pen.'
      },
      {
        question: 'What does it send home?',
        answer: 'Nothing about how you use it. No analytics, no daily ping.'
      },
      {
        question: 'Is it free?',
        answer: 'Yes, and open source under the MIT licence.'
      },
      {
        question: 'Do I need an API key?',
        answer: 'No. Your agent brings its own.'
      },
      {
        question: 'Can I undo what it did?',
        answer: 'Yes. Every change an agent makes is one undo step.'
      }
    ]
  },
  get: {
    title: 'One canvas. Both of you.',
    action: 'Get it',
    needs: {
      mac: 'Free for Mac, macOS 13 or later.',
      windows: 'Free for Windows 10 or later.',
      linux: 'Free for Linux, Ubuntu 22.04 or as new.',
      any: 'Free for Mac, Windows and Linux.'
    },
    bend: 'Bend the logo while you are here.',
    handle: 'Bend the logo',
    send: 'Send it to my computer',
    sent: 'Link copied'
  },
  footer: {
    label: 'Site',
    privacy: 'Privacy',
    changelog: 'Changelog',
    licence: 'MIT licence',
    language: 'Language'
  },
  download: {
    title: 'Take it home.',
    lede: '{version} is free, open source and asks for no account.',
    needs: {
      mac: 'macOS 13 or later',
      windows: 'Windows 10 or later',
      linux: 'Ubuntu 22.04 or as new, WebKitGTK 2.38'
    },
    yours: 'Your {platform}',
    arch: {
      appleSilicon: 'Apple silicon',
      intel: 'Intel',
      x64: 'x64',
      arm: 'ARM64'
    },
    get: 'Download {file} for {platform}',
    fromSource: 'Build it from source',
    beta: 'Show me the beta',
    noBeta: 'No beta right now',
    betaNote: 'A stable app does not update to a beta. Install the beta to try it.',
    notes: 'What is new',
    checksums: 'Checksums',
    allFiles: 'Every file',
    unavailable: 'The list of downloads could not be loaded. Every file is on GitHub.',
    onGitHub: 'Open the releases',
    phone: {
      title: 'It lives on your computer.',
      send: 'Send yourself the link',
      share: 'Share',
      copy: 'Copy link',
      copied: 'Copied'
    }
  }
}
