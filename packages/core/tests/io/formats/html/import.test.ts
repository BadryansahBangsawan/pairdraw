import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { readHTMLDocument } from '@pairdraw/core/io/formats/html/import'

// The layout from #788: a phone-sized column with a title, a card, and a button.
const DEMO = `<div style="width:390px;height:844px;background:#0b0f1a;display:flex;flex-direction:column;padding:24px;gap:16px">
  <div style="font-size:28px;font-weight:700;color:#fff">D-claro</div>
  <div style="background:#151b2b;border-radius:16px;padding:20px;color:#fff">Saldo disponible</div>
  <button style="background:#2563eb;border-radius:12px;padding:14px;color:#fff">Enviar dinero</button>
</div>`

describe('reading HTML with nothing in it', () => {
  test('refuses empty input instead of opening an empty document', async () => {
    await expect(readHTMLDocument('')).rejects.toThrow('No layers')
    await expect(readHTMLDocument('   \n  ')).rejects.toThrow('No layers')
  })

  test('refuses a document whose body has no layers', async () => {
    await expect(readHTMLDocument('<html><body></body></html>')).rejects.toThrow('No layers')
  })

  test('reads the format adapter the same way', async () => {
    const { headlessHTMLReader } = await import('#core/io/formats/html/import')
    const read = expectDefined(headlessHTMLReader.readDocument, 'readDocument')
    await expect(read({ name: 'empty.html', data: new TextEncoder().encode('') })).rejects.toThrow(
      'No layers'
    )
  })
})

