import { INK, SOFT } from './palette'
import { cup, frame, text, type DemoNode } from './scene'
import { bagButton, greeting, menuCard, promo } from './shop'

/** A smaller drag is a slip of the hand, and grows to this. */
export const MIN_BOX = { width: 150, height: 130 }

export interface Outline {
  x: number
  y: number
  width: number
  height: number
  radius: number
}

export interface Plan {
  shape: 'screen' | 'banner' | 'card'
  /** What the agent draws, one after another, each first as an outline. */
  blocks: { outline: Outline; node: DemoNode }[]
}

const PAD = 18
const GAP = 8

const block = (node: DemoNode): Plan['blocks'][number] => ({
  node,
  outline: {
    x: node.x,
    y: node.y,
    width: node.width,
    height: node.height,
    radius: node.radius || 10
  }
})

/** As many columns as fit cards of a readable width, and the width that fills the row. */
function columns(inner: number): { count: number; width: number } {
  const count = Math.max(1, Math.floor((inner + GAP) / (96 + GAP)))
  return { count, width: (inner - (count - 1) * GAP) / count }
}

/** Rows of the menu from `top` down to the end of the box, the last one cut by its edge. */
function menu(width: number, height: number, top: number): DemoNode[] {
  const { count, width: card } = columns(width - 2 * PAD)
  const rows = Math.ceil((height - top) / (142 + GAP))
  return Array.from({ length: Math.max(rows, 0) * count }, (_, index) =>
    menuCard(
      index,
      PAD + (index % count) * (card + GAP),
      top + Math.floor(index / count) * (142 + GAP),
      card
    )
  )
}

/** A phone or tablet screen: the shop's home. */
function screen(width: number, height: number): DemoNode[] {
  const inner = width - 2 * PAD
  const withBag = width >= 210
  const nodes: DemoNode[] = [
    frame('Header', [PAD, 26, inner, 40], undefined, 10, [
      ...greeting(inner - (withBag ? 44 : 0)),
      ...(withBag ? [bagButton(inner - 36, 2)] : [])
    ])
  ]
  if (height >= 230) nodes.push(promo(PAD, 82, inner, Math.min(122 + (width - 250) * 0.12, 170)))
  const top = nodes.length > 1 ? nodes[1].y + nodes[1].height + 18 : 82
  if (height - top > 90) {
    nodes.push(text('Popular', [PAD, top, inner], 14, 700, INK))
    nodes.push(...menu(width, height - 12, top + 26))
  }
  return nodes
}

/** The top of a website: the shop's name, its drink of the day, and a cup. */
function banner(width: number, height: number): DemoNode[] {
  const size = Math.min(height * 0.86, width * 0.44)
  const title = Math.max(18, Math.min(height * 0.15, width * 0.062, 72))
  const left = Math.max(PAD, width * 0.05)
  const room = width - size - left - PAD * 1.5
  const middle = height / 2 - title * 1.5
  const nodes: DemoNode[] = [
    frame('Title', [left, middle, room, title * 2.44], undefined, 12, [
      text('Palm sugar latte', [0, 0, room], title, 700, INK, { lines: 2 })
    ])
  ]
  const under = middle + title * 2.44 + 14
  if (under + 40 < height) {
    nodes.push(
      frame('Order', [left, under, Math.min(118, room), 40], 'button', 20, [
        text('Rp 28.000', [0, 12, Math.min(118, room)], 13, 700, INK, { align: 'center' })
      ])
    )
  }
  if (middle > 50) {
    nodes.unshift(
      frame('Brand', [left, 22, room, 26], undefined, 8, [
        text('Kopi Senja', [0, 0, room], 18, 700, 'main')
      ])
    )
  }
  nodes.push(
    frame(
      'Picture',
      [width - size - PAD, (height - size) / 2, size, size],
      'main',
      Math.min(30, size * 0.12),
      [cup(size * 0.12, size * 0.12, size * 0.76)],
      true
    )
  )
  return nodes
}

/** A card: one drink, its price, and the button. */
function card(width: number, height: number): DemoNode[] {
  const inner = width - 2 * PAD
  const wantsButton = height >= 200
  const under = 48 + (wantsButton ? 50 : 0)
  const picture = Math.max(height - under - 2 * PAD, 40)
  const size = Math.min(picture, inner) * 0.86
  const y = PAD + picture + 8
  const nodes: DemoNode[] = [
    frame(
      'Picture',
      [PAD, PAD, inner, picture],
      'main',
      18,
      [cup((inner - size) / 2, (picture - size) / 2, size)],
      true
    ),
    frame('Name', [PAD, y, inner, 38], undefined, 8, [
      text('Palm sugar latte', [0, 0, inner], 14, 700, INK),
      text('Rp 28.000', [0, 20, inner], 12, 500, SOFT)
    ])
  ]
  if (wantsButton) {
    nodes.push(
      frame('Add to bag', [PAD, height - PAD - 40, inner, 40], 'button', 18, [
        text('Add to bag', [0, 12, inner], 13, 700, INK, { align: 'center' })
      ])
    )
  }
  return nodes
}

/** What the scripted agent draws in a box of this size. */
export function planScene(width: number, height: number): Plan {
  const ratio = height / width
  if (ratio >= 1.2) return { shape: 'screen', blocks: screen(width, height).map(block) }
  if (ratio <= 0.66) return { shape: 'banner', blocks: banner(width, height).map(block) }
  return width > 420
    ? { shape: 'screen', blocks: screen(width, height).map(block) }
    : { shape: 'card', blocks: card(width, height).map(block) }
}
