import init, {
  Port, port_kind, receive, import_score, notice, computer_key, release_computer_keys
} from './piano.js'

const info = {
  midi: 'Connect MIDI', connected: false, pad_output: false, surface: 'Performance', output: 'Browser default',
  audio: 'Preparing samples', active: false
}
const canvas = document.getElementById('piano')
const file = document.getElementById('file')
const load = document.getElementById('loading')
const storageKey = 'sonora.v1'
function startupFailure(message) {
  load.querySelector('span').textContent = message
  if (!load.isConnected) document.body.append(load)
}
const graphicsError = 'WebGL 2 is unavailable. Enable hardware acceleration or try another browser.'
function supportsGraphics() {
  const probe = document.createElement('canvas').getContext('webgl2')
  if (!probe) return false
  probe.getExtension('WEBGL_lose_context')?.loseContext()
  return true
}
const graphics = supportsGraphics()
let graphicsLost = false
canvas.addEventListener('webglcontextcreationerror', () => {
  graphicsLost = true
  startupFailure(graphicsError)
})
canvas.addEventListener('webglcontextlost', () => {
  graphicsLost = true
  startupFailure('The graphics connection was lost. Reload this page to restart the piano.')
})
let context, synth, scope, ready = false, sink = 0
const waiting = []
async function audioModule() {
  const response = await fetch('./piano_engine.wasm')
  if (!response.ok) throw new Error('Missing audio engine')
  return WebAssembly.compile(await response.arrayBuffer())
}
const samples = graphics && audioModule().then(module =>
  new Promise((resolve) => {
    const worker = new Worker('./decode.js')
    const done = (samples, error) => {
      worker.terminate()
      info.audio = error ? 'String model · Sample bank unavailable' : 'Press a key to enable audio'
      resolve({ module, samples, modelOnly: !!error })
    }
    worker.onmessage = ({ data }) => done(data.samples || [], data.error)
    worker.onerror = () => done([], 'Worker unavailable')
    worker.postMessage(module)
  })
).catch(error => {
  console.error(error)
  info.audio = 'Audio engine could not load. Reload to try again.'
  return null
})
async function startAudio() {
  if (!graphics || graphicsLost) return
  if (context) {
    if (context.state !== 'running') await context.resume()
    return
  }
  try {
    context = new AudioContext({ latencyHint: 'interactive' })
    await context.resume()
    const [bank] =
      await Promise.all([samples, context.audioWorklet.addModule('./worklet.js')])
    if (!bank) return
    const { module, samples: decoded, modelOnly } = bank
    synth = new AudioWorkletNode(context, 'sonora', {
      numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2],
      processorOptions: { module }
    })
    synth.onprocessorerror = () => { info.active = false; info.audio = 'Audio processor stopped' }
    synth.port.onmessage = ({ data }) => {
      if (data !== 'ready') return
      scope = context.createAnalyser()
      scope.fftSize = 2048
      synth.connect(scope).connect(context.destination)
      for (const e of waiting) synth.port.postMessage(e)
      waiting.length = 0
      ready = info.active = true
      info.audio = (modelOnly ? 'String model' : 'Web Audio') + '  ·  ' + context.sampleRate + ' Hz  ·  Stereo'
    }
    synth.port.postMessage({ samples: decoded }, decoded.map(s => s.pcm))
  } catch (error) {
    console.error(error)
    info.audio = 'Audio unavailable · Use HTTPS or localhost'
  }
}
for (const event of ['pointerdown', 'keydown', 'touchstart']) {
  window.addEventListener(event, startAudio, { passive: true, capture: true })
}

// Get physical keys to the worklet before winit's next animation frame.
// Always accept releases, even if focus or modifiers changed while held.
function playKey(e) {
  const down = e.type === 'keydown'
  if (down && (e.repeat || e.ctrlKey || e.metaKey || e.altKey || e.isComposing ||
    (e.target !== canvas && e.target !== document.body))) return
  const age = e.timeStamp ? Math.max(0, performance.now() - e.timeStamp) : 0
  if (computer_key(e.code, down, e.shiftKey, age)) {
    e.preventDefault()
    e.stopPropagation()
  }
}

