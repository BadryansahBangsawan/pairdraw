/**
 * The web app's side of `rust/desktop/tests/clip.rs`: what its Copy writes for each scene of
 * `scenes.json`, and what its Paste reads from the desktop app's bytes. From the repository root:
 *
 *   bun rust/desktop/tests/fixtures/clipboard/web.ts write         # each <scene>.html here
 *   bun rust/desktop/tests/fixtures/clipboard/web.ts read <folder> # pastes each <scene>.html
 */
import { readFileSync, writeFileSync } from 'node:fs'

import { parseFigmaClipboard } from '@pairdraw/fig/clipboard'
import { SceneGraph } from '@pairdraw/scene-graph'
import { setIdSession } from '@pairdraw/scene-graph/ids'

import { createClipboardCopyActions } from '../../../../../packages/core/src/editor/clipboard/copy.ts'
import { createEditor } from '../../../../../packages/core/src/editor/index.ts'
import { hermeticFontManagers, installHermeticFonts } from '../../../../parity/fonts-hermetic.ts'

const HERE = new URL('./', import.meta.url)
/** The `randomInt()` of every copy, as `PASTE_ID` of the Rust test. */
const PASTE_ID = 1234567

type Overrides = Record<string, unknown>
interface Step {
  node: string
  type?: string
  instanceOf?: string
  parent: string
  overrides: Overrides
}
interface Scene {
  name: string
  properties?: boolean
  images?: Record<string, string>
  collections?: Array<{ id: string }>
  variables?: Array<{ id: string }>
  steps: Step[]
  select: string[]
}

const scenes: Scene[] = JSON.parse(readFileSync(new URL('scenes.json', HERE), 'utf8'))

function build(scene: Scene) {
  const graph = new SceneGraph()
  const ids = new Map([['page', graph.getPages()[0].id]])
  for (const [hash, bytes] of Object.entries(scene.images ?? {}))
    graph.images.set(hash, new Uint8Array(Buffer.from(bytes, 'base64')))
  for (const collection of scene.collections ?? [])
    graph.addCollection(structuredClone(collection) as never)
  for (const variable of scene.variables ?? [])
    graph.addVariable(structuredClone(variable) as never)
  for (const step of scene.steps) {
    const parent = ids.get(step.parent) as string
    const overrides = structuredClone(step.overrides)
    const node = step.instanceOf
      ? graph.createInstance(ids.get(step.instanceOf) as string, parent, overrides)
      : graph.createNode(step.type as never, parent, overrides)
    ids.set(step.node, (node as { id: string }).id)
  }
  return { graph, nodes: scene.select.map((name) => graph.getNode(ids.get(name) as string)) }
}

async function write() {
  const random = crypto.getRandomValues.bind(crypto)
  crypto.getRandomValues = ((array: Int32Array) =>
    array instanceof Int32Array ? array.fill(PASTE_ID) : random(array)) as never
  for (const scene of scenes) {
    const { graph, nodes } = build(scene)
    const copied = await createClipboardCopyActions({ graph } as never).prepareCopy(
      nodes as never,
      {
        properties: scene.properties
      }
    )
    writeFileSync(new URL(`${scene.name}.html`, HERE), copied.html)
    console.log(scene.name, copied.html.length)
  }
}

async function read(folder: string) {
  for (const scene of scenes) {
    const editor = createEditor({ graph: new SceneGraph() } as never)
    const html = readFileSync(`${folder}/${scene.name}.html`, 'utf8')
    await editor.pasteFromHTML(html)
    const { graph } = editor
    const describe = (id: string): unknown => {
      const node = graph.getNode(id)
      if (!node) return null
      return {
        type: node.type,
        name: node.name,
        size: [node.width, node.height],
        text:
          node.type === 'TEXT' ? `${node.text} ${node.fontFamily} ${node.fontWeight}` : undefined,
        fill: node.fills[0]?.imageHash ? `image ${node.fills[0].imageHash}` : node.fills[0]?.color,
        layout: node.layoutMode,
        bound: Object.entries(node.boundVariables).map(
          ([field, id]) => `${field} ${graph.variables.get(id)?.name}`
        ),
        style: node.fillStyleId || node.textStyleId ? 'linked' : undefined,
        component: node.componentId ? graph.getNode(node.componentId)?.name : undefined,
        vertices: node.vectorNetwork?.vertices.length,
        children: node.childIds.map(describe)
      }
    }
    const page = graph.getNode(editor.state.currentPageId)
    // Paste reads no images from the clipboard; they travel in it for Figma and the desktop app.
    const blobs = (await parseFigmaClipboard(html))?.blobs ?? []
    const images = Object.entries(scene.images ?? {}).map(([hash, bytes]) =>
      blobs.some((blob) => Buffer.from(blob).equals(Buffer.from(bytes, 'base64'))) ? hash : 'lost'
    )
    console.log(scene.name, JSON.stringify(page?.childIds.map(describe)), ...images)
  }
}

// The app runs in a webview, which compresses the layers with deflate; Bun would take its own zstd.
Object.defineProperty(Bun, 'zstdCompressSync', { value: undefined })
installHermeticFonts()
for (const manager of hermeticFontManagers())
  for (const style of ['Regular', 'Bold']) await manager.loadFont('Inter', style)
setIdSession(7)
if (process.argv[2] === 'write') await write()
else await read(process.argv[3])
process.exit(0)
