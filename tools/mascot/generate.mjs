// node tools/mascot/generate.mjs <temporary Edge profile directory> (Node 22+)
import { spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { crc32, deflateSync } from 'node:zlib'

const edge = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'
const result = spawnSync(edge, [
    '--headless=new', '--disable-gpu', '--disable-background-networking',
    '--no-first-run', '--disable-sync', '--user-data-dir=' + resolve(process.argv[2]),
    '--dump-dom', new URL('tus.html', import.meta.url).href,
], { encoding: 'utf8', windowsHide: true, maxBuffer: 8 << 20 })
if (result.status !== 0) throw result.error ?? Error(result.stderr)
const frames = Array.from(result.stdout.matchAll(/<p>([A-Za-z0-9+/=]+)<\/p>/g),
    match => Buffer.from(match[1], 'base64'))
if (frames.length !== 64) throw Error('Expected 64 frames')

function uint(n) {
    const bytes = Buffer.alloc(4)
    bytes.writeUInt32BE(n)
    return bytes
}

function chunk(type, bytes = Buffer.alloc(0)) {
    const data = Buffer.concat([Buffer.from(type), bytes])
    return Buffer.concat([uint(bytes.length), data, uint(crc32(data))])
}

function sheet(w, h) {
    const header = Buffer.concat([uint(w * 4), uint(h * 4), Buffer.from([8, 6, 0, 0, 0])])
    const stride = w * 16 + 1 // PNG filter byte + four RGBA frames
    const rows = Buffer.alloc(stride * h * 4)
    for (let i = 0; i < 16; i++) {
        const frame = frames.shift()
        if (frame.length !== w * h * 4) throw Error('Wrong frame size')
        // Round to a finer step for alpha so translucent edges stay smooth.
        for (let j = 0; j < frame.length; j++) {
            const step = j % 4 === 3 ? 2 : 4
            frame[j] = Math.min(255, Math.round(frame[j] / step) * step)
        }
        for (let y = 0; y < h; y++) {
            const offset = (Math.floor(i / 4) * h + y) * stride + 1 + i % 4 * w * 4
            frame.copy(rows, offset, y * w * 4, (y + 1) * w * 4)
        }
    }
    return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', header),
        chunk('IDAT', deflateSync(rows, { level: 9 })), chunk('IEND')])
}

const out = new URL('../../assets/mascot/', import.meta.url)
mkdirSync(out, { recursive: true })
for (const dpi of [100, 125, 150, 200]) {
    const png = sheet(56 * dpi / 100, 40 * dpi / 100)
    writeFileSync(new URL('tus-' + dpi + '.png', out), png)
    console.log(dpi, png.length)
}
