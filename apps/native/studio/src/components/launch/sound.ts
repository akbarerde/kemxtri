/** Cues share the animation clock. Return a stop function for an interrupted intro. */
export function playLaunchSound(entranceMs: number, shineAtMs: number) {
  let audio: AudioContext
  try {
    audio = new AudioContext()
  } catch {
    return
  }
  const close = () => {
    if (audio.state !== "closed") void audio.close().catch(() => {})
  }
  if (audio.state !== "running") {
    close()
    return
  }

  const start = audio.currentTime
  const cue = (fraction: number) => start + (entranceMs * fraction) / 1000
  const note = (
    at: number,
    fromHz: number,
    toHz: number,
    peak: number,
    seconds: number
  ) => {
    const tone = audio.createOscillator()
    const gain = audio.createGain()
    tone.frequency.setValueAtTime(fromHz, at)
    tone.frequency.exponentialRampToValueAtTime(toHz, at + seconds)
    gain.gain.setValueAtTime(0.0001, at)
    gain.gain.exponentialRampToValueAtTime(peak, at + 0.008)
    gain.gain.exponentialRampToValueAtTime(0.0001, at + seconds)
    tone.connect(gain).connect(audio.destination)
    tone.start(at)
    tone.stop(at + seconds)
    return tone
  }

  // A soft impact, a rising spring on the turn, and the smaller landing.
  note(cue(0.52), 280, 98, 0.14, 0.13)
  note(cue(0.535), 340, 710, 0.065, 0.23)
  note(cue(0.64), 230, 110, 0.085, 0.1)

  // A short brush of air as the felt word opens out from the X.
  const length = 0.31
  const noise = audio.createBuffer(
    1,
    Math.ceil(audio.sampleRate * length),
    audio.sampleRate
  )
  const samples = noise.getChannelData(0)
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1
  const swish = audio.createBufferSource()
  swish.buffer = noise
  const band = audio.createBiquadFilter()
  band.type = "bandpass"
  const gain = audio.createGain()
  const unfold = cue(0.73)
  band.frequency.setValueAtTime(650, unfold)
  band.frequency.exponentialRampToValueAtTime(2300, unfold + length)
  gain.gain.setValueAtTime(0.0001, unfold)
  gain.gain.exponentialRampToValueAtTime(0.08, unfold + 0.1)
  gain.gain.exponentialRampToValueAtTime(0.0001, unfold + length)
  swish.connect(band).connect(gain).connect(audio.destination)
  swish.start(unfold)

  // Two bell notes travel with the single sweep of light.
  const shine = start + shineAtMs / 1000
  note(shine, 987.77, 987.77, 0.065, 0.33)
  const sparkle = note(shine + 0.125, 1480, 1480, 0.044, 0.39)
  sparkle.onended = close
  return close
}
