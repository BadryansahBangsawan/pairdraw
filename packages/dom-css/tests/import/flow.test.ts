import { describe, expect, it } from 'bun:test'

import { createHeadlessCSSRuntime, htmlToSceneGraph } from '#dom-css/index'

import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { layoutSizing } from '@pairdraw/scene-graph/layout'

async function importHTML(html: string) {
  const graph = await htmlToSceneGraph(html, { runtime: createHeadlessCSSRuntime() })
  const byName = (name: string): SceneNode => {
    const node = [...graph.getAllNodes()].find((candidate) => candidate.name === name)
    if (!node) throw new Error(`Missing ${name}`)
    return node
  }
  const sizing = (node: SceneNode) => [
    layoutSizing(graph, node, 'HORIZONTAL'),
    layoutSizing(graph, node, 'VERTICAL')
  ]
  return { graph, byName, sizing }
}

function textIn(graph: SceneGraph, parent: SceneNode): SceneNode {
  const text = graph.getChildren(parent.id).find((child) => child.type === 'TEXT')
  if (!text) throw new Error(`No text in ${parent.name}`)
  return text
}

describe('HTML flow as auto layout', () => {
  it('stacks block flow vertically and stretches block children across', async () => {
    const { graph, byName, sizing } = await importHTML(
      `<div id="page" style="width:390px"><div id="card" style="padding:20px">Saldo</div></div>`
    )
    expect(byName('page').layoutMode).toBe('VERTICAL')
    const card = byName('card')
    expect(card.layoutMode).toBe('VERTICAL')
    expect(card.paddingTop).toBe(20)
    expect(sizing(card)).toEqual(['FILL', 'HUG'])
    // Text in a block wraps at the block's width.
    expect(textIn(graph, card).textAutoResize).toBe('HEIGHT')
  })

  it('hugs inline-level content and centers a button label', async () => {
    const { graph, byName, sizing } = await importHTML(
      `<div><button id="send" style="padding:14px">Enviar</button><span id="tag" style="padding:4px">New</span></div>`
    )
    const send = byName('send')
    expect(send).toMatchObject({ primaryAxisAlign: 'CENTER', counterAxisAlign: 'CENTER' })
    expect(sizing(send)).toEqual(['HUG', 'HUG'])
    const tag = byName('tag')
    expect(tag.layoutMode).toBe('HORIZONTAL')
    expect(sizing(tag)).toEqual(['HUG', 'HUG'])
    expect(textIn(graph, send).textAutoResize).toBe('WIDTH_AND_HEIGHT')
  })

  it('lays inline content with boxes in it out in lines that wrap, without a box per break', async () => {
    const { graph, byName } = await importHTML(
      `<p id="line" style="width:300px">Names follow <code id="chip" style="background:#eee;padding:0 4px">Cell</code> from here.<br></p>`
    )
    const line = byName('line')
    expect(line).toMatchObject({ layoutMode: 'HORIZONTAL', layoutWrap: 'WRAP' })
    expect(graph.getChildren(line.id).map((child) => child.text || child.name)).toEqual([
      'Names follow ',
      'chip',
      ' from here.'
    ])
  })

  it('keeps text that does not wrap on one line at its own width, clipped by its box', async () => {
    const { graph, byName, sizing } = await importHTML(
      `<div style="width:300px"><span id="name" style="display:block;width:40px;overflow:hidden;white-space:nowrap">Selected focused</span></div>`
    )
    const text = textIn(graph, byName('name'))
    expect(text.textAutoResize).toBe('WIDTH_AND_HEIGHT')
    expect(sizing(text)[0]).toBe('HUG')
    expect(byName('name').clipsContent).toBe(true)
  })

  it('lays content out inside a border, as CSS gives a border room', async () => {
    const { byName } = await importHTML(
      `<div id="bar" style="display:flex;padding:4px;border:1px solid #000"><div style="width:10px;height:10px"></div></div><div id="plain" style="display:flex;padding:4px"></div>`
    )
    expect(byName('bar').strokesIncludedInLayout).toBe(true)
    expect(byName('plain').strokesIncludedInLayout).toBe(false)
  })

  it('shows the value of a text field, or its placeholder, as its text', async () => {
    const { graph, byName } = await importHTML(
      `<div><input id="name" style="width:120px" value="Rename"><input id="search" placeholder="Search"><input id="check" type="checkbox" value="on"></div>`
    )
    expect(textIn(graph, byName('name')).text).toBe('Rename')
    expect(textIn(graph, byName('search')).text).toBe('Search')
    expect(graph.getChildren(byName('check').id)).toHaveLength(0)
  })

  it('places flex items in their CSS order', async () => {
    const { graph, byName } = await importHTML(
      `<div id="row" style="display:flex;flex-wrap:wrap"><div id="picker" style="order:2;width:80px;height:8px"></div><div id="send" style="width:20px;height:8px"></div><div id="first" style="order:-1;width:20px;height:8px"></div></div>`
    )
    expect(graph.getChildren(byName('row').id).map((child) => child.name)).toEqual([
      'first',
      'send',
      'picker'
    ])
  })

  it('stacks block children inside an inline-block, which sits in a line itself', async () => {
    const { byName, sizing } = await importHTML(
      `<div style="width:300px"><div id="chip" style="display:inline-block"><div>Title</div><div>Detail</div></div></div>`
    )
    const chip = byName('chip')
    expect(chip.layoutMode).toBe('VERTICAL')
    expect(sizing(chip)).toEqual(['HUG', 'HUG'])
  })

  it('adds padding to a size derived from aspect-ratio', async () => {
    const { byName } = await importHTML(
      `<div id="square" style="width:100px;aspect-ratio:1;padding:10px"></div>`
    )
    expect(byName('square')).toMatchObject({ width: 120, height: 120 })
  })

  it('stretches flex items across unless they set their own cross size', async () => {
    const { byName, sizing } = await importHTML(
      `<div id="column" style="display:flex;flex-direction:column;width:300px">
        <div id="stretched" style="padding:8px">A</div>
        <div id="narrow" style="width:120px;height:20px"></div>
        <div id="grown" style="flex:1">B</div>
      </div>`
    )
    expect(byName('column').counterAxisAlign).toBe('STRETCH')
    expect(sizing(byName('stretched'))).toEqual(['FILL', 'HUG'])
    expect(sizing(byName('narrow'))).toEqual(['FIXED', 'FIXED'])
    expect(sizing(byName('grown'))[1]).toBe('FILL')
  })

  it('reads justify-content: space-around as space around, keeping the gap', async () => {
    const { byName } = await importHTML(
      `<div id="row" style="display:flex;justify-content:space-around;gap:6px;width:300px">
        <div style="width:20px;height:20px"></div>
        <div style="width:20px;height:20px"></div>
      </div>`
    )
    expect(byName('row')).toMatchObject({ primaryAxisAlign: 'SPACE_AROUND', itemSpacing: 6 })
  })

  it('places padding and borders outside an explicit size unless border-box', async () => {
    const { byName } = await importHTML(
      `<div id="content" style="width:100px;height:50px;padding:10px;border:2px solid #000">A</div>
       <div id="border" style="width:100px;padding:10px;box-sizing:border-box">B</div>`
    )
    expect(byName('content')).toMatchObject({ width: 124, height: 74 })
    expect(byName('border').width).toBe(100)
  })

  it('gives a border room by its style, also in the default current color', async () => {
    const { byName } = await importHTML(
      `<div id="styled" style="width:100px;border:2px solid">A</div>
       <div id="unstyled" style="width:100px;border-width:2px">B</div>`
    )
    expect(byName('styled').width).toBe(104)
    // A border without a style is none, so it takes no room.
    expect(byName('unstyled').width).toBe(100)
  })

  it('hugs text in a stretching row and in boxes sized to their content', async () => {
    const { graph, byName, sizing } = await importHTML(
      `<nav style="display:flex;width:400px"><div id="links" style="display:flex;gap:8px"><a>Docs</a></div></nav>
       <div style="position:relative;width:200px"><div id="badge" style="position:absolute;padding:2px 8px">Popular</div></div>`
    )
    // A row stretches its items across, which is no reason for text to stop sizing itself.
    expect(textIn(graph, byName('links')).textAutoResize).toBe('WIDTH_AND_HEIGHT')
    // An absolute box sizes to its content, so its text hugs rather than filling it.
    const badge = byName('badge')
    expect(sizing(badge)).toEqual(['HUG', 'HUG'])
    expect(textIn(graph, badge).textAutoResize).toBe('WIDTH_AND_HEIGHT')
  })

  it('gives text only what CSS inherits, centering it in a button', async () => {
    const { graph, byName } = await importHTML(
      `<div style="position:relative;width:200px"><div id="badge" style="position:absolute;left:120px;top:8px;opacity:0.5;color:#ff0000">Popular</div></div>
       <button id="send" style="width:200px">Send</button>`
    )
    const text = textIn(graph, byName('badge'))
    // The badge's position and opacity are its own; its color is the text's.
    expect(text).toMatchObject({ layoutPositioning: 'AUTO', x: 0, y: 0, opacity: 1 })
    expect(text.fills[0]?.type).toBe('SOLID')
    expect(textIn(graph, byName('send')).textAlignHorizontal).toBe('CENTER')
  })

  it('maps CSS grid onto grid layout with its tracks and gaps', async () => {
    const { byName } = await importHTML(
      `<div id="gallery" style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));gap:24px;width:600px">
         <div id="first" style="padding:8px">A</div><div id="second" style="padding:8px">B</div>
       </div>`
    )
    const gallery = byName('gallery')
    expect(gallery.layoutMode).toBe('GRID')
    expect(gallery.gridTemplateColumns).toEqual([
      { sizing: 'FR', value: 1 },
      { sizing: 'FR', value: 1 }
    ])
    expect([gallery.gridColumnGap, gallery.gridRowGap]).toEqual([24, 24])
  })

  it('keeps fixed tracks apart from fractional ones and separate row and column gaps', async () => {
    const { byName } = await importHTML(
      `<div id="split" style="display:grid;grid-template-columns:240px 1fr;column-gap:12px;row-gap:8px;width:800px">
         <div id="side">A</div><div id="main">B</div>
       </div>`
    )
    const split = byName('split')
    expect(split.gridTemplateColumns).toEqual([
      { sizing: 'FIXED', value: 240 },
      { sizing: 'FR', value: 1 }
    ])
    expect([split.gridColumnGap, split.gridRowGap]).toEqual([12, 8])
  })

  it('spans a grid child across the columns it asks for', async () => {
    const { byName } = await importHTML(
      `<div style="display:grid;grid-template-columns:repeat(3, minmax(0, 1fr));gap:16px;width:600px">
         <div id="wide" style="grid-column:span 2">A</div><div id="small">B</div>
       </div>`
    )
    expect(byName('wide').gridPosition).toMatchObject({ columnSpan: 2 })
  })

  it('keeps grid items at their own size and leaves tracks it cannot express stacked', async () => {
    const { byName, sizing } = await importHTML(
      `<div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));width:600px"><div id="item" style="padding:12px">A</div></div>
       <div id="fluid" style="display:grid;grid-template-columns:repeat(auto-fit, minmax(240px, 1fr))"><div>C</div></div>`
    )
    // A grid item is placed in its cell rather than stretched like a block or a flex item.
    expect(sizing(byName('item'))).toEqual(['HUG', 'HUG'])
    // `auto-fit` needs a container width the document does not have at import time.
    expect(byName('fluid').layoutMode).toBe('VERTICAL')
  })

  it('fills a 100% width and leaves out display: none', async () => {
    const { graph, byName, sizing } = await importHTML(
      `<div style="display:flex"><div id="wide" style="width:100%">A</div><div id="hidden" style="display:none">B</div></div>`
    )
    expect(sizing(byName('wide'))[0]).toBe('FILL')
    expect([...graph.getAllNodes()].some((node) => node.name === 'hidden')).toBe(false)
  })

  it('maps align-content on fixed-height wrapped flex containers', async () => {
    const { byName } = await importHTML(
      `<div id="flex-start" style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:flex-start"><div style="width:80px;height:40px"></div></div>
       <div id="start" style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:start"><div style="width:80px;height:40px"></div></div>
       <div id="center" style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:center"><div style="width:80px;height:40px"></div></div>
       <div id="flex-end" style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:flex-end"><div style="width:80px;height:40px"></div></div>
       <div id="end" style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:end"><div style="width:80px;height:40px"></div></div>
       <div id="between" style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-items:center;align-content:space-between"><div style="width:80px;height:40px"></div></div>
       <div id="normal" style="display:flex;flex-wrap:wrap;width:100px;height:200px;align-content:normal"><div style="width:80px;height:40px"></div></div>`
    )
    expect(byName('flex-start')).toMatchObject({
      counterAxisAlign: 'MIN',
      counterAxisAlignContent: 'AUTO'
    })
    expect(byName('start')).toMatchObject({
      counterAxisAlign: 'MIN',
      counterAxisAlignContent: 'AUTO'
    })
    expect(byName('center')).toMatchObject({
      counterAxisAlign: 'CENTER',
      counterAxisAlignContent: 'AUTO'
    })
    expect(byName('flex-end')).toMatchObject({
      counterAxisAlign: 'MAX',
      counterAxisAlignContent: 'AUTO'
    })
    expect(byName('end')).toMatchObject({
      counterAxisAlign: 'MAX',
      counterAxisAlignContent: 'AUTO'
    })
    expect(byName('between')).toMatchObject({
      counterAxisAlign: 'CENTER',
      counterAxisAlignContent: 'SPACE_BETWEEN'
    })
    expect(byName('normal')).toMatchObject({
      counterAxisAlign: 'STRETCH',
      counterAxisAlignContent: 'AUTO'
    })
  })

  it('leaves hugging wrapped flex containers unchanged regardless of align-content', async () => {
    const { byName, sizing } = await importHTML(
      `<div id="hug-center" style="display:flex;flex-wrap:wrap;width:100px;align-items:flex-start;align-content:center"><div style="width:80px;height:40px"></div></div>
       <div id="hug-between" style="display:flex;flex-wrap:wrap;width:100px;row-gap:10px;align-content:space-between"><div style="width:80px;height:40px"></div></div>`
    )
    expect(sizing(byName('hug-center'))).toEqual(['FIXED', 'HUG'])
    expect(byName('hug-center')).toMatchObject({
      counterAxisAlign: 'MIN',
      counterAxisAlignContent: 'AUTO'
    })
    expect(sizing(byName('hug-between'))).toEqual(['FIXED', 'HUG'])
    expect(byName('hug-between')).toMatchObject({
      counterAxisAlign: 'STRETCH',
      counterAxisAlignContent: 'AUTO',
      counterAxisSpacing: 10
    })
  })
})
