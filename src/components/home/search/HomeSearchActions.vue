<script setup lang="ts">
import { templateRef } from '@vueuse/core'

import type { DocumentKind } from '@pairdraw/scene-graph'
import { useViewportKind } from '@pairdraw/vue/editor/viewport-kind'
import { useI18n } from '@pairdraw/vue/i18n'

import { openFileDialog } from '@/app/shell/menu/use'
import { createChoices } from '@/components/home/create-choices'
import AppButton from '@/components/ui/button/AppButton.vue'
import AppInput from '@/components/ui/input/AppInput.vue'
import Tip from '@/components/ui/overlay/Tip.vue'

import { useHomeSearchFocus } from './use-home-search-focus'

/** The place a new design is created in, when it is not a local file. */
const { destination = null, creatingDisabled = false } = defineProps<{
  /** The place a new design is created in, when it is not a local file. */
  destination?: string | null
  /** Home does not know yet where a new design would go, as while Cloud checks the session. */
  creatingDisabled?: boolean
}>()
const emit = defineEmits<{ 'new-document': [kind: DocumentKind] }>()

const query = defineModel<string>({ required: true })
const { menu, files } = useI18n()
const { isMobile, isTouch } = useViewportKind()
const searchInput = templateRef<{ focus: (options?: FocusOptions) => void }>('searchInput')
useHomeSearchFocus(searchInput)
</script>

<template>
  <!-- A row once the documents card is wide enough (`@container/home`), a stack before. -->
  <div class="mb-6 flex flex-col gap-3 @2xl/home:mb-8 @2xl/home:flex-row @2xl/home:items-center">
    <AppInput
      ref="searchInput"
      v-model="query"
      type="search"
      name="file-search"
      autocomplete="off"
      class="@2xl/home:flex-1"
      size="md"
      :density="isTouch ? 'comfortable' : 'compact'"
      :placeholder="isMobile ? files.searchFiles : files.searchRecentAndStorageFiles"
      :aria-label="files.searchFiles"
    >
      <template #leading><icon-lucide-search class="size-4" /></template>
    </AppInput>
    <div class="grid grid-cols-2 gap-2 @2xl/home:contents">
      <AppButton
        :size="isTouch ? 'lg' : 'md'"
        variant="outline"
        class="col-span-2 @2xl/home:col-span-1"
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
          :class="{ 'col-span-2 @2xl/home:col-span-1': createChoices.length === 1 }"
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
