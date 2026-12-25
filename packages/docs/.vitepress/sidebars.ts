import type { ProgrammableLabels, SidebarLabels } from './labels.ts'
import type { DefaultTheme } from 'vitepress'

export const guideSidebar = (prefix: string, labels: SidebarLabels): DefaultTheme.SidebarItem[] => [
  {
    text: labels.overview,
    items: [
      { text: labels.gettingStarted, link: `${prefix}/getting-started` },
      { text: labels.features, link: `${prefix}/overview/features` },
      { text: labels.comparison, link: `${prefix}/overview/comparison` },
      // English only until translated; locales link to the canonical page.
      { text: 'vs Paper', link: '/overview/comparison-paper' },
      { text: 'vs Figma', link: '/overview/comparison-figma' },
      { text: 'vs pen.dev', link: '/overview/comparison-pen-dev' },
      { text: 'Open by design', link: '/overview/open-by-design' },
      { text: labels.privacy, link: '/overview/privacy' },
    ],
  },
]

export const userGuideSidebar = (
  prefix: string,
  labels: SidebarLabels,
): DefaultTheme.SidebarItem[] => [
  {
    text: labels.gettingAround,
    items: [
      { text: 'Home', link: '/user-guide/home' },
      { text: labels.canvasNav, link: `${prefix}/user-guide/canvas-navigation` },
      { text: labels.selection, link: `${prefix}/user-guide/selection-and-manipulation` },
      { text: labels.contextMenu, link: `${prefix}/user-guide/context-menu` },
      { text: labels.windows, link: '/user-guide/windows' },
      { text: 'Settings', link: '/user-guide/settings' },
    ],
  },
  {
    text: labels.creatingContent,
    items: [
      { text: labels.shapes, link: `${prefix}/user-guide/drawing-shapes` },
      { text: labels.text, link: `${prefix}/user-guide/text-editing` },
      { text: labels.pen, link: `${prefix}/user-guide/pen-tool` },
      { text: labels.vectorEditing, link: `${prefix}/user-guide/vector-edit` },
      // English only until translated; locales link to the canonical page.
      { text: labels.icons, link: '/user-guide/icons' },
      { text: labels.photos, link: '/user-guide/photos' },
      { text: labels.browser, link: '/user-guide/browser' },
      { text: labels.script, link: '/user-guide/script-layers' },
      { text: labels.snapshot, link: '/user-guide/page-snapshots' },
      { text: labels.variations, link: '/user-guide/variations' },
      { text: 'Slides', link: '/user-guide/slides' },
      { text: 'Shader Mode', link: '/user-guide/shader-mode' },
    ],
  },
  {
    text: labels.organizing,
    items: [
      { text: labels.layers, link: `${prefix}/user-guide/layers-and-pages` },
      { text: labels.exporting, link: `${prefix}/user-guide/exporting` },
      // English only until translated; locales link to the canonical page.
      { text: labels.pairdrawCloud, link: '/user-guide/pairdraw-cloud' },
      { text: labels.cloudStorage, link: '/user-guide/cloud-storage' },
    ],
  },
  {
    text: labels.advanced,
    items: [
      { text: labels.autoLayout, link: `${prefix}/user-guide/auto-layout` },
      { text: labels.components, link: `${prefix}/user-guide/components` },
      { text: labels.variables, link: `${prefix}/user-guide/variables` },
      { text: labels.designSystem, link: `${prefix}/user-guide/design-system` },
      // English only until translated; locales link to the canonical page.
      { text: labels.checkingDesigns, link: '/user-guide/checking-designs' },
      { text: 'Comments', link: '/user-guide/comments' },
      { text: 'Statuses', link: '/user-guide/statuses' },
      { text: 'Agent notes', link: '/user-guide/agent-notes' },
      { text: labels.research, link: '/user-guide/research' },
      { text: labels.prototype, link: '/user-guide/playing-a-prototype' },
      { text: labels.plugins, link: '/user-guide/plugins' },
    ],
  },
]

