import { translate } from './translate.mjs'

// Single request over stdin. Only an explicit vision request can carry a PNG
// after the header. Keep the pipe open to cancel if the parent exits.
let header = Buffer.alloc(0), request, remaining = 0, busy = false
const chunks = []
const reply = value => process.stdout.write(JSON.stringify(value) + '\n', () => process.exit(0))
process.stdin.on('end', () => process.exit(0))
process.stdin.on('data', async data => {
  if (busy) return
  try {
    if (!request) {
      const end = data.indexOf(10)
      header = Buffer.concat([header,end < 0 ? data : data.subarray(0,end)])
      if (header.length > 131072) throw Error()
      if (end < 0) return
      request = JSON.parse(header.toString('utf8'))
      data = data.subarray(end + 1)
      if (request.task === 'vision') {
        remaining = request.imageBytes
        if (!Number.isInteger(remaining) || remaining < 1 || remaining > 8388608) throw Error()
      }
    }
    if (data.length > remaining) throw Error()
    if (data.length) chunks.push(data)
    remaining -= data.length
    if (remaining) return
    busy = true
    // Installed-package diagnostics use the real stdin/stdout path, without a provider.
    if (request.task === 'health') return reply({result:'ready'})
    if (request.task === 'vision') request.png = Buffer.concat(chunks)
    reply(await translate(request))
  } catch {
    busy = true
    reply({error:'input'})
  }
})
