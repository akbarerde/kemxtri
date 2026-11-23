/**
 * The launch screen's sound, synthesized with the Web Audio API (no audio
 * files): a soft whoosh while the mark becomes the logo, then a two-note
 * chime with the shine. Times are seconds from the call.
 */
const VOLUME = 0.2

export function playLaunchSound(whooshAt: number, chimeAt: number) {
  let ctx: AudioContext
  try {
    ctx = new AudioContext()
  } catch {
    return // No audio output: stay silent.
  }
  const master = ctx.createGain()
  master.gain.value = VOLUME
  master.connect(ctx.destination)
  const start = ctx.currentTime

  // Whoosh: band-passed noise whose pitch rises as the wordmark unfolds.
  const length = 0.8
  const noise = ctx.createBuffer(
    1,
    Math.ceil(ctx.sampleRate * length),
    ctx.sampleRate
  )
  const samples = noise.getChannelData(0)
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1
  const source = ctx.createBufferSource()
  source.buffer = noise
  const band = ctx.createBiquadFilter()
  band.type = "bandpass"
  band.Q.value = 0.9
  const whoosh = ctx.createGain()
  const w0 = start + whooshAt
  band.frequency.setValueAtTime(350, w0)
  band.frequency.exponentialRampToValueAtTime(2600, w0 + length)
  whoosh.gain.setValueAtTime(0.0001, w0)
  whoosh.gain.exponentialRampToValueAtTime(0.6, w0 + length * 0.4)
  whoosh.gain.exponentialRampToValueAtTime(0.0001, w0 + length)
  source.connect(band).connect(whoosh).connect(master)
  source.start(w0)
  source.stop(w0 + length)

  // Chime: E6 then B6, each a sine with a quick attack and a long tail.
  const notes: Array<[number, number]> = [
    [1318.51, 0],
    [1975.53, 0.09],
  ]
  for (const [frequency, delay] of notes) {
    const t = start + chimeAt + delay
    const tone = ctx.createOscillator()
    tone.type = "sine"
    tone.frequency.value = frequency
    const envelope = ctx.createGain()
    envelope.gain.setValueAtTime(0.0001, t)
    envelope.gain.exponentialRampToValueAtTime(0.5, t + 0.015)
    envelope.gain.exponentialRampToValueAtTime(0.0001, t + 1.4)
    tone.connect(envelope).connect(master)
    tone.start(t)
    tone.stop(t + 1.5)
  }

  const end = (chimeAt + 1.6) * 1000
  setTimeout(() => void ctx.close().catch(() => {}), end)
}
