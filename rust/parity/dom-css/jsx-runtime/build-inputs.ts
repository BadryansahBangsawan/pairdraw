/**
 * Writes `jsx-runtime/inputs.jsonl`: transport specs for `runJsxRuntimeScript`
 * (`../jsx-runtime.ts`), in this order: `jsx`/`jsxs`/`jsxDEV` with element and Fragment tags,
 * props/attrs/styles, every child kind, and the document entry with nested and invalid children.
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const rows: unknown[] = []
const script = (op: unknown) => rows.push(op)

const FRAGMENT = { $fragment: true }
const box = (extra: Record<string, unknown> = {}) => ({
  tag: 'div',
  props: { className: 'p-2', children: 'x', ...extra }
})

script({ op: 'jsx', ...box() })
script({ op: 'jsxs', ...box({ children: ['a', 2, false, null, ['b']] }) })
script({ op: 'jsxDEV', ...box({ id: 'root', hidden: true, 'data-x': 3, onClick: 'ignored' }) })
script({ op: 'jsx', tag: 'span', props: { children: [] } })
script({ op: 'jsx', tag: 'span', props: {} })
script({ op: 'jsx', tag: 'div', props: { class: 'a', className: 'b', children: 'x' } })
script({ op: 'jsx', tag: 'div', props: { style: 'color: red; width: 10px', children: 'x' } })
script({ op: 'jsx', tag: 'div', props: { style: 'color: red; width: 10px;', children: 'x' } })
script({ op: 'jsx', tag: 'div', props: { style: 'background: url(data:image/png;base64,AA); height: 2px' } })
script({ op: 'jsx', tag: 'div', props: { style: { backgroundColor: 'red', marginTop: 4, empty: '', nil: null } } })
script({ op: 'jsx', tag: 'div', props: { style: { '--token': 'var(--x)', WebkitLineClamp: 2 } } })
script({ op: 'jsx', tag: 'div', props: { style: {} } })
script({ op: 'jsx', tag: 'div', props: { children: [{ type: 'element', tagName: 'b', attrs: {}, children: [{ type: 'text', text: 'y' }] }] } })
script({ op: 'jsx', tag: 'div', props: { children: { type: 'text', text: 'z' } } })
script({ op: 'jsx', tag: FRAGMENT, props: { children: ['a', { type: 'text', text: 'b' }] } })
script({ op: 'jsx', tag: FRAGMENT, props: {} })
script({ op: 'jsxToDesignDocumentCore', input: [{ type: 'text', text: 'a' }, 'b', 3] })
script({ op: 'jsxToDesignDocumentCore', input: null })
script({ op: 'jsxToDesignDocumentCore', input: { type: 'element', tagName: 'p', attrs: { id: 'x' }, children: [] } })
script({ op: 'jsx', tag: { $function: true }, props: {} })
script({ op: 'jsx', tag: 4, props: {} })
script({ op: 'jsx', tag: 'div', props: 'x' })
script({ op: 'jsx', tag: 'div', props: { children: { type: 'other' } } })
script({
  op: 'jsxToDesignDocument',
  input: { tag: 'div', props: { className: 'box', children: [{ tag: 'span', props: { children: 'x' } }] } },
  cssText: 'div { color: red; } .box { width: 10px } span { color: blue }'
})
script({
  op: 'jsxToDesignDocument',
  input: { tag: 'div', props: { className: 'box', children: 'x' } }
})
script({ op: 'jsxToDesignDocument', input: { tag: 'div', props: { children: 'x' } }, cssText: '' })
script({
  op: 'jsxToDesignDocument',
  input: { tag: 'div', props: { style: { color: 'green' }, children: 'x' } },
  cssText: 'div { color: red; width: 20px }'
})
script({
  op: 'jsxToDesignDocument',
  input: [{ tag: 'div', props: { children: 'a' } }, { tag: 'p', props: { children: 'b' } }],
  cssText: 'p { color: red }'
})
script({
  op: 'jsxToDesignDocument',
  input: { tag: { $fragment: true }, props: { children: [{ tag: 'b', props: { children: 'x' } }] } },
  cssText: 'b { font-weight: 700 }'
})
script({
  op: 'tailwindJSXToDesignDocument',
  input: { tag: 'div', props: { className: 'p-2 text-red-500', children: 'x' } },
  candidates: 'p-2 text-red-500'
})
script({
  op: 'tailwindJSXToDesignDocument',
  input: { tag: 'div', props: { className: 'p-2', children: 'x' } },
  candidates: ['p-2', 'm-1']
})
script({
  op: 'tailwindJSXToSceneGraph',
  input: { tag: 'div', props: { className: 'p-2', children: 'x' } },
  candidates: ['p-2']
})
script({
  op: 'tailwindJSXToDesignDocument',
  input: { tag: 'div', props: { className: 'p-2', children: 'x' } },
  candidates: ['p-2'],
  cssText: '.p-2 { color: blue }'
})
script({ op: 'jsxToDesignDocument', input: { notATag: true } })
script({ op: 'jsxToSceneGraph', input: [{ tag: 'div', props: {} }, { props: {} }] })
script({
  op: 'jsxToSceneGraph',
  input: { tag: 'div', props: { className: 'box', children: [{ tag: 'span', props: { children: 'x' } }] } },
  cssText: 'div { color: red; } .box { width: 10px } span { color: blue }'
})
script({ op: 'jsxToSceneGraph', input: { tag: 'p', props: { children: 'x' } } })
script({
  op: 'jsxToSceneGraph',
  input: { tag: 'div', props: { style: { color: 'green' }, children: 'x' } },
  cssText: 'div { color: red; width: 20px }',
  pageName: 'Frame'
})

const text = `${rows.map((op) => JSON.stringify({ fn: 'runJsxRuntimeScript', args: [JSON.stringify(op)] })).join('\n')}\n`
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), text)
console.log(JSON.stringify({ lines: rows.length }))
