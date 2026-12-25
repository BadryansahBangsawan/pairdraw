<script setup lang="ts">
import { useData } from 'vitepress'
import DefaultTheme, { VPNavBarSearch } from 'vitepress/theme-without-fonts'
import { computed } from 'vue'

import { isPlayKind } from '../playable/play'
import PlayCode from '../playable/PlayCode.vue'
import { providePlay } from '../playable/usePlay'
import NotFoundPage from './NotFoundPage.vue'
import SidebarTools from './SidebarTools.vue'

/** VitePress's layout with the site's search, 404 page, and the code of a page's example. */
const { frontmatter } = useData()
const kind = computed(() => (isPlayKind(frontmatter.value.play) ? frontmatter.value.play : null))
providePlay(kind)
</script>

<template>
  <DefaultTheme.Layout>
    <template #sidebar-nav-before>
      <div class="sidebar-search"><VPNavBarSearch /></div>
    </template>
    <template #sidebar-nav-after><SidebarTools /></template>
    <template #aside-top><PlayCode v-if="kind" class="aside-play" /></template>
    <template #not-found><NotFoundPage /></template>
  </DefaultTheme.Layout>
</template>

<style>
.sidebar-search {
  margin-bottom: 12px;
}

.sidebar-search .VPNavBarSearch {
  padding: 0 !important;
}

.sidebar-search button {
  display: flex !important;
  align-items: center;
  gap: 10px;
  border: 0 !important;
  border-radius: 24px !important;
  padding: 0 16px !important;
  width: 100% !important;
  height: 48px !important;
  background: var(--pd-page) !important;
  color: var(--pd-text-2) !important;
  font: 500 15px var(--pd-body) !important;
}

.sidebar-search .text {
  display: inline !important;
  flex: 1;
  font-size: 15px !important;
  text-align: left;
}

.sidebar-search .keys {
  border: 0 !important;
  border-radius: 8px !important;
  background: var(--pd-inset);
  color: var(--pd-ink);
}

.aside-play {
  margin-bottom: 18px;
}
</style>
