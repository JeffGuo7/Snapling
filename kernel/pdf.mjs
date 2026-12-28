// One offline job. The host picks the inputs and exclusively owns the output file.
import {readFileSync} from 'node:fs'
import {combine} from './pdf-pages.mjs'

async function main() {
  const {files, pages} = JSON.parse(readFileSync(0, 'utf8'))
  if (!Array.isArray(files) || !files.length || files.length > 64) throw Error()
  process.stdout.write(await combine(files.map(path => readFileSync(path)), pages))
}
main().catch(error => { process.exitCode = error.message === 'range' ? 2 : 1 })
