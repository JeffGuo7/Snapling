import {PDFDocument} from 'pdf-lib'

function select(text, total) {
  if (!text.trim()) return Array.from({length:total}, (_, i) => i)
  const order = []
  for (const part of text.split(/[,，]/)) {
    const match = /^(\d+)(?:\s*[-–]\s*(\d+))?$/.exec(part.trim())
    if (!match) throw Error('range')
    const a = Number(match[1]), b = Number(match[2] ?? a)
    if (a < 1 || b < a || b > total || order.length + b - a + 1 > 2000) throw Error('range')
    for (let i = a; i <= b; i++) order.push(i-1)
  }
  return order
}

export async function combine(buffers, pages) {
  const output = await PDFDocument.create()
  const all = []
  for (const bytes of buffers) {
    const doc = await PDFDocument.load(bytes, {updateMetadata:false})
    if (!doc.getPageCount() || all.length + doc.getPageCount() > 2000) throw Error()
    doc.getPageIndices().forEach(index => all.push({doc,index}))
  }
  if (!all.length) throw Error()
  const order = select(pages, all.length).map(index => all[index])
  // Copy each source in one call to share its fonts and images.
  for (const doc of new Set(order.map(p => p.doc))) {
    const picks = order.filter(p => p.doc === doc)
    const copies = await output.copyPages(doc, picks.map(p => p.index))
    const queue = copies.values()
    for (let i=0; i<order.length; ++i) {
      if (order[i].doc === doc) order[i] = {page:queue.next().value}
    }
  }
  for (const {page} of order) output.addPage(page)
  return output.save()
}
