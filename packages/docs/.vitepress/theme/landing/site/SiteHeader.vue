<script setup lang="ts">
import { useRoute } from 'vitepress'
import { shallowRef, useTemplateRef, watch } from 'vue'
import IconBookOpen from '~icons/lucide/book-open'
import IconDownload from '~icons/lucide/download'
import IconMenu from '~icons/lucide/menu'
import IconX from '~icons/lucide/x'
import IconGithub from '~icons/simple-icons/github'

import { LINKS } from '../content/links'
import { STOPS } from '../tour/stops'
import PairdrawMark from './PairdrawMark.vue'
import { useSite } from './useSite'

/** Takes the place of VitePress's own navigation bar on every page (see `config.ts`). */
const { messages, home, link, tone, drawn } = useSite()
const route = useRoute()
const menu = useTemplateRef<HTMLDialogElement>('menu')
const here = shallowRef('')

function openMenu(): void {
  here.value = window.location.hash.slice(1) || (drawn.value ? 'draw' : '')
  menu.value?.showModal()
}

function closeMenu(): void {
  menu.value?.close()
}

watch(() => [route.path, route.hash], closeMenu)
</script>

<template>
  <header class="site-chrome bar" :class="{ 'site-light': drawn }" :data-tone="tone">
    <a class="brand" :href="home" :aria-label="messages.home">
      <PairdrawMark class="mark" />
      <span>Pairdraw</span>
    </a>
    <nav class="actions" :aria-label="messages.site">
      <a class="docs" :href="link(LINKS.docs)">{{ messages.docs }}</a>
      <a class="github" :href="LINKS.github" :aria-label="messages.github">
        <IconGithub />
      </a>
      <a class="download on-accent" :href="link(LINKS.downloadPage)">
        <IconDownload />
        {{ messages.download }}
      </a>
    </nav>
    <button
      class="menu-button"
      type="button"
      aria-haspopup="dialog"
      :aria-label="messages.menu"
      @click="openMenu"
    >
      <IconMenu />
    </button>
    <dialog ref="menu" class="menu canvas-dots site-light" :aria-label="messages.menu">
      <div class="menu-top">
        <a class="brand" :href="home" @click="closeMenu">
          <PairdrawMark class="mark" />
          <span>Pairdraw</span>
        </a>
        <button class="menu-button" type="button" :aria-label="messages.close" @click="closeMenu">
          <IconX />
        </button>
      </div>
      <ul class="stops">
        <li v-for="(stop, index) in STOPS" :key="stop.id">
          <a
            :href="`${home}#${stop.id}`"
            :aria-current="here === stop.id ? 'location' : undefined"
            @click="closeMenu"
          >
            <i />{{ messages.stops[index] }}
          </a>
        </li>
      </ul>
      <div class="menu-links">
        <a :href="link(LINKS.docs)" @click="closeMenu"><IconBookOpen />{{ messages.docs }}</a>
        <a :href="LINKS.github"><IconGithub />{{ messages.github }}</a>
        <a class="menu-download on-accent" :href="link(LINKS.downloadPage)" @click="closeMenu">
          <IconDownload />{{ messages.download }}
        </a>
      </div>
    </dialog>
  </header>
</template>

<style scoped>
.bar {
  position: fixed;
  inset: 0 0 auto;
  z-index: 40;
  display: flex;
  justify-content: space-between;
  margin: 0 auto;
  padding: 28px 32px 0;
  max-width: 1440px;
  color: var(--pd-ink);
  font-family: var(--pd-body);
  pointer-events: none;
}

/* On a drawing the bar belongs to the window, as wide as it is. */
.bar.site-light {
  max-width: none;
}

.bar > * {
  pointer-events: auto;
}

.brand {
  display: flex;
  align-items: center;
  gap: 11px;
  height: 56px;
  border-radius: 28px;
  padding: 0 22px 0 17px;
  background: var(--pd-panel);
  box-shadow: var(--pd-shadow);
  font: 700 19px var(--pd-head);
  letter-spacing: -0.02em;
  transition: transform 0.25s var(--pd-pop);
}

