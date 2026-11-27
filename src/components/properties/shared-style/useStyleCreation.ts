import { ref, type Ref } from 'vue'

/** The name row a section shows while it creates a shared style from the selected layers. */
export function useStyleCreation(style: {
  defaultName: Ref<string>
  create: (name: string) => unknown
}) {
  const creating = ref(false)
  const name = ref('')

  function start() {
    name.value = style.defaultName.value
    creating.value = true
  }

  function confirm() {
    if (!creating.value) return
    style.create(name.value)
    creating.value = false
  }

  function cancel() {
    creating.value = false
  }

  return { creating, name, start, confirm, cancel }
}
