// Offline pipe test for the actual production bundle and runtime.
// Run after "npm run build". Only this test injects a fake transport.
const assert = require('node:assert/strict')
const path = require('node:path')

const examples = {
    Chinese: ['Simplified Chinese', '文件', '打开', '保存'],
    English: ['US English', 'File', 'Open', 'Save'],
    Japanese: ['Japanese', 'ファイル', '開く', '保存'],
    Korean: ['Korean', '파일', '열기', '저장']
}
const key = 'synthetic-test-only'
const rows = ['File', 'Open', 'Save']
const target = process.env.SNAPLING_PIPE_TEST

if (require.main === module) {
    const {spawn} = require('node:child_process')
    const {once} = require('node:events')
    const dir = path.resolve(process.argv[2] || path.join(__dirname, '../target/pi'))
    const runtime = path.join(dir, process.platform === 'win32' ? 'node.exe' : 'node')
    async function test(provider, model, language, layout) {
        const child = spawn(runtime, ['--no-addons', '--require', __filename, path.join(dir, 'pi.cjs')], {
            windowsHide: true, timeout: 9000,
            env: {SystemRoot: process.env.SystemRoot, SNAPLING_PIPE_TEST:language}
        })
        let stdout = '', stderr = ''
        child.stdout.setEncoding('utf8').on('data', data => { stdout += data })
        child.stderr.setEncoding('utf8').on('data', data => { stderr += data })
        child.stdin.write(JSON.stringify({
            provider, model, key, text: layout ? rows.join('\n') : rows[1],
            task: layout ? 'layout' : undefined, target: language
        }) + '\n')
        const [status] = await once(child, 'close')
        assert.equal(status, 0, stderr)
        const expected = layout ? examples[language].slice(1).join('\n') : examples[language][2]
        assert.deepEqual(JSON.parse(stdout), {result:expected})
    }
    async function run() {
        for (const language of Object.keys(examples)) {
            await test('deepseek', 'deepseek-flash', language, false)
            await test('opencode-go', 'deepseek-v4.1-flash', language, true)
        }
        console.log('8 offline bundle checks passed: text, reordered image rows, four targets')
    }
    run().catch(error => { console.error(error); process.exitCode = 1 })
} else {
    // Loaded before pi.cjs in the child. No request leaves the process.
    const [language, ...translations] = examples[target]
    const version = require('node:fs').readFileSync(path.join(__dirname, '../Cargo.toml'), 'utf8')
        .match(/^version = "([^"]+)"/m)[1]
    globalThis.fetch = async (_url, options) => {
        const {messages} = JSON.parse(options.body)
        const headers = new Headers(options.headers)
        assert.equal(headers.get('user-agent'), 'Snapling/' + version)
        assert.equal(headers.get('authorization'), 'Bearer ' + key)
        assert.equal(options.redirect, 'error')
        assert.ok(messages[0].content.includes(language))
        let content = translations[1]
        if (messages[1].content !== rows[1]) {
            assert.deepEqual(JSON.parse(messages[1].content), rows.map((text, id) => ({id, text})))
            content = JSON.stringify(translations.map((text, id) => ({id, text})).reverse())
        }
        const response = {id:'sample', choices:[{index:0, delta:{content}, finish_reason:'stop'}]}
        return new Response('data: ' + JSON.stringify(response) + '\n\ndata: [DONE]\n\n',
            {headers:{'Content-Type':'text/event-stream'}})
    }
}
