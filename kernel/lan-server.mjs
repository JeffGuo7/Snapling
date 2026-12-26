// The launcher owns the private pipe. The only HTTP client is a guest.
import { randomBytes } from 'node:crypto'
import { createReadStream, createWriteStream } from 'node:fs'
import { mkdtemp, rm, open, lstat } from 'node:fs/promises'
import { createServer } from 'node:http'
import { isIPv4 } from 'node:net'
import { networkInterfaces, tmpdir } from 'node:os'
import { join, basename, isAbsolute } from 'node:path'
import { createInterface } from 'node:readline'
import qrcode from 'qrcode-generator'
import { pipeline } from 'node:stream/promises'

const token = () => randomBytes(18).toString('base64url')
const LIMIT = 512 * 1024 * 1024
const TOTAL = 2 * LIMIT
const COUNT = 64
const LOOPBACK = '127.0.0.1'
const privateIP = ip => isIPv4(ip) && /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(ip)
const ipv4 = ip => ip.split('.').reduce((v,n) => (v << 8) | +n, 0)

function networks(test) {
    if (test) return [{name:'Loopback', ip:LOOPBACK, mask:'255.0.0.0'}]
    const list = []
    for (const [name, rows] of Object.entries(networkInterfaces())) {
        for (const {internal, address:ip, netmask:mask} of rows || []) {
            if (!internal && privateIP(ip) && isIPv4(mask) && ipv4(mask) !== 0) {
                list.push({name, ip, mask})
            }
        }
    }
    const virtual = n => /virtual|docker|wsl|vmware|vEthernet|tun|vpn|box|tailscale/i.test(n.name)
    return list.sort((a,b) => Number(virtual(a)) - Number(virtual(b)))
}

function sameNetwork(ip, net) {
    return (net.ip === LOOPBACK ? ip === LOOPBACK : privateIP(ip)) &&
        ((ipv4(ip) ^ ipv4(net.ip)) & ipv4(net.mask)) === 0
}

