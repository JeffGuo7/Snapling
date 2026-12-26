import test from 'node:test'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises'
import { request } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { PassThrough } from 'node:stream'
import { setTimeout as delay } from 'node:timers/promises'
import { startTransfer } from './lan-server.mjs'

const html = '<p>轻划</p>'
const ip = '127.0.0.1'
const get = async (base,route='state') => {
    const resp = await fetch(base+route)
    assert.equal(resp.status,200)
    return resp.json()
}
const post = async (base, route, body, expected=200) => {
    const r = await fetch(base + route, {method:'POST',body,headers:{'X-Snapling':'1',Origin:new URL(base).origin}})
    const json = await r.json()
    assert.equal(r.status,expected,JSON.stringify(json))
    if (expected === 200) assert.deepEqual(json,{})
    else assert.ok(json.error)
}

async function setup(t,opts={}) {
    const root = await mkdtemp(join(tmpdir(),'snapling-lan-test-'))
    const dir = join(root,'cache')
    await mkdir(dir)
    const input = new PassThrough()
    const output = new PassThrough()
    const messages = []
    output.setEncoding('utf8').on('data',line => {
        assert.ok(line.endsWith('\n'))
        messages.push(JSON.parse(line))
    })
    const app = startTransfer({html,input,output,loopbackForTests:true,tempRoot:dir,...opts})
    t.after(async () => {
        await app.close()
        assert.deepEqual(await readdir(dir),[])
        await rm(root,{recursive:true,force:true})
    })
    async function receive(from,type) {
        for (let i=0;i<250;i++) {
            const value = messages.slice(from).find(m => m.type === type)
            if (value) return value
            await delay(8)
        }
        assert.fail('Missing '+type+' message')
    }
    function send(op,args={}) {
        input.write(JSON.stringify({op,...args})+'\n')
    }
    function command(op,args={},type=['send','save'].includes(op)?'done':'state') {
        const mark = messages.length
        send(op,args)
        return receive(mark,type)
    }
    const start = () => command('start',{ip})
    return {...app,root,dir,messages,receive,input,output,send,command,start}
}

test('Explicit close exits the helper even if the launcher pipe is still open', async t => {
    const helper = new URL('./lan-server.mjs',import.meta.url).href
    const script = 'import {startTransfer} from '+JSON.stringify(helper)+';await startTransfer({html:""}).closed'
    const proc = spawn(process.execPath,['--no-addons','--input-type=module','-e',script],{windowsHide:true})
    t.after(() => proc.stdin.end())
    let response = ''
    proc.stdout.setEncoding('utf8').on('data',chunk => { response += chunk })
    const exit = once(proc,'close',{signal:AbortSignal.timeout(5000)})
    proc.stdin.write('{"op":"close"}\n')
    assert.equal((await exit)[0],0)
    assert.equal(JSON.parse(response).active,false)
})

