// Only the launcher pipe controls a session. The browser is guest-only.
import { startTransfer } from './lan-server.mjs'
const html = GUEST_PAGE
startTransfer({html}).closed.then(
    () => { process.exitCode = 0 },
    () => { process.exitCode = 1 }
)
