/**
 * Scripts for the HTML reader of the E9 driver (`../e9.ts`, `./html.ts`): `htmlParse` on the
 * repo's own HTML, hand-built tag soup that reaches the tree builder's insertion modes, and seeded
 * random markup (mulberry32, seed `SEED`).
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const SEED = 20261218
const ROOT = join(import.meta.dirname, '../../../..')

type Op = Record<string, unknown>
const script = (...ops: Op[]): string => JSON.stringify([{ op: 'editorCreate' }, ...ops])
export const htmlLines: string[] = []
const add = (...ops: Op[]) => htmlLines.push(script(...ops))

function mulberry32(seed: number): () => number {
  let a = seed
  return () => {
    a |= 0
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const rand = mulberry32(SEED)
const pick = <T>(items: readonly T[]): T => items[Math.floor(rand() * items.length)]
const int = (max: number) => Math.floor(rand() * max)

const parse = (html: string, document = false) =>
  add({ op: 'htmlParse', html, ...(document ? { document: true } : {}) })
const parseBoth = (html: string) => {
  parse(html)
  parse(html, true)
}

// --- the repo's own files ------------------------------------------------------------------------
const FILES = [
  'rust/parity/fixtures/plain-changelog.html',
  'rust/app-cases/export-html-circle.out/out/circle-html.html',
  'rust/app-cases/export-html-ds.out/out/ds-html.html',
  'rust/app-cases/export-html-pensimple.out/out/pensimple-html.html',
  'rust/app-cases/export-html-slots.out/out/slots-html.html',
  'rust/app-cases/export-html-standalone.out/out/ds.html',
  'rust/app-cases/export-html-tailwind.out/out/ds-tw.html',
  'tests/fixtures/clipboard/green-50.pairdraw.html',
  'tests/fixtures/clipboard/figjam-connectors.html',
  'public/oauth/mcp.html',
  'public/oauth/openrouter.html',
  'updater.html'
]
for (const file of FILES) parseBoth(readFileSync(join(ROOT, file), 'utf8'))

// --- hand-built markup -----------------------------------------------------------------------------
const HAND = [
  '\uFEFFbom',
  '\uFEFF<p>a</p>\uFEFF',
  '',
  'plain text',
  '<div>a</div>',
  '<p>one<p>two<div>three</div>',
  '<table><tr><td>x</table>',
  '<table><caption>c</caption><thead><tr><th>h<tbody><tr><td>d<tfoot><tr><td>f</table>',
  '<tr><td>x</td></tr>',
  '<td>x</td><td>y</td>',
  '<b><i>x</b>y</i>',
  '<a href=1><a href=2>x</a></a>',
  '<table><a>x<tr><td>y</table>',
  '<svg viewBox="0 0 1 1"><clipPath id=c><rect/></clipPath><foreignObject><div>x</div></foreignObject></svg>',
  '<svg xlink:href="a" xmlns:xlink="http://www.w3.org/1999/xlink"><use xlink:href="#a"/></svg>',
  '<math><mi>x</mi><annotation-xml encoding="text/html"><div>d</div></annotation-xml></math>',
  '&amp; &lt; &gt; &nbsp; &copy &notanentity; &#x41; &#65 &#0; &#128; &#x110000; &#xD800; &AMP &ampx;',
  '<p title="a&amp;b &lt; &copy &copyx=1">t</p>',
  '<!--x--><!-- a --><!---->x<!-->y<!--->z',
  '<?php echo 1 ?>x',
  '<![CDATA[x]]>y',
  '<svg><![CDATA[x<y]]></svg>',
  '<!doctype html><html lang="en"><head><title>T &amp; U</title></head><body class="b">x</body></html>',
  '<template><div>t</div><tr><td>c</template>after',
  '<template><template><p>n</template></template>',
  '<style>a { color: red }</style><div>x</div>',
  '<style>a > b { }</style></style><p>y',
  '<script>var a = "<div>";</script><p>z',
  '<textarea><b>x</b></textarea><p>y',
  '<title>a<b>c</title>d',
  '<noscript><p>n</p></noscript>x',
  '<plaintext><b>x',
  '<xmp><b>x</xmp>y',
  '<iframe><b>x</iframe>y',
  '<noembed><b>x</noembed>y',
  '<noframes><b>x</noframes>y',
  '<select><option>a<option>b<optgroup label=g><option>c</select>',
  '<form><form><input></form></form>',
  '<form><div><form>x</form></div></form>',
  '<ul><li>a<li>b<ul><li>c</ul></ul>',
  '<dl><dt>a<dd>b<dt>c</dl>',
  '<h1>a<h2>b</h1>c',
  '<p>a</br>b</p>',
  '<br/>x<br>y</br>',
  '<image src=a><isindex>',
  '<frameset><frame></frameset>',
  '<body onload=x><div>a</div>',
  '<html lang=a><body class=b>x',
  '<head><meta charset=utf-8></head><body>x',
  '<div a=1 a=2 A=3 b c="d e" f=\'g "h"\' i=j k=>x</div>',
  '<DIV CLASS="A">B</DIV>',
  '<div\tclass\n=\r"x">y</div>',
  '<div>\r\nline\rbreak\n</div>',
  '<div>\u0000x\u0000</div>',
  '<div>    x</div>',
  '<p>&#x1F600; 😀 é</p>',
  '<img src=x alt=">"><input value=\'\'>',
  '<button><button>x</button></button>',
  '<span><div>x</div></span>',
  '<p><table><tr><td>x</table>',
  '<nobr>a<nobr>b</nobr></nobr>',
  '<font color=red><b>x</font></b>',
  '<ruby>a<rt>b<rp>c</ruby>',
  '<details><summary>s</summary>d</details>',
  '<menu><li>a</menu>',
  '<object><param name=a><embed src=b></object>',
  '<a href="javascript:x">y</a>',
  '<div style="color: red; background: url(a.png)">x</div>',
  '</div>stray</p>',
  '<div><p>x</div></p>',
  '<tbody><tr><td>x',
  '<col><colgroup><col></colgroup>',
  '<caption>x</caption>',
  '<style>',
  '<div',
  '<div a="b',
  '<',
  '<<',
  '< a>x',
  '<1>x</1>',
  '<a-b c-d=e>x</a-b>',
  '<svg><g><path d="M0 0"/><title>t</title><desc>d</desc></g></svg>',
  '<svg><div>x</div></svg>',
  '<svg><p>x</svg>',
  '<svg><foreignObject><p>a<b>c</foreignObject></svg>',
  '<math><mtext><b>x</b></mtext><mglyph/></math>',
  '<div><svg viewBox="0 0 1 1"><circle r=1></circle></svg></div>',
  '<svg><altGlyph/><linearGradient gradientTransform="a"><stop/></linearGradient><textPath/></svg>',
  '<svg><CLIPPATH/><foreignobject/><lineargradient/></svg>',
  '<math definitionurl=a><mi/></math>'
]
for (const html of HAND) parseBoth(html)

// --- seeded random markup --------------------------------------------------------------------------
// Two inputs html5ever 0.39 parses differently from parse5 8.0.1 stay out of the random pool (open
// differences in the lane notes): content other than `option`, `optgroup`, `hr` and text inside a
// `select` (html5ever follows the 2025 spec, parse5 the older one), and a table section tag as
// the first token of a fragment followed by non-table content and a nested section tag.
const TAGS = [
  'div', 'p', 'span', 'a', 'b', 'i', 'em', 'strong', 'ul', 'ol', 'li', 'table', 'tr', 'td', 'th',
  'h1', 'h2', 'section', 'button', 'form', 'input', 'textarea', 'svg', 'g', 'path', 'math', 'mi',
  'template', 'style', 'script', 'title', 'br', 'img', 'dl', 'dt', 'dd', 'nobr', 'font',
  'html', 'head', 'body', 'frameset', 'noscript', 'iframe', 'foreignObject', 'clipPath', 'label', 'pre', 'code'
]
const ATTRS = ['class="a b"', 'id=x', 'style="color:red"', 'hidden', 'href="#"', 'data-x=1', 'CLASS=Z', 'viewBox="0 0 4 4"', 'a=1 a=2', 'title="&amp;"']
const TEXTS = ['x', 'Hello world', ' ', '  \n  ', '&amp;', '&lt;b&gt;', '&nbsp;', '&copy', 'é', '😀', '\u0000', '\r\n', 'a\tb']
const randomMarkup = (depth: number): string => {
  const count = 1 + int(5)
  return Array.from({ length: count }, () => {
    const roll = rand()
    if (roll < 0.25) return pick(TEXTS)
    if (roll < 0.3) return pick(['<!--c-->', '<!doctype html>', '<?x?>', '<![CDATA[y]]>', '</' + pick(TAGS) + '>', '<br/>'])
    const tag = pick(TAGS)
    const attrs = Array.from({ length: int(3) }, () => ' ' + pick(ATTRS)).join('')
    const open = `<${tag}${attrs}${rand() < 0.1 ? '/' : ''}>`
    const inner = depth < 3 && rand() < 0.7 ? randomMarkup(depth + 1) : ''
    return open + inner + (rand() < 0.7 ? `</${rand() < 0.1 ? pick(TAGS) : tag}>` : '')
  }).join('')
}
for (let i = 0; i < 400; i++) {
  const html = randomMarkup(0)
  parse(html, rand() < 0.3)
}

// --- the styled document (`htmlStyled`) ----------------------------------------------------------------
const styled = (html: string, cssText?: string) =>
  add({ op: 'htmlStyled', html, ...(cssText === undefined ? {} : { cssText }) })

for (const file of FILES.slice(0, 8)) styled(readFileSync(join(ROOT, file), 'utf8'))

const STYLED: Array<[string, string?]> = [
  ['\uFEFFbom'],
  ['<div style="width: 100px; height: 50px; background: #fff">x</div>'],
  ['<div style="COLOR: Red; color: blue !important; color: green">x</div>'],
  ['<div style="margin: 1px 2px; padding: 3px 4px 5px; margin-top: 9px">x</div>'],
  ['<div style="margin: 0 auto; padding-inline: 4px 8px; padding-block: 2px; margin-block: 1px">x</div>'],
  ['<div style="border: 1px solid #ccc">x</div>', ''],
  ['<div style="border: 2px dashed red; border-top: 1px dotted blue">x</div>'],
  ['<div style="border: thin SOLID">x</div>'],
  ['<div style="background: url(a.png) no-repeat #f00">x</div>'],
  ['<div style="background: linear-gradient(red, blue)">x</div>'],
  ['<div style="background: transparent">x</div>'],
  ['<div style="width: calc(2 * 8px); height: calc( 3px*4 ); top: calc(1rem * 2); left: calc(1px + 2px)">x</div>'],
  ['<div style="width: calc(2rem * 3rem); height: calc(1.5.5 * 2)">x</div>'],
  ['<div style=":root{a:b}">x</div>'],
  ['<div style="">x</div>'],
  ['<div style="  ">x</div>'],
  ['<div style="color:red;;;background:blue">x</div>'],
  ['<div style="color">x</div>'],
  ['<div style="a:b:c;d:e">x</div>'],
  ['<div style="font-family: \'A B\', serif; content: \';\'">x</div>'],
  ['<div style="--x: 4px; width: var(--x); height: var(--y, 9px); top: var(--y, var(--x))">x</div>'],
  ['<div style="--a: var(--b); --b: 1px; width: var(--a)">x</div>'],
  ['<div style="width: var(--0bad, 5px); height: var( --x , 6px ); top: var(--x"></div>'],
  ['<style>.a{color:red}.b{color:blue}#i{color:green}div{color:black}</style><div class="a b" id="i">x</div>'],
  ['<style>div.a{color:red}.a{color:blue}</style><div class="a">x</div><p class="a">y</p>'],
  ['<style>.a .b{color:red}.a>.b{color:blue}.a > .c{color:green}</style><div class="a"><span class="b">x</span><div><span class="b">y</span></div><p class="c">z</p></div>'],
  ['<style>.a >{color:red} > .b{color:red} .a>>.b{color:red}</style><div class="a"><i class="b">x</i></div>'],
  ['<style>*{margin:0}div *{padding:1px}*.x{color:red}</style><div><b class="x">x</b></div>'],
  ['<style>a:hover{color:red}[x]{color:red}div::before{color:red}.a:first-child{color:red}</style><div class="a" x>x</div><a>y</a>'],
  ['<style>.w-\\[10px\\]{width:10px}.\\32xl\\:p-4{padding:1rem}.a\\.b{color:red}</style><div class="w-[10px] 2xl:p-4 a.b">x</div>'],
  ['<style>:root{--c:red;--s:4px}.a{color:var(--c);padding:var(--s)}</style><div class="a">x</div>'],
  ['<style>:root{--c:red}html{--d:blue}.a{color:var(--c)} .b{color:var(--d)}</style><div class="a">x</div><p class="b">y</p>'],
  ['<style>@media (min-width:1px){.a{color:red}}@supports (a:b){.a{width:1px}}@layer x{.a{height:2px}}.a{top:3px}</style><div class="a">x</div>'],
  ['<style>@import url(x.css);.a{color:red}</style><div class="a">x</div>'],
  ['<style>@charset "utf-8";.a{color:red}</style><div class="a">x</div>'],
  ['<style>@font-face{font-family:x}@keyframes k{from{a:1}}@page{margin:0}.a{color:red}</style><div class="a">x</div>'],
  ['<style>.a{color:red;b{c:d}e:f}</style><div class="a">x</div>'],
  ['<style>.a{color:red}/* c */.b{color:blue}/* unclosed</style><div class="a b">x</div>'],
  ['<style>.a{color:red}</style><style>.a{color:blue}</style><div class="a">x</div>'],
  ['<div><style>.a{color:red}</style><p class="a">x</p></div>'],
  ['<svg><style>.a{fill:red}</style><rect class="a"/></svg><p class="a">x</p>'],
  ['<template><style>.a{color:red}</style></template><p class="a">x</p>'],
  ['<div class="a">x</div>', '.a{color:red}'],
  ['<style>.a{color:red}</style><div class="a">x</div>', '.a{color:blue}'],
  ['<div class="a">x</div>', '  '],
  ['<div class="a">x</div>', '@media x{.a{color:red}}'],
  ['<p style="color:red">a<span>b</span><b style="font-size:9px">c<i>d</i></b></p>'],
  ['<div style="font-weight:700;line-height:1.2;font-size:12px;font-family:Inter;color:#123"><p>a<span style="color:red">b</span></p></div>'],
  ['<div style="display:flex;gap:8px;text-align:center;font-style:italic"><span>a</span><span>b</span></div>'],
  ['<ul><li>a</li><li>b <b>c</b></li></ul>'],
  ['<p>a <b>b</b> c</p>'],
  ['<p>a<b> b </b>c</p>'],
  ['<div>\n  <p>a</p>\n  <p>b</p>\n</div>'],
  ['<div> <span>a</span> <span>b</span> </div>'],
  ['<!-- c --><div>a<!-- d -->b</div>'],
  ['<span> </span><div> </div>'],
  ['<table><tr><td style="padding:1px">x</td></tr></table>'],
  ['<img src="data:image/png;base64,AAAA" style="width:10px"><input value="v"><br>'],
  ['<DIV CLASS="A" ID="I" STYLE="COLOR:RED">X</DIV>'],
  ['<div 1=a 0=b x=c 2=d>x</div>'],
  ['<div __proto__="x" constructor="y" class="z">x</div>'],
  ['<div class="  a   b\tc\n"></div>'],
  ['<style>div{color:red}</style>', undefined],
  ['<div style="color:red"></div>', 'div{color:blue}']
]
for (const [html, css] of STYLED) styled(html, css)

const CSS_PROPS: Array<[string, () => string]> = [
  ['color', () => pick(['red', '#fff', 'rgb(1,2,3)', 'var(--c)', 'var(--m, blue)'])],
  ['background', () => pick(['#fff', 'url(a.png) #eee', 'transparent', 'linear-gradient(red, blue)', 'var(--c) no-repeat'])],
  ['margin', () => pick(['0', '1px 2px', '1px 2px 3px', '1px 2px 3px 4px', 'auto', '0 auto'])],
  ['padding', () => pick(['0', '4px', '1px 2px', '1px 2px 3px 4px'])],
  ['padding-inline', () => pick(['2px', '1px 3px'])],
  ['border', () => pick(['1px solid red', '2px dashed #00f', 'none', 'thin dotted', '1px'])],
  ['width', () => pick(['10px', '50%', 'calc(2 * 4px)', 'calc(1rem * 2)', 'auto', 'var(--w, 5px)'])],
  ['font-size', () => pick(['12px', '1rem', 'var(--fs)', 'calc(2 * 6px)'])],
  ['--c', () => pick(['red', '#00f', 'var(--m)'])],
  ['--w', () => pick(['7px', 'var(--c)'])],
  ['--fs', () => '14px'],
  ['font-weight', () => pick(['400', 'bold', '700'])],
  ['display', () => pick(['flex', 'block', 'inline', 'grid'])],
  ['COLOR', () => 'green']
]
const randomCSSBlock = () =>
  Array.from({ length: 1 + int(4) }, () => {
    const [name, value] = pick(CSS_PROPS)
    return `${name}: ${value()}${rand() < 0.15 ? ' !important' : ''}`
  }).join(rand() < 0.1 ? ';;' : '; ')
const SELECTORS = ['div', '.a', '.b', '#i', 'p', 'span', 'div.a', '.a .b', '.a > .b', '*', ':root', 'div > p', '.a, .b', 'p span', '[x]', 'a:hover', 'body', 'html']
const randomCSS = () =>
  Array.from({ length: 1 + int(5) }, () => {
    const rule = `${pick(SELECTORS)} { ${randomCSSBlock()} }`
    return rand() < 0.15 ? `@media screen { ${rule} }` : rule
  }).join('\n')
const randomStyledHTML = (depth: number): string =>
  Array.from({ length: 1 + int(4) }, () => {
    if (rand() < 0.3) return pick(['x', ' ', 'text', '\n'])
    const tag = pick(['div', 'p', 'span', 'b', 'a', 'ul', 'li', 'section'])
    const attrs = [
      rand() < 0.5 ? ` class="${pick(['a', 'b', 'a b'])}"` : '',
      rand() < 0.15 ? ' id="i"' : '',
      rand() < 0.3 ? ` style="${randomCSSBlock()}"` : '',
      rand() < 0.1 ? ' x' : ''
    ].join('')
    return `<${tag}${attrs}>${depth < 3 && rand() < 0.7 ? randomStyledHTML(depth + 1) : ''}</${tag}>`
  }).join('')
for (let i = 0; i < 300; i++) {
  const html = `${rand() < 0.6 ? `<style>${randomCSS()}</style>` : ''}${randomStyledHTML(0)}`
  styled(html, rand() < 0.2 ? randomCSS() : undefined)
}

// --- HTML to layers (`htmlRead`, `readHTMLDocument` without Tailwind) ------------------------------
// The op builds its own graph and lays it out, so it is the last op of every script (a deferred
// op in the TS driver draws its root and page ids where the Rust op draws them).
const read = (html: string, options: Op = {}) => add({ op: 'htmlRead', html, ...options })

for (const file of FILES.slice(0, 8)) {
  const html = readFileSync(join(ROOT, file), 'utf8')
  read(html, { pageName: 'Doc' })
}

const READ: Array<[string, Op?]> = [
  // Empty pages and markup the reader refuses.
  [''],
  ['   '],
  ['<body></body>'],
  ['<!-- only a comment -->'],
  ['<div style="display: none">hidden</div>'],
  // Boxes: sizes, aspect ratio, box sizing, padding, borders, radii, positioning.
  ['<div style="width: 200px; height: 100px; background: #f00">x</div>'],
  ['<div style="width: 100px; aspect-ratio: 16 / 9">x</div>'],
  ['<div style="height: 50px; aspect-ratio: 2">x</div>'],
  ['<div style="width: 20px; aspect-ratio: auto">x</div>'],
  ['<div style="width: 100px; height: 50px; padding: 4px">x</div>'],
  ['<div style="width: 100px; height: 50px; padding: 4px; border: 2px solid red">x</div>'],
  ['<div style="width: 100px; box-sizing: border-box; padding: 4px; border: 3px solid red">x</div>'],
  ['<div style="min-width: 10px; max-width: 20px; min-height: 5px; max-height: 6px">x</div>'],
  ['<div style="border: 2px dashed red; border-top: 1px dotted blue">x</div>'],
  ['<div style="border: thin SOLID">x</div>'],
  ['<div style="border-radius: 4px; border-top-left-radius: 8px">x</div>'],
  ['<div style="position: absolute; left: 10px; top: 20px">x</div>'],
  ['<div style="position: fixed; left: -5px; top: 3px">x</div>'],
  ['<div style="overflow: hidden; width: 10px; height: 10px">x</div>'],
  ['<div style="overflow: clip; width: 10px; height: 10px">x</div>'],
  ['<div style="opacity: 0.5">x</div>'],
  ['<div style="opacity: var(--o, 0.25)">x</div>'],
  ['<div style="box-shadow: 0 4px 8px rgb(0 0 0 / 0.2), inset 0 1px #fff">x</div>'],
  ['<div style="box-shadow: none">x</div>'],
  ['<div style="background-color: var(--c, #123456)">x</div>'],
  // Background pictures: gradients, tiles, placements, origins, clips, data URLs.
  ['<div style="width: 100px; height: 100px; background: linear-gradient(red, blue)">x</div>'],
  ['<div style="width: 100px; height: 100px; background: url(data:image/png;base64,AAAA) no-repeat #f00">x</div>'],
  ['<div style="width: 100px; height: 100px; background-image: url(data:image/png;base64,AAAA); background-repeat: no-repeat; background-position: center; background-size: contain">x</div>'],
  ['<div style="width: 100px; height: 100px; background-image: url(data:image/png;base64,AAAA); background-size: 50% 25%; background-origin: content-box; background-clip: padding-box; padding: 4px; border: 2px solid red">x</div>'],
  ['<div style="width: 100px; height: 100px; background: url(data:image/png;base64,AAAA)">x</div>'],
  ['<div style="width: 100px; height: 100px; background: url(data:image/png;base64,AAAA) repeat-x 10px 20px / 30px 40px content-box">x</div>'],
  ['<div style="width: 100px; height: 100px; background: url(nope.png) no-repeat">x</div>'],
  ['<div style="width: 100px; height: 100px; background: url(data:image/png;base64,***)">x</div>'],
  ['<div style="width: 100px; height: 100px; background: red, blue">x</div>'],
  // Images and form fields.
  ['<img src="data:image/png;base64,AAAA" style="width: 10px; height: 10px; object-fit: contain">'],
  ['<img src="data:image/png;base64,AAAA" style="object-fit: cover">'],
  ['<img src="https://example.com/a.png">'],
  ['<img src="" data-image-source-b64="aHR0cHM6Ly9leGFtcGxlLmNvbS9iLnBuZw==">'],
  ['<div><img src="data:image/png;base64,AAAA" width="4"></div>'],
  ['<input value="hello">'],
  ['<input placeholder="hint">'],
  ['<input type="password" value="secret">'],
  ['<input type="checkbox" value="x">'],
  ['<input type="TEXT" value="v">'],
  ['<button>Press</button>'],
  // Layout: flex, grid, wrapping, order, alignment.
  ['<div style="display: flex; gap: 8px; padding: 4px"><div style="width: 10px; height: 10px"></div><div style="width: 10px; height: 10px"></div></div>'],
  ['<div style="display: flex; flex-direction: column; align-items: center; justify-content: space-between"><span>a</span><span>b</span></div>'],
  ['<div style="display: flex; flex-wrap: wrap; align-content: space-between; width: 40px; height: 40px"><span>a</span><span>b</span></div>'],
  ['<div style="display: flex; flex-wrap: wrap; align-content: center; width: 40px; height: 40px"><span>a</span><span>b</span></div>'],
  ['<div style="display: flex"><div style="order: 2">b</div><div style="order: 1">a</div></div>'],
  ['<div style="display: flex"><div style="flex-grow: 1">a</div><div style="width: 10px">b</div></div>'],
  ['<div style="display: flex"><div style="width: 100%; height: 100%">a</div></div>'],
  ['<div style="display: flex; align-items: stretch"><div style="width: 10px; height: 10px">a</div></div>'],
  ['<div style="display: flex"><div style="align-self: flex-end">a</div></div>'],
  ['<div style="display: grid; grid-template-columns: 10px 20px; grid-template-rows: 10px; gap: 2px"><div style="grid-column: 2 / 3; grid-row: 1 / 2">a</div></div>'],
  ['<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 4px 2px"><div>a</div><div>b</div></div>'],
  ['<div style="display: grid; grid-template-columns: auto-fit 1fr"><div>a</div></div>'],
  ['<div style="display: grid; grid-template-columns: 1fr 2fr"><div style="grid-area: 1 / 1 / 2 / 3">a</div></div>'],
  // Flow and text: blocks, inline boxes, lists, links, breaks, inputs.
  ['<div><p>a</p><p>b</p></div>'],
  ['<div>text before <span>a</span> <span>b</span> after</div>'],
  ['<div><span style="padding: 2px">a</span><span>b</span></div>'],
  ['<p>a <b>b</b> <i>c</i></p>'],
  ['<p>a<br>b</p>'],
  ['<div>a<br><br>b</div>'],
  ['<ul><li>a</li><li>b <b>c</b></li></ul>'],
  ['<ol><li>a<ul><li>b</li></ul></li><li></li></ol>'],
  ['<ul style="padding-inline-start: 0"><li>a</li></ul>'],
  ['<p style="margin-top: 10px; margin-bottom: 6px">a</p><p style="margin-top: 4px">b</p>'],
  ['<p style="text-indent: 8px">a</p>'],
  ['<p>a</p><p>a</p><p>a</p>'],
  ['<p><a href="https://example.com">link</a></p>'],
  ['<p><a href="">empty</a></p>'],
  ['<p><a>no href</a></p>'],
  ['<p><a href="x"><span>span</span></a></p>'],
  ['<div><a href="x">a</a>b</div>'],
  // Text styles.
  ['<p style="font-family: Georgia, serif; font-size: 12px; font-weight: 700; font-style: italic; color: #123; letter-spacing: 1px; line-height: 1.5">a</p>'],
  ['<p style="line-height: normal">a</p>'],
  ['<p style="line-height: 20px; text-align: center; text-transform: uppercase; text-decoration: underline">a</p>'],
  ['<p style="text-decoration: line-through wavy #f00; text-decoration-thickness: 2px; text-underline-offset: 3px; text-decoration-skip-ink: none">a</p>'],
  ['<p style="white-space: nowrap">a</p>'],
  ['<p style="white-space: pre">a  b\nc</p>'],
  ['<p style="text-shadow: 0 1px 2px red">a</p>'],
  ['<span style="font-weight: 700">a</span><span>b</span>'],
  ['<div style="text-align: right"><span>a</span></div>'],
  // Font resolution: generic stacks, concrete stacks, hosts with and without faces.
  ['<p style="font-family: Georgia, serif">a</p>', { fonts: ['Georgia', 'Times New Roman'] }],
  ['<p style="font-family: Georgia, serif">a</p>', { fonts: ['Times New Roman', 'Times'] }],
  ['<p style="font-family: monospace">a</p>', { fonts: ['Consolas'] }],
  ['<p style="font-family: sans-serif">a</p>'],
  ['<p style="font-family: Georgia, serif">a</p>'],
  ['<p style="font-family: \'A B\', \'C D\'">a</p>'],
  ['<p style="font-family: Missing, Missing2">a</p>', { fonts: ['Missing2'] }],
  // Page sizing and names.
  ['<div style="position: absolute; left: 30px; top: 40px; width: 10px; height: 20px"></div>'],
  ['<div style="width: 10px; height: 10px"></div>', { pageName: 'Layers' }],
  ['<div style="width: 10px; height: 10px"></div>', { pageName: '' }],
  // CSS alongside the markup.
  ['<div class="a">x</div>', { cssText: '.a { width: 12px; height: 6px; background: #abc }' }],
  ['<style>.a { color: red }</style><div class="a">x</div>', { cssText: '.a { width: 3px }' }],
  // BOM / JS whitespace trimming (U+FEFF trimmed, U+0085 kept), logical padding/margin shorthands, and calc().
  [
    '\ufeffbom',
    {
      cssText:
        '#i { padding-inline: 1px 3px; font-size: calc(2 * 6px) }\na:hover { --w: 7px; display: block; display: flex !important }\n:root { padding: 4px; display: flex; background: #fff !important }'
    }
  ],
  ['<div>\ufeff</div><div>\ufeffhi\ufeff</div>'],
  ['\u0085nel\u0085'],
  ['<div id="a">hi</div>', { cssText: '\ufeff#a { padding-inline: 1px 3px; font-size: calc(2 * 6px) }' }],
  ['<div id="a">hi</div>', { cssText: '#a { padding-inline: 10px }' }],
  ['<div id="a">hi</div>', { cssText: '#a { padding-inline: 1px 3px }' }],
  ['<div id="a">hi</div>', { cssText: '#a { padding-block: 8px }' }],
  ['<div id="a">hi</div>', { cssText: '#a { padding-block: 2px 6px }' }],
  ['<div id="a">hi</div>', { cssText: '#a { margin-inline: 12px }' }],
  ['<div id="a">hi</div>', { cssText: '#a { margin-inline: 4px 12px }' }],
  ['<div id="a">hi</div>', { cssText: '#a { margin-block: 5px 9px }' }],
  [
    '<div id="a">hi</div>',
    {
      cssText:
        '#a { font-size: calc(2 * 6px); padding-inline: calc(1px + 3px) calc(10px - 4px); width: calc(200px / 2); height: calc((10px + 5px) * 2) }'
    }
  ],
  ['<div id="a">hi</div>', { cssText: '#a { margin-inline: calc(-4px + 10px) calc(2px * 3) }' }],
  // Tailwind classes, compiled by the Tailwind compiler and used as the document's stylesheet;
  // the caller passes the class list (`readHTMLDocument`'s `tailwind` option).
  ['<div class="w-4 h-4">x</div>', { tailwind: ['w-4', 'h-4'] }],
  ['<div class="flex gap-2"><span class="p-2">a</span><span>b</span></div>', { tailwind: ['flex', 'gap-2', 'p-2'] }],
  ['<div class="bg-red-500 text-white">x</div>', { tailwind: ['bg-red-500', 'text-white'] }],
  ['<div class="md:flex w-4">x</div>', { tailwind: ['md:flex', 'w-4'] }],
  ['<div class="w-4">x</div>', { tailwind: [] }],
  ['<div class="w-4">x</div>', { tailwind: ['w-4'], cssText: '.w-4 { height: 9px }' }],
  ['<div class="w-4">x</div>', { tailwind: ['w-4'], cssText: '@import "tailwindcss";\n.w-4 { height: 9px }' }],
  ['<p class="text-xl font-bold">Hi</p>', { tailwind: ['text-xl', 'font-bold'], pageName: 'TW' }],
  ['<div class="w-4">x</div>', { tailwind: 'w-4' }]
]
for (const [html, options] of READ) read(html, options)

// Seeded documents: the same generated markup and CSS as `htmlStyled`, every third one.
for (let i = 0; i < 300; i++) {
  const html = `${rand() < 0.6 ? `<style>${randomCSS()}</style>` : ''}${randomStyledHTML(0)}`
  const css = rand() < 0.2 ? randomCSS() : undefined
  if (i % 3 === 0) read(html, css === undefined ? {} : { cssText: css })
}
