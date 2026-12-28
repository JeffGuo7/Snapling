import test from 'node:test'
import assert from 'node:assert/strict'
import {PDFDocument} from 'pdf-lib'
import {combine} from './pdf-pages.mjs'

test('merge, extract and reorder across documents without accepting invalid ranges', async () => {
  const a = await PDFDocument.create(), b = await PDFDocument.create()
  a.addPage([310,400])
  a.addPage([320,400])
  b.addPage([330,400])
  const files = [await a.save(), await b.save()]
  async function widths(pages) {
    const doc = await PDFDocument.load(await combine(files,pages))
    return doc.getPages().map(p => p.getWidth())
  }
  assert.deepEqual(await widths(''),[310,320,330])
  assert.deepEqual(await widths('3，1-2,3'),[330,310,320,330])
  assert.deepEqual(await widths(' 2 '),[320])
  for (const bad of ['4','1-0','2-1','0','1,','9x','1-99999999']) {
    await assert.rejects(combine(files,bad),/range/)
  }
  await assert.rejects(combine([Buffer.from('invalid')],''))
})
