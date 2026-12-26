// Only the launcher pipe controls a session. The browser is guest-only.
import { startTransfer } from './lan-server.mjs'
import page from './lan.html'
import icon from '../assets/plugins/transfer.svg'

const html = page.replace('<!--brand-->', icon)
startTransfer({html}).closed.then(
    () => { process.exitCode = 0 },
    () => { process.exitCode = 1 }
)