describe('reading HTML', () => {
  test('lays out block children and flex items as a browser does', async () => {
    const { graph } = await readHTMLDocument(DEMO)
    const node = (id: string | undefined) => {
      const found = id === undefined ? undefined : graph.getNode(id)
      if (!found) throw new Error(`Missing layer ${id}`)
      return found
    }
    const column = node(graph.getPages()[0]?.childIds[0])
    const [title, card, button] = column.childIds.map(node)

    // Padding sits outside the 390px width, as CSS's content-box sizing puts it, and each
    // child fills that width, one below the other 16px apart.
    expect(column).toMatchObject({ width: 438, height: 892 })
    expect(title).toMatchObject({ x: 24, y: 24, width: 390 })
    expect(card).toMatchObject({ x: 24, y: title.y + title.height + 16, width: 390 })
    expect(button).toMatchObject({ x: 24, y: card.y + card.height + 16, width: 390 })

    // The card wraps its padding around the text, and the button centers its label.
    const cardText = node(card.childIds[0])
    expect(cardText).toMatchObject({ x: 20, y: 20 })
    expect(card.height).toBe(cardText.height + 40)
    const label = node(button.childIds[0])
    expect(label.x * 2 + label.width).toBeCloseTo(390, 0)
  })

  test('lays out fixed-height wrapped flex containers by align-content without changing hugging ones', async () => {
    const cases: [string, [number, number]][] = [
      ['flex-start', [0, 40]],
      ['center', [60, 100]],
      ['flex-end', [120, 160]],
      ['space-between', [0, 160]],
      ['normal', [0, 100]]
    ]
    for (const [alignContent, expectedYs] of cases) {
      const { graph } = await readHTMLDocument(
        `<div style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:${alignContent}">
          <div style="width:80px;height:40px"></div>
          <div style="width:80px;height:40px"></div>
        </div>`
      )
      const container = expectDefined(
        graph.getNode(graph.getPages()[0]?.childIds[0] ?? ''),
        `container (${alignContent})`
      )
      const [row1, row2] = container.childIds.map((id) => expectDefined(graph.getNode(id), id))
      expect([row1.y, row2.y]).toEqual(expectedYs)
    }

    // A hugging wrapped container keeps its gap and content height even with align-content: space-between.
    const { graph: hugGraph } = await readHTMLDocument(
      `<div style="display:flex;flex-wrap:wrap;width:100px;row-gap:10px;align-content:space-between">
        <div style="width:80px;height:40px"></div>
        <div style="width:80px;height:40px"></div>
      </div>`
    )
    const hugContainer = expectDefined(
      hugGraph.getNode(hugGraph.getPages()[0]?.childIds[0] ?? ''),
      'hug container'
    )
    const [hugRow1, hugRow2] = hugContainer.childIds.map((id) =>
      expectDefined(hugGraph.getNode(id), id)
    )
    expect(hugContainer.height).toBe(90)
    expect([hugRow1.y, hugRow2.y]).toEqual([0, 50])
  })

  // The tops of the items in a wrapped flex container, as the import lays them out.
  async function wrappedItemYs(containerStyle: string, items: string[]): Promise<number[]> {
    const { graph } = await readHTMLDocument(
      `<div style="display:flex;flex-wrap:wrap;${containerStyle}">${items
        .map((style) => `<div style="${style}"></div>`)
        .join('')}</div>`
    )
    const container = expectDefined(graph.getNode(graph.getPages()[0]?.childIds[0] ?? ''), 'box')
    return container.childIds.map((id) => expectDefined(graph.getNode(id), id).y)
  }

  test('keeps align-items when align-content is stretch, which flex containers treat as normal', async () => {
    const ys = await wrappedItemYs(
      'width:100px;height:200px;align-items:center;align-content:stretch',
      ['width:40px;height:40px', 'width:40px;height:80px']
    )
    expect(ys).toEqual([80, 60])
  })

  test('aligns items of different heights within their line by align-items, not align-content', async () => {
    const items = ['width:40px;height:40px', 'width:40px;height:80px']
    const cases: [string, number[]][] = [
      ['align-content:center', [60, 60]],
      ['align-content:flex-end', [120, 120]],
      ['align-items:center;align-content:flex-start', [20, 0]]
    ]
    for (const [alignment, expectedYs] of cases) {
      const ys = await wrappedItemYs(`width:100px;height:200px;${alignment}`, items)
      expect(ys, alignment).toEqual(expectedYs)
    }

    // An item without a height of its own still stretches to the height of its line.
    const { graph } = await readHTMLDocument(
      `<div style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:flex-start">
        <div style="width:40px"><div style="width:10px;height:20px"></div></div>
        <div style="width:40px;height:80px"></div>
      </div>`
    )
    const container = expectDefined(graph.getNode(graph.getPages()[0]?.childIds[0] ?? ''), 'box')
    const hugging = expectDefined(graph.getNode(container.childIds[0] ?? ''), 'hugging item')
    expect(hugging).toMatchObject({ y: 0, height: 80 })
  })

  // The top and height of each item in a wrapped flex container, as the import lays them out.
  async function wrappedItemBoxes(containerStyle: string, items: string): Promise<number[][]> {
    const { graph } = await readHTMLDocument(
      `<div style="display:flex;flex-wrap:wrap;${containerStyle}">${items}</div>`
    )
    const container = expectDefined(graph.getNode(graph.getPages()[0]?.childIds[0] ?? ''), 'box')
    return container.childIds.map((id) => {
      const item = expectDefined(graph.getNode(id), id)
      return [item.y, item.height]
    })
  }

  test('keeps the earlier layout, fixed-height items unstretched, when a stretching item ignores align-content', async () => {
    for (const alignContent of ['center', 'flex-end']) {
      const [, fixed] = await wrappedItemBoxes(
        `width:100px;height:200px;align-content:${alignContent}`,
        '<div style="width:40px"><div style="width:5px;height:20px"></div></div><div style="width:40px;height:80px"></div>'
      )
      expect(fixed, alignContent).toEqual([0, 80])
      const [, tall, , short] = await wrappedItemBoxes(
        `width:100px;height:300px;align-content:${alignContent}`,
        '<div style="width:50px">A</div><div style="width:50px;height:60px"></div><div style="width:50px">B</div><div style="width:50px;height:30px"></div>'
      )
      expect([tall, short], alignContent).toEqual([
        [0, 60],
        [165, 30]
      ])
    }
  })

  test('keeps the earlier layout under align-content: space-between when an item stretches', async () => {
    const box = '<div style="width:80px"><div style="height:40px"></div></div>'
    expect(
      await wrappedItemBoxes('width:100px;height:200px;align-content:space-between', box + box)
    ).toEqual([
      [0, 100],
      [100, 100]
    ])
    expect(
      await wrappedItemBoxes(
        'width:100px;height:200px;align-items:flex-start;align-content:space-between',
        '<div style="width:40px;align-self:stretch"><div style="height:40px"></div></div><div style="width:40px;height:80px"></div><div style="width:60px;height:30px"></div>'
      )
    ).toEqual([
      [0, 80],
      [0, 80],
      [80, 30]
    ])
  })

  test('keeps the row gap under align-content: space-between when the rows and gaps do not fit', async () => {
    const twoRows = await wrappedItemYs(
      'width:100px;height:100px;row-gap:20px;align-content:space-between',
      ['width:80px;height:45px', 'width:80px;height:45px']
    )
    expect(twoRows).toEqual([0, 65])
    const threeRows = await wrappedItemYs(
      'width:100px;height:150px;row-gap:20px;align-content:space-between',
      ['width:80px;height:45px', 'width:80px;height:45px', 'width:80px;height:45px']
    )
    expect(threeRows).toEqual([0, 65, 130])
  })
})
