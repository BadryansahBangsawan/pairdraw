// Expected values for rust/shared/sg-shaders tests: run from the worktree root (output pasted into src/lib.rs tests) with
// node --import=$(sh rust/parity/node-tools.sh) rust/shared/sg-shaders/tests/shader-keys.mjs
const m = await import(process.cwd() + '/packages/scene-graph/src/shaders/model.ts')
const preset = { components: [{ type: 'Aurora', props: { b: 1, 2: true, a: [undefined, NaN, -0], c: undefined, d: 'é' } }] }
console.log(JSON.stringify({
  preset: m.shaderPresetKey(preset),
  date: m.shaderPresetKey({ components: [{ type: 'T', props: { at: new Date(0), bad: new Date(NaN), m: new Map([[1, 2]]), u8: new Uint8Array([7, 8]) } }] }),
  frameSource: m.shaderFrameKey({ image: 'a', source: 'x', preset: preset }),
  current: [
    m.isShaderFrameCurrent({ image: 'a', source: 'x', frame: { width: 10.5, height: 3.49, preset: m.shaderSourceKey('x') } }, { width: 11, height: 3 }),
    m.isShaderFrameCurrent({ image: 'a', source: 'x', frame: { width: 10.4, height: 3, preset: m.shaderSourceKey('x') } }, { width: 11, height: 3 }),
    m.isShaderFrameCurrent({ image: 'a', preset, frame: { width: '4', height: 3, preset: m.shaderPresetKey(preset) } }, { width: 4.2, height: 2.5 }),
    m.isShaderFrameCurrent({ image: 'a', preset }, { width: 4, height: 3 })
  ],
  errors: [
    (() => { try { m.shaderPresetKey(undefined) } catch (e) { return `${e.name}: ${e.message}` } })(),
    (() => { try { m.shaderFrameKey({ source: 5 }) } catch (e) { return `${e.name}: ${e.message}` } })(),
    (() => { try { m.shaderPresetKey({ n: 1n }) } catch (e) { return `${e.name}: ${e.message}` } })(),
    (() => { try { m.isShaderFrameCurrent({ source: 'x', frame: null }, { width: 1, height: 1 }) } catch (e) { return `${e.name}: ${e.message}` } })()
  ]
}, null, 1))
