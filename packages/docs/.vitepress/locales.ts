import {
  DE,
  DE_PROG,
  ES,
  ES_PROG,
  FR,
  FR_PROG,
  IT,
  IT_PROG,
  PL,
  PL_PROG,
  RU,
  RU_PROG,
  SITE_GROUPS
} from './labels.ts'
import { localeThemeConfig } from './locale-theme.ts'

export const docsLocales = {
  root: {
    label: 'English',
    lang: 'en'
  },
  de: {
    label: 'Deutsch',
    lang: 'de',
    description: 'Quelloffener Design-Editor für dich und deinen Coding-Agenten.',
    themeConfig: localeThemeConfig('/de', DE, DE_PROG, SITE_GROUPS.de)
  },
  it: {
    label: 'Italiano',
    lang: 'it',
    description: 'Editor di design open source per te e il tuo agente di programmazione.',
    themeConfig: localeThemeConfig('/it', IT, IT_PROG, SITE_GROUPS.it)
  },
  fr: {
    label: 'Français',
    lang: 'fr',
    description: 'Éditeur de design open source pour vous et votre agent de code.',
    themeConfig: localeThemeConfig('/fr', FR, FR_PROG, SITE_GROUPS.fr)
  },
  es: {
    label: 'Español',
    lang: 'es',
    description: 'Editor de diseño de código abierto para ti y tu agente de programación.',
    themeConfig: localeThemeConfig('/es', ES, ES_PROG, SITE_GROUPS.es)
  },
  pl: {
    label: 'Polski',
    lang: 'pl',
    description: 'Edytor graficzny z otwartym kodem dla Ciebie i Twojego agenta kodującego.',
    themeConfig: localeThemeConfig('/pl', PL, PL_PROG, SITE_GROUPS.pl)
  },
  ru: {
    label: 'Русский',
    lang: 'ru',
    description: 'Дизайн-редактор с открытым кодом для вас и вашего агента для программирования.',
    themeConfig: localeThemeConfig('/ru', RU, RU_PROG, SITE_GROUPS.ru)
  }
}
