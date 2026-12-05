import { describe, expect, test } from 'bun:test'

import { detectCode, readCodeDocument } from '#core/io/formats/code'

describe('code import detection for arrow components and fragments', () => {
  test('detects an arrow-function JSX component without return, import, or export', async () => {
    const source = `const Card = () => (<div className="p-4">Hello</div>)`

    expect(detectCode(source)).toBe('jsx')
    const { graph, kind } = await readCodeDocument(source)
    expect(kind).toBe('jsx')
    expect(graph.getPages()[0].childIds.length).toBeGreaterThan(0)
  })

  test('detects a React fragment as JSX rather than HTML', () => {
    const source = `<><div>Hello</div></>`

    expect(detectCode(source)).toBe('jsx')
  })
})
