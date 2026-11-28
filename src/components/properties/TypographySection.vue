<script setup lang="ts">
import { computed, ref } from 'vue'

import { resolveEditorProfile } from '@pairdraw/core'
import { MIXED, type MixedValue } from '@pairdraw/vue/controls/node-props'
import { useEditorMessages, useI18n } from '@pairdraw/vue/i18n'
import { TypographyControlsRoot } from '@pairdraw/vue/primitives/TypographyControls'

import { useEditorStore } from '@/app/editor/active-store'
import { loadFont } from '@/app/editor/fonts'
import {
  isTextLinkEditorOpen,
  openTextLinkEditor,
  textLinkTargets,
  textLinkValue
} from '@/app/editor/links'
import { featureLabel } from '@/app/editor/tokens/feature-label'
import { openSettingsDialog } from '@/app/settings/dialog'
import { appMenuShortcutLabel } from '@/app/shell/menu/shortcut'
import NumberField from '@/components/inputs/NumberField.vue'
import OverriddenMarker from '@/components/properties/OverriddenMarker.vue'
import SharedStyleField from '@/components/properties/shared-style/SharedStyleField.vue'
import FontAxisField from '@/components/properties/typography/FontAxisField.vue'
import FontFamilyField from '@/components/properties/typography/FontFamilyField.vue'
import LetterSpacingField from '@/components/properties/typography/LetterSpacingField.vue'
import LineHeightField from '@/components/properties/typography/LineHeightField.vue'
import VariableNumberField from '@/components/properties/VariableNumberField.vue'
import IconButton from '@/components/ui/button/IconButton.vue'
import Tip from '@/components/ui/overlay/Tip.vue'
import PanelFieldGroup from '@/components/ui/panel/PanelFieldGroup.vue'
import PanelGrid from '@/components/ui/panel/PanelGrid.vue'
import PanelSection from '@/components/ui/panel/PanelSection.vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import SegmentedControl from '@/components/ui/select/SegmentedControl.vue'
import AppSwitch from '@/components/ui/toggle/AppSwitch.vue'
import { segmentedTrack } from '@/theme/select/segmented-control'

const { panels, menu, fonts } = useI18n()
const editorMessages = useEditorMessages()
const store = useEditorStore()
const nodeIds = computed(() => [...store.state.selectedIds])
const firstNodeId = computed(() => nodeIds.value.at(0) ?? '')
/** Whether the texts, or the characters being edited, link anywhere. */
const hasLink = computed(() => textLinkValue(store, textLinkTargets(store)) !== null)
/** A read-only document opens links from the canvas but cannot change them. */
const canEditLinks = computed(() => resolveEditorProfile(store.state).edits)
function editLink(event: MouseEvent) {
  const button = event.currentTarget
  openTextLinkEditor(store, button instanceof HTMLElement ? button : null)
}
const fontLoader = { load: loadFont }
const alignmentOptions = computed(() => [
  { value: 'LEFT', label: panels.value.alignLeft },
  { value: 'CENTER', label: panels.value.alignCenterHorizontally },
  { value: 'RIGHT', label: panels.value.alignRight },
  { value: 'JUSTIFIED', label: panels.value.textAlignment }
])
const verticalAlignmentOptions = computed(() => [
  { value: 'TOP', label: panels.value.alignTop },
  { value: 'CENTER', label: panels.value.alignCenterVertically },
  { value: 'BOTTOM', label: panels.value.alignBottom }
])
const textCaseOptions = computed(() => [
  { value: 'ORIGINAL', label: panels.value.textCaseOriginal },
  { value: 'UPPER', label: panels.value.textCaseUpper },
  { value: 'LOWER', label: panels.value.textCaseLower },
  { value: 'TITLE', label: panels.value.textCaseTitle }
])
const listOptions = computed(() => [
  { value: 'NONE', label: panels.value.listNone },
  { value: 'UNORDERED', label: panels.value.listBulleted },
  { value: 'ORDERED', label: panels.value.listNumbered }
])
const paragraphFields = computed(
  () =>
    [
      { key: 'listSpacing', label: panels.value.listSpacing, property: 'list-spacing' },
      {
        key: 'paragraphSpacing',
        label: panels.value.paragraphSpacing,
        property: 'paragraph-spacing'
      },
      { key: 'paragraphIndent', label: panels.value.paragraphIndent, property: 'paragraph-indent' }
    ] as const
)
const truncationOptions = computed(() => [
  { value: 'DISABLED', label: panels.value.truncationDisabled },
  { value: 'ENDING', label: panels.value.truncationEnding }
])
/** The features the selected font has, labelled as Figma names them; read in the template. */
function featureOptions(available: readonly { tag: string; standard: boolean }[]) {
  return available.map((feature) => ({
    tag: feature.tag,
    standard: feature.standard,
    label: featureLabel(panels.value, feature.tag)
  }))
}

