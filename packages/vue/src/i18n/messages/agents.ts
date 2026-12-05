import { params } from '@nanostores/i18n'

import { i18n } from '#vue/i18n/create'

/** How a chat's agent works: its session's model, reasoning, and mode, folder, and approvals. */
export const agentMessageDefaults = {
  sessionModel: 'Model',
  sessionReasoning: 'Reasoning effort',
  sessionMode: 'Mode',
  sessionControlFailed: params('{agent} could not switch to {value}.'),
  projectFolder: 'Project folder',
  projectFolderNone: 'No project folder',
  projectFolderIn: params('{agent} works in {folder}'),
  projectFolderOutside: params('{agent} works in Pairdraw’s own folder, outside your projects.'),
  projectFolderChoose: 'Choose project folder…',
  projectFolderClear: 'Stop using this folder',
  projectFolderConfirmTitle: params('Let {agent} work in {folder}?'),
  projectFolderConfirmDescription: params(
    '{agent} can read every file in {path} and write code there. It asks before changing files unless its mode or Always allow in Settings lets it edit without asking. The next message starts a new session in this folder.'
  ),
  projectFolderConfirmMode: params('It starts there in {mode}, its default mode.'),
  projectFolderConfirm: 'Use folder',
  projectFolderCancel: 'Cancel',
  projectFolderFailed: 'Could not open the folder picker.',
  alwaysAllow: 'Always allow',
  alwaysAllowHint:
    "Allows every agent's permission request without asking, so coding agents run commands and change files right away. Turn it off to answer each request yourself."
} as const

export const agentMessages = i18n('agents', agentMessageDefaults)
