<script setup lang="ts">
import { useId } from 'vue'

import { useI18n } from '@pairdraw/vue/i18n'

import { openExternalLink } from '@/app/shell/ui'
import AppButton from '@/components/ui/button/AppButton.vue'
import AppInput from '@/components/ui/input/AppInput.vue'
import AppTextarea from '@/components/ui/input/AppTextarea.vue'

defineProps<{
  description: string
  link: string
  readOnly?: boolean
  invalid?: boolean
}>()

const emit = defineEmits<{
  'update:description': [value: string]
  'update:link': [value: string]
  commitDescription: []
  commitLink: []
}>()

const { panels } = useI18n()
const errorId = useId()
</script>

<template>
  <div class="flex flex-col gap-3">
    <div class="flex flex-col gap-1">
      <label v-if="!readOnly" class="text-xs text-muted" :for="`${errorId}-description`">
        {{ panels.componentDescription }}
      </label>
      <span v-else class="text-xs text-muted">{{ panels.componentDescription }}</span>
      <p v-if="readOnly" class="whitespace-pre-wrap text-xs" data-test-id="component-description">
        {{ description || panels.componentDocumentationEmpty }}
      </p>
      <AppTextarea
        v-else
        :id="`${errorId}-description`"
        :model-value="description"
        :rows="3"
        :placeholder="panels.componentDescriptionPlaceholder"
        :aria-label="panels.componentDescription"
        data-test-id="component-description"
        @update:model-value="emit('update:description', String($event))"
        @blur="emit('commitDescription')"
        @keydown.enter.exact.prevent="emit('commitDescription')"
      />
    </div>

    <div class="flex flex-col gap-1">
      <label v-if="!readOnly" class="text-xs text-muted" :for="`${errorId}-link`">
        {{ panels.componentDocumentationLink }}
      </label>
      <span v-else class="text-xs text-muted">{{ panels.componentDocumentationLink }}</span>
      <template v-if="readOnly">
        <AppButton
          v-if="link"
          color="primary"
          variant="link"
          size="xs"
          class="self-start"
          data-test-id="component-documentation-link"
          @click="openExternalLink(link)"
        >
          <icon-lucide-book-open class="size-3" />
          {{ panels.openDocumentation }}
        </AppButton>
        <p v-else class="text-xs text-muted" data-test-id="component-documentation-empty">—</p>
      </template>
      <template v-else>
        <AppInput
          :id="`${errorId}-link`"
          :model-value="link"
          type="url"
          tone="panel"
          size="sm"
          :state="invalid ? 'invalid' : 'idle'"
          :placeholder="panels.componentDocumentationLinkPlaceholder"
          :aria-label="panels.componentDocumentationLink"
          :aria-invalid="invalid"
          :aria-describedby="invalid ? errorId : undefined"
          data-test-id="component-documentation-link"
          @update:model-value="emit('update:link', String($event))"
          @blur="emit('commitLink')"
          @enter="emit('commitLink')"
        />
        <p v-if="invalid" :id="errorId" class="text-xs text-error">
          {{ panels.componentDocumentationInvalid }}
        </p>
      </template>
    </div>
  </div>
</template>
