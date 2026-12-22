// With a local dist/ server running, use "node tests/web-smoke.cjs [URL]".
// Chromium's real AudioWorklet runs the Rust engine. Simulated Web MIDI
// keeps this test independent of USB devices or microphone permissions.
const assert = require('node:assert/strict')
const { chromium } = require('playwright')
const fs = require('node:fs')
const path = require('node:path')

async function main() {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader'],
  })
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, hasTouch: true })
    const errors = []
    page.on('pageerror', e => { errors.push(e.message); console.error(e.message) })
    await page.addInitScript(() => {
      const keyboard = { id: 'keys', name: 'Launchkey 61 MK2', state: 'connected', type: 'input' }
      const controls = { ...keyboard, id: 'pads', name: keyboard.name + ' InControl' }
      const output = { ...controls, type: 'output', send(bytes) { window.leds.push(Array.from(bytes)) } }
      window.leds = []
      window.play = (...bytes) => keyboard.onmidimessage({ data: new Uint8Array(bytes) })
      window.usb = {
        inputs: new Map([['keys', keyboard], ['pads', controls]]), outputs: new Map([['pads', output]])
      }
      Object.defineProperty(navigator, 'requestMIDIAccess', { value: async () => window.usb })
    })
    const click = async (x, y) => {
      await page.mouse.click(x, y)
      await page.waitForTimeout(650)
    }
    const start = async () => {
      await page.waitForSelector('#loading', { state: 'detached', timeout: 45000 })
      await page.waitForTimeout(1250)
    }
    await page.goto(process.argv[2] || 'http://localhost:8080/')
    await start()
    await click(1098, 41) // Audio & MIDI
    await click(567, 562) // Connect MIDI
    await page.waitForFunction(() => {
      const state = JSON.parse(sonora.status())
      return state.active && state.connected && state.pad_output && window.leds.length === 16
    })
    assert.deepEqual(await page.evaluate(() => leds[0]), [0x9f, 40, 9])
    await page.keyboard.press('Escape')
    await page.waitForTimeout(450)
    await page.evaluate(() => { play(0x90, 48, 100); play(0x90, 64, 97) })
    await page.waitForFunction(() => {
      const wave = new Float32Array(512)
      return sonora.scope(wave) && wave.some(x => Math.abs(x) > 0.003)
    })
    await page.evaluate(() => {
      play(0x80, 48, 0)
      play(0x80, 64, 0)
      play(0x99, 41, 120)
      play(0xb0, 21, 91)
      play(0xb0, 113, 127)
    })
    await page.waitForFunction(() => leds.some(([, k, v]) => k === 44 && v === 45))
    await page.waitForFunction(() => {
      const s = JSON.parse(localStorage.getItem('sonora.v1'))
      return s?.preset === 1 && Math.abs(s.params[0] - 91/127) < 0.001
    })
    console.log('Web MIDI, feedback, stereo AudioWorklet and parameter persistence passed')

    const devices = await page.evaluate(async () => {
      const status = () => JSON.parse(sonora.status()).midi
      const other = { id: 'other', name: 'Other', type: 'input', state: 'connected' }
      const before = leds.length
      usb.inputs.set(other.id, other)
      usb.onstatechange()
      const extraLeds = leds.length - before
      await sonora.changeMidi(1)
      const selected = status()
      usb.inputs = new Map([[other.id, other], ...usb.inputs])
      usb.onstatechange()
      const restored = status()
      usb.inputs.get('keys').state = 'disconnected'
      usb.onstatechange()
      const off = status()
      usb.inputs.get('keys').state = 'connected'
      usb.onstatechange()
      const stillOff = status()
      await sonora.changeMidi(0)
      return [extraLeds, selected, restored, off, stillOff, status()]
    })
    assert.deepEqual(devices, [0, 'Launchkey 61 MK2', 'Launchkey 61 MK2', 'MIDI off', 'MIDI off', 'Auto · Launchkey 61 MK2'])
    console.log('Manual MIDI selection, disconnect and refresh passed')

    for (const [version, fader, level] of [[3, 53, 89], [4, 5, 52]]) {
      await page.evaluate(({ version, fader, level }) => {
        const name = 'Launchkey 61 MK' + version + ' DAW'
        const surface = usb.inputs.get('pads')
        const out = usb.outputs.get('pads')
        surface.name = out.name = name
        window.leds = []
        return sonora.changeMidi(0).then(() => {
          surface.onmidimessage({ data: new Uint8Array([0xbf, fader, level]) })
        })
      }, { version, fader, level })
      await page.waitForFunction(({ version, level }) => {
        const saved = JSON.parse(localStorage.getItem('sonora.v1'))
        const status = JSON.parse(sonora.status())
        return status.surface === 'DawMk' + version &&
          Math.abs(saved.params[8] - level/127) < 0.001 &&
          leds.some(([s,k,v]) => s === 0x9f && k === 12 && v === 127) &&
          leds.some(([s,k,v]) => s === 0x90 && k === 97 && v === 9)
      }, { version, level })
      await page.evaluate(() => sonora.changeMidi(1))
      assert.deepEqual(await page.evaluate(() => leds.at(-1)), [0x9f,12,0])
      console.log('MK' + version + ' DAW entry, faders, session pad lights and exit passed')
    }

    const data = fs.readFileSync(path.join(__dirname, '..', 'scores', '02-paper-boats.musicxml'), 'utf8')
      .replace('Paper Boats', 'A local test score')
    await click(648, 40)
    const [picker] = await Promise.all([page.waitForEvent('filechooser', {timeout: 10000}), click(1309, 150)])
    await picker.setFiles({ name: 'test.musicxml', mimeType: 'application/xml', buffer: Buffer.from(data) })
    await page.waitForFunction(() => {
      const s = JSON.parse(localStorage.getItem('sonora.v1'))
      return s?.original_count === 16 && s.last === s.original_count && s.scores[0].title === 'A local test score'
    })
    console.log('Local MusicXML file chooser passed')
    await page.reload()
    await start()
    await page.setViewportSize({ width: 390, height: 844 })
    await page.waitForTimeout(750)
    await page.touchscreen.tap(191, 23) // Library
    await page.waitForTimeout(750)
    await page.touchscreen.tap(102, 146) // Beginner
    await page.waitForTimeout(750)
    await page.touchscreen.tap(200, 329)
    await page.waitForFunction(() => {
      const s = JSON.parse(localStorage.getItem('sonora.v1'))
      return s?.last < s?.original_count && s.preset === 1 && s.scores.length === 1
    })
    console.log('Restored library and phone touch navigation passed')
    const tap = async (x, y) => {
      await page.touchscreen.tap(x, y)
      await page.waitForTimeout(650)
    }
    await tap(191, 23)
    await tap(317, 146) // My scores
    await tap(361, 224)
    await tap(102, 474) // Cancel
    const saved = () => page.evaluate(() => JSON.parse(localStorage.getItem('sonora.v1')))
    assert.equal((await saved()).scores.length, 1)
    await tap(361, 224)
    await tap(282, 474) // Remove
    await page.waitForFunction(() => JSON.parse(localStorage.getItem('sonora.v1')).scores.length === 0)
    await page.reload()
    await start()
    assert.equal((await saved()).scores.length, 0)
    assert.deepEqual(errors, [])
    console.log('Import removal, cancellation and reload passed')
  } finally {
    await browser.close()
  }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
