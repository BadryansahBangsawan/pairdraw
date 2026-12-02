<script setup lang="ts">
import { templateRef } from '@vueuse/core'
import { tv } from 'tailwind-variants'

import type { DocumentKind } from '@pairdraw/scene-graph'
import { useViewportKind } from '@pairdraw/vue/editor/viewport-kind'
import { useI18n } from '@pairdraw/vue/i18n'

import { recentFilesSort } from '@/app/recent-files/sort'
import { openFileDialog } from '@/app/shell/menu/use'
import { createChoices } from '@/components/home/create-choices'
import AppButton from '@/components/ui/button/AppButton.vue'
import AppInput from '@/components/ui/input/AppInput.vue'
import Tip from '@/components/ui/overlay/Tip.vue'
import SegmentedControl from '@/components/ui/select/SegmentedControl.vue'
import theme from '@/theme/home/recent-header'

import { useHomeSearchFocus } from '../search/use-home-search-focus'
import RecentFilesSortMenu from './RecentFilesSortMenu.vue'

/** The heading and controls over Recent files, the first thing under Home's location row. */
const {
  hasFiles = false,
  destination = null,
  creatingDisabled = false
} = defineProps<{
  /** At least one recent document exists, so sorting and the view toggle have something to act on. */
  hasFiles?: boolean
  /** The place a new design is created in, when it is not a local file. */
  destination?: string | null
  /** Home does not know yet where a new design would go, as while Cloud checks the session. */
  creatingDisabled?: boolean
}>()
const emit = defineEmits<{ 'new-document': [kind: DocumentKind] }>()
const { menu, files, panels } = useI18n()
const { isTouch, isMobile } = useViewportKind()
const styles = tv(theme)()
const query = defineModel<string>('query', { required: true })
const view = defineModel<'grid' | 'list'>('view', { required: true })
const searchInput = templateRef<{ focus: (options?: FocusOptions) => void }>('searchInput')
useHomeSearchFocus(searchInput)
</script>

<template>
  <div :class="styles.root()">
    <div :class="styles.heading()">
      <h2 :class="styles.title()">{{ files.recentFiles }}</h2>
      <p :class="styles.description()">{{ files.recentFilesDescription }}</p>
    </div>
    <div :class="styles.actions()">
      <AppInput
        ref="searchInput"
        v-model="query"
        type="search"
        name="file-search"
        autocomplete="off"
        :class="styles.search()"
        size="md"
        :density="isTouch ? 'comfortable' : 'compact'"
        :placeholder="isMobile ? files.searchFiles : files.searchRecentAndStorageFiles"
        :aria-label="files.searchFiles"
      >
        <template #leading><icon-lucide-search class="size-4" /></template>
      </AppInput>
      <RecentFilesSortMenu
        v-if="hasFiles"
        v-model="recentFilesSort"
        :size="isTouch ? 'lg' : 'sm'"
      />
      <SegmentedControl
        v-model="view"
        required
        :label="files.recentFiles"
        :size="isTouch ? 'touch' : 'md'"
        :options="[
          { value: 'grid', label: panels.gridView },
          { value: 'list', label: panels.listView }
        ]"
      >
        <template #option="{ option }">
          <icon-lucide-layout-grid v-if="option.value === 'grid'" class="size-3.5" />
          <icon-lucide-list v-else class="size-3.5" />
        </template>
      </SegmentedControl>
      <AppButton
        :size="isTouch ? 'lg' : 'md'"
        variant="outline"
        data-test-id="home-open-file"
        @click="openFileDialog"
      >
        <template #leading><icon-lucide-folder-open class="size-3.5" /></template>
        {{ menu.open }}
      </AppButton>
      <Tip
        v-for="choice in createChoices"
        :key="choice.kind"
        :label="destination ? files.createIn({ place: destination }) : ''"
        :disabled="!destination"
        side="bottom"
      >
        <AppButton
          :size="isTouch ? 'lg' : 'md'"
          :color="choice.color"
          :variant="choice.variant"
          :data-test-id="`home-new-${choice.kind}`"
          :disabled="creatingDisabled"
          @click="emit('new-document', choice.kind)"
        >
          <template #leading><component :is="choice.icon" class="size-3.5" /></template>
          {{ files[choice.label] }}
        </AppButton>
      </Tip>
    </div>
  </div>
</template>
