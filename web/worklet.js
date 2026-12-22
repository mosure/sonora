class Piano extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super()
    this.engine = new WebAssembly.Instance(processorOptions.module).exports
    this.chordFrame = 0
    this.port.onmessage = ({ data }) => {
      const e = this.engine
      if (data.samples) {
        for (const { gain, corr, pcm } of data.samples) {
          const ptr = e.pcm_buffer(pcm.byteLength / 4)
          new Int16Array(e.memory.buffer, ptr, pcm.byteLength / 2).set(new Int16Array(pcm))
          e.add_sample(gain, corr)
        }
        this.ptr = e.start_engine(sampleRate)
        this.buffer = new Float32Array(e.memory.buffer, this.ptr, 8192)
        this.port.postMessage('ready')
      } else {
        let delay = data[3]
        // Only computer-key attacks have a fifth field. Count samples from
        // the first attack, even across render quanta. A late arrival plays
        // immediately instead of paying another full window of latency.
        const joinChord = data[4]
        if (joinChord !== undefined) {
          if (joinChord) delay = Math.max(0, this.chordFrame - currentFrame) / sampleRate
          else this.chordFrame = currentFrame + Math.round(delay * sampleRate)
        }
        e.event(data[0], data[1], data[2], delay)
      }
    }
  }
  process(_, outputs) {
    if (!this.buffer) return true
    const [l, r] = outputs[0]
    const e = this.engine
    e.render(l.length)
    if (this.buffer.buffer !== e.memory.buffer) {
      this.buffer = new Float32Array(e.memory.buffer, this.ptr, 8192)
    }
    for (let i = 0; i < l.length; ++i) {
      l[i] = this.buffer[2*i]
      r[i] = this.buffer[2*i+1]
    }
    return true
  }
}
registerProcessor('sonora', Piano)
