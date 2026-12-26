// Only build and test code reads translation files from disk. The runtime
// carries a small subset of static labels with the LAN page.
import { readFileSync } from 'node:fs'

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8')
const guest = read('./lan.html') + read('./lan-server.mjs')
export const guestCopy = Object.fromEntries(read('../locales/ui.tsv').split(/\r?\n/)
    .filter(line => line && !line.startsWith('#')).map(line => line.split('\t'))
    .filter(([key]) => guest.includes(key)).map(([key,...translations]) => [key, translations]))

export function buildGuest() {
    return read('./lan.html')
        .replace('<!--brand-->', () => read('../assets/plugins/transfer.svg'))
        .replace('/*guest-copy*/{}', () => JSON.stringify(guestCopy).replaceAll('<','\\u003c'))
}
