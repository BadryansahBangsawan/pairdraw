/**
 * Scripts for the code reader of the E9 driver (`../../e9.ts`): `readCodeDocument` on JSX/TSX and
 * HTML sources, hand-written to reach detection, the size limits, the reader's report, the
 * Tailwind compiler (with and without the caller's class list, stylesheet or document tokens),
 * page names and every argument error the driver throws.
 *
 * `codeRead` builds its own graph and is async, so it is the last op of every script (a deferred
 * op in the TS driver draws its ids where the Rust op draws them).
 */

type Op = Record<string, unknown>
const script = (...ops: Op[]): string => JSON.stringify([{ op: 'editorCreate' }, ...ops])
export const codeLines: string[] = []
const add = (op: Op) => codeLines.push(script(op))

// --- HTML sources (`readCodeDocument`'s html half) ----------------------------------------------
add({ op: 'codeRead', code: '<div style="width:100px;height:50px;background:#00ff00">Hi</div>' })
add({ op: 'codeRead', code: '<div class="w-4 h-4 bg-red-500">x</div>' })
add({
  op: 'codeRead',
  code: '<div class="flex gap-2"><span class="p-2">a</span><span>b</span></div>'
})
add({ op: 'codeRead', code: '<div class="md:flex w-4 hover:bg-slate-50">x</div>' })
add({ op: 'codeRead', code: '<p class="text-xl font-bold">Hi</p>', pageName: 'Code' })
add({
  op: 'codeRead',
  code: '<div style="width:10px;height:10px">x</div>',
  css: '.note { color: red }'
})
add({
  op: 'codeRead',
  code: '<div class="brand">x</div>',
  tokensCSS: '@theme { --color-brand: #123456 }',
  css: '.brand { width: 20px; height: 10px; background: var(--color-brand) }'
})
add({ op: 'codeRead', code: '<div class="w-4">x</div>', tailwind: false })
add({ op: 'codeRead', code: '<div><span>nested</span></div>', pageName: '' })
// The caller names the reader instead of detection.
add({ op: 'codeRead', code: '<div style="width: 10px; height: 10px">x</div>', kind: 'html' })
add({ op: 'codeRead', code: 'just some prose', kind: 'html' })

// --- JSX sources (`readCodeDocument`'s jsx half) ------------------------------------------------
add({
  op: 'codeRead',
  kind: 'jsx',
  code: '<div style={{ width: 100, height: 50, background: "#00ff00" }}>Hi</div>'
})
add({
  op: 'codeRead',
  code: 'export default function App() { return <div className="w-8 h-8 bg-blue-500">x</div> }'
})
add({
  op: 'codeRead',
  code: 'const Card = ({ title }) => <div className="p-4 border"><h2>{title}</h2></div>\nexport default function App() { return <Card title="Hi" /> }'
})
add({ op: 'codeRead', code: '<><div className="w-4">a</div><div>b</div></>' })
add({
  op: 'codeRead',
  code: 'export function App() { return <img src="/hero.png" alt="Hero" className="size-8" /> }'
})
add({ op: 'codeRead', kind: 'jsx', code: '<div className="w-4">{user.name}</div>' })
add({
  op: 'codeRead',
  code: 'export default () => <div className="a">x</div>',
  css: '.a { width: 33px; height: 22px; background: #abc }'
})
add({
  op: 'codeRead',
  kind: 'jsx',
  code: '<div className="bg-brand">x</div>',
  tokensCSS: '@theme { --color-brand: #ff0000 }'
})
add({
  op: 'codeRead',
  code: 'export default () => <div className="w-4" style={{ height: 12 }}>x</div>',
  tailwind: false
})

// --- refusals -----------------------------------------------------------------------------------
// Detection finds no element: ordinary text pastes as text, not code.
add({ op: 'codeRead', code: '' })
add({ op: 'codeRead', code: 'plain words, no markup' })
add({ op: 'codeRead', code: '<div>' })
// Past the size a paste reads, decided before the parse.
add({ op: 'codeRead', code: `<div>${'a'.repeat(200_000)}</div>` })
// More layers than a paste takes.
add({ op: 'codeRead', code: '<div></div>'.repeat(2_001) })
// The reader's errors: an empty JSX source and a source it cannot parse.
add({ op: 'codeRead', code: '', kind: 'jsx' })
add({ op: 'codeRead', code: 'const x = ; export default () => <div/>' })
// The driver's argument errors, before the read.
add({ op: 'codeRead' })
add({ op: 'codeRead', code: 5 })
add({ op: 'codeRead', code: '<div/>', kind: 'htmlx' })
add({ op: 'codeRead', code: '<div/>', kind: 5 })
add({ op: 'codeRead', code: '<div/>', tailwind: 'yes' })
add({ op: 'codeRead', code: '<div/>', css: 5 })
add({ op: 'codeRead', code: '<div/>', tokensCSS: 5 })
add({ op: 'codeRead', code: '<div/>', pageName: 5 })
