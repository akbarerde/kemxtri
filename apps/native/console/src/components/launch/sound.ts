/**
 * The launch screen's sound, synthesized with the Web Audio API (no audio
 * files): a soft plop when a toy lands, a whoosh when the pile is flung out.
 */
const VOLUME = 0.35
/** At most one plop per this many ms, so a pile never turns into noise. */
const PLOP_GAP_MS = 45

export interface LaunchSound {
  plop: (impact: number, size: number) => void
  whoosh: () => void
  close: () => void
}

const SILENT: LaunchSound = {
  plop: () => {},
  whoosh: () => {},
  close: () => {},
}

export function createLaunchSound(): LaunchSound {
  let ctx: AudioContext
  try {
    ctx = new AudioContext()
  } catch {
    return SILENT // No audio output.
  }
  const master = ctx.createGain()
  master.gain.value = VOLUME
  master.connect(ctx.destination)
  let lastPlop = 0

  const plop = (impact: number, size: number) => {
    const now = performance.now()
    if (now - lastPlop < PLOP_GAP_MS) return
    lastPlop = now
    const t = ctx.currentTime
    // Smaller toys sound higher; a little randomness keeps it lively.
    const pitch = (480 + Math.random() * 220) * (110 / Math.max(60, size))
    const tone = ctx.createOscillator()
    tone.type = "sine"
    tone.frequency.setValueAtTime(pitch, t)
    tone.frequency.exponentialRampToValueAtTime(pitch * 0.45, t + 0.12)
    const envelope = ctx.createGain()
    const peak = 0.12 + impact * 0.35
    envelope.gain.setValueAtTime(0.0001, t)
    envelope.gain.exponentialRampToValueAtTime(peak, t + 0.008)
    envelope.gain.exponentialRampToValueAtTime(0.0001, t + 0.18)
    tone.connect(envelope).connect(master)
    tone.start(t)
    tone.stop(t + 0.2)
  }

  const whoosh = () => {
    const t = ctx.currentTime
    const length = 0.6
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
    band.Q.value = 0.8
    band.frequency.setValueAtTime(2400, t)
    band.frequency.exponentialRampToValueAtTime(300, t + length)
    const gain = ctx.createGain()
    gain.gain.setValueAtTime(0.0001, t)
    gain.gain.exponentialRampToValueAtTime(0.7, t + length * 0.25)
    gain.gain.exponentialRampToValueAtTime(0.0001, t + length)
    source.connect(band).connect(gain).connect(master)
    source.start(t)
    source.stop(t + length)
  }

  return {
    plop,
    whoosh,
    close: () => {
      setTimeout(() => void ctx.close().catch(() => {}), 1000)
    },
  }
}
