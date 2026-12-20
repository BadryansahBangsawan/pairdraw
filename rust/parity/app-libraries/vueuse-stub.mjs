const values = new Map()
export function __resetVueUseStorage() {
  values.clear()
}
export function useLocalStorage(key, defaults) {
  if (!values.has(key)) values.set(key, structuredClone(defaults))
  return {
    get value() {
      return values.get(key)
    },
    set value(next) {
      values.set(key, next)
    }
  }
}