function filename(raw) {
    const clean = (raw || '').replace(/[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069<>:"/\\|?*]/g, '_')
        .trim().replace(/[. ]+$/, '')
    if (!clean || Buffer.byteLength(clean) > 255) return null
    return /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(clean) ? '_' + clean : clean
}
function disposition(name) {
    const encoded = encodeURIComponent(name).replace(/['()*]/g, c => '%' + c.charCodeAt(0).toString(16))
    return 'attachment; filename="download"; filename*=UTF-8\'\'' + encoded
}
function send(res, data={}, status=200, type='application/json; charset=utf-8') {
    if (res.destroyed) return
    res.writeHead(status, {'Content-Type':type})
    res.end(typeof data === 'string' ? data : JSON.stringify(data))
}
function fail(res, status, error) {
    if (res.headersSent) return res.destroy()
    res.setHeader('Connection','close')
    send(res, {error}, status)
}

async function listen(ip, handle) {
    const prefix = '/' + token() + '/'
    let authority
    const server = createServer({headersTimeout:10_000, requestTimeout:600_000}, (req,res) => {
        res.setHeader('Cache-Control','no-store')
        res.setHeader('Referrer-Policy','no-referrer')
        res.setHeader('X-Content-Type-Options','nosniff')
        res.setHeader('X-Frame-Options','DENY')
        res.setHeader('Cross-Origin-Resource-Policy','same-origin')
        res.setHeader('Content-Security-Policy', "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
        const {headers, method, url} = req
        if (headers.host !== authority || req.headersDistinct.host?.length !== 1 ||
            !url.startsWith(prefix) ||
            headers.origin !== undefined && headers.origin !== 'http://' + authority ||
            method !== 'GET' && (method !== 'POST' || headers['x-snapling'] !== '1')) {
            return fail(res,403,'链接无效，请重新扫码。')
        }
        const [route, query] = url.slice(prefix.length).split('?',2)
        if (headers['transfer-encoding'] || (route !== 'upload' && Number(headers['content-length'] || 0))) {
            return fail(res,400,'请求格式不正确。')
        }
        handle(req,res,route,new URLSearchParams(query)).catch(() => {
            fail(res,500,'传输中断，请检查可用空间后重试。')
        })
    })
    server.setTimeout(45_000)
    server.maxConnections = 32
    server.on('clientError', (_,socket) => socket.destroy())
    await new Promise((resolve,reject) => {
        server.once('error',reject)
        server.listen({host:ip,port:0,exclusive:true},resolve)
    })
    authority = ip + ':' + server.address().port
    return {
        url:'http://' + authority + prefix,
        close:() => new Promise(resolve => {
            server.close(resolve)
            server.closeAllConnections()
        })
    }
}

class TransferError extends Error {
    constructor(message,status=400) {
        super(message)
        this.status = status
    }
}
function message(e) {
    if (e instanceof TransferError) return e.message
    if (e.code === 'EEXIST') return '已有同名文件，请换个名称。'
    if (e.code === 'ENOENT') return '文件或目录已不存在。'
    if (e.code === 'ENOSPC') return '磁盘空间不足。'
    return '传输失败，请检查文件、可用空间和读写权限。'
}
function qr(url) {
    const code = qrcode(0,'M')
    code.addData(url)
    code.make()
    const n = code.getModuleCount()
    return Array.from({length:n},(_,y) =>
        Array.from({length:n},(_,x) => code.isDark(y,x) ? '1' : '0').join(''))
}
function snapshot(s,host) {
    return {
        active:!!s, expiresAt:s?.expiresAt || 0, used:s?.used || 0,
        limit:LIMIT,totalLimit:TOTAL,maxFiles:COUNT,
        files:s ? [...s.files.values()].map(f => ({id:f.id,name:f.name,size:f.size,mine:f.host === host})) : []
    }
}
async function track(s,job) {
    s.jobs.add(job)
    try { return await job } finally { s.jobs.delete(job) }
}

// File paths and names never cross the transport boundary together. The
// immutable copy in the session directory is addressed only by a random ID.
async function upload(s, name, size, copy, host) {
    if (!name) throw new TransferError('文件名为空或过长。')
    if (!Number.isSafeInteger(size) || size < 0) throw new TransferError('缺少文件大小。',411)
    if (size > LIMIT) throw new TransferError('单个文件不能超过 512 MiB。',413)
    if (size + s.used > TOTAL || s.files.size + s.uploading >= COUNT) {
        throw new TransferError('共享空间已满，请让电脑端先移除部分文件。',413)
    }
    const id = token()
    const path = join(s.dir,id)
    // Reserve before awaiting so concurrent transfers cannot overrun the quota.
    s.used += size
    s.uploading++
    try {
        const out = createWriteStream(path,{flags:'wx',mode:0o600})
        await copy(out)
        if (out.bytesWritten !== size || s.abort.signal.aborted) {
            throw new TransferError('传输未完成，请重新发送。',409)
        }
        s.files.set(id,{id,name,size,host,path,readers:0})
    } finally {
        s.uploading--
        if (!s.files.has(id)) {
            await rm(path,{force:true})
            s.used -= size
        }
    }
}

function sharedFile(s,id) {
    const f = s.files.get(id)
    if (!f || f.removing) throw new TransferError('文件已移除。',404)
    return f
}
async function remove(s,id) {
    const f = sharedFile(s,id)
    if (f.readers) throw new TransferError('文件正在下载，请稍后再移除。',409)
    f.removing = true
    try {
        await rm(f.path,{force:true})
        s.files.delete(id)
        s.used -= f.size
    } finally { f.removing = false }
}
async function download(s,id,res) {
    const f = sharedFile(s,id)
    f.readers++
    try {
        res.writeHead(200,{'Content-Type':'application/octet-stream','Content-Length':f.size,
            'Content-Disposition':disposition(f.name)})
        await pipeline(createReadStream(f.path),res,{signal:s.abort.signal})
    } finally { f.readers-- }
}

// Only commands from stdin can select a source or destination. Never choose
// the destination from the guest-supplied name or overwrite an existing file.
async function localCopy(s,cmd,signal,emit) {
    const {op,path,id} = cmd
    if (typeof path !== 'string' || !isAbsolute(path) || path.includes('\0')) {
        throw new TransferError('请重新选择文件或保存位置。')
    }
    const sendFile = op === 'send'
    const f = sendFile ? {name:filename(basename(path)),path} : sharedFile(s,id)
    if (sendFile) {
        const meta = await lstat(path)
        if (!meta.isFile()) throw new TransferError('请选择普通文件。')
        f.size = meta.size
    }
    signal.throwIfAborted()
    const copy = async out => {
        let last = -1
        // A growing source cannot overflow the reserved size.
        const input = createReadStream(f.path,{end:Math.max(0,f.size-1)})
        await pipeline(input,async function* (parts) {
            let count = 0
            for await (const part of parts) {
                count += part.length
                if (count > f.size) throw new TransferError('文件已变化，请重新发送。')
                const percent = Math.min(99,Math.floor(count * 100 / f.size))
                if (percent !== last) emit({type:'progress',name:f.name,percent})
                last = percent
                yield part
            }
        },out,{signal})
        signal.throwIfAborted()
        if (out.bytesWritten !== f.size) throw new TransferError('文件已变化，请重新发送。')
    }
    if (sendFile) await upload(s,f.name,f.size,copy,true)
    else {
        f.readers++
        try {
            const dest = await open(path,'wx',0o600)
            try {
                await copy(dest.createWriteStream())
            } catch (e) {
                await dest.close()
                await rm(path,{force:true})
                throw e
            }
        } finally { f.readers-- }
    }
    emit({type:'progress',name:f.name,percent:100})
}

export function startTransfer({html, input=process.stdin, output=process.stdout, loopbackForTests=false,
        lifetimeMs=1_800_000, tempRoot=tmpdir()}) {
    const {promise:closed,resolve,reject} = Promise.withResolvers()
    const lines = createInterface({input, crlfDelay:Infinity, terminal:false})
    let active, closing = false, pending = Promise.resolve()
    const serial = action => {
        const next = pending.then(action)
        pending = next.catch(() => {})
        return next
    }
    const emit = data => {
        if (!output.destroyed) output.write(JSON.stringify(data)+'\n')
    }
    const state = () => emit({type:'state',...snapshot(active,true),
        interfaces:networks(loopbackForTests).map(({ip,name}) => ({ip,name})),
        url:active?.site.url || '',qr:active?.qr || []})
    async function stop() {
        const s = active
        if (!s) return
        active = null
        clearTimeout(s.timeout)
        s.abort.abort()
        await Promise.allSettled([s.site.close(), ...s.jobs])
        await rm(s.dir,{recursive:true,force:true,maxRetries:5,retryDelay:100})
    }
    async function start(ip) {
        const net = networks(loopbackForTests).find(n => n.ip === ip)
        if (!net) throw new TransferError('请选择已连接的局域网。')
        if (active || closing) throw new TransferError('请先结束当前共享。')
        const s = {files:new Map(),used:0,uploading:0,jobs:new Set(),abort:new AbortController()}
        s.dir = await mkdtemp(join(tempRoot,'snapling-lan-'))
        try {
            s.site = await listen(ip,async (req,res,route,q) => {
                if (!sameNetwork(req.socket.remoteAddress,net) || active !== s ||
                    closing || s.expiresAt <= Date.now()) return fail(res,403,'请使用同一局域网。')
                const post = req.method === 'POST'
                if (!post && !route) return send(res,html,200,'text/html; charset=utf-8')
                if (!post && route === 'state') return send(res,snapshot(s,false))
                try {
                    if (post && route === 'upload') {
                        await track(s,upload(s,filename(q.get('name')),Number(req.headers['content-length']),
                            out => pipeline(req,out,{signal:s.abort.signal}),false))
                        send(res)
                    } else if (!post && /^file\/[\w-]+$/.test(route)) {
                        await track(s,download(s,route.slice(5),res))
                    } else return fail(res,404,'未找到请求内容。')
                    if (s === active) state()
                } catch (e) {
                    fail(res,e.status || 500,message(e))
                }
            })
            s.qr = qr(s.site.url)
        } catch {
            await s.site?.close()
            await rm(s.dir,{recursive:true,force:true})
            throw new TransferError('无法开启共享，请检查网络连接。')
        }
        active = s
        s.expiresAt = Date.now() + lifetimeMs
        s.timeout = setTimeout(() => {
            if (active === s) dispatch({op:'stop'})
        },lifetimeMs)
    }
    async function transfer(cmd) {
        const s = active
        const {op} = cmd
        const done = (ok,message) => emit({type:'done',op,ok,message})
        if (!s || closing || s.expiresAt <= Date.now()) return done(false,'请先开始共享。')
        if (s.local) return done(false,'请等待当前文件传输完成。')
        s.local = new AbortController()
        const signal = AbortSignal.any([s.local.signal,s.abort.signal])
        try {
            await track(s,localCopy(s,cmd,signal,emit))
            if (active === s) state()
            done(true,op === 'send' ? '文件已发送。' : '文件已保存。')
        } catch (e) {
            done(false,signal.aborted ? '已取消传输。' : message(e))
        } finally { s.local = null }
    }
    function close() {
        if (!closing) {
            closing = true
            lines.close()
            input.destroy()
            serial(stop).then(resolve,reject)
        }
        return closed
    }
    function dispatch(cmd) {
        if (closing) return
        const report = e => emit({type:'error',message:message(e)})
        const op = cmd?.op
        if (op === 'close') return close()
        if (op === 'cancel') return active?.local?.abort()
        if (op === 'save' || op === 'send') return transfer(cmd)
        serial(async () => {
            if (closing) return
            if (op === 'start') await start(cmd.ip)
            else if (op === 'stop') await stop()
            else if (op === 'remove' && active) await remove(active,cmd.id)
            else if (op !== 'state') throw new TransferError('无法执行这项操作。')
            state()
        }).catch(e => {
            report(e)
            state()
        })
    }
    lines.on('line',line => {
        try { dispatch(JSON.parse(line)) }
        catch { emit({type:'error',message:'指令格式错误。'}) }
    })
    lines.on('close',close).on('error',close)
    output.on('error',close)
    state()
    return {close,closed}
}
