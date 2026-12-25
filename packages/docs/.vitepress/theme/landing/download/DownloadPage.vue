<script setup lang="ts">
import { useData } from 'vitepress'
import { computed, shallowRef } from 'vue'
import IconAppWindow from '~icons/lucide/app-window'
import IconCopy from '~icons/lucide/copy'
import IconDownload from '~icons/lucide/download'
import IconShare from '~icons/lucide/share'
import IconApple from '~icons/simple-icons/apple'
import IconLinux from '~icons/simple-icons/linux'

import { LINKS } from '../content/links'
import { provideLandingMessages, type LandingMessages } from '../content/messages'
import { fill } from '../content/messages/fill'
import { titleSize } from '../ui/title'
import { useCopy } from '../ui/useCopy'
import { formatSize, PLATFORM_NAMES } from './format'
import { PLATFORMS } from './releases'
import { data as releases } from './releases.data'
import { rowsFor } from './rows'
import { useVisitorSystem } from './visitor'

/** The copy of the page's locale, imported by that locale's `download.md`. */
const { messages } = defineProps<{ messages: LandingMessages }>()
provideLandingMessages(messages)
const { lang } = useData()
const words = computed(() => messages.download)
const system = useVisitorSystem()

const beta = shallowRef(false)
const release = computed(() => (beta.value ? releases.beta : releases.stable) ?? releases.stable)
const ICONS = { mac: IconApple, windows: IconAppWindow, linux: IconLinux }
const cards = computed(() =>
  PLATFORMS.map((platform) => ({
    platform,
    name: PLATFORM_NAMES[platform],
    rows: release.value ? rowsFor(release.value, platform, words.value, system.value) : [],
    yours: system.value?.platform === platform
  }))
)
/** What a tile on a small screen opens: the first file of the system. */
const tileLink = (card: (typeof cards.value)[number]): string =>
  (card.rows.find((row) => row.yours) ?? card.rows.at(0))?.files[0].file.url ?? LINKS.download

