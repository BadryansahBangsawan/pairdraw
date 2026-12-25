<script setup lang="ts">
import { useLandingMessages } from '../content/messages'
import { useTour } from '../tour/useTour'
import AgentLogo from './AgentLogo.vue'
import { AGENTS } from './agents'

/** The agents a visitor may already have; the chosen one says its name. */
const messages = useLandingMessages()
const { agent } = useTour()
</script>

<template>
  <fieldset class="picker">
    <legend class="site-hidden">{{ messages.agents }}</legend>
    <label v-for="{ id, name } in AGENTS" :key="id" :title="name">
      <input v-model="agent" type="radio" name="agent" :value="id" :aria-label="name" />
      <AgentLogo :agent="id" />
      <span v-if="agent === id" class="name" aria-hidden="true">{{ name }}</span>
    </label>
    <slot />
  </fieldset>
</template>

<style scoped>
.picker {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin: 0;
  border: 0;
  border-radius: 31px;
  padding: 7px 10px;
  min-width: 0;
  height: 62px;
  background: #141512;
}

label {
  position: relative;
  display: grid;
  place-items: center;
  border-radius: 13px;
  width: 40px;
  height: 40px;
  background: #fff;
  color: #141512;
  cursor: pointer;
}

label:has(:checked) {
  width: 48px;
  height: 48px;
}

label:has(:focus-visible) {
  outline: 3px solid var(--pd-accent);
  outline-offset: 2px;
}

input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

.agent-logo {
  width: 24px;
  height: 24px;
}

label:has(:checked) .agent-logo {
  width: 32px;
  height: 32px;
}

.name {
  display: none;
}

.tour .picker {
  position: absolute;
  top: 630px;
  left: 82px;
  justify-content: start;
  gap: 10px;
  border-radius: 0;
  padding: 0;
  height: 64px;
  background: none;
}

.tour label {
  display: flex;
  justify-content: center;
  border-radius: 22px;
  width: 64px;
  height: 64px;
  transition: transform 0.25s var(--pd-pop);
}

.tour label:hover {
  transform: translateY(-3px);
}

.tour label:has(:checked) {
  gap: 12px;
  padding: 0 22px 0 11px;
  width: auto;
  box-shadow: 0 0 0 3px #141512;
}

.tour .agent-logo {
  width: 34px;
  height: 34px;
}

.tour label:has(:checked) .agent-logo {
  width: 42px;
  height: 42px;
}

.tour .name {
  display: inline;
  font: 600 17px var(--pd-body);
}
</style>
