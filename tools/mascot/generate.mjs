// node tools/mascot/generate.mjs (Node 22+ and local Edge)
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const edge = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'
const profile = mkdtempSync(join(tmpdir(), 'tus-'))
const out = new URL('../../assets/mascot/', import.meta.url)
try {
    const result = spawnSync(edge, [
        '--headless=new', '--disable-gpu', '--disable-background-networking',
        '--no-first-run', '--disable-sync', '--user-data-dir=' + profile,
        '--host-resolver-rules=MAP * ~NOTFOUND', '--force-device-scale-factor=1',
        '--dump-dom', new URL('tus.html', import.meta.url).href,
    ], { encoding: 'utf8', windowsHide: true, maxBuffer: 8 << 20 })
    if (result.status !== 0) throw result.error ?? Error(result.stderr)
    const sheets = new Map()
    for (const [, name, data] of result.stdout.matchAll(/<p data-key="((?:lcd|govde)-(?:100|125|150|200))">([^<]+)<\/p>/g)) {
        sheets.set(name, Buffer.from(data, 'base64'))
    }
    if (sheets.size !== 8) throw Error('Expected eight atlases')
    const total = [...sheets.values()].reduce((sum, png) => sum + png.length, 0)
    if (total > 400000) throw Error('Atlas budget exceeded: ' + total)
    mkdirSync(out, { recursive: true })
    for (const [name, png] of sheets) writeFileSync(new URL(name + '.png', out), png)
    console.log(total, 'bytes')
} finally {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 })
}