/** How many common switches come before the font's own, where the disclosure sits. */
function standardCount(available: readonly { standard: boolean }[]): number {
  return available.filter((feature) => feature.standard).length
}

/** The font's own features stay folded until asked for, so the panel keeps its height. */
const featuresOpen = ref(false)

/** Empty when the text layers differ, so selects and segmented controls show no choice. */
function picked<T>(value: MixedValue<T>): T | '' {
  return value === MIXED ? '' : value
}
</script>

<template>
  <TypographyControlsRoot v-slot="ctx" :font-loader="fontLoader">
    <PanelSection v-if="ctx.node.value" :label="panels.typography" data-test-id="typography">
      <template #actions>
        <OverriddenMarker
          :node-id="ctx.node.value.id"
          :fields="[
            'text',
            'fontFamily',
            'fontSize',
            'fontWeight',
<<<<<<< HEAD
            'lineHeight',
            'letterSpacing',
=======
            'fontStyle',
            'lineHeight',
            'letterSpacing',
            'italic',
            'textAlignHorizontal',
            'textAlignVertical',
            'textCase',
            'textDecoration',
            'fontVariations',
            'fontFeatures',
            'textLanguage',
            'textAutoResize',
            'textTruncation',
            'maxLines',
            'leadingTrim',
            'listSpacing',
            'hangingList',
            'textDirection',
            'styleRuns',
            'textParagraphs',
