// Node loader hook for `load.mjs`: after the TS loader transpiles a module, appends the statements
// described there to two of them. Every other module passes through unchanged.
const PATCHES = {
  // The process-wide minter: `reset(session)` restarts it and every counter registered below.
  '/packages/scene-graph/src/ids.ts':
    "\n;globalThis[Symbol.for('pairdraw.ids.reset')] = (session) => {" +
    ' idSession = session; nextLocalID = 1;' +
    " for (const restart of globalThis[Symbol.for('pairdraw.ids.restarts')] ?? []) restart() };\n",
  // `createComponentPropertyId` draws 8 random bytes; under the hook it counts instead:
  // `prop:0000000000000001`, `prop:0000000000000002`, ... from each reset.
  '/packages/scene-graph/src/components/properties.ts':
    '\n;{ let propertyCount = 0;' +
    " const restarts = (globalThis[Symbol.for('pairdraw.ids.restarts')] ??= []);" +
    ' restarts.push(() => { propertyCount = 0 });' +
    " createComponentPropertyId = () => `prop:${(++propertyCount).toString(16).padStart(16, '0')}` };\n"
}

export async function load(url, context, next) {
  const loaded = await next(url, context)
  if (!url.startsWith('file:')) return loaded
  const path = new URL(url).pathname
  const suffix = Object.keys(PATCHES).find((end) => path.endsWith(end))
  if (suffix === undefined) return loaded
  const source = typeof loaded.source === 'string' ? loaded.source : new TextDecoder().decode(loaded.source)
  return { ...loaded, source: source + PATCHES[suffix] }
}
