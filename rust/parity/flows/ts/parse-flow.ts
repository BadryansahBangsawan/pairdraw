/**
 * Prints the TS schema's parsed flow JSON for each given flow file, so the Rust interpreter's
 * parser can be checked against the TS parser on the committed flows.
 *
 * Usage: env -u CI bun rust/parity/flows/ts/parse-flow.ts <flow.yaml> ...
 */
import { readFileSync } from 'node:fs'
import { parseFlow } from './schema.ts'

const flows = process.argv.slice(2).map((file) => parseFlow(readFileSync(file, 'utf8'), file))
process.stdout.write(JSON.stringify(flows))
