// Decode the same Vorbis packets as the native engine, away from both the
// render thread and the real-time audio thread.
onmessage = async ({ data: module }) => {
  try {
    const e = new WebAssembly.Instance(module).exports
    const response = await fetch('./grand.bank')
    if (!response.ok) throw new Error('Missing sample bank')
    const raw = await response.arrayBuffer()
    const bank = new DataView(raw)
    if (bank.getUint32(0) !== 0x53475031) throw new Error('Unknown sample bank')
    const samples = []
    let p = 4
    for (let i = 0; i < 120; ++i) {
      const gain = bank.getFloat32(p, true)
      const corr = bank.getFloat32(p + 4, true)
      const size = bank.getUint32(p + 8, true)
      p += 12
      const ogg = e.prepare_ogg(size)
      new Uint8Array(e.memory.buffer, ogg, size).set(new Uint8Array(raw, p, size))
      p += size
      const frames = e.decode_sample()
      if (!frames) throw new Error('Vorbis decode failed')
      const start = e.pcm_buffer(frames)
      samples.push({ gain, corr, pcm: e.memory.buffer.slice(start, start + frames * 4) })
    }
    postMessage({ samples }, samples.map(s => s.pcm))
  } catch (error) {
    postMessage({ error: error.message })
  }
}