test('Private pipe starts idle, discloses no control routes and only accepts a trusted POST', async t => {
    const {messages,command,dir,input,start} = await setup(t)
    const state = messages[0]
    assert.equal(state.type,'state')
    assert.equal(state.active,false)
    assert.equal(state.url,'')
    assert.deepEqual(state.qr,[])
    assert.deepEqual(state.files,[])
    assert.deepEqual(state.interfaces,[{name:'Loopback',ip}])
    assert.deepEqual(await readdir(dir),[])
    input.write('{no}\n')
    assert.equal(messages.at(-1).type,'error')
    assert.equal((await command('send',{path:'x'})).ok,false)
    await command('start',{ip:'0.0.0.0'},'error')
    assert.deepEqual(await readdir(dir),[])
    const {url:guest,qr} = await start()
    assert.match(guest,/^http:\/\/127\.0\.0\.1:\d+\/[\w-]{24}\/$/)
    assert.ok(qr.length>=21 && qr.every(row=>row.length===qr.length && /^[01]+$/.test(row)))
    assert.ok(qr[0].startsWith('1111111'))
    await command('start',{ip},'error')
    const page = await fetch(guest)
    assert.equal(await page.text(),html)
    assert.equal(page.headers.get('cache-control'),'no-store')
    assert.equal(page.headers.get('referrer-policy'),'no-referrer')
    assert.match(page.headers.get('content-security-policy'),/frame-ancestors 'none'/)
    assert.equal((await fetch(new URL('/state',guest))).status,403)
    assert.equal((await fetch(guest+'upload?name=f',{method:'POST'})).status,403)
    assert.equal((await fetch(guest+'upload?name=f',{method:'POST',headers:{'X-Snapling':'1',Origin:'https://example.invalid'}})).status,403)
    assert.equal(await new Promise((resolve,reject) => {
        request(guest,{headers:{Host:'example.invalid'}},r => {
            r.resume()
            resolve(r.statusCode)
        }).on('error',reject).end()
    }),403)
    assert.equal((await fetch(guest+'qr.svg')).status,404)
    const peer = await get(guest)
    for (const privateField of ['url','interfaces','qr','dir']) assert.ok(!(privateField in peer))
    for (const route of ['start','stop','close','save','send','remove/abc']) await post(guest,route,null,404)
})

test('Byte-for-byte in both directions, opaque temporary names and host-only removal', async t => {
    const {root,dir,start,command,receive,messages} = await setup(t)
    const {url:guest} = await start()
    const bytes = Buffer.from([0,2,0,34,255,128,255,200])
    const name = '新 文件 (1).jpg'
    const src = join(root,name)
    await writeFile(src,bytes)
    assert.equal((await command('send',{path:src})).ok,true)
    assert.ok(messages.some(m=>m.type==='progress' && m.percent===100 && m.name===name))
    await writeFile(src,'changed')
    const mark = messages.length
    await post(guest,'upload?name='+encodeURIComponent('../a:b\r\n.txt'),Buffer.from('收到'))
    assert.equal((await receive(mark,'state')).files.length,2)
    await post(guest,'upload?name=empty.bin',Buffer.alloc(0))
    const state = await command('state')
    assert.equal(state.used,bytes.length+Buffer.byteLength('收到'))
    assert.equal(state.totalLimit,1024**3)
    const [out,incoming,empty] = state.files
    assert.equal(out.name,name)
    assert.equal(out.mine,true)
    assert.equal(incoming.mine,false)
    assert.equal(empty.size,0)
    assert.doesNotMatch(incoming.name,/[:/\\\r\n]/)
    assert.ok(!state.files.some(f => 'path' in f))
    const paths = await readdir(dir)
    assert.equal(paths.length,1)
    const files = await readdir(join(dir,paths[0]))
    assert.equal(files.length,3)
    assert.ok(files.every(file => /^[\w-]{24}$/.test(file)))
    assert.deepEqual((await get(guest)).files.map(f => f.mine),[false,true,true])
    const result = await fetch(guest+'file/'+out.id)
    assert.match(result.headers.get('content-disposition'),/^attachment;.*filename\*=UTF-8''%E6/)
    assert.deepEqual(Buffer.from(await result.arrayBuffer()),bytes)
    const dest = join(root,'手机 上传.txt')
    assert.equal((await command('save',{path:dest,id:incoming.id})).ok,true)
    assert.equal(await readFile(dest,'utf8'),'收到')
    assert.equal((await command('save',{path:dest,id:out.id})).ok,false)
    assert.equal(await readFile(dest,'utf8'),'收到')
    assert.equal((await command('save',{path:'relative',id:out.id})).ok,false)
    assert.equal((await command('save',{path:join(root,'empty'),id:empty.id})).ok,true)
    assert.equal((await command('send',{path:join(root,'empty')})).ok,true)
    assert.equal((await command('send',{path:root})).ok,false)
    assert.equal((await command('send',{path:join(root,'missing')})).ok,false)
    await post(guest,'remove/'+incoming.id,null,404)
    assert.equal((await command('remove',{id:incoming.id})).used,bytes.length)
    assert.equal((await fetch(guest+'file/'+incoming.id)).status,404)
    assert.equal((await command('stop')).active,false)
    assert.deepEqual(await readdir(dir),[])
    assert.equal(await readFile(dest,'utf8'),'收到')
    await assert.rejects(fetch(guest))
    assert.notEqual((await start()).url,guest)
})

