<script setup lang="ts">
import { useData } from 'vitepress'
import { useLayout } from 'vitepress/theme-without-fonts'
import { computed } from 'vue'
import IconArrowRight from '~icons/lucide/arrow-right'
import IconList from '~icons/lucide/list'

import { nextPage } from './next-page'
import { useSite } from './useSite'

/** Takes the place of VitePress's bar for small screens (see `config.ts`). */
const { open } = defineProps<{ open: boolean }>()
const emit = defineEmits<{ 'open-menu': [] }>()
const { messages } = useSite()
const { hasSidebar, sidebarGroups } = useLayout()
const { page } = useData()
const next = computed(() => nextPage(sidebarGroups.value, page.value.relativePath))
</script>

<template>
  <div v-if="hasSidebar" class="site-chrome docs-bar">
    <button
      type="button"
      class="contents"
      :aria-expanded="open"
      aria-controls="VPSidebarNav"
      @click="emit('open-menu')"
    >
      <IconList />{{ messages.contents }}
    </button>
    <a v-if="next" class="next" :href="next">{{ messages.next }}<IconArrowRight /></a>
  </div>
</template>

<style scoped>
.docs-bar {
  display: none;
}

@media (max-width: 959px) {
  .docs-bar {
    position: fixed;
    inset: auto 16px max(16px, env(safe-area-inset-bottom));
    z-index: 30;
    display: flex;
    justify-content: space-between;
    border-radius: 31px;
    padding: 6px;
    height: 62px;
    background: var(--pd-inset);
    box-shadow: var(--pd-shadow);
    color: var(--pd-ink);
    font: 600 15px var(--pd-body);
  }
}

.contents,
.next {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  border-radius: 25px;
  padding: 0 20px;
  background: none;
  font: inherit;
  cursor: pointer;
}

.docs-bar .next {
  background: var(--pd-dock);
  color: var(--pd-on-dock);
}

svg {
  width: 18px;
  height: 18px;
}
</style>
