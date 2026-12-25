import { INK, SOFT } from './palette'
import { cup, frame, icon, text, type DemoNode, type Drink, type Paint } from './scene'

/** The app being drawn in the demos: a small coffee shop, on phone screens of 250 by 520. */
export const PHONE = { width: 250, height: 520 }

const phone = (name: string, children: DemoNode[]): DemoNode =>
  frame(name, [0, 0, PHONE.width, PHONE.height], 'paper', 30, children, true)

const round = (name: string, x: number, y: number, fill: Paint, inner: DemoNode): DemoNode =>
  frame(name, [x, y, 36, 36], fill, 18, [inner])

export const MENU: readonly { name: string; price: string; drink: Drink }[] = [
  { name: 'Americano', price: 'Rp 22.000', drink: 'americano' },
  { name: 'Cappuccino', price: 'Rp 26.000', drink: 'latte' },
  { name: 'Matcha', price: 'Rp 30.000', drink: 'matcha' },
  { name: 'Mocha', price: 'Rp 29.000', drink: 'mocha' }
]

export function menuCard(index: number, x: number, y: number, width = 105): DemoNode {
  const item = MENU[index % MENU.length]
  return frame(item.name, [x, y, width, 142], '#FFFFFF', 18, [
    cup((width - 65) / 2, 12, 65, item.drink),
    text(item.name, [12, 86, width - 16], 12, 600, INK),
    text(item.price, [12, 110, width - 16], 12, 500, SOFT)
  ])
}

export const greeting = (width: number): DemoNode[] => [
  text('Good evening', [0, 0, width], 12, 500, SOFT),
  text('Kopi Senja', [0, 14, width], 20, 700, 'main')
]

export function promo(x: number, y: number, width: number, height: number): DemoNode {
  return frame(
    'Promo',
    [x, y, width, height],
    'main',
    22,
    [
      text('Palm sugar latte', [16, 18, 96], 16, 700, 'paper', { lines: 2 }),
      frame('Price', [16, height - 44, 84, 28], 'button', 14, [
        text('Rp 28.000', [0, 7, 84], 12, 700, INK, { align: 'center' })
      ]),
      cup(width - 92, (height - 86) / 2, 104)
    ],
    true
  )
}

export const bagButton = (x: number, y: number): DemoNode =>
  round('Bag', x, y, '#FFFFFF', icon('bag', [10, 10, 16], 'main'))

export const homeScreen = (): DemoNode =>
  phone('Home', [
    frame('Greeting', [18, 26, 160, 40], undefined, 0, greeting(160)),
    bagButton(196, 28),
    promo(18, 82, 214, 122),
    text('Popular', [18, 222, 200], 14, 700, INK),
    menuCard(0, 18, 248),
    menuCard(1, 127, 248),
    menuCard(2, 18, 400),
    menuCard(3, 127, 400)
  ])

export const detailScreen = (): DemoNode =>
  phone('Detail', [
    frame('Photo', [0, 0, 250, 262], 'main', 0, [cup(40, 56, 170)]),
    round('Back', 18, 24, 'paper', icon('back', [10, 10, 16], 'main')),
    text('Palm sugar latte', [18, 282, 220], 19, 700, INK),
    text('Rp 28.000', [18, 310, 200], 14, 600, 'main'),
    ...['S', 'M', 'L'].map((size, index) =>
      frame(`Size ${size}`, [18 + index * 74, 344, 66, 40], index === 1 ? 'main' : '#FFFFFF', 14, [
        text(size, [0, 12, 66], 13, 700, index === 1 ? 'paper' : INK, { align: 'center' })
      ])
    ),
    text('Double shot, oat milk, less sweet', [18, 400, 214], 12, 500, SOFT),
    frame('Add to bag', [18, 446, 214, 52], 'button', 20, [
      icon('bag', [58, 18, 16], INK),
      text('Add to bag', [82, 17, 100], 14, 700, INK)
    ])
  ])

const bagLine = (y: number, name: string, price: string, drink: Drink): DemoNode =>
  frame(name, [18, y, 214, 64], '#FFFFFF', 18, [
    cup(10, 10, 44, drink),
    text(name, [64, 15, 104], 12, 600, INK),
    text(price, [64, 34, 90], 12, 500, SOFT),
    frame('Count', [174, 19, 30, 26], 'paper', 13, [
      text('×1', [0, 5, 30], 12, 700, INK, { align: 'center' })
    ])
  ])

/** What the bag screen has from the start. */
export const bagScreen = (): DemoNode =>
  phone('Your bag', [
    round('Back', 18, 24, '#FFFFFF', icon('back', [10, 10, 16], 'main')),
    text('Your bag', [66, 30, 160], 18, 700, INK),
    bagLine(82, 'Palm sugar latte', 'Rp 28.000', 'latte'),
    bagLine(154, 'Matcha', 'Rp 30.000', 'matcha')
  ])

/** The parts the agent adds to the bag, and the step that adds each. */
export const BAG_PARTS: readonly { step: number; node: DemoNode }[] = [
  {
    step: 1,
    node: frame('Pick up', [18, 226, 214, 72], 'main', 18, [
      text('Pick up at', [16, 16, 180], 12, 500, 'paper'),
      text('Serui, 18.30', [16, 36, 180], 15, 700, 'paper')
    ])
  },
  {
    step: 2,
    node: frame('Note', [18, 312, 214, 44], '#FFFFFF', 16, [
      text('Less ice, please', [16, 14, 180], 12, 500, SOFT)
    ])
  },
  {
    step: 2,
    node: frame('Total', [18, 370, 214, 54], '#FFFFFF', 16, [
      text('Total', [16, 18, 90], 13, 600, INK),
      text('Rp 58.000', [130, 18, 80], 14, 700, INK)
    ])
  },
  {
    step: 3,
    node: frame('Pay', [18, 446, 214, 52], 'button', 20, [
      text('Pay Rp 58.000', [0, 17, 214], 14, 700, INK, { align: 'center' })
    ])
  }
]

/** The bag with every part in place. */
export function fullBag(): DemoNode {
  const screen = bagScreen()
  return {
    ...screen,
    children: [...(screen.children ?? []), ...BAG_PARTS.map((part) => part.node)]
  }
}
