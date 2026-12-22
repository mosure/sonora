// node tests/web-chords.cjs [URL] with Playwright and Chromium installed.
const assert = require('node:assert/strict')
const { setTimeout: wait } = require('node:timers/promises')
const { chromium } = require('playwright')

// Observe the frame passed to the real WASM synth. Keep the probe out of
// production and leave the worklet's message handling and rendering intact.
function instrumentAudio() {
  window.notes = []
  window.AudioWorkletNode = class extends AudioWorkletNode {
    constructor(...args) {
      super(...args)
      this.port.addEventListener('message', ({ data }) => {
        if (data.note) notes.push(data.note)
      })
    }
  }
  const add = Worklet.prototype.addModule
  Worklet.prototype.addModule = async function(url) {
    const probe = `
      const registerProcessor = (name, Piano) => globalThis.registerProcessor(name, class extends Piano {
        constructor(options) {
          super(options)
          const original = this.engine
          this.engine = { ...original, event: (kind, key, value, delay) => {
            original.event(kind, key, value, delay)
            if (kind === 1) {
              const frame = currentFrame + Math.round(delay * sampleRate)
              this.port.postMessage({ note: { key, value, frame, currentFrame, sampleRate } })
            }
          } }
        }
      })
    `
    const code = await (await fetch(url)).text()
    const blob = URL.createObjectURL(new Blob([probe, code], { type: 'text/javascript' }))
    try { return await add.call(this, blob) } finally { URL.revokeObjectURL(blob) }
  }
}

async function main() {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader'],
  })
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
    const errors = []
    page.on('pageerror', e => { errors.push(e.message); console.error(e.message) })
    await page.addInitScript(instrumentAudio)
    await page.goto(process.argv[2] || 'http://localhost:8080/')
    await page.waitForSelector('#loading', { state: 'detached', timeout: 45000 })
    await page.waitForTimeout(500)
    // The first key must unlock audio and survive sample-bank startup.
    await page.keyboard.down('z')
    await page.waitForFunction(() => {
      const wave = new Float32Array(512)
      return notes.length && sonora.scope(wave) && wave.some(x => Math.abs(x) > 0.003)
    })
    await page.keyboard.up('z')
    await page.waitForFunction(() => notes.length >= 2)
    assert.deepEqual(await page.evaluate(() => notes.splice(0).map(n => [n.key, n.value])), [[48, 82], [48, 0]])

    // Issue each key independently of rendering and of previous key handlers.
    const cdp = await page.context().newCDPSession(page)
    const keys = ['a', 'd', 'g', 'k']
    const play = async down => {
      const start = Date.now() - 10
      await Promise.all(keys.map(async (key, i) => {
        if (down) await wait(2 * i)
        await cdp.send('Input.dispatchKeyEvent', {
          type: down ? 'rawKeyDown' : 'keyUp', key, code: 'Key' + key.toUpperCase(),
          windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0), timestamp: (start + 2 * i) / 1000
        })
      }))
    }
    const spreads = []
    for (let i = 0; i < 8; ++i) {
      await play(true)
      await wait(90)
      await play(false)
      await page.waitForFunction(() => notes.length >= 8)
      const received = await page.evaluate(() => notes.splice(0))
      const attacks = received.slice(0, 4)
      assert.deepEqual(attacks.map(n => n.key), [60, 64, 67, 72])
      assert.deepEqual(received.map(n => n.value), [82, 82, 82, 82, 0, 0, 0, 0])
      const first = attacks[0]
      assert.equal(first.frame - first.currentFrame, Math.round(first.sampleRate * 0.012))
      for (const n of attacks) {
        // If the host has already rendered the deadline, play immediately.
        assert.equal(n.frame, Math.max(first.frame, n.currentFrame))
      }
      spreads.push(attacks.at(-1).frame - first.frame)
    }
    assert.ok(spreads.includes(0), 'no chord landed on one sample')
    console.log('Four-note chord spreads in samples', spreads)

    // Deliver packets in one task, as after a busy frame. Verify synchronous
    // dispatch, a fixed (non-sliding) window, and releases on focus loss.
    const events = await page.evaluate(() => {
      const log = []
      const send = sonora.send
      sonora.send = (...msg) => {
        if (msg[0] === 1 || msg[0] === 2) log.push([...msg.slice(0, 3), msg[4] ?? null])
        send(...msg)
      }
      const base = performance.now() - 100
      const key = (ms, code, down = true, options = {}) => {
        const e = new KeyboardEvent(down ? 'keydown' : 'keyup', { bubbles: true, code, ...options })
        Object.defineProperty(e, 'timeStamp', { value: base + ms })
        document.querySelector('#piano').dispatchEvent(e)
      }
      key(0, 'KeyZ')
      key(7, 'KeyD')
      key(8, 'KeyD', true, { repeat: true })
      key(9, 'KeyS', true, { ctrlKey: true })
      key(15, 'KeyG')
      key(16, 'KeyG', false)
      key(17, 'KeyG', true, { shiftKey: true })
      key(18, 'BracketRight')
      key(19, 'KeyZ', false, { altKey: true })
      key(20, 'KeyZ')
      key(21, 'Space')
      window.dispatchEvent(new Event('blur'))
      sonora.send = send
      return log
    })
    assert.deepEqual(events, [
      [1, 48, 82, false], [1, 64, 82, true], [1, 67, 82, false],
      [1, 67, 0, null], [1, 67, 113, false], [1, 48, 0, null],
      [1, 60, 82, true], [2, 0, 1, null],
      [1, 64, 0, null], [1, 67, 0, null], [1, 60, 0, null], [2, 0, 0, null]
    ])
    assert.deepEqual(errors, [])
    console.log('Startup, rolled notes, repeats, modifiers, octave, pedal and blur passed')
  } finally {
    await browser.close()
  }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