>>>>>>> 3ee2e3716 (fix(editor): reset a row's mapped keys and mark the rows that record)
            'textStyleId'
          ]"
        />
      </template>
      <SharedStyleField kind="text" :label="panels.textStyle" />

      <div class="mb-1.5 flex min-w-0 items-center gap-1.5">
        <FontFamilyField
          :node-ids="ctx.nodes.value.map((text) => text.id)"
          :family="picked(ctx.merged('fontFamily'))"
          @select="ctx.actions.setFamily"
        />
        <!-- Where fonts come from is an app preference; it lives in Settings. -->
        <IconButton
          :label="fonts.settingsTitle"
          size="xs"
          data-test-id="font-settings-trigger"
          @click="openSettingsDialog('fonts')"
        >
          <icon-lucide-settings class="size-3.5" />
        </IconButton>
        <Tip
          v-if="ctx.hasMissingFonts.value"
          :label="
            'Missing font' +
            (ctx.missingFonts.value.length > 1 ? 's' : '') +
            ': ' +
            ctx.missingFonts.value.join(', ')
          "
        >
          <icon-lucide-alert-triangle
            role="img"
            :aria-label="
              'Missing font' +
              (ctx.missingFonts.value.length > 1 ? 's' : '') +
              ': ' +
              ctx.missingFonts.value.join(', ')
            "
            class="size-3.5 shrink-0 text-warning-action"
          />
        </Tip>
      </div>

      <PanelGrid :columns="2" class="mb-3">
        <PanelFieldGroup :label="panels.fontWeight">
          <AppSelect
            :label="panels.fontWeight"
            :model-value="picked(ctx.faceName.value)"
            :options="ctx.faces.value"
            :placeholder="panels.mixed"
            @update:model-value="ctx.actions.setFace(String($event))"
          />
        </PanelFieldGroup>
        <PanelFieldGroup :label="panels.fontSize">
          <VariableNumberField
            :model-value="ctx.merged('fontSize')"
            :aria-label="panels.fontSize"
            :min="1"
            :max="1000"
            :node-id="ctx.node.value.id"
            :node-ids="ctx.nodes.value.map((text) => text.id)"
            binding-path="fontSize"
            @update:model-value="ctx.actions.updateProp('fontSize', $event)"
            @commit="(v: number, p: number) => ctx.actions.commitProp('fontSize', v, p)"
          />
        </PanelFieldGroup>
      </PanelGrid>

      <PanelGrid
        v-if="ctx.axes.value.length > 0"
        :columns="2"
        class="mb-3"
        data-property="variable-axes"
      >
        <PanelFieldGroup v-for="axis in ctx.axes.value" :key="axis.tag" :label="axis.name">
          <FontAxisField
            :axis="axis"
            :optical-size-auto="ctx.opticalSizeAuto.value"
            @preview="ctx.actions.previewAxis(axis.tag, $event)"
            @commit="ctx.actions.setAxis(axis.tag, $event)"
            @cancel="ctx.actions.cancelAxis()"
            @update:optical-size-auto="ctx.actions.setOpticalSizeAuto($event)"
          />
        </PanelFieldGroup>
      </PanelGrid>

      <PanelGrid :columns="2" class="mb-3">
        <PanelFieldGroup :label="panels.lineHeight">
          <LineHeightField
            :nodes="ctx.nodes.value"
            @update="ctx.actions.updateProp('lineHeight', $event)"
            @commit="(v, p) => ctx.actions.commitProp('lineHeight', v, p)"
            @cancel="ctx.actions.cancelProp('lineHeight')"
          />
        </PanelFieldGroup>
        <PanelFieldGroup :label="panels.letterSpacing">
          <LetterSpacingField
            :nodes="ctx.nodes.value"
            @update="ctx.actions.updateProp('letterSpacing', $event)"
            @commit="(v, p) => ctx.actions.commitProp('letterSpacing', v, p)"
            @cancel="ctx.actions.cancelProp('letterSpacing')"
          />
        </PanelFieldGroup>
      </PanelGrid>

      <div class="border-t border-border pt-3">
        <PanelFieldGroup :label="panels.direction" class="mb-3">
          <AppSelect
            :label="panels.direction"
            :model-value="picked(ctx.merged('textDirection'))"
            :placeholder="panels.mixed"
            :options="[
              { value: 'AUTO', label: panels.auto },
              { value: 'LTR', label: 'LTR' },
              { value: 'RTL', label: 'RTL' }
            ]"
            @update:model-value="ctx.actions.setDirection($event as 'AUTO' | 'LTR' | 'RTL')"
          />
        </PanelFieldGroup>

        <PanelFieldGroup :label="panels.textAlignment" class="mb-3">
          <SegmentedControl
            :model-value="picked(ctx.merged('textAlignHorizontal'))"
            :options="alignmentOptions"
            :label="panels.textAlignment"
            @change="ctx.actions.align($event as 'LEFT' | 'CENTER' | 'RIGHT' | 'JUSTIFIED')"
          >
            <template #option="{ option }">
              <icon-lucide-align-left v-if="option.value === 'LEFT'" class="size-3.5" />
              <icon-lucide-align-center v-else-if="option.value === 'CENTER'" class="size-3.5" />
              <icon-lucide-align-right v-else-if="option.value === 'RIGHT'" class="size-3.5" />
              <icon-lucide-align-justify v-else class="size-3.5" />
            </template>
          </SegmentedControl>
        </PanelFieldGroup>

        <PanelFieldGroup :label="panels.verticalTextAlignment" class="mb-3">
          <SegmentedControl
            :model-value="picked(ctx.merged('textAlignVertical'))"
            :options="verticalAlignmentOptions"
            :label="panels.verticalTextAlignment"
            @change="ctx.actions.setVerticalAlign($event as 'TOP' | 'CENTER' | 'BOTTOM')"
          >
            <template #option="{ option }">
              <icon-lucide-align-vertical-justify-start
                v-if="option.value === 'TOP'"
                class="size-3.5"
              />
              <icon-lucide-align-vertical-justify-center
                v-else-if="option.value === 'CENTER'"
                class="size-3.5"
              />
              <icon-lucide-align-vertical-justify-end v-else class="size-3.5" />
            </template>
          </SegmentedControl>
        </PanelFieldGroup>
      </div>

      <div class="border-t border-border pt-3">
        <PanelFieldGroup
          :label="panels.textFormatting"
          class="mb-3"
          :ui="{ container: 'flex-row gap-1.5' }"
        >
          <div :class="segmentedTrack" role="toolbar" :aria-label="panels.textFormatting">
            <IconButton
              :label="`${menu.bold} (${appMenuShortcutLabel('text.bold')})`"
              size="xs"
              :active="ctx.activeFormatting.value.includes('bold')"
              @click="ctx.actions.toggleBold"
            >
              <icon-lucide-bold class="size-3.5" />
            </IconButton>
            <IconButton
              :label="`${menu.italic} (${appMenuShortcutLabel('text.italic')})`"
              size="xs"
              :active="ctx.activeFormatting.value.includes('italic')"
              @click="ctx.actions.toggleItalic"
            >
              <icon-lucide-italic class="size-3.5" />
            </IconButton>
            <IconButton
              :label="`${menu.underline} (${appMenuShortcutLabel('text.underline')})`"
              size="xs"
              :active="ctx.activeFormatting.value.includes('underline')"
              @click="ctx.actions.toggleDecoration('UNDERLINE')"
            >
              <icon-lucide-underline class="size-3.5" />
            </IconButton>
            <IconButton
              :label="menu.strikethrough"
              size="xs"
              :active="ctx.activeFormatting.value.includes('strikethrough')"
              @click="ctx.actions.toggleDecoration('STRIKETHROUGH')"
            >
              <icon-lucide-strikethrough class="size-3.5" />
            </IconButton>
            <IconButton
              v-if="canEditLinks"
              :label="hasLink ? editorMessages.editTextLink : editorMessages.addTextLink"
              size="xs"
              aria-haspopup="dialog"
              :aria-expanded="isTextLinkEditorOpen(store)"
              data-property="text-link"
              @click="editLink"
            >
              <icon-lucide-link class="size-3.5" />
            </IconButton>
          </div>
        </PanelFieldGroup>

        <PanelGrid :columns="2" class="mb-3">
          <PanelFieldGroup :label="panels.textCase">
            <AppSelect
              :label="panels.textCase"
              :model-value="picked(ctx.merged('textCase'))"
              :placeholder="panels.mixed"
              :options="textCaseOptions"
              @update:model-value="
                ctx.actions.setTextCase($event as 'ORIGINAL' | 'UPPER' | 'LOWER' | 'TITLE')
              "
            />
          </PanelFieldGroup>
          <PanelFieldGroup :label="panels.truncation">
            <AppSelect
              :label="panels.truncation"
              :model-value="picked(ctx.merged('textTruncation'))"
              :placeholder="panels.mixed"
              :options="truncationOptions"
              @update:model-value="ctx.actions.setTruncation($event as 'DISABLED' | 'ENDING')"
            />
          </PanelFieldGroup>
        </PanelGrid>

        <PanelFieldGroup
          v-if="ctx.merged('textTruncation') === 'ENDING'"
          :label="panels.maxLines"
          class="mb-3"
        >
          <NumberField
            :model-value="ctx.merged('maxLines') ?? 1"
            :aria-label="panels.maxLines"
            :min="1"
            :step="1"
            data-property="max-lines"
            @update:model-value="
              ctx.actions.updateProp('maxLines', Math.max(1, Math.round($event)))
            "
            @commit="
              (value: number, previous: number) =>
                ctx.actions.commitProp('maxLines', value, previous)
            "
          />
        </PanelFieldGroup>
      </div>

      <div class="border-t border-border pt-3">
        <PanelFieldGroup
          :label="panels.listsAndParagraphs"
          class="mb-3"
          data-property="lists-and-paragraphs"
        >
          <div class="flex flex-col gap-1.5">
            <div class="flex items-center gap-1.5">
              <SegmentedControl
                class="flex-1"
                :model-value="ctx.listType.value ?? ''"
                :options="listOptions"
                :label="panels.listStyle"
                data-property="list-style"
                @change="ctx.actions.setListType($event as 'NONE' | 'ORDERED' | 'UNORDERED')"
              >
                <template #option="{ option }">
                  <icon-lucide-list v-if="option.value === 'UNORDERED'" class="size-3.5" />
                  <icon-lucide-list-ordered
                    v-else-if="option.value === 'ORDERED'"
                    class="size-3.5"
                  />
                  <icon-lucide-minus v-else class="size-3.5" />
                </template>
              </SegmentedControl>
              <IconButton
                :label="panels.hangingLists"
                :active="ctx.merged('hangingList') === true"
                data-property="hanging-lists"
                @click="ctx.actions.setHangingList(ctx.merged('hangingList') !== true)"
              >
                <icon-lucide-list-indent-decrease class="size-3.5" />
              </IconButton>
            </div>
            <PanelGrid :columns="3">
              <Tip v-for="field in paragraphFields" :key="field.key" :label="field.label">
                <VariableNumberField
                  v-if="field.key !== 'listSpacing'"
                  :model-value="ctx.paragraphSpacing(field.key)"
                  :aria-label="field.label"
                  :min="0"
                  :node-id="firstNodeId"
                  :node-ids="nodeIds"
                  :binding-path="
                    field.key === 'paragraphSpacing' ? 'paragraphSpacing' : 'paragraphIndent'
                  "
                  :data-property="field.property"
                  @update:model-value="
                    ctx.actions.previewParagraphSpacing(field.key, Math.max(0, $event))
                  "
                  @commit="
                    (value: number) =>
                      ctx.actions.setParagraphSpacing(field.key, Math.max(0, value))
                  "
                >
                  <template #icon>
                    <icon-lucide-pilcrow v-if="field.key === 'paragraphSpacing'" class="size-3" />
                    <icon-lucide-arrow-right-to-line v-else class="size-3" />
                  </template>
                </VariableNumberField>
                <NumberField
                  v-else
                  :model-value="ctx.paragraphSpacing(field.key)"
                  :aria-label="field.label"
                  :min="0"
                  :disabled="ctx.listType.value === 'NONE'"
                  :data-property="field.property"
                  @update:model-value="
                    ctx.actions.previewParagraphSpacing(field.key, Math.max(0, $event))
                  "
                  @commit="
                    (value: number) =>
                      ctx.actions.setParagraphSpacing(field.key, Math.max(0, value))
                  "
                >
                  <template #icon>
                    <icon-lucide-between-vertical-start
                      v-if="field.key === 'listSpacing'"
                      class="size-3"
                    />
                    <icon-lucide-pilcrow
                      v-else-if="field.key === 'paragraphSpacing'"
                      class="size-3"
                    />
                    <icon-lucide-arrow-right-to-line v-else class="size-3" />
                  </template>
                </NumberField>
              </Tip>
            </PanelGrid>
          </div>
        </PanelFieldGroup>
      </div>

      <div
        v-if="ctx.availableFeatures.value.length > 0"
        class="grid gap-2.5 border-t border-border pt-3"
        data-property="font-features"
      >
        <template
          v-for="(feature, index) in featureOptions(ctx.availableFeatures.value)"
          :key="feature.tag"
        >
          <button
            v-if="index === standardCount(ctx.availableFeatures.value)"
            type="button"
            class="flex items-center justify-between gap-1.5 text-[11px] text-muted"
            :aria-expanded="featuresOpen"
            data-property="font-features-more"
            @click="featuresOpen = !featuresOpen"
          >
            <span>{{ panels.moreFontFeatures }}</span>
            <icon-lucide-chevron-down
              class="size-3 transition-transform"
              :class="featuresOpen ? 'rotate-180' : ''"
            />
          </button>
          <label
            v-if="feature.standard || featuresOpen"
            class="flex items-center justify-between gap-1.5 text-[11px] text-muted"
          >
            <span>{{ feature.label }}</span>
            <AppSwitch
              :model-value="ctx.featureState(feature.tag) === true"
              :state="ctx.featureState(feature.tag) === MIXED ? 'mixed' : 'idle'"
              :label="feature.label"
              :data-property="`font-feature-${feature.tag.toLowerCase()}`"
              @update:model-value="ctx.actions.setFontFeature(feature.tag, $event)"
            />
          </label>
        </template>
      </div>
    </PanelSection>
  </TypographyControlsRoot>
</template>
