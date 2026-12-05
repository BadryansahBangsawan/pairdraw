import { expect, test } from 'bun:test'

import { removeNestedMember } from '@/app/automation/mcp/clients/json/edit'
import { parseJSONTree, treeValue } from '@/app/automation/mcp/clients/json/tree'

// Valid JSON with comments: the entry is the last member and its object closes on the same line,
// after a line that ends in a comment. Removing it must still give a document, not a refusal.
const config = `{
  "mcpServers": {
    "other": {"command": "x"}, // keep
    "pairdraw": {"command": "pairdraw-mcp"} }
}
`

test('removes the last entry when its object closes on the same line', () => {
  const removed = removeNestedMember(config, 'mcpServers', 'pairdraw')
  expect(removed).not.toBeNull()
  const tree = parseJSONTree(removed ?? '')
  expect(tree && treeValue(tree)).toEqual({ mcpServers: { other: { command: 'x' } } })
})
