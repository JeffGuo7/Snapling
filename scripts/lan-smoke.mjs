// This script is never included in shipped binaries. Loopback is hard-coded.
import { startTransfer } from '../kernel/lan-server.mjs'
import { buildGuest } from '../kernel/guest.mjs'

await startTransfer({html:buildGuest(), loopbackForTests:true}).closed
