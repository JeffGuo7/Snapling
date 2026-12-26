import { readFileSync, writeFileSync } from 'node:fs'
import { Resvg } from '@resvg/resvg-js'
import { PNG } from 'pngjs'

// Average premultiplied samples so transparent edges don't develop dark halos.
function raster(svg, size, options) {
  const scale = 4
  const side = size * scale
  const pixels = new Resvg(svg, { font: { loadSystemFonts: false }, fitTo: { mode: 'width', value: side } }).render().pixels
  const png = new PNG({width: size, height: size})
  for (let y = 0; y < size; ++y) for (let x = 0; x < size; ++x) {
    let r = 0, g = 0, b = 0, a = 0
    for (let i = 0; i < scale; ++i) for (let j = 0; j < scale; ++j) {
      const p = ((y * scale + i) * side + x * scale + j) * 4
      r += pixels[p]; g += pixels[p + 1]; b += pixels[p + 2]; a += pixels[p + 3]
    }
    const out = (y * size + x) * 4
    if (a) {
      for (const [index, sum] of [r,g,b].entries())
        png.data[out + index] = Math.min(255, Math.round(sum * 255 / a))
      png.data[out + 3] = Math.round(a / (scale * scale))
    }
  }
  return PNG.sync.write(png, options)
}

function icon(name, sizes, svg = readFileSync(name + '.svg'), options) {
  const entries = [...new Set(sizes)].sort((a,b) => a - b)
  const header = Buffer.alloc(6 + entries.length * 16)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(entries.length, 4)
  let offset = header.length
  const frames = entries.map((size, i) => {
    const frame = raster(svg, size, options)
    const p = 6 + i * 16
    header[p] = header[p + 1] = size % 256
    header.writeUInt16LE(1, p + 4)
    header.writeUInt16LE(32, p + 6)
    header.writeUInt32LE(frame.length, p + 8)
    header.writeUInt32LE(offset, p + 12)
    offset += frame.length
    return frame
  })
  if (name === 'swift') writeFileSync('swift.png', raster(svg, 512))
  writeFileSync((name === 'swift' ? 'snapling' : name) + '.ico', Buffer.concat([header, ...frames]))
}

const scaled = size => Array.from({length: 9}, (_, i) => Math.round(size * (4 + i) / 4))
icon('swift', [...scaled(16), ...scaled(30), 64, 96, 128, 256])
icon('translate', [...scaled(22), ...scaled(30), ...scaled(32)])
icon('capture', scaled(32))

// Plugin artwork has long runs of identical pixels in each gradient row.
for (const [, name] of readFileSync('provider.rc', 'utf8').matchAll(/^\d+ ICON "(plugins\/[a-z-]+)\.ico"/gm)) {
  icon(name, scaled(32), undefined, { filterType: 0, deflateStrategy: 0 })
}

// Build only the marks used in settings. Preserve each logo's aspect ratio within the square.
const providers = JSON.parse(readFileSync('../kernel/providers.json','utf8'))
const pending = new Set(providers.map(p => p.id).filter(id => id !== 'offline'))
for (const line of readFileSync('brands.txt','utf8').trim().split(/\r?\n/)) {
  const [slug,...ids] = line.split(/\s+/)
  for (const id of ids) if (!pending.delete(id)) throw Error('Unknown or duplicate provider: '+id)
  const source = ['openrouter','opencode'].includes(slug)
    ? 'brands/'+slug+'.svg' : 'node_modules/@lobehub/icons-static-svg/icons/'+slug+'.svg'
  const svg = readFileSync(source, 'utf8')
  const square = svg.replace(/<svg\b[^>]*>/, tag => tag.replace(/\b(width|height)="[^"]*"/g, '$1="96"'))
  icon('brands/'+slug, scaled(20), square)
}
if (pending.size) throw Error('Missing provider icons: '+[...pending])
