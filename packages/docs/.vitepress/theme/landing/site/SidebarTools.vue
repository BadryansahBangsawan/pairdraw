<script setup lang="ts">
import { useData, withBase } from 'vitepress'
import { computed } from 'vue'
import IconGlobe from '~icons/lucide/globe'
import IconSunMoon from '~icons/lucide/sun-moon'

import { useSite } from './useSite'

/** Language, and light or dark, at the end of the docs' sidebar. */
const { site, localeIndex, isDark } = useData()
const { messages } = useSite()
const languages = computed(() =>
  Object.entries(site.value.locales).map(([key, locale]) => ({
    key,
    label: locale.label,
    href: withBase(key === 'root' ? '/getting-started' : `/${key}/getting-started`)
  }))
)

function open(event: Event): void {
  const chosen = languages.value.find(
    (language) => event.target instanceof HTMLSelectElement && language.key === event.target.value
  )
  if (chosen) window.location.assign(chosen.href)
}
</script>

<template>
  <div class="site-chrome tools">
    <label>
      <IconGlobe />
      <span class="site-hidden">{{ messages.language }}</span>
      <select :value="localeIndex" @change="open">
        <option v-for="{ key, label } in languages" :key :value="key">{{ label }}</option>
      </select>
    </label>
    <button type="button" :aria-label="messages.appearance" @click="isDark = !isDark">
      <IconSunMoon />
    </button>
  </div>
</template>

<style scoped>
.tools {
  display: flex;
  gap: 8px;
  margin-top: auto;
  padding: 24px 4px 4px;
}

label {
  position: relative;
  display: flex;
  flex: 1;
  align-items: center;
  border-radius: 21px;
  background: var(--pd-page);
}

label svg {
  position: absolute;
  left: 16px;
  pointer-events: none;
}

select {
  border-radius: 21px;
  padding: 0 12px 0 42px;
  width: 100%;
  height: 42px;
  background: transparent;
  color: var(--pd-ink);
  font: 500 14px var(--pd-body);
  cursor: pointer;
}

button {
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 21px;
  width: 42px;
  height: 42px;
  background: var(--pd-page);
  cursor: pointer;
}

svg {
  width: 18px;
  height: 18px;
}
</style>
