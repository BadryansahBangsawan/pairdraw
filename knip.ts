import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

import type { KnipConfig } from 'knip'
import * as v from 'valibot'

/** VitePress pages import their components and data loaders from `<script setup>` blocks. */
const scriptBlock = /<script\b[^>]*>([\s\S]*?)<\/script>/g

// Every workspace runs its own `*.test.ts` files with `bun test`, which knip cannot see through
// `tools/dev/unit-tests` or a package's own `test` script.
const tests = ['tests/**/*.test.ts']

const manifestSchema = v.object({ exports: v.optional(v.unknown()) })

/** Every file a package's `exports` names, which knip already takes as an entry. */
function exportedFiles(workspace: string): Set<string> {
  const files = new Set<string>()
  const visit = (value: unknown): void => {
    if (typeof value !== 'string') {
      if (value && typeof value === 'object') Object.values(value).forEach(visit)
      return
    }
    // `exports` names the build; knip maps `dist/x.js` back to `src/x.ts`.
    files.add(value.replace(/^\.\/dist\//, 'src/').replace(/(\.d)?\.m?[jt]s$/, '.ts'))
    files.add(value.replace(/^\.\//, ''))
  }
  const manifest = v.parse(
    v.pipe(v.string(), v.parseJson(), manifestSchema),
    readFileSync(`${workspace}/package.json`, 'utf8')
  )
  visit(manifest.exports)
  return files
}

/**
 * Modules the end-to-end specs import into the page by their dev-server URL, such as
 * `await import('/src/app/shell/theme.ts')` inside `page.evaluate`, grouped by workspace.
 */
const pageModules = (() => {
  const urls = execFileSync(
    'git',
    ['grep', '-h', '-E', '[\'"`]/(src|packages|tests)/[A-Za-z0-9_./-]+\\.(ts|vue)[\'"`]', 'tests'],
    { encoding: 'utf8' }
  )
    .split('\n')
    // A spec also names these URLs in module-graph filters, `.includes('/src/…')`; not an import.
    .filter((line) => !line.includes('.includes('))
    .flatMap((line) =>
      [...line.matchAll(/[\'"`]\/(src|packages|tests)\/[A-Za-z0-9_./-]+\.(ts|vue)[\'"`]/g)].map(
        (match) => match[0]
      )
    )
  const byWorkspace = new Map<string, string[]>()
  for (const url of new Set(urls)) {
    const path = url.slice(2, -1)
    const [, packageName] = /^packages\/([^/]+)\//.exec(path) ?? []
    const workspace = packageName ? `packages/${packageName}` : '.'
    const entry = packageName ? path.slice(workspace.length + 1) : path
    if (packageName && exportedFiles(workspace).has(entry)) continue
    byWorkspace.set(workspace, [...(byWorkspace.get(workspace) ?? []), entry])
  }
  return byWorkspace
})()

const config: KnipConfig = {
  compilers: {
    md: (text: string) => [...text.matchAll(scriptBlock)].map((match) => match[1]).join('\n')
  },
  ignoreFiles: [
    // Only the docs site's pages are code; other Markdown is prose.
    '**/*.md',
    // A UI family exports its parts from `index.ts` whether or not a caller uses them
    // (`src/AGENTS.md`, UI).
    'src/components/ui/*/index.ts',
    // Fixtures are data read through test helpers by path, not modules something imports.
    'tests/fixtures/**',
    // The Rust rewrite workspace: recorded cases, fixture copies, and generated napi scaffolds
    // that rust-anything loads by path (`rust/MAP.md`).
    'rust/**'
  ],
  ignoreIssues: {
    // Vendored third-party skills ship byte-for-byte; their scripts, README code fences, and
    // exports are theirs, not our modules or our dependencies.
    'src/app/ai/skills/builtin/**': [
      'files',
      'exports',
      'types',
      'duplicates',
      'binaries',
      'unresolved'
    ],
    // The design system's families export all their parts and helpers, as above.
    'src/components/ui/**': ['exports', 'types'],
    // `migrate.ts` registers each migration module whole, through a namespace import.
    'packages/cloud/src/**/db/migrations/*.ts': ['exports'],
    // Kiwi's schema runtime keeps the module surface of the library it was ported from.
    'packages/kiwi/src/schema-runtime/**': ['exports', 'types'],
    // Copied from mermaid by `generate:mermaid-sources`; never edited by hand.
    'packages/mermaid/src/upstream/**': ['exports', 'types']
  },
  ignoreDependencies: [
    // Modules the host provides: Cloudflare Workers' `cloudflare:*` and the VS Code API.
    'cloudflare',
    'vscode'
  ],
  ignoreUnresolved: [
    // unplugin-icons resolves these at build time.
    '~icons/*',
    // The deployment's own settings, which each Cloudflare deployment adds next to the Worker.
    './pairdraw-cloud.toml'
  ],
  // System tools some code and tests run when installed; ffmpeg encodes CLI videos, and Windows'
  // taskkill ends the app the package check starts.
  ignoreBinaries: ['ffmpeg', 'figma-use', 'identify', 'magick', 'open', 'osascript', 'taskkill'],
  workspaces: {
    '.': {
      ignoreDependencies: [
        // Icon sets unplugin-icons reads for `icon-lucide-*` and `~icons/lucide/*`.
        '@iconify-json/lucide',
        // Spawned by name: `attw` (`check:packages`) and WebdriverIO's `runner: 'local'`.
        '@arethetypeswrong/cli',
        '@wdio/local-runner',
        // Code the DOM/CSS export end-to-end specs generate imports these.
        'radix-ui',
        'react',
        'react-dom'
      ],
      entry: [
        // Pages beside `index.html`, which the Vite plugin reads on its own (`vite.config.ts`).
        'src/cloud/main.ts',
        'src/updater.ts',
        // Built separately by vite-plugin-pwa's injectManifest (`vite/pwa`).
        'src/sw.ts',
        // The boot splash compiles these into every page (`vite/boot-splash`).
        'src/splash/theme.ts',
        'src/splash/style.css',
        // Scripts the static OAuth pages in `public/oauth` load.
        'public/oauth/*.js',
        // Page scripts the desktop shell embeds with `include_str!`.
        'desktop/src/system/browser-*.js',
        // The browser extensions bundle these with their own `build.ts`.
        'extensions/*/build.ts',
        'extensions/chrome/src/{popup,content,worker}.ts',
        'extensions/chrome/src/popup.css',
        'extensions/vscode/src/extension.ts',
        'extensions/vscode/src/webview/main.ts',
        'extensions/*/tests/**/*.test.ts',
        'extensions/*/src/**/*.d.ts',
        'steiger.config.ts',
        ...tests,
        // Ambient declarations that tsconfig includes.
        'tests/**/*.d.ts',
        // `bunfig.toml` preloads these into every `bun test` run.
        'tests/helpers/mcp/discovery-isolation.ts',
        'tests/helpers/fonts/offline.ts',
        // Spawned as separate processes by the tests that use them.
        'tests/helpers/agents/acp-agent.ts',
        'tests/helpers/tauri/fig-export-fixture.ts',
        // Benchmarks and visual support scripts run by hand (`check:arch` allows both).
        'tests/**/*.bench.ts',
        'tests/engine/render/canvas/visual/*.ts'
      ]
    },
    vite: {
      // `vite/aliases.ts` points `node:*` imports at these in browser builds.
      entry: ['empty-node-module.ts', 'node-process.ts']
    },
    'packages/*': {
      entry: [...tests]
    },
    'packages/core': {
      entry: [...tests],
      // An optional peer: only the AI SDK adapter (`src/tools/ai-adapter.ts`) imports it.
      ignoreDependencies: ['ai']
    },
    'packages/cloud': {
      // `tests/e2e/cloudflare/run.ts` runs the Worker under `wrangler dev`; deployments run it too.
      ignoreDependencies: ['wrangler'],
      entry: [
        ...tests,
        // Run by `tests/e2e/*` scripts as separate processes.
        'tests/e2e/*.ts',
        'tests/e2e/cloudflare/*.ts',
        'deploy/cloudflare/*.ts'
      ]
    },
    'packages/docs': {
      // Pages, their VitePress data loaders, and scripts the pages include as code samples.
      entry: [
        '**/*.md',
        '**/*.data.ts',
        'public/**/*.js',
        // `.vitepress/config.ts` puts these in the place of the theme's own parts.
        '.vitepress/theme/landing/site/{SiteHeader,DocsBar,NoFooter}.vue',
        // The file viewer's tests, run by hand on a page of their own.
        '.vitepress/viewer/tests/{playwright.config,viewer.spec}.ts',
        '.vitepress/viewer/tests/page/{main,vite.config}.ts'
      ],
      ignoreDependencies: [
        // unplugin-icons reads this set for the landing's `~icons/simple-icons/*`.
        '@iconify-json/simple-icons',
        // The landing compiles the app's own source, whose imports the VitePress SSR build leaves
        // external and resolves from here.
        '@iconify/vue',
        '@pairdraw/design-jsx',
        '@pairdraw/dom-css',
        'canvaskit-wasm'
      ],
      // Aliases from `.vitepress/config.ts` and `vite/app-source.ts`.
      paths: {
        '#docs-api/*': ['programmable/sdk/api/*'],
        '#app-public/*': ['../../public/*']
      }
    },
    'packages/dom-css': {
      entry: [...tests],
      // The component export tests link these into a temporary app so generated code resolves them.
      ignoreDependencies: ['@iconify/react', '@iconify/vue', 'radix-ui', 'reka-ui', 'shaders']
    },
    'packages/harness': {
      entry: [...tests],
      // Pinned for pi-mcp-adapter, which imports it as an optional peer (`tests/dependencies.test.ts`).
      ignoreDependencies: ['@earendil-works/pi-tui']
    },
    'packages/mcp': {
      entry: [...tests, 'tests/agents/fixtures/*.ts']
    },
    'packages/vue': {
      // The example app in the package README.
      entry: [...tests, 'example/src/main.ts', 'example/vite.config.ts'],
      // An optional peer: only the canvas surface imports it, for apps that draw a canvas.
      ignoreDependencies: ['canvaskit-wasm']
    },
    'packages/web-capture': {
      // Bundled into `desktop/src/system/browser-capture.js`.
      entry: [...tests, 'src/capturer/page.ts']
    },
    tools: {
      // Types for `mdast`, which the tool workspaces below this folder import and resolve from here.
      ignoreDependencies: ['@types/mdast']
    },
    'tools/generate/visual-oracles': {
      // `src/cli.ts` runs each operation by its path.
      entry: [...tests, 'src/cli.ts', 'src/operations/**/*.ts']
    },
    'tools/release/release-packages': {
      // Release workflow steps run these by path (`.github/workflows/build.yml`).
      entry: [...tests, 'src/changelog/*.ts', 'src/extract-release-notes.ts', 'src/native/*.ts']
    }
  }
}

// Each workspace's page modules join its entries.
for (const [name, modules] of pageModules) {
  const workspaces = (config.workspaces ??= {})
  const workspace = (workspaces[name] ??= { entry: [...tests] })
  workspace.entry = [workspace.entry ?? [], modules].flat()
}

export default config