export const programmableSidebar = (
  prefix: string,
  labels: ProgrammableLabels,
): DefaultTheme.SidebarItem[] => [
  {
    text: labels.overview,
    items: [
      { text: labels.overview, link: `${prefix}/programmable/` },
      { text: labels.cli, link: '/reference/cli' },
      { text: labels.inspecting, link: `${prefix}/programmable/cli/inspecting` },
      { text: labels.exporting, link: `${prefix}/programmable/cli/exporting` },
      { text: labels.analyzing, link: `${prefix}/programmable/cli/analyzing` },
      { text: labels.ci, link: '/programmable/cli/check' },
      { text: labels.comparing, link: '/programmable/cli/comparing' },
      { text: labels.git, link: `${prefix}/programmable/cli/git` },
      { text: labels.appControl, link: '/programmable/cli/app-control' },
      { text: labels.scripting, link: `${prefix}/programmable/cli/scripting` },
      { text: 'Headless agents', link: '/programmable/cli/agents' },
      { text: labels.jsxRenderer, link: `${prefix}/programmable/jsx-renderer` },
      { text: 'Native JavaScript APIs', link: '/programmable/native-api' },
      { text: 'Design authoring reference', link: '/reference/design-authoring' },
      { text: labels.mcpServer, link: '/programmable/mcp-server' },
      { text: labels.aiChat, link: `${prefix}/programmable/ai-chat` },
      ...(!prefix
        ? [
            { text: 'Coding agents', link: '/programmable/coding-agents' },
            { text: 'Coding agents in the browser', link: '/programmable/browser-agents' },
            { text: 'Embedding the editor', link: '/programmable/embed' },
            { text: 'Web capture', link: '/programmable/web-capture' },
            { text: 'VS Code extension', link: '/programmable/vscode' },
            {
              text: 'BYOK Compatibility',
              link: '/programmable/byok-provider-compatibility',
            },
          ]
        : []),
      { text: labels.collaboration, link: `${prefix}/programmable/collaboration` },
    ],
  },
]

export const referenceSidebar = (
  prefix: string,
  label: string,
  labels: SidebarLabels,
): DefaultTheme.SidebarItem[] => [
  {
    text: label,
    items: [
      { text: 'Keyboard Shortcuts', link: '/reference/keyboard-shortcuts' },
      { text: 'CLI', link: '/reference/cli' },
      { text: 'Node Types', link: '/reference/node-types' },
      { text: 'Scene Graph', link: '/reference/scene-graph' },
      { text: labels.figmaMatrix, link: `${prefix}/reference/figma-compatibility` },
      ...(!prefix ? [{ text: 'DOM/CSS Mapping', link: '/reference/dom-css-mapping' }] : []),
      { text: 'File Format', link: '/reference/file-format' },
      { text: 'Self-hosting Cloud', link: '/reference/self-hosting-cloud' },
    ],
  },
]

export const developmentSidebar = (
  prefix: string,
  label: string,
  labels: SidebarLabels,
): DefaultTheme.SidebarItem[] => [
  {
    text: label,
    items: [
      { text: 'Contributing', link: `${prefix}/development/contributing` },
      { text: 'Testing', link: `${prefix}/development/testing` },
      { text: labels.architecture, link: `${prefix}/development/architecture` },
      { text: '.fig Reader Architecture', link: '/development/fig-reader' },
      { text: labels.techStack, link: `${prefix}/development/tech-stack` },
      ...(!prefix
        ? [
            { text: 'Roadmap', link: '/development/roadmap' },
            { text: 'AI Chat Replies', link: '/development/ai-chat' },
            { text: 'Behaviours and Preview', link: '/development/behaviours-and-preview' },
            { text: 'Cloud Architecture', link: '/development/cloud' },
            { text: 'Document Identity', link: '/development/document-identity' },
            { text: 'Navigation Performance', link: '/development/navigation-performance' },
            { text: 'Renderer Lifecycle', link: '/development/renderer-lifecycle' },
            { text: 'Renderer Profiler', link: '/development/renderer-profiler' },
            { text: 'Vector Conversion', link: '/development/vector-conversion' },
          ]
        : []),
    ],
  },
]