.brand:hover {
  transform: scale(1.03);
}

.mark {
  width: 28px;
  height: 28px;
}

.actions {
  display: flex;
  gap: 4px;
  height: 56px;
  border-radius: 28px;
  padding: 5px;
  background: var(--pd-dock);
  color: var(--pd-on-dock);
  transition: background 0.4s;
}

[data-tone='night'] .actions,
[data-tone='night'] > .menu-button {
  background: #2b2c26;
}

[data-tone='night'] .github {
  background: #3a3b34;
}

.actions a {
  display: flex;
  align-items: center;
  height: 46px;
  border-radius: 23px;
  font-size: 14px;
  font-weight: 600;
}

.docs {
  padding: 0 16px;
}

.docs:hover {
  background: var(--pd-dock-2);
}

.github {
  justify-content: center;
  width: 46px;
  background: var(--pd-dock-2);
}

.github svg {
  width: 20px;
  height: 20px;
}

.download {
  gap: 8px;
  padding: 0 20px 0 17px;
  background: var(--pd-accent);
  color: #141512;
  font-weight: 700 !important;
  transition: transform 0.25s var(--pd-pop);
}

.download:hover {
  transform: scale(1.04);
}

.download svg,
.menu-links svg {
  width: 18px;
  height: 18px;
}

.menu-button {
  display: none;
  align-items: center;
  justify-content: center;
  width: 50px;
  height: 50px;
  border: 0;
  border-radius: 25px;
  background: var(--pd-dock);
  color: var(--pd-on-dock);
  cursor: pointer;
}

.menu-button svg {
  width: 20px;
  height: 20px;
}

.menu {
  position: fixed;
  inset: 0;
  margin: 0;
  border: 0;
  padding: 16px;
  width: 100vw;
  max-width: none;
  height: 100dvh;
  max-height: none;
  color: var(--pd-ink);
  overflow-y: auto;
}

.menu[open] {
  display: flex;
  flex-direction: column;
  animation: menu-in 0.3s var(--pd-glide);
}

@keyframes menu-in {
  from {
    opacity: 0;
    transform: scale(1.06);
  }
}

.menu-top {
  display: flex;
  justify-content: space-between;
}

.stops {
  display: flex;
  flex: 1;
  flex-direction: column;
  justify-content: center;
  gap: 12px;
  margin: 24px 4px;
  padding: 0;
  list-style: none;
}

.stops a {
  display: flex;
  align-items: center;
  gap: 16px;
  min-height: 56px;
  color: var(--pd-text-2);
  font: 700 46px/1.1 var(--pd-head);
  letter-spacing: -0.04em;
}

.stops i {
  flex: none;
  border: 3px solid #141512;
  border-radius: 3px;
  width: 16px;
  height: 16px;
  background: #fff;
}

.stops [aria-current] {
  color: var(--pd-ink);
}

.stops [aria-current] i {
  border-color: #fff;
  border-radius: 50%;
  width: 26px;
  height: 26px;
  background: var(--pd-accent);
}

.menu-links {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  margin: 0 4px;
}

.menu-links a {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 58px;
  border-radius: 29px;
  padding: 0 26px 0 23px;
  background: var(--pd-panel);
  font-size: 16px;
  font-weight: 600;
}

.menu-links .menu-download {
  flex: 1 0 100%;
  justify-content: center;
  height: 62px;
  background: var(--pd-accent);
  color: #141512;
}

@media (max-width: 959px) {
  .bar {
    padding: 16px 16px 0;
  }

  .brand {
    gap: 9px;
    height: 50px;
    padding: 0 20px 0 15px;
    font-size: 17px;
  }

  .mark {
    width: 25px;
    height: 25px;
  }

  .actions {
    display: none;
  }

  .menu-button {
    display: flex;
  }

  /* Without scripts the menu cannot open; the links are in the page. */
  :global(html:not(.js) .bar > .menu-button) {
    display: none;
  }
}
</style>
