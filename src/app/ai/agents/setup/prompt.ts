import dedent from 'dedent'

import { ACP_AGENTS, IS_TAURI, type ACPAgentID } from '@pairdraw/core/constants'

import { COMPANION_COMMAND } from '@/app/automation/companion/connection'
import { MCP_INSTALL_COMMAND } from '@/app/automation/mcp/failure'
import { APP_NAME, CODING_AGENTS_GUIDE_URL } from '@/constants'

const SIGN_IN: Record<ACPAgentID, string> = {
  'claude-code':
    'Make sure I am signed in to Claude Code: run `claude` and use `/login` if it asks me to sign in.',
  codex: 'Make sure I am signed in to Codex: run `codex login` if I am not.',
  'gemini-cli': 'Make sure I am signed in to Gemini CLI: run `gemini` and choose a sign-in method.',
  agy: 'Make sure I am signed in to Antigravity CLI: run `agy` and use `/login`, or sign in with Google when asked.',
  omp: 'Make sure omp has a model I can use: run `omp` and use `/login`, or add a provider key.'
}

/** Whether an agent's install command runs Bun, which installs into the home folder, not npm's. */
export function installsWithBun(command: string): boolean {
  return /^bun\b/.test(command)
}
/** Whether an agent's install command runs npm, whose global folder needs its own permissions. */
export function installsWithNpm(command: string): boolean {
  return /^npm\b/.test(command)
}

export function codingAgentGuideURL(agentID: ACPAgentID): string {
  return `${CODING_AGENTS_GUIDE_URL}#${agentID}`
}

const NPM_PERMISSIONS = dedent`
  3. If npm fails with a permission error (EACCES), set up a global npm folder in my home directory (for example \`npm config set prefix ~/.npm-global\` and add \`~/.npm-global/bin\` to my PATH) and install again; use sudo only if I agree.
`
const ADMIN_RIGHTS =
  '3. If the install fails because it needs administrator rights, tell me the command to run myself instead; use sudo only if I agree.'

/**
 * Markdown to paste into a coding agent the person already uses, asking it to install what
 * Pairdraw needs to start it. Written for the agent, so it stays in English. In the browser the
 * companion is Pairdraw's MCP server, so only the desktop shell has a server to install.
 */
export function codingAgentSetupPrompt(agentID: ACPAgentID, desktop = IS_TAURI): string {
  const agent = ACP_AGENTS.find((candidate) => candidate.id === agentID)
  if (!agent) return ''
  const install = agent.installCommand ?? `Install ${agent.name}`
  // An agent installed with curl or Bun is not an npm install, so npm's permission advice would not apply.
  const npm = installsWithNpm(install)
  let manager = ''
  if (npm) manager = ' with npm'
  else if (installsWithBun(install)) manager = ' with npm or Bun, whichever this computer has'
  const faults = npm ? NPM_PERMISSIONS : ADMIN_RIGHTS
  if (!desktop) return browserSetupPrompt(agent, install, manager, faults)
  return dedent`
    Help me connect ${agent.name} to ${APP_NAME}, an open-source design editor. ${APP_NAME} starts ${agent.name} through the Agent Client Protocol and gives it canvas tools through ${APP_NAME}'s local MCP server, so both need to be installed on this computer.

    Please do this for me:

    1. If \`${agent.command}\` is not on my PATH, install it${manager}: \`${install}\`
    2. If \`pairdraw-mcp-http\` is not on my PATH, install ${APP_NAME}'s MCP server: \`${MCP_INSTALL_COMMAND}\`
    ${faults}
    4. Confirm both commands are found, for example with \`which ${agent.command}\` and \`which pairdraw-mcp-http\` (\`where\` on Windows). If a global ${npm ? 'npm' : 'package'} folder is missing from my PATH, tell me how to add it.
    5. ${SIGN_IN[agentID]}

    Then tell me what you installed and anything I still need to do myself. I will press "Connect ${agent.name}" or "Retry" in ${APP_NAME}'s AI setup afterwards.

    Setup guide: ${codingAgentGuideURL(agentID)}
  `
}

function browserSetupPrompt(
  agent: (typeof ACP_AGENTS)[number],
  install: string,
  manager: string,
  faults: string
): string {
  return dedent`
    Help me connect ${agent.name} to ${APP_NAME}, an open-source design editor that I use in the browser. ${APP_NAME}'s companion runs on this computer, starts ${agent.name} through the Agent Client Protocol and gives it canvas tools.

    Please do this for me:

    1. If \`${agent.command}\` is not on my PATH, install it${manager}: \`${install}\`
    ${faults.replace(/^3\./, '2.')}
    3. ${SIGN_IN[agent.id]}

    Then tell me what you installed and anything I still need to do myself. I will start the companion in my own terminal with \`${COMPANION_COMMAND}\`, open the link it prints, and press "Connect ${agent.name}" in ${APP_NAME}'s AI setup.

    Setup guide: ${codingAgentGuideURL(agent.id)}
  `
}
