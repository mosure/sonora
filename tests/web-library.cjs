// node tests/web-library.cjs [URL] with Playwright and Chromium installed.
// Observe messages arriving at the actual stereo AudioWorklet. The three
// pieces should be identifiable by their very first left/right entrances.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { chromium } = require('playwright')

async function main() {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader'],
  })
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, hasTouch: true })
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    await page.addInitScript(() => {
      window.sent = []
      // Record the real output of the first audition, even while the UI is
      // blocked. No changes to the engine or the worklet's message handling.
      const add = Worklet.prototype.addModule
      Worklet.prototype.addModule = async function(url) {
        const probe = `
          const registerProcessor = (name, Piano) => globalThis.registerProcessor(name, class extends Piano {
            constructor(options) {
              super(options)
              this.samples = new Float32Array(Math.round(sampleRate * 1.05))
              const original = this.engine
              this.engine = { ...original, event: (kind, ...args) => {
                if (kind === 14 && this.pos === undefined) this.pos = 0
                original.event(kind, ...args)
              } }
            }
            process(inputs, outputs) {
              const running = super.process(inputs, outputs)
              if (this.pos < this.samples.length) {
                const [left, right] = outputs[0]
                for (let i = 0; i < left.length; i++) this.samples[this.pos++] = (left[i]+right[i])*0.5
                if (this.pos >= this.samples.length) {
                  this.port.postMessage({ mono: this.samples, rate: sampleRate })
                }
              }
              return running
            }
          })
        `
        const code = await (await fetch(url)).text()
        const blob = URL.createObjectURL(new Blob([probe, code], { type: 'text/javascript' }))
        try { return await add.call(this, blob) } finally { URL.revokeObjectURL(blob) }
      }
      window.AudioWorkletNode = class extends AudioWorkletNode {
        constructor(...args) {
          super(...args)
          this.port.addEventListener('message', ({data}) => { if (data.mono) window.capture = data })
          const send = this.port.postMessage.bind(this.port)
          this.port.postMessage = (data, ...rest) => {
            if (Array.isArray(data)) sent.push(data)
            if (data[0] === 14 && !window.stalled) {
              window.stalled = true
              setTimeout(() => {
                const until = performance.now() + 1000
                while (performance.now() < until) { /* simulate a long paint */ }
              }, 0)
            }
            return send(data, ...rest)
          }
        }
      }
    })
    const start = async () => {
      await page.waitForSelector('#loading', { state: 'detached', timeout: 45000 })
      await page.waitForTimeout(800)
    }
    const click = async (x, y) => {
      await page.mouse.click(x, y)
      await page.waitForTimeout(600)
    }
    const clear = () => page.evaluate(() => { sent.length = 0 })
    const last = () => page.evaluate(() => JSON.parse(sonora.readStore())?.last || 0)
    const expectMusic = async keys => {
      await page.waitForFunction(n => {
        const wave = new Float32Array(512)
        return sent.filter(([kind,,v]) => kind === 7 && v).length >= n &&
          sent.some(([kind,,v]) => kind === 13 && v) &&
          sonora.scope(wave) && wave.some(x => Math.abs(x) > 0.001)
      }, keys.length, { timeout: 6000 })
      const notes = await page.evaluate(() => sent.filter(([kind,,v]) => kind === 7 && v).map(e => e[1]))
      assert.deepEqual(notes.slice(0,keys.length), keys)
    }
    const stopped = async () => {
      const ending = await page.evaluate(() => sent.filter(e => [7,8,13].includes(e[0])).at(-1))
      assert.equal(ending?.[0], 8, 'expected stop after the final demo or pedal event')
    }
    await page.goto(process.argv[2] || 'http://localhost:8080/')
    await start()

    // Move First Light to bar 9. A preview must leave this position intact.
    await page.keyboard.press('ArrowRight')
    await page.waitForTimeout(500)
    await click(640, 42)
    const [book] = await Promise.all([
      page.waitForEvent('download', { timeout: 10000 }), click(1118, 150),
    ])
    assert.equal(book.suggestedFilename(), 'sonora-songbook.pdf')
    const pdf = fs.readFileSync(path.join(__dirname,'..','output','pdf','sonora-songbook.pdf'))
    assert.ok(fs.readFileSync(await book.path()).equals(pdf))
    console.log('Library download matches the printable songbook')
    for (const [x, y, keys] of [[666,363,[42,73,69]], [1354,363,[43,50,69]], [666,507,[50,57,66]]]) {
      await clear()
      await click(x, y)
      await expectMusic(keys)
      if (keys[0] === 42) {
        await page.waitForFunction(() => window.capture, null, {timeout:6000})
        const gains = await page.evaluate(() => {
          const {mono, rate} = capture
          // Compare the fundamental before and after each written entrance.
          const magnitude = (key, at) => {
            const n = Math.round(0.12*rate)
            const freq = 440 * 2 ** ((key-69)/12)
            let x = 0, y = 0
            for (let j = 0; j < n; j++) {
              const a = 2*Math.PI * j / rate * freq
              const v = mono[j + Math.round(at*rate)] * (1-Math.cos(2*Math.PI*j/n))
              x += Math.cos(a)*v
              y += Math.sin(a)*v
            }
            return Math.hypot(x,y)/n
          }
          return [73,69,66].map((key,i) => {
            const t = (i+1) * 30/144 * 1.25
            return magnitude(key,t+0.015) / Math.max(0.0001, magnitude(key,t-0.14))
          })
        })
        console.log('C#5, A4, F#4 onset gains during a one-second main-thread stall', gains)
        assert.ok(gains.every(x => x > 2))
      }
      assert.equal(await last(), 0)
      await click(x, y)
      await stopped()
    }
    // The selected study is Easy. Keyboard Play under Beginner must start
    // the first visible card (Paper Boats), leaving First Light untouched.
    await click(219,252)
    await clear()
    await page.keyboard.press('Enter')
    await expectMusic([60,64,67])
    await page.keyboard.press('Enter')
    await page.waitForTimeout(550)
    await stopped()
    await click(97,252)
    // The Old Pier moves from row four on desktop to the next page on
    // a phone. Its stop button must remain visible across the transition.
    await clear()
    await click(666,797)
    await expectMusic([50,53,57])
    await page.setViewportSize({width:390, height:844})
    await page.waitForTimeout(750)
    await page.touchscreen.tap(348,225)
    await page.waitForTimeout(550)
    await stopped()
    assert.equal(await last(), 0)
    await page.setViewportSize({width:1440, height:900})
    await page.waitForTimeout(750)
    console.log('Play follows the filter and the active card stays visible on resize')

    await click(666,363)
    await click(501,42)
    await stopped()
    await clear()
    await page.keyboard.press('Enter')
    await expectMusic([45,67])
    await page.keyboard.press('ArrowUp')
    await page.waitForFunction(() => sent.some(([kind]) => kind === 15), null, { timeout: 4000 })
    await page.keyboard.press('Enter')
    await page.waitForTimeout(400)
    await stopped()
    console.log('Three featured works, stop on navigation, unchanged practice position and tempo edit passed')

    // Practice, reload and replay an original whose index used to denote
    // the first imported score. Also exercise the narrow preview hit boxes.
    await click(640,42)
    await click(315,362)
    await page.waitForFunction(() => JSON.parse(sonora.readStore())?.last === 8)
    await page.reload()
    await start()
    await page.setViewportSize({width:390, height:844})
    await page.waitForTimeout(750)
    // The phrase menu should lead directly to the octave reprise in bar 63.
    await page.touchscreen.tap(177,109)
    await page.waitForTimeout(750)
    await clear()
    await page.touchscreen.tap(346,568)
    await expectMusic([42,54,73,78,85])
    const chord = await page.evaluate(() =>
      sent.filter(([kind,,v]) => kind===7 && v).slice(0,5).map(e=>e[3]))
    assert.deepEqual(chord, [0,0,0,0,0])
    console.log('Phone jump to bar 63 and five-note chord passed')
    // Switch to studying the same passage, then tap the highlighted notes.
    // The last one is C#6, just beyond the former four-octave touch range.
    await page.touchscreen.tap(177,109)
    await page.waitForTimeout(650)
    await page.touchscreen.tap(152,568)
    await page.waitForTimeout(650)
    await stopped()
    await clear()
    for (const x of [60,145,279,316,365]) {
      await page.touchscreen.tap(x,748)
      await page.waitForTimeout(310)
    }
    const fingers = await page.evaluate(() =>
      sent.filter(([kind,,v]) => kind===1 && v).map(e => e[1]))
    assert.deepEqual(fingers, [42,54,73,78,85])
    console.log('Every target in the wide chord is playable from the phone keyboard')
    await page.touchscreen.tap(191,23)
    await page.waitForTimeout(750)
    await clear()
    await page.touchscreen.tap(348,328)
    await expectMusic([43,50,69])
    assert.equal(await last(), 8)
    await page.touchscreen.tap(348,328)
    await page.waitForTimeout(550)
    await stopped()
    assert.deepEqual(errors, [])
    console.log('New original selection, reload and phone audition passed')
  } finally {
    await browser.close()
  }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
