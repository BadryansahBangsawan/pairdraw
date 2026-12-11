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
