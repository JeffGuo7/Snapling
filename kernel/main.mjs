import { createInterface } from 'node:readline'
import { translate } from './translate.mjs'

// One request over an anonymous pipe. The parent keeps stdin open until
// the response, so exiting the desktop app also cancels a pending request.
const lines = createInterface({input: process.stdin})
lines.on('close', () => process.exit(0))
lines.once('line', async line => {
  let reply
  try { reply = await translate(JSON.parse(line)) } catch { reply = {error:'input'} }
  process.stdout.write(JSON.stringify(reply) + '\n', () => process.exit(0))
})
