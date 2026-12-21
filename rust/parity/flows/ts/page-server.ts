import { readFileSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import { resolve } from 'node:path'

export const LOCAL_BROWSER_HTML = `<!doctype html>
<html>
<head>
  <meta charset="utf-8" />
  <title>Local Browser Test</title>
  <style>
    html, body { margin: 0; padding: 0; background: #1e88e5; color: #fff; font-family: sans-serif; }
    h1 { margin: 24px; font-size: 28px; }
    button { margin: 0 24px; padding: 8px 16px; }
  </style>
</head>
<body>
  <h1 id="heading">Local Browser Test</h1>
  <button id="go">Action</button>
</body>
</html>`

const SHOT_PATH = resolve(import.meta.dirname, '../browser-shot.png')

export interface LocalPageServer {
  url: string
  close: () => Promise<void>
}

export async function startLocalPageServer(): Promise<LocalPageServer> {
  const shot = readFileSync(SHOT_PATH)
  const server: Server = createServer((req, res) => {
    if (req.url === '/shot.png') {
      res.writeHead(200, { 'content-type': 'image/png', 'content-length': shot.byteLength })
      res.end(shot)
      return
    }
    const body = Buffer.from(LOCAL_BROWSER_HTML, 'utf8')
    res.writeHead(200, {
      'content-type': 'text/html; charset=utf-8',
      'content-length': body.byteLength
    })
    res.end(body)
  })
  await new Promise<void>((resolveReady, rejectReady) => {
    server.once('error', rejectReady)
    server.listen(0, '127.0.0.1', () => resolveReady())
  })
  const addr = server.address()
  if (!addr || typeof addr !== 'object') {
    server.close()
    throw new Error('local page server did not bind a TCP port')
  }
  return {
    url: `http://127.0.0.1:${addr.port}/`,
    close: () =>
      new Promise<void>((resolveClose) => {
        server.close(() => resolveClose())
      })
  }
}