test('An interrupted upload releases its reserved quota and file', async t => {
    const {dir,start,command} = await setup(t)
    const {url:guest,limit} = await start()
    const begin = size => {
        const req = request(guest+'upload?name=test.bin',{method:'POST',headers:{'X-Snapling':'1','Content-Length':size}})
        req.on('error',() => {})
        req.write('a')
        return req
    }
    const tooBig = begin(limit+1)
    await new Promise(resolve => tooBig.once('response',res => {
        assert.equal(res.statusCode,413)
        res.resume()
        resolve()
    }))
    const waitFor = async size => {
        for (let i = 0; i < 100; i++) {
            if ((await get(guest)).used === size) return
            await delay(10)
        }
        assert.fail('Unexpected reserved size')
    }
    const interrupted = begin(limit)
    await waitFor(limit)
    interrupted.destroy()
    await waitFor(0)
    const [folder] = await readdir(dir)
    assert.deepEqual(await readdir(join(dir,folder)),[])
    const active = begin(limit)
    const second = begin(limit)
    await waitFor(2 * limit)
    await post(guest,'upload?name=overflow','x',413)
    await command('stop')
    active.destroy()
    second.destroy()
    assert.deepEqual(await readdir(dir),[])
})

test('Session expiry retires the guest URL, emits idle state and keeps the pipe open', async t => {
    const {start,command,messages,receive} = await setup(t,{lifetimeMs:120})
    const {url:guest} = await start()
    const next = await receive(messages.length,'state')
    assert.equal(next.active,false)
    assert.deepEqual(next.qr,[])
    await assert.rejects(fetch(guest))
    assert.equal((await command('state')).active,false)
})

test('Launcher EOF waits for pending file operations and closes the listener', async t => {
    const {dir,start,input,closed} = await setup(t)
    const {url:guest} = await start()
    const partial = request(guest+'upload?name=partial.bin',{
        method:'POST',headers:{'X-Snapling':'1','Content-Length':4096}
    })
    partial.on('error',() => {})
    partial.write('part')
    for (let i = 0; i < 50 && (await get(guest)).used !== 4096; i++) await delay(10)
    assert.equal((await get(guest)).used,4096)
    input.end()
    await closed
    assert.deepEqual(await readdir(dir),[])
    await assert.rejects(fetch(guest))
    partial.destroy()
})

test('Cancelled sends and saves have one completion each and leave no partial files', async t => {
    const {root,dir,start,command,send,messages,closed,output} = await setup(t)
    const path = join(root,'source.bin')
    await writeFile(path,Buffer.alloc(1024*1024,44))
    const {url:guest} = await start()
    const first = command('send',{path})
    send('cancel')
    assert.equal((await first).ok,false)
    assert.equal((await command('state')).used,0)
    assert.equal((await command('send',{path})).ok,true)
    const [f] = (await command('state')).files
    output.once('data',line => {
        assert.equal(JSON.parse(line).type,'progress')
        send('cancel')
    })
    const save = command('save',{path:join(root,'copy'),id:f.id})
    assert.equal((await save).ok,false)
    await assert.rejects(readFile(join(root,'copy')),e=>e.code==='ENOENT')
    assert.deepEqual(messages.filter(m=>m.type==='done').map(m=>m.op),['send','send','save'])
    send('close')
    await closed
    assert.deepEqual(await readdir(dir),[])
    await assert.rejects(fetch(guest))
})
