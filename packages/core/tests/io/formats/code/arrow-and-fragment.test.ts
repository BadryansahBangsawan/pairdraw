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

  test('detects a concise arrow-function component without className and reads it as JSX', async () => {
    const source = `const Box = () => <div>Hello</div>`

    expect(detectCode(source)).toBe('jsx')
    const { graph, kind } = await readCodeDocument(source)
    expect(kind).toBe('jsx')
    expect(graph.getPages()[0].childIds.length).toBeGreaterThan(0)
  })

  test('detects a React fragment with plain HTML elements inside and reads it as JSX', async () => {
    const source = `<><div>Hello</div><span>World</span></>`

    expect(detectCode(source)).toBe('jsx')
    const { graph, kind } = await readCodeDocument(source)
    expect(kind).toBe('jsx')
    expect(graph.getPages()[0].childIds.length).toBeGreaterThan(0)
  })

  test('detects JSX markup with an arrow handler as JSX while keeping plain HTML as HTML', () => {
    expect(detectCode(`<button onClick={() => save()}>Save</button>`)).toBe('jsx')
    expect(detectCode(`<div>Hello</div>`)).toBe('html')
    expect(detectCode(`<div class="p-4">Hello</div>`)).toBe('html')
    expect(detectCode(`<p>Click A => B to export the file</p>`)).toBe('html')
  })

  test('does not take plain text prose containing => or export for code', () => {
    expect(detectCode(`Click A => B to export the file`)).toBeNull()
    expect(detectCode(`We export data => see <div> note`)).toBeNull()
    expect(detectCode(`See export => <b>bold</b>`)).toBeNull()
    expect(detectCode(`To export this view, wrap it in <div>Hello</div>.`)).toBeNull()
    expect(detectCode(`When A => B, wrap it in <div>Hello</div>.`)).toBeNull()
    expect(detectCode(`export => <b>bold</b>`)).toBeNull()
  })

  test('detects a one-line class component as JSX', () => {
    expect(detectCode(`class A extends React.Component { render() { return <div>x</div> } }`)).toBe(
      'jsx'
    )
  })

  test('does not detect a bare arrow expression the JSX reader cannot read', () => {
    expect(detectCode(`() => <div>x</div>`)).toBeNull()
  })

  test('does not take plain script or prose with tags for JSX', () => {
    expect(
      detectCode(`const el = '<div>x</div>'\nitems.forEach((item) => { console.log(item) })`)
    ).toBeNull()
    expect(detectCode(`function keys (F1) open <b>help</b>`)).toBeNull()
    expect(detectCode(`<p>Use <> and </> for fragments</p>`)).toBe('html')
  })

  test('reads components whose return is not markup right away or whose parameters hold parentheses', async () => {
    const sources = [
      'const Foo = ({ user }) => {\n  return user ? <Dashboard /> : <Login />\n}',
      'const Foo = ({ items }) => {\n  return items.length ? (\n    <ul></ul>\n  ) : (\n    <p>none</p>\n  )\n}',
      'const Foo = () => {\n  const content = <div>hi</div>\n  return content\n}',
      'function Card({ onClick = () => {} }) { return <div onClick={onClick}>hi</div> }',
      'function Card({ onClick = () => {}, a }) {\n  return a ? <div onClick={onClick}>hi</div> : <span/>\n}',
      'function Card(props: { onClick: () => void; a: boolean }) {\n  return props.a ? <div>hi</div> : <span/>\n}'
    ]
    for (const source of sources) {
      expect(detectCode(source)).toBe('jsx')
      const { graph } = await readCodeDocument(source)
      expect(graph.getPages()[0].childIds.length).toBeGreaterThan(0)
    }
  })
})
