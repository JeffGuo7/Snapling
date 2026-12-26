import { build } from 'esbuild'
import { existsSync, readFileSync, mkdirSync, copyFileSync, writeFileSync, readdirSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { catalogs } from './catalog.mjs'
import { models, vision } from './translate.mjs'
const dir = '../target/pi'
mkdirSync(dir, {recursive:true})
const output = await build({entryPoints:['main.mjs'], bundle:true, outfile:dir+'/pi.cjs',
    // Gemini only needs the fetch client. Skip Node's ADC, metadata and proxy dependencies.
    alias:{'@google/genai':'@google/genai/web'},
    plugins:[{name:'pi-catalog',setup(builder){
      builder.onLoad({filter:/[\\/]catalog\.mjs$/}, () => ({contents:'export const catalogs = '+JSON.stringify(catalogs)}))
    }}],
    platform:'node', target:'node24', minify:true, metafile:true, legalComments:'inline'})
if (process.platform === 'win32') {
    copyFileSync('node_modules/node-win-x64/bin/node.exe',dir+'/node.exe')
} else {
    if (process.versions.node !== '24.24.0') throw Error('Use Node.js 24.24.0 for the redistributable runtime and matching license')
    copyFileSync(process.execPath,dir+'/node')
}
writeFileSync(dir+'/models.json', JSON.stringify({...models, vision}))
const used = new Set(Object.keys(output.metafile.outputs[dir+'/pi.cjs'].inputs)
    .filter(i => i.startsWith('node_modules/')).map(i => i.match(/^(.*node_modules\/(?:@[^/]+\/)?[^/]+)/)[1]))
const notices = []
for (const pkg of used) {
    const meta = JSON.parse(readFileSync(pkg+'/package.json'))
    const file = readdirSync(pkg).find(f => /^licen[cs]e(\.md|\.txt)?$/i.test(f))
    notices.push(meta.name+' '+meta.version+' '+meta.license)
    if (file) notices.push(readFileSync(pkg+'/'+file,'utf8'))
    else if (!pkg.includes('@earendil-works/')) throw Error('Missing license: '+pkg)
}
for (const [repo, hash] of [
    ['earendil-works/pi/v1.8.0','4780a6e9d4b2213784027092b8f305d49059728495fab1ddb93f3c6fb8b283c7'],
    ['nodejs/node/v24.24.0','0d3371e921ea91519c5fb046f169eb2fb3ac3a9cee53d06a7e87604425dc491b']
]) {
    const url = 'https://raw.githubusercontent.com/'+repo+'/LICENSE'
    const cache = '../target/license-cache/'+hash
    const license = existsSync(cache) ? readFileSync(cache,'utf8') : await (await fetch(url)).text()
    if (createHash('sha256').update(license).digest('hex') !== hash) throw Error('License mismatch: '+url)
    if (!existsSync(cache)) {
        mkdirSync('../target/license-cache',{recursive:true})
        writeFileSync(cache,license)
    }
    notices.push(url,license)
}
writeFileSync(dir+'/PiNotices.txt',notices.join('\n\n'))
console.log('Pi kernel bundled with notices:', [...used])
