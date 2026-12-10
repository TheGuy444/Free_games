//! A small software synthesizer: every sound in the game is made here from oscillators and
//! filtered noise, so there are no sound files and no dependencies.
//!
//! - A [`Sound`] is a one-shot: a few [`Layer`]s (a waveform or noise, a pitch glide, an
//!   attack/hold/release envelope, a low-pass filter, vibrato), a pan and an echo send.
//! - A [`Bed`] is a looping ambience (wind, surf, rain): filtered noise whose level and colour
//!   glide to new targets, with a slow swell and gusting.
//! - The [`Mixer`] plays them. The game sends it [`Cmd`]s; the platform layer owns it (usually
//!   on its audio thread) and asks it for interleaved stereo samples with [`Mixer::render`].
//!
//! Everything is deterministic for a given seed, so tests can render a sound and check it.

/// How many ambience beds the mixer holds.
pub const BEDS: usize = 6;
/// The most one-shots playing at once (the oldest is dropped past this).
pub const MAX_VOICES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
    /// White noise (shape it with `lowpass`).
    Noise,
}

/// One partial of a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub wave: Wave,
    /// Start and end pitch in Hz: the pitch glides (exponentially) over attack + hold + release.
    pub freq: f32,
    pub freq_end: f32,
    pub gain: f32,
    /// Envelope, in seconds: rise, sit at full, then fall away.
    pub attack: f32,
    pub hold: f32,
    pub release: f32,
    /// Two-pole low-pass cutoff in Hz (0: none).
    pub lowpass: f32,
    /// Vibrato: (rate in Hz, depth as a fraction of the pitch).
    pub vibrato: (f32, f32),
    /// Seconds after the sound starts that this layer comes in.
    pub delay: f32,
}

impl Layer {
    /// A layer with a flat pitch, a quick attack and the given release.
    pub fn new(wave: Wave, freq: f32, gain: f32, release: f32) -> Layer {
        Layer { wave, freq, freq_end: freq, gain, attack: 0.005, hold: 0.0, release, lowpass: 0.0, vibrato: (0.0, 0.0), delay: 0.0 }
    }
    pub fn noise(gain: f32, lowpass: f32, release: f32) -> Layer {
        Layer { lowpass, ..Layer::new(Wave::Noise, 0.0, gain, release) }
    }
    pub fn glide(mut self, to: f32) -> Layer {
        self.freq_end = to;
        self
    }
    pub fn env(mut self, attack: f32, hold: f32, release: f32) -> Layer {
        self.attack = attack;
        self.hold = hold;
        self.release = release;
        self
    }
    pub fn lp(mut self, hz: f32) -> Layer {
        self.lowpass = hz;
        self
    }
    pub fn vib(mut self, rate: f32, depth: f32) -> Layer {
        self.vibrato = (rate, depth);
        self
    }
    pub fn at(mut self, delay: f32) -> Layer {
        self.delay = delay;
        self
    }
    /// How long it sounds, from the start of the sound, in seconds.
    pub fn length(&self) -> f32 {
        self.delay + self.attack + self.hold + self.release
    }
}

/// A one-shot sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub layers: Vec<Layer>,
    pub gain: f32,
    /// -1 hard left .. +1 hard right.
    pub pan: f32,
    /// How much of it goes to the echo (0..1): distance over water.
    pub echo: f32,
    /// Seconds before it starts.
    pub delay: f32,
    /// Multiplies every layer's low-pass (and gives the unfiltered ones one): below 1 muffles
    /// it, for distance or being under water.
    pub muffle: f32,
}

impl Sound {
    pub fn new(layers: Vec<Layer>) -> Sound {
        Sound { layers, gain: 1.0, pan: 0.0, echo: 0.0, delay: 0.0, muffle: 1.0 }
    }
    pub fn length(&self) -> f32 {
        self.delay + self.layers.iter().map(|l| l.length()).fold(0.0, f32::max)
    }
}

/// Where a looping ambience is heading: it glides there smoothly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BedTarget {
    pub gain: f32,
    /// Low-pass cutoff in Hz: low for a distant roar, high for hiss.
    pub cutoff: f32,
    /// A slow rise and fall in level (0..1), like surf, at `swell_hz`.
    pub swell: f32,
    pub swell_hz: f32,
    /// Random gusting of level and cutoff (0..1).
    pub gust: f32,
}