const { copied, copy } = useCopy()
const pageURL = (): string => window.location.href.replace(/#.*$/, '')
async function share(): Promise<void> {
  if (!('share' in navigator)) {
    await copy(pageURL())
    return
  }
  try {
    await navigator.share({ title: 'Pairdraw', url: pageURL() })
  } catch (error) {
    if (!(error instanceof DOMException && error.name === 'AbortError')) await copy(pageURL())
  }
}

const size = computed(() => ({
  '--title': `${titleSize(words.value.title, 136, 900, 1)}px`,
  '--title-small': `${titleSize(words.value.phone.title, 58, 350, 3)}px`
}))
</script>

<template>
  <main class="site-page site-light download-page" data-tone="orange" :style="size">
    <h1 class="title wide">{{ words.title }}</h1>
    <h1 class="title small">{{ words.phone.title }}</h1>
    <p v-if="release" class="lede">{{ fill(words.lede, { version: release.version }) }}</p>
    <div v-else class="lede missing" role="status">
      <p>{{ words.unavailable }}</p>
      <a :href="LINKS.download">{{ words.onGitHub }}</a>
    </div>

    <section class="send">
      <h2>{{ words.phone.send }}</h2>
      <button type="button" class="share on-accent" @click="share">
        <IconShare />{{ words.phone.share }}
      </button>
      <button type="button" @click="copy(pageURL())">
        <IconCopy />{{ copied ? words.phone.copied : words.phone.copy }}
      </button>
    </section>

    <div class="cards">
      <svg class="stem" viewBox="0 0 1440 900" aria-hidden="true">
        <path d="M620 640C760 640 760 250 1010 236" />
      </svg>
      <article
        v-for="card in cards"
        :key="card.platform"
        class="card"
        :data-platform="card.platform"
        :data-yours="card.yours || undefined"
      >
        <a class="tile" :href="tileLink(card)" :aria-label="card.name" />
        <component :is="ICONS[card.platform]" class="logo" />
        <h2>{{ card.name }}</h2>
        <p>{{ words.needs[card.platform] }}</p>
        <ul>
          <li
            v-for="row in card.rows"
            :key="row.label"
            :data-yours="row.yours || undefined"
            :class="{ 'on-accent': row.yours }"
          >
            <a
              v-for="{ label, file } in row.files"
              :key="file.name"
              :href="file.url"
              :title="`${file.name}, ${formatSize(file.size, lang)}`"
              :aria-label="fill(words.get, { file: label, platform: card.name })"
            >
              {{ label }}<i><IconDownload /></i>
            </a>
          </li>
          <li v-if="card.rows.length === 0">
            <a :href="release ? '/development/contributing' : LINKS.download">
              {{ release ? words.fromSource : words.onGitHub }}<i><IconDownload /></i>
            </a>
          </li>
        </ul>
        <span v-if="card.yours" class="you" aria-hidden="true">
          <svg viewBox="0 0 30 30" width="30" height="30">
            <path
              d="M4.4 3.6 26 12.2c1 .4 1 1.8-.1 2.1l-8.6 2.8-3.4 8.6c-.4 1-1.8 1-2.1-.1L2.6 5.4c-.4-1.1.7-2.2 1.8-1.8Z"
              fill="#141512"
              stroke="#fff"
              stroke-width="2.2"
            />
          </svg>
          <b>{{ fill(words.yours, { platform: card.name }) }}</b>
        </span>
      </article>
    </div>

    <div class="end">
      <p v-if="release" class="links">
        <a :href="release.url">{{ words.notes }}</a>
        <a v-if="release.checksums" :href="release.checksums">{{ words.checksums }}</a>
        <a :href="release.url">{{ words.allFiles }}</a>
      </p>
      <div class="beta">
        <button
          type="button"
          role="switch"
          :aria-checked="beta"
          :disabled="!releases.beta"
          @click="beta = !beta"
        >
          <i />{{ releases.beta ? words.beta : words.noBeta }}
        </button>
        <p v-if="beta">{{ words.betaNote }}</p>
      </div>
    </div>
  </main>
</template>

<style scoped>
.download-page {
  position: relative;
  box-sizing: border-box;
  min-height: 100vh;
  overflow: clip;
  padding: 112px max(76px, calc((100vw - 1288px) / 2)) 48px;
  background: #ff5b2e;
  color: #141512;
  font-family: var(--pd-body);
}

.title {
  margin: 0;
  font: 700 clamp(64px, 9.4vw, var(--title)) / 0.94 var(--pd-head);
  letter-spacing: -0.045em;
}

.small,
.send {
  display: none;
}

.lede {
  margin: 34px 0 0 6px;
  max-width: 420px;
  font-size: 21px;
  font-weight: 500;
  line-height: 1.45;
}

.missing p {
  margin: 0 0 16px;
}

.missing a {
  display: inline-flex;
  align-items: center;
  border-radius: 26px;
  padding: 0 24px;
  height: 52px;
  background: #141512;
  color: #f2f1ec;
  font-size: 16px;
  font-weight: 600;
}

.cards {
  position: relative;
  display: flex;
  justify-content: space-between;
  gap: 24px;
  margin: 40px 24px 0;
}

.stem {
  position: absolute;
  top: -412px;
  left: calc(50% - 720px);
  width: 1440px;
  height: 900px;
  pointer-events: none;
}

.stem path {
  fill: none;
  stroke: #141512;
  stroke-linecap: round;
  stroke-width: 16;
}

.card {
  position: relative;
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  border-radius: 44px;
  padding: 36px 28px 24px;
  width: 300px;
  min-height: 356px;
  background: #fff;
  box-shadow: 0 16px 40px rgb(20 21 18 / 0.14);
  transition: transform 0.35s var(--pd-pop);
}

.card[data-platform='mac'] {
  transform: rotate(-4deg);
}

.card[data-platform='windows'] {
  transform: translateY(40px) rotate(3deg);
}

.card[data-platform='linux'] {
  transform: translateY(-140px) rotate(-2deg);
}

.card:is(:hover, :focus-within)[data-platform='windows'] {
  transform: translateY(34px);
}

.card:is(:hover, :focus-within)[data-platform='mac'] {
  transform: translateY(-6px);
}

.card:is(:hover, :focus-within)[data-platform='linux'] {
  transform: translateY(-146px);
}

.card[data-yours] {
  background: #141512;
  color: #f2f1ec;
}

.tile {
  display: none;
}

.logo {
  width: 74px;
  height: 74px;
}

.card h2 {
  margin: 26px 0 6px;
  font: 700 44px/1 var(--pd-head);
  letter-spacing: -0.04em;
}

.card p {
  margin: 0 0 18px;
  color: #5e6058;
  font-size: 15px;
  font-weight: 500;
}

.card[data-yours] p {
  color: #a9aba1;
}

ul {
  display: grid;
  gap: 8px;
  margin: auto 0 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  border-radius: 26px;
  background: #f2f1ec;
}

li a {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: space-between;
  border-radius: 26px;
  padding: 0 7px 0 18px;
  height: 52px;
  font-size: 14px;
  font-weight: 700;
}

li i {
  display: grid;
  place-items: center;
  border-radius: 50%;
  width: 38px;
  height: 38px;
  background: #fff;
}

li a:hover i {
  background: #141512;
  color: #fff;
}

li svg {
  width: 17px;
  height: 17px;
}

.card[data-yours] li {
  background: #2b2c26;
}

.card[data-yours] li i {
  background: none;
}

.card[data-yours] li[data-yours] {
  background: #ff5b2e;
  color: #141512;
}

.card[data-yours] li[data-yours] i {
  background: #141512;
  color: #f2f1ec;
}

.you {
  position: absolute;
  top: 214px;
  left: calc(100% + 8px);
  z-index: 2;
  pointer-events: none;
}

.card[data-platform='linux'] .you {
  right: calc(100% + 8px);
  left: auto;
}

.you b {
  display: block;
  margin: -2px 0 0 18px;
  border-radius: 6px 16px 16px;
  padding: 0 14px;
  background: #141512;
  color: #f2f1ec;
  font: 700 13px/32px var(--pd-body);
  white-space: nowrap;
}

.end {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-top: 78px;
}

.links {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 22px;
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}

.links a {
  padding: 10px 0;
  text-decoration: underline;
  text-underline-offset: 4px;
}

.beta button {
  display: flex;
  align-items: center;
  gap: 12px;
  border: 0;
  border-radius: 28px;
  padding: 0 22px 0 8px;
  height: 56px;
  background: #141512;
  color: #f2f1ec;
  font: 600 15px var(--pd-body);
  cursor: pointer;
}

.beta button:disabled {
  color: #a9aba1;
  cursor: default;
}

.beta i {
  display: block;
  border-radius: 20px;
  width: 64px;
  height: 40px;
  background: #3a3b34;
}

.beta i::before {
  display: block;
  margin: 4px;
  border-radius: 50%;
  width: 32px;
  height: 32px;
  background: #f2f1ec;
  content: '';
  transition: translate 0.25s var(--pd-pop);
}

.beta button:disabled i::before {
  background: #7c7e75;
}

.beta [aria-checked='true'] i {
  background: #ff5b2e;
}

.beta [aria-checked='true'] i::before {
  translate: 24px 0;
}

.beta p {
  margin: 10px 0 0;
  max-width: 320px;
  font-size: 14px;
  font-weight: 500;
  line-height: 1.4;
}

@media (max-width: 1160px) {
  .stem,
  .you {
    display: none;
  }

  .cards {
    flex-wrap: wrap;
    justify-content: start;
    gap: 28px;
    margin-inline: 0;
  }

  .card[data-platform] {
    transform: none;
  }
}

@media (max-width: 699px) {
  .download-page {
    padding: 92px 20px 32px;
  }

  .title {
    font-size: var(--title-small);
    line-height: 0.96;
  }

  .wide {
    display: none;
  }

  .small {
    display: block;
  }

  .lede {
    margin: 20px 2px 0;
    font-size: 16px;
  }

  .send {
    display: grid;
    gap: 14px;
    margin: 36px -4px 28px;
    border-radius: 34px;
    padding: 22px 20px 20px;
    background: #141512;
    color: #f2f1ec;
  }

  .send h2 {
    margin: 0;
    font: 700 24px/1.1 var(--pd-head);
    letter-spacing: -0.03em;
  }

  .send button {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    border: 0;
    border-radius: 29px;
    height: 58px;
    background: #2b2c26;
    color: #f2f1ec;
    font: 600 16px var(--pd-body);
    cursor: pointer;
  }

  .send .share {
    background: #ff5b2e;
    color: #141512;
    font-weight: 700;
  }

  .send svg {
    width: 18px;
    height: 18px;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    margin: 0 -4px;
  }

  .card {
    border-radius: 30px;
    padding: 16px;
    width: auto;
    min-height: 124px;
    box-shadow: none;
  }

  .tile {
    position: absolute;
    inset: 0;
    display: block;
    border-radius: inherit;
  }

  .logo {
    width: 30px;
    height: 30px;
  }

  .card h2 {
    margin: auto 0 0;
    font: 700 17px/1.2 var(--pd-body);
    letter-spacing: -0.01em;
  }

  .card :is(p, ul) {
    display: none;
  }

  .end {
    margin-top: 28px;
  }
}
</style>