let access, surface, colors
const off = Symbol('MIDI off')
let selectedInput = null, activeInputs = '', topology = ''
// Web MIDI also reports opening or closing a port as a state change. Only
// reconnect if a device changed, otherwise entering DAW mode can recurse.
function devices() {
  return [...access.inputs.values(), ...access.outputs.values()]
    .map(p => [p.type, p.id, p.state].join('/')).sort().join('|')
}
function lightPads(data) {
  if (surface?.state !== 'connected') return
  for (let i = 0; i < data.length; i += 3) {
    if (data[i+2] !== colors?.[i+2]) surface.send(data.slice(i,i+3))
  }
  colors = data.slice()
}
function disconnect() {
  if (surface?.state === 'connected') {
    if (colors) {
      for (let i = 0; i < colors.length; i += 3) surface.send([colors[i],colors[i+1],0])
    }
    if (info.surface.startsWith('Daw')) surface.send([0x9f,12,0])
  }
  colors = surface = undefined
  activeInputs = ''
  info.pad_output = false
  info.surface = 'Performance'
  if (access) for (const p of access.inputs.values()) p.onmidimessage = null
}
function connectMidi(dir, hotplug = false) {
  topology = devices()
  const ports = Array.from(access.inputs.values()).filter(p => p.state === 'connected')
  const options = [null, ...ports.map(p => p.id), off]
  const position = options.indexOf(selectedInput)
  if (hotplug) {
    if (position === -1) selectedInput = off
  } else {
    selectedInput = dir ? options[(position + dir + options.length) % options.length] : null
  }
  let selected = ports.filter(p => p.id === selectedInput)
  if (selectedInput === null) {
    const launchkeys = ports.filter(p => /launchkey/i.test(p.name))
    selected = launchkeys.length ? launchkeys : ports.filter(p => !/through|thru|pipewire/i.test(p.name))
  }
  // Device IDs are stable across enumeration order changes. Avoid switching a
  // manual selection to a different keyboard when a driver appears or leaves.
  const ids = selected.map(p => p.id).sort().join('|')
  if (hotplug && activeInputs && ids !== activeInputs) {
    receive(new Uint8Array([0xb0,123,0]), Port.Performance, 0)
  }
  if (hotplug && ids === activeInputs && surface?.state === 'connected'
      && access.outputs.has(surface.id)) return
  disconnect()
  activeInputs = ids
  for (const p of selected) {
    const kind = port_kind(p.name || '')
    p.onmidimessage = e => receive(e.data, kind, e.timeStamp ? performance.now() - e.timeStamp : 0)
    if (kind !== Port.Performance && !surface) {
      info.surface = Port[kind]
      surface = Array.from(access.outputs.values())
        .find(q => q.state === 'connected' && port_kind(q.name || '') === kind)
      if (surface && info.surface.startsWith('Daw')) surface.send([0x9f,12,127])
      info.pad_output = !!surface
    }
  }
  info.connected = selected.length > 0
  info.midi = selectedInput === off ? 'MIDI off' :
    (selectedInput === null ? 'Auto · ' : '') + (selected[0]?.name || 'No MIDI device')
  info.revision = (info.revision || 0) + 1
}

async function changeMidi(dir) {
  if (!navigator.requestMIDIAccess) {
    info.midi = 'Web MIDI unavailable'
    notice('Web MIDI needs a compatible browser on HTTPS or localhost')
    return
  }
  try {
    if (!access) {
      access = await navigator.requestMIDIAccess({ sysex: false })
      access.onstatechange = () => {
        if (devices() !== topology) connectMidi(0, true)
      }
      dir = 0
    }
    connectMidi(dir)
  } catch (error) {
    const blocked = error.name === 'NotAllowedError' || error.name === 'SecurityError'
    info.connected = false
    info.midi = blocked ? 'MIDI permission denied' : 'MIDI unavailable'
    notice(blocked ? 'Allow MIDI in your browser’s site permissions' : 'Check your MIDI driver and reconnect the keyboard')
  }
}
async function changeOutput(dir) {
  await startAudio()
  if (!context?.setSinkId || !navigator.mediaDevices) {
    notice('Use your system audio settings to change output')
    return
  }
  try {
    const choices = (await navigator.mediaDevices.enumerateDevices())
      .filter(p => p.kind === 'audiooutput' && p.deviceId && p.deviceId !== 'default')
    if (!choices.length && dir) {
      if (navigator.mediaDevices.selectAudioOutput) {
        const choice = await navigator.mediaDevices.selectAudioOutput()
        await context.setSinkId(choice.deviceId)
        info.output = choice.label || 'Selected output'
      } else {
        notice('Your browser exposes only its default output')
      }
      return
    }
    sink = dir ? (sink + dir + choices.length + 1) % (choices.length + 1) : 0
    await context.setSinkId(sink ? choices[sink-1].deviceId : '')
    info.output = sink ? choices[sink-1].label || 'Output ' + sink : 'Browser default'
  } catch { notice('Audio output selection was unavailable') }
}
async function readFile(f) {
  if (!f) return
  if (f.size > 8*1024*1024) return notice('Score exceeds 8 MiB')
  import_score(f.name, new Uint8Array(await f.arrayBuffer()))
  file.value = ''
  canvas.focus()
}
file.onchange = () => readFile(file.files[0])
window.addEventListener('dragover', e => e.preventDefault())
window.addEventListener('drop', e => { e.preventDefault(); readFile(e.dataTransfer.files[0]) })
window.addEventListener('pagehide', disconnect)
window.addEventListener('pageshow', e => { if (e.persisted && access) connectMidi(0, true) })
const trace = new Float32Array(2048)
globalThis.sonora = {
  send(...msg) {
    if (ready) synth.port.postMessage(msg)
    else if (waiting.length < 2048) waiting.push(msg)
  },
  status() {
    if (load.isConnected && !graphicsLost && graphics) load.remove()
    return JSON.stringify(info)
  },
  scope(out) {
    if (!scope) return false
    scope.getFloatTimeDomainData(trace)
    for (let i = 0; i < out.length; ++i) out[i] = trace[i*4]
    return true
  },
  changeOutput, changeMidi, lightPads,
  openFile() { file.click() },
  downloadSongbook() {
    const link = document.createElement('a')
    link.href = './sonora-songbook.pdf'
    link.download = 'sonora-songbook.pdf'
    link.click()
  },
  readStore() { try { return localStorage.getItem(storageKey) } catch { return null } },
  saveStore(v) { try { localStorage.setItem(storageKey, v); return true } catch { return false } }
}
if (graphics) {
  init().then(() => {
    window.addEventListener('keydown', playKey, true)
    window.addEventListener('keyup', playKey, true)
    window.addEventListener('blur', release_computer_keys)
    window.addEventListener('pagehide', release_computer_keys)
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) release_computer_keys()
    })
    canvas.focus()
  }).catch(error => {
    startupFailure('Could not load Sonora. Check that all app files are available, then reload.')
    console.error(error)
  })
} else {
  startupFailure(graphicsError)
}