impl Default for BedTarget {
    fn default() -> Self {
        BedTarget { gain: 0.0, cutoff: 800.0, swell: 0.0, swell_hz: 0.1, gust: 0.0 }
    }
}

/// What the game tells the mixer.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Play(Sound),
    Bed(usize, BedTarget),
    /// Cut every one-shot (the beds fade on their own).
    StopAll,
}

/// SplitMix-ish noise, one step per sample.
#[derive(Clone, Copy, Debug)]
struct Noise(u32);

impl Noise {
    #[inline]
    fn next(&mut self) -> f32 {
        // xorshift32
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Two cascaded one-pole low-passes.
#[derive(Clone, Copy, Debug, Default)]
struct Lp2 {
    a: f32,
    b: f32,
}

impl Lp2 {
    #[inline]
    fn run(&mut self, x: f32, k: f32) -> f32 {
        self.a += (x - self.a) * k;
        self.b += (self.a - self.b) * k;
        self.b
    }
}

/// The one-pole coefficient for a cutoff.
#[inline]
fn coef(hz: f32, rate: f32) -> f32 {
    if hz <= 0.0 {
        1.0
    } else {
        (1.0 - (-std::f32::consts::TAU * hz / rate).exp()).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug)]
struct LayerState {
    phase: f32,
    lp: Lp2,
    noise: Noise,
}

#[derive(Clone, Debug)]
struct Voice {
    sound: Sound,
    /// Seconds since it was asked for (it sounds once this passes `sound.delay`).
    t: f32,
    len: f32,
    st: Vec<LayerState>,
    gl: f32,
    gr: f32,
}

#[derive(Clone, Debug)]
struct Bed {
    target: BedTarget,
    now: BedTarget,
    lp: [Lp2; 2],
    noise: [Noise; 2],
    swell_ph: f32,
    gust: f32,
    gust_to: f32,
    gust_t: f32,
}

/// Plays sounds and beds into interleaved stereo.
pub struct Mixer {
    pub rate: f32,
    voices: Vec<Voice>,
    beds: Vec<Bed>,
    /// The echo: a stereo feedback delay line, darkened on each pass.
    echo: Vec<[f32; 2]>,
    echo_at: usize,
    echo_lp: [f32; 2],
    seed: u32,
    /// Scratch for the echo send (kept so the audio callback doesn't allocate).
    wet: Vec<[f32; 2]>,
}

/// Echo time (seconds) and how much comes back each pass.
const ECHO_SECS: f32 = 0.27;
const ECHO_FEEDBACK: f32 = 0.48;

impl Mixer {
    pub fn new(rate: u32) -> Mixer {
        let rate = rate.max(8000) as f32;
        let beds = (0..BEDS)
            .map(|i| Bed {
                target: BedTarget::default(),
                now: BedTarget::default(),
                lp: [Lp2::default(); 2],
                noise: [Noise(0x9e37_79b9 ^ (i as u32 * 7919 + 1)), Noise(0x85eb_ca6b ^ (i as u32 * 104_729 + 3))],
                swell_ph: i as f32 * 1.3,
                gust: 0.0,
                gust_to: 0.0,
                gust_t: 0.0,
            })
            .collect();
        Mixer {
            rate,
            voices: Vec::new(),
            beds,
            echo: vec![[0.0; 2]; (ECHO_SECS * rate) as usize],
            echo_at: 0,
            echo_lp: [0.0; 2],
            seed: 0x2545_f491,
            wet: Vec::new(),
        }
    }

    /// One-shots playing right now (or waiting on their delay).
    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// A bed's current level (it glides toward its target).
    pub fn bed_level(&self, i: usize) -> f32 {
        self.beds.get(i).map(|b| b.now.gain).unwrap_or(0.0)
    }

    pub fn apply(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Play(s) => {
                if s.gain <= 1e-4 || s.layers.is_empty() {
                    return;
                }
                if self.voices.len() >= MAX_VOICES {
                    self.voices.remove(0);
                }
                let pan = s.pan.clamp(-1.0, 1.0);
                // equal-power pan
                let a = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
                let st = s
                    .layers
                    .iter()
                    .map(|_| {
                        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        LayerState { phase: 0.0, lp: Lp2::default(), noise: Noise(self.seed | 1) }
                    })
                    .collect();
                let len = s.length();
                self.voices.push(Voice { gl: a.cos(), gr: a.sin(), len, st, sound: s, t: 0.0 });
            }
            Cmd::Bed(i, t) => {
                if let Some(b) = self.beds.get_mut(i) {
                    b.target = BedTarget {
                        gain: t.gain.max(0.0),
                        cutoff: t.cutoff.clamp(20.0, 16000.0),
                        swell: t.swell.clamp(0.0, 1.0),
                        gust: t.gust.clamp(0.0, 1.0),
                        ..t
                    };
                }
            }
            Cmd::StopAll => self.voices.clear(),
        }
    }

    /// Fill `out` (interleaved left, right) with the next samples.
    pub fn render(&mut self, out: &mut [f32]) {
        let dt = 1.0 / self.rate;
        let frames = out.len() / 2;
        out.fill(0.0);
        let mut wet = std::mem::take(&mut self.wet);
        wet.clear();
        wet.resize(frames, [0.0; 2]);
        // --- one-shots
        for v in &mut self.voices {
            for f in 0..frames {
                let t = v.t + f as f32 * dt - v.sound.delay;
                if t < 0.0 {
                    continue;
                }
                let mut s = 0.0;
                for (l, st) in v.sound.layers.iter().zip(v.st.iter_mut()) {
                    let lt = t - l.delay;
                    if lt < 0.0 || lt > l.attack + l.hold + l.release {
                        continue;
                    }
                    let env = if lt < l.attack {
                        lt / l.attack.max(1e-4)
                    } else if lt < l.attack + l.hold {
                        1.0
                    } else {
                        let k = 1.0 - (lt - l.attack - l.hold) / l.release.max(1e-4);
                        k * k
                    };
                    let span = (l.attack + l.hold + l.release).max(1e-3);
                    let mut hz = if l.freq_end != l.freq && l.freq > 0.0 && l.freq_end > 0.0 {
                        l.freq * (l.freq_end / l.freq).powf((lt / span).min(1.0))
                    } else {
                        l.freq
                    };
                    if l.vibrato.1 > 0.0 {
                        hz *= 1.0 + l.vibrato.1 * (std::f32::consts::TAU * l.vibrato.0 * lt).sin();
                    }
                    st.phase = (st.phase + hz * dt).fract();
                    let p = st.phase;
                    let raw = match l.wave {
                        Wave::Sine => (std::f32::consts::TAU * p).sin(),
                        Wave::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
                        Wave::Saw => 2.0 * p - 1.0,
                        Wave::Square => {
                            if p < 0.5 {
                                0.7
                            } else {
                                -0.7
                            }
                        }
                        Wave::Noise => st.noise.next(),
                    };
                    let cut = if l.lowpass > 0.0 {
                        l.lowpass * v.sound.muffle
                    } else if v.sound.muffle < 1.0 {
                        12000.0 * v.sound.muffle
                    } else {
                        0.0
                    };
                    let x = if cut > 0.0 { st.lp.run(raw, coef(cut, self.rate)) } else { raw };
                    s += x * env * l.gain;
                }
                s *= v.sound.gain;
                out[f * 2] += s * v.gl;
                out[f * 2 + 1] += s * v.gr;
                if v.sound.echo > 0.0 {
                    wet[f][0] += s * v.gl * v.sound.echo;
                    wet[f][1] += s * v.gr * v.sound.echo;
                }
            }
            v.t += frames as f32 * dt;
        }
        self.voices.retain(|v| v.t < v.len + 0.05);
        // --- beds
        let glide = 1.0 - (-(frames as f32) * dt / 0.6).exp();
        for b in &mut self.beds {
            let from = b.now;
            let to = b.target;
            b.now.gain += (to.gain - from.gain) * glide;
            b.now.cutoff += (to.cutoff - from.cutoff) * glide;
            b.now.swell += (to.swell - from.swell) * glide;
            b.now.swell_hz = to.swell_hz;
            b.now.gust += (to.gust - from.gust) * glide;
            if b.now.gain < 1e-4 && to.gain < 1e-4 {
                continue;
            }
            // a new gust every second or two, reached smoothly
            b.gust_t -= frames as f32 * dt;
            if b.gust_t <= 0.0 {
                b.gust_to = (b.noise[0].next() * 0.5 + 0.5) * b.now.gust;
                b.gust_t = 0.8 + (b.noise[1].next() * 0.5 + 0.5) * 1.6;
            }
            for f in 0..frames {
                let k = f as f32 / frames.max(1) as f32;
                let gain = from.gain + (b.now.gain - from.gain) * k;
                b.gust += (b.gust_to - b.gust) * (dt * 1.2);
                b.swell_ph = (b.swell_ph + b.now.swell_hz * dt).fract();
                let sw = 0.5 - 0.5 * (std::f32::consts::TAU * b.swell_ph).cos();
                let level = gain * (1.0 - b.now.swell * (1.0 - sw * sw)) * (1.0 + b.gust * 0.8);
                let cut = coef(b.now.cutoff * (1.0 + b.gust * 1.5) * (0.7 + 0.6 * sw * b.now.swell + (1.0 - b.now.swell) * 0.3), self.rate);
                for ch in 0..2 {
                    let n = b.noise[ch].next();
                    out[f * 2 + ch] += b.lp[ch].run(n, cut) * level;
                }
            }
        }
        // --- echo, then a soft clip
        let n = self.echo.len();
        let k = coef(2400.0, self.rate);
        for f in 0..frames {
            let back = self.echo[self.echo_at];
            for ch in 0..2 {
                self.echo_lp[ch] += (back[ch] - self.echo_lp[ch]) * k;
                out[f * 2 + ch] += back[ch] * 0.6;
            }
            // cross the channels on the way back round, so it spreads
            self.echo[self.echo_at] = [wet[f][0] + self.echo_lp[1] * ECHO_FEEDBACK, wet[f][1] + self.echo_lp[0] * ECHO_FEEDBACK];
            self.echo_at = (self.echo_at + 1) % n;
            for ch in 0..2 {
                let x = out[f * 2 + ch];
                out[f * 2 + ch] = x / (1.0 + x.abs());
            }
        }
        self.wet = wet;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    #[test]
    fn silence_until_asked() {
        let mut m = Mixer::new(22050);
        let mut buf = vec![0.0; 2048];
        m.render(&mut buf);
        assert!(buf.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn a_tone_sounds_then_ends() {
        let mut m = Mixer::new(22050);
        m.apply(Cmd::Play(Sound::new(vec![Layer::new(Wave::Sine, 440.0, 0.5, 0.2)])));
        let mut buf = vec![0.0; 2 * 2205];
        m.render(&mut buf);
        assert!(rms(&buf) > 0.05);
        assert!(buf.iter().all(|v| v.abs() <= 1.0));
        for _ in 0..10 {
            m.render(&mut buf);
        }
        assert_eq!(m.voices(), 0);
    }

    #[test]
    fn pan_puts_it_on_one_side() {
        let mut m = Mixer::new(22050);
        let mut s = Sound::new(vec![Layer::new(Wave::Triangle, 300.0, 0.5, 0.3)]);
        s.pan = 1.0;
        m.apply(Cmd::Play(s));
        let mut buf = vec![0.0; 2 * 2000];
        m.render(&mut buf);
        let l: Vec<f32> = buf.iter().step_by(2).copied().collect();
        let r: Vec<f32> = buf.iter().skip(1).step_by(2).copied().collect();
        assert!(rms(&r) > 10.0 * rms(&l));
    }

    #[test]
    fn a_bed_glides_up_and_back_down() {
        let mut m = Mixer::new(22050);
        m.apply(Cmd::Bed(0, BedTarget { gain: 0.5, cutoff: 600.0, ..Default::default() }));
        let mut buf = vec![0.0; 2 * 1024];
        for _ in 0..60 {
            m.render(&mut buf);
        }
        assert!((m.bed_level(0) - 0.5).abs() < 0.02);
        assert!(rms(&buf) > 0.01);
        m.apply(Cmd::Bed(0, BedTarget::default()));
        for _ in 0..80 {
            m.render(&mut buf);
        }
        assert!(m.bed_level(0) < 0.01);
    }
}
