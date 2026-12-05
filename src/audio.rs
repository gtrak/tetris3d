use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx {
    Move,
    Rotate,
    Lock,
    Clear,
    Perfect,
    Surge,
    Hold,
    LevelUp,
    GameOver,
    Ui,
}

struct Voice {
    kind: Sfx,
    t: f32,
    dur: f32,
    note: u32,
}

fn sin(ph: f32) -> f32 {
    (ph * std::f32::consts::TAU).sin()
}

fn square(ph: f32) -> f32 {
    if sin(ph) >= 0.0 {
        1.0
    } else {
        -1.0
    }
}

fn saw(ph: f32) -> f32 {
    2.0 * (ph - ph.floor()) - 1.0
}

fn noise(t: f32, rate: f32) -> f32 {
    let h = (t * rate) as u64;
    let h = (h.wrapping_mul(1103515245) >> 13) & 0xff;
    (h as f32 / 128.0) - 1.0
}

fn env(p: f32, k: f32) -> f32 {
    (1.0 - p).powf(k)
}

fn synth(v: &mut Voice, rate: f32) -> f32 {
    let t = v.t;
    let p = (t / v.dur).clamp(0.0, 1.0);
    match v.kind {
        Sfx::Move => square(200.0 * t) * env(p, 2.5) * 0.09,
        Sfx::Rotate => square(320.0 * t) * env(p, 2.5) * 0.09,
        Sfx::Lock => {
            let f = 150.0 * (1.0 - p) + 45.0;
            sin(f * t) * env(p, 1.6) * 0.40 + noise(t, rate) * env(p, 5.0) * 0.22
        }
        Sfx::Clear => {
            let freqs = [523.25, 659.25, 783.99, 1046.50];
            let f = freqs[(v.note as usize).min(3)];
            let tp = t - v.note as f32 * 0.055;
            if tp < 0.0 {
                0.0
            } else {
                let pp = (tp / 0.4).clamp(0.0, 1.0);
                (sin(f * tp) + 0.35 * sin(2.0 * f * tp)) * env(pp, 2.2) * 0.20
            }
        }
        Sfx::Perfect => {
            let freqs = [659.25, 830.61, 987.77, 1318.51];
            let f = freqs[(v.note as usize).min(3)];
            let tp = t - v.note as f32 * 0.06;
            if tp < 0.0 {
                0.0
            } else {
                let pp = (tp / 0.5).clamp(0.0, 1.0);
                (sin(f * tp) + 0.3 * sin(2.0 * f * tp)) * env(pp, 2.0) * 0.20
            }
        }
        Sfx::Surge => {
            let f = 55.0 + 70.0 * p;
            saw(f * t) * env(p, 1.8) * 0.30 + noise(t, rate) * env(p, 3.0) * 0.18
        }
        Sfx::Hold => sin(880.0 * t) * env(p, 3.0) * 0.08,
        Sfx::LevelUp => {
            let f = 300.0 + 900.0 * p;
            sin(f * t) * env(p, 1.2) * 0.22
        }
        Sfx::GameOver => {
            let f = 420.0 * (1.0 - p) + 60.0;
            saw(f * t) * env(p, 1.4) * 0.26
        }
        Sfx::Ui => sin(660.0 * t) * env(p, 2.0) * 0.12,
    }
}

/// Generative composition state: timeline plus voice-leading memory so pads
/// move by step instead of jumping.
pub struct MusicState {
    pub t: f64,
    chord_prev: usize,
    pad: [u32; 3],
}

impl MusicState {
    pub fn new() -> Self {
        MusicState {
            t: 0.0,
            chord_prev: usize::MAX,
            pad: [0; 3],
        }
    }
}

/// 16-bar cycle: section A (bars 0-7) then section B (bars 8-15); odd cycles
/// ornament the A theme.
const CHORDS_A: [usize; 8] = [0, 0, 1, 1, 2, 2, 3, 0];
const CHORDS_B: [usize; 8] = [0, 3, 1, 3, 0, 3, 2, 3];

/// (beat in cycle, scale degree, length in beats)
const MELODY_A: [(f64, u8, f64); 17] = [
    (16.0, 2, 1.0),
    (17.0, 3, 0.5),
    (17.5, 2, 0.5),
    (18.0, 1, 1.0),
    (19.0, 0, 1.0),
    (20.0, 2, 1.5),
    (21.5, 4, 0.5),
    (22.0, 3, 1.0),
    (23.0, 2, 1.0),
    (24.0, 3, 1.0),
    (25.0, 4, 0.5),
    (25.5, 3, 0.5),
    (26.0, 2, 1.0),
    (27.0, 1, 1.0),
    (28.0, 0, 2.0),
    (30.0, 2, 1.0),
    (31.0, 3, 1.0),
];
const MELODY_B: [(f64, u8, f64); 12] = [
    (48.0, 4, 1.0),
    (49.0, 5, 0.5),
    (49.5, 4, 0.5),
    (50.0, 3, 1.0),
    (51.0, 4, 1.0),
    (52.0, 5, 1.5),
    (53.5, 6, 0.5),
    (54.0, 5, 1.0),
    (55.0, 4, 1.0),
    (56.0, 3, 2.0),
    (58.0, 1, 2.0),
    (60.0, 0, 4.0),
];
const COUNTER_A: [(f64, u8, f64); 8] = [
    (16.0, 1, 2.0),
    (18.0, 2, 2.0),
    (20.0, 3, 2.0),
    (22.0, 2, 2.0),
    (24.0, 1, 2.0),
    (26.0, 0, 2.0),
    (28.0, 4, 2.0),
    (30.0, 2, 2.0),
];
const COUNTER_B: [(f64, u8, f64); 7] = [
    (48.0, 2, 2.0),
    (50.0, 1, 2.0),
    (52.0, 2, 2.0),
    (54.0, 3, 2.0),
    (56.0, 2, 2.0),
    (58.0, 1, 2.0),
    (60.0, 2, 4.0),
];
/// Minor scale degrees to semitones over the root.
const SCALE: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];

const PROG: [[u32; 4]; 4] = [
    [45, 3, 7, 10],
    [41, 4, 7, 11],
    [48, 4, 7, 11],
    [43, 4, 7, 10],
];

const KEY_SHIFT: [i32; 4] = [0, 2, -3, 5];

/// Warm tone: fundamental plus soft harmonics.
fn tone(f: f32, t: f32) -> f32 {
    let x = 2.0 * std::f32::consts::PI * f * t;
    (x.sin() + 0.35 * (2.0 * x).sin() + 0.12 * (3.0 * x).sin()) * 0.68
}

/// Pluck envelope: fast attack, exponential decay (click-free note starts).
fn pluck(x: f32, decay: f32) -> f32 {
    (x / 0.004).min(1.0) * (-x * decay).exp()
}

fn midi(m: u32) -> f32 {
    440.0 * 2.0f32.powf((m as f32 - 69.0) / 12.0)
}

fn shifted(root: u32, shift: i32) -> u32 {
    ((root as i32 + shift).max(12)) as u32
}

pub fn music_intensity(level: u32) -> u32 {
    (level / 2).min(3)
}

/// Move the pad voicing toward the new chord by the smallest steps.
fn voice_lead(st: &mut MusicState, chord: [u32; 4], shift: i32) {
    let tones = [
        shifted(chord[0], shift),
        shifted(chord[1], shift),
        shifted(chord[2], shift),
        shifted(chord[3], shift),
    ];
    let mut out = [0u32; 3];
    for v in 0..3 {
        let prev = if st.pad[v] == 0 { tones[v] + 12 } else { st.pad[v] };
        let mut best = prev;
        let mut bd = i32::MAX;
        for &t in tones.iter() {
            for oct in [-24i32, -12, 0, 12, 24] {
                let c = (t as i32 + oct).clamp(24, 96) as u32;
                let d = (c as i32 - prev as i32).abs();
                if d < bd {
                    bd = d;
                    best = c;
                }
            }
        }
        out[v] = best;
    }
    st.pad = out;
}

/// Active melody/counter event at `beat`, or None outside the events.
fn event_at(events: &[(f64, u8, f64)], beat: f64, from: f64, to: f64) -> Option<(f64, u8, f64)> {
    if beat < from || beat >= to {
        return None;
    }
    events
        .iter()
        .find(|(b, _, d)| *b <= beat && beat < b + *d)
        .copied()
}

fn music_sample(st: &mut MusicState, rate: f32, level: u32, intensity: u32) -> f32 {
    let bpm = 88.0 + 4.0 * (level.min(12) as f32);
    let beat = st.t * (bpm / 60.0) as f64;
    let cycle = beat as u32 % 64;
    let bar = (beat / 4.0) as u32;
    let bip = bar % 8;
    let cycle_bar = cycle / 4;
    let section = cycle_bar / 8;
    let ornament = (beat as u32 / 64) % 2 == 1;
    let chord_i = if section == 0 {
        CHORDS_A[bip as usize]
    } else {
        CHORDS_B[bip as usize]
    };
    let chord = PROG[chord_i];
    let shift = KEY_SHIFT[((level / 5) % 4) as usize];
    let t = st.t as f32;
    let mut s = 0.0f32;

    if chord_i != st.chord_prev {
        st.chord_prev = chord_i;
        voice_lead(st, chord, shift);
    }

    let swell = 0.72 + 0.28 * (std::f32::consts::PI * (bip as f32 + 0.5) / 8.0).sin();
    let cadence_bar = bip == 7;
    // one-bar drum break at each section change
    let bar_break = bip == 0 && bar >= 8;

    // ---- drums ----
    let mut kick_env = 0.0f32;
    if intensity >= 1 && !bar_break && !(cadence_bar && beat_in(beat) >= 2.0) {
        let kicks: [f32; 4] = if intensity >= 2 {
            [0.0, 1.0, 2.0, 3.0]
        } else {
            [0.0, 2.0, 2.0, 2.0]
        };
        let n = if intensity >= 2 { 4 } else { 2 };
        for i in 0..n {
            let x = beat_in(beat) - kicks[i];
            if (0.0..0.4).contains(&x) {
                let xf = x;
                // sub body, audible mid thump and beater click so the kick
                // survives laptop speakers and phone amps
                let sub_phase = 2.0
                    * std::f32::consts::PI
                    * (40.0 * xf + 3.0 * (1.0 - (-20.0 * xf).exp()));
                let mid_phase = 2.0
                    * std::f32::consts::PI
                    * (110.0 * xf + 6.0 * (1.0 - (-30.0 * xf).exp()));
                let env = (-xf * 8.0).exp();
                s += sub_phase.sin() * env * 0.16;
                s += mid_phase.sin() * (-xf * 14.0).exp() * 0.24;
                s += noise(t, rate) * (-xf * 90.0).exp() * 0.05;
                kick_env = kick_env.max(env);
            }
        }
    }
    let duck = 1.0 - 0.30 * kick_env;
    // crash splash welcoming a new section
    if intensity >= 1 && bip == 0 && bar > 0 && beat_in(beat) < 1.5 {
        s += noise(t, rate) * (-beat_in(beat) * 2.5).exp() * 0.05;
    }
    if intensity >= 1 && !bar_break {
        let snares: [f32; 2] = if cadence_bar { [3.0, 3.0] } else { [1.0, 3.0] };
        for &sb in snares.iter() {
            let x = beat_in(beat) - sb;
            if (0.0..0.3).contains(&x) {
                s += noise(t, rate) * (-x * 13.0).exp() * 0.16;
                s += (2.0 * std::f32::consts::PI * 190.0 * x).sin() * (-x * 20.0).exp() * 0.09;
                s += (2.0 * std::f32::consts::PI * 330.0 * x).sin() * (-x * 26.0).exp() * 0.05;
            }
        }
        let hat_div = if intensity >= 2 { 4.0 } else { 2.0 };
        let hb = beat * hat_div;
        let hx = (hb - hb.floor()) as f32;
        let vel = if (hb as u32) % 2 == 0 { 1.0 } else { 0.6 };
        if !(cadence_bar && beat_in(beat) < 2.0) {
            s += noise(t, rate)
                * (-hx * (if intensity >= 2 { 45.0 } else { 26.0 })).exp()
                * 0.042
                * vel;
        }
        if cadence_bar && beat_in(beat) >= 3.5 {
            let step = (beat_in(beat) - 3.5) * 4.0;
            let sx = (step - step.floor()) as f32;
            let rising = (step / 2.0).clamp(0.0, 1.0);
            s += noise(t, rate) * (-sx * 20.0).exp() * (0.04 + 0.12 * rising);
        }
        // tom fill every fourth bar
        if bar % 4 == 3 {
            let bi = beat_in(beat);
            if bi >= 2.0 {
                let g = (bi - 2.0) * 2.0;
                let step = g as u32;
                let sx = g - step as f32;
                let toms = [220.0f32, 180.0, 150.0, 120.0];
                let f = toms[(step % 4) as usize];
                s += (2.0 * std::f32::consts::PI * f * sx).sin() * pluck(sx, 9.0) * 0.10;
            }
        }
        // riser across the cadence bar
        if intensity >= 2 && cadence_bar {
            let x = beat_in(beat);
            let phase = 2.0
                * std::f32::consts::PI
                * (180.0 * x + 55.0 * x * x);
            s += phase.sin() * 0.02 * (x / 4.0).clamp(0.0, 1.0);
        }
    }

    // ---- bass: composed figure with a passing tone into the next root ----
    {
        let root = midi(shifted(chord[0], shift));
        let next_i = if section == 0 {
            CHORDS_A[((bip + 1) % 8) as usize]
        } else {
            CHORDS_B[((bip + 1) % 8) as usize]
        };
        let next_root = midi(shifted(PROG[next_i][0], shift));
        let passing = (root + next_root) / 2.0;
        let bi = beat_in(beat);
        let mut benv = 0.0f32;
        let mut f = root;
        if bi < 1.0 {
            benv = gate(bi, 0.9);
        } else if bi < 1.5 {
            benv = gate(bi - 1.0, 0.4);
            f = root * 1.5;
        } else if bi < 2.0 {
            benv = gate(bi - 1.5, 0.4);
        } else if bi < 3.0 {
            benv = gate(bi - 2.0, 0.9);
        } else if bi < 3.5 && !cadence_bar {
            benv = gate(bi - 3.0, 0.4);
            f = passing;
        } else if bi >= 3.5 && !cadence_bar {
            benv = gate(bi - 3.5, 0.4);
            f = next_root;
        }
        s += tone(f, t) * benv * 0.10 * duck;
        // power-chord fifth under the downbeats
        if benv > 0.0 && (bi < 1.0 || (2.0..3.0).contains(&bi)) {
            s += tone(f * 1.5, t) * benv * 0.06 * duck;
        }
    }

    // ---- pad: voice-led chord tones ----
    {
        let bar_frac = ((beat / 4.0) - (beat / 4.0).floor()) as f32;
        let pad_env =
            (bar_frac * 5.0).min(1.0) * (1.0 - bar_frac * 0.35) * 0.032 * duck * swell;
        for v in 0..3 {
            s += tone(midi(st.pad[v]), t + v as f32 * 0.013) * pad_env;
        }
    }

    // ---- comp: staggered chord strums on the off-beats ----
    if !cadence_bar {
        let bi = beat_in(beat);
        for &off in &[1.5f32, 3.5] {
            if bi >= off && bi < off + 0.9 {
                for v in 0..4 {
                    let x = bi - off - v as f32 * 0.018;
                    if x >= 0.0 {
                        let f = midi(shifted(chord[v], shift) + 12);
                        s += tone(f, t) * pluck(x, 2.2) * 0.030 * duck;
                    }
                }
            }
        }
    }

    // ---- air: sustained high fifth for depth ----
    if intensity >= 2 {
        let lfo = 0.5 + 0.5 * (t * 0.125).sin();
        let f = midi(shifted(chord[0], shift) + 24);
        let f5 = midi(shifted(chord[0], shift) + 31);
        s += tone(f, t) * 0.010 * lfo * swell;
        s += tone(f5, t) * 0.016 * lfo * swell;
    }

    // ---- arpeggio: up-down figure over the chord ----
    if intensity >= 2 && cycle >= 8 {
        let step = (beat * 4.0) as u32;
        let sx = (beat * 4.0 - step as f64) as f32;
        let pos = step % 8;
        let idx = if pos < 4 { pos } else { 7 - pos } % 4;
        let f = midi(shifted(chord[idx as usize], shift) + 12);
        let f2 = midi(shifted(chord[((idx + 2) % 4) as usize], shift) + 12);
        let aenv = pluck(sx, 14.0);
        s += tone(f, t) * aenv * 0.040 * duck * swell;
        s += tone(f2, t) * aenv * 0.024 * duck * swell;
    }

    // ---- melody + counter-melody ----
    if intensity >= 1 {
        if let Some((b, deg, _dur)) = event_at(
            if section == 0 { &MELODY_A[..] } else { &MELODY_B[..] },
            beat,
            if section == 0 { 16.0 } else { 48.0 },
            if section == 0 { 32.0 } else { 64.0 },
        ) {
            let x = (beat - b) as f32;
            let semis = SCALE[deg as usize % 7];
            let f = midi(shifted(chord[0], shift) + (semis as u32) + 24);
            let env = pluck(x, 6.0);
            let accent = if (b as u32) % 2 == 0 { 1.15 } else { 1.0 };
            s += tone(f, t) * env * 0.06 * accent * swell;
            s += tone(f / 2.0, t) * env * 0.02 * swell;
            // harmony third above the melody note
            let h =
                midi(shifted(chord[0], shift) + (SCALE[(deg as usize + 2) % 7] as u32) + 24);
            s += tone(h, t) * env * 0.026 * accent * swell;
        }
        // ornament: lower-neighbour passing note before beat-head notes
        if ornament && section == 0 {
            for &(b, deg, _d) in MELODY_A.iter() {
                if (b as u32) % 2 == 0 && deg > 0 && beat >= b - 0.5 && beat < b {
                    let x = (beat - (b - 0.5)) as f32;
                    let semis = SCALE[(deg as usize + 6) % 7];
                    let f = midi(shifted(chord[0], shift) + (semis as u32) + 24);
                    s += tone(f, t) * pluck(x, 10.0) * 0.03 * swell;
                }
            }
        }
        if let Some((b, deg, _dur)) = event_at(
            if section == 0 { &COUNTER_A[..] } else { &COUNTER_B[..] },
            beat,
            if section == 0 { 16.0 } else { 48.0 },
            if section == 0 { 32.0 } else { 64.0 },
        ) {
            let x = (beat - b) as f32;
            let semis = SCALE[deg as usize % 7];
            let f = midi(shifted(chord[0], shift) + (semis as u32) + 12);
            let env = pluck(x, 3.5);
            s += tone(f, t) * env * 0.038 * swell;
            s += tone(f / 2.0, t) * env * 0.014 * swell;
            let h = midi(shifted(chord[0], shift) + (SCALE[(deg as usize + 2) % 7] as u32) + 12);
            s += tone(h, t) * env * 0.022 * swell;
        }
        // cadence: sustained tonic lets the phrase land
        if cadence_bar && beat_in(beat) < 2.0 {
            let x = beat_in(beat);
            let f = midi(shifted(chord[0], shift) + 24);
            s += tone(f, t) * (x / 0.01).min(1.0) * (-x * 1.1).exp() * 0.055;
        }
    }

    st.t += 1.0 / rate as f64;
    s
}

fn beat_in(beat: f64) -> f32 {
    (beat - (beat / 4.0).floor() * 4.0) as f32
}

fn gate(x: f32, len: f32) -> f32 {
    let within = x - x.floor();
    if within < len {
        (1.0 - within / len) * (within / 0.004).min(1.0)
    } else {
        0.0
    }
}

fn render<T: cpal::Sample + cpal::FromSample<f32>>(
    voices: &Mutex<Vec<Voice>>,
    music: &Mutex<MusicState>,
    data: &mut [T],
    rate: f32,
    channels: usize,
    gain: &AtomicU32,
    mgain: &AtomicU32,
    master: &AtomicU32,
    level: &AtomicU32,
) {
    let mut vs = voices.lock().unwrap();
    vs.retain(|v| v.t < v.dur + 0.1);
    let mut ms = music.lock().unwrap();
    let g = f32::from_bits(gain.load(Ordering::Relaxed));
    let mg = f32::from_bits(mgain.load(Ordering::Relaxed));
    let m = f32::from_bits(master.load(Ordering::Relaxed));
    let lv = level.load(Ordering::Relaxed);
    let intensity = music_intensity(lv);
    for frame in data.chunks_mut(channels) {
        let mut mix = 0.0f32;
        for v in vs.iter_mut() {
            mix += synth(v, rate);
            v.t += 1.0 / rate;
        }
        mix = mix * g + music_sample(&mut ms, rate, lv, intensity) * mg;
        let s = (mix * m * 1.5).tanh() * 0.85;
        for out in frame.iter_mut() {
            *out = T::from_sample(s);
        }
    }
}

pub fn duration(kind: Sfx) -> f32 {
    match kind {
        Sfx::Move | Sfx::Rotate | Sfx::Ui | Sfx::Hold => 0.07,
        Sfx::Lock => 0.18,
        Sfx::Clear => 0.55,
        Sfx::Perfect => 0.8,
        Sfx::Surge => 0.6,
        Sfx::LevelUp => 0.45,
        Sfx::GameOver => 1.0,
    }
}

pub struct AudioEngine {
    voices: Arc<Mutex<Vec<Voice>>>,
    gain: Arc<AtomicU32>,
    mgain: Arc<AtomicU32>,
    master: Arc<AtomicU32>,
    level: Arc<AtomicU32>,
    _stream: Option<cpal::Stream>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let voices: Arc<Mutex<Vec<Voice>>> = Arc::new(Mutex::new(Vec::new()));
        let music: Arc<Mutex<MusicState>> = Arc::new(Mutex::new(MusicState::new()));
        let gain = Arc::new(AtomicU32::new(0.7f32.to_bits()));
        let mgain = Arc::new(AtomicU32::new(0.5f32.to_bits()));
        let master = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let level = Arc::new(AtomicU32::new(1));
        let stream = Self::build_stream(
            Arc::clone(&voices),
            Arc::clone(&music),
            Arc::clone(&gain),
            Arc::clone(&mgain),
            Arc::clone(&master),
            Arc::clone(&level),
        );
        Self {
            voices,
            gain,
            mgain,
            master,
            level,
            _stream: stream,
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.master
            .store(if muted { 0.0f32 } else { 1.0f32 }.to_bits(), Ordering::Relaxed);
    }

    pub fn set_music(&self, on: bool) {
        self.mgain
            .store(if on { 0.5f32 } else { 0.0f32 }.to_bits(), Ordering::Relaxed);
    }

    pub fn set_sfx_volume(&self, vol: u8) {
        self.gain
            .store(((vol as f32) / 100.0).clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_level(&self, level: u32) {
        self.level.store(level.max(1), Ordering::Relaxed);
    }

    fn build_stream(
        voices: Arc<Mutex<Vec<Voice>>>,
        music: Arc<Mutex<MusicState>>,
        gain: Arc<AtomicU32>,
        mgain: Arc<AtomicU32>,
        master: Arc<AtomicU32>,
        level: Arc<AtomicU32>,
    ) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let rate = supported.sample_rate() as f32;
        let channels = supported.channels() as usize;
        let err = |e: cpal::Error| eprintln!("audio stream error: {e}");

        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => {
                let v = Arc::clone(&voices);
                let m = Arc::clone(&music);
                let g = Arc::clone(&gain);
                let mg = Arc::clone(&mgain);
                let ms = Arc::clone(&master);
                let lv = Arc::clone(&level);
                device
                    .build_output_stream(
                        supported.clone().into(),
                        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                            render(&v, &m, data, rate, channels, &g, &mg, &ms, &lv)
                        },
                        err,
                        None,
                    )
                    .ok()?
            }
            cpal::SampleFormat::I16 => {
                let v = Arc::clone(&voices);
                let m = Arc::clone(&music);
                let g = Arc::clone(&gain);
                let mg = Arc::clone(&mgain);
                let ms = Arc::clone(&master);
                let lv = Arc::clone(&level);
                device
                    .build_output_stream(
                        supported.clone().into(),
                        move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                            render(&v, &m, data, rate, channels, &g, &mg, &ms, &lv)
                        },
                        err,
                        None,
                    )
                    .ok()?
            }
            _ => return None,
        };
        stream.play().ok()?;
        Some(stream)
    }

    pub fn play(&mut self, kind: Sfx) {
        let mut vs = self.voices.lock().unwrap();
        if vs.len() > 32 {
            vs.remove(0);
        }
        let dur = duration(kind);
        vs.push(Voice {
            kind,
            t: 0.0,
            dur,
            note: 0,
        });
        if kind == Sfx::Clear || kind == Sfx::Perfect {
            for note in 1..4u32 {
                vs.push(Voice {
                    kind,
                    t: 0.0,
                    dur,
                    note,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_offline(kind: Sfx, rate: f32) -> Vec<f32> {
        let dur = duration(kind);
        let mut vs = Vec::new();
        vs.push(Voice {
            kind,
            t: 0.0,
            dur,
            note: 0,
        });
        if kind == Sfx::Clear || kind == Sfx::Perfect {
            for note in 1..4u32 {
                vs.push(Voice {
                    kind,
                    t: 0.0,
                    dur,
                    note,
                });
            }
        }
        let n = (rate * (dur + 0.15)) as usize;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let mut mix = 0.0f32;
            for v in vs.iter_mut() {
                mix += synth(v, rate);
                v.t += 1.0 / rate;
            }
            out.push((mix * 1.5).tanh() * 0.85);
        }
        out
    }

    #[test]
    fn every_sfx_produces_audible_finite_decaying_signal() {
        for kind in [
            Sfx::Move,
            Sfx::Rotate,
            Sfx::Lock,
            Sfx::Clear,
            Sfx::Perfect,
            Sfx::Surge,
            Sfx::Hold,
            Sfx::LevelUp,
            Sfx::GameOver,
            Sfx::Ui,
        ] {
            let buf = render_offline(kind, 48000.0);
            let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.02, "{kind:?} too quiet: {peak}");
            assert!(buf.iter().all(|s| s.is_finite()), "{kind:?} non-finite");
            let tail = buf[buf.len() - 100..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(tail < peak * 0.25, "{kind:?} does not decay: {tail}");
        }
    }

    #[test]
    fn mute_gain_silences_the_mix() {
        let master = AtomicU32::new(0.0f32.to_bits());
        let unity = AtomicU32::new(1.0f32.to_bits());
        let voices: Mutex<Vec<Voice>> = Mutex::new(vec![Voice {
            kind: Sfx::Lock,
            t: 0.0,
            dur: duration(Sfx::Lock),
            note: 0,
        }]);
        let music: Mutex<MusicState> = Mutex::new(MusicState::new());
        let level = AtomicU32::new(4);
        let mut buf = [0.0f32; 256];
        render(&voices, &music, &mut buf, 48000.0, 1, &unity, &unity, &master, &level);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn music_is_audible_and_finite_at_all_levels() {
        for level in [1u32, 3, 6, 12] {
            let mut st = MusicState::new();
            let rate = 48000.0;
            let n = (rate * 4.0) as usize;
            let mut peak = 0.0f32;
            let mut sum = 0.0f64;
            let intensity = music_intensity(level);
            for _ in 0..n {
                let s = music_sample(&mut st, rate, level, intensity);
                assert!(s.is_finite(), "music non-finite at level {level}");
                peak = peak.max(s.abs());
                sum += (s * s) as f64;
            }
            let rms = (sum / n as f64).sqrt() as f32;
            assert!(peak > 0.02, "music too quiet at level {level}: {peak}");
            assert!(rms > 0.004, "music too thin at level {level}: {rms}");
            assert!(peak < 0.9, "music clipping at level {level}: {peak}");
        }
    }

    #[test]
    fn music_intensity_scales_with_level() {
        assert_eq!(music_intensity(1), 0);
        assert_eq!(music_intensity(2), 1);
        assert_eq!(music_intensity(4), 2);
        assert_eq!(music_intensity(6), 3);
        assert_eq!(music_intensity(99), 3);
    }

    #[test]
    fn music_has_rhythmic_motion() {
        let mut st = MusicState::new();
        let rate = 48000.0;
        let n = (rate * 4.0) as usize;
        let mut prev = 0.0f32;
        let mut changes = 0usize;
        for _ in 0..n {
            let s = music_sample(&mut st, rate, 8, music_intensity(8));
            assert!(s.is_finite());
            if (s - prev).abs() > 0.002 {
                changes += 1;
            }
            prev = s;
        }
        assert!(changes > 50, "music too static: {changes}");
    }

    #[test]
    fn music_peaks_stay_under_control() {
        // 20s covers a full 8-bar phrase at every level's tempo
        for level in [1u32, 5, 12] {
            let mut st = MusicState::new();
            let rate = 48000.0;
            let n = (rate * 20.0) as usize;
            let intensity = music_intensity(level);
            let mut peak = 0.0f32;
            for _ in 0..n {
                let s = music_sample(&mut st, rate, level, intensity);
                peak = peak.max(s.abs());
            }
            assert!(peak > 0.05, "level {level} music too quiet: {peak}");
            assert!(peak < 0.9, "level {level} music clipping: {peak}");
        }
    }

    #[test]
    fn cadence_bar_is_sparser_than_climax() {
        // energy of bar 7 (cadence) should sit below the mid-phrase climax
        let rate = 48000.0f32;
        let bpm = 88.0 + 4.0 * 6.0;
        let bar_secs = 4.0 * 60.0 / bpm;
        let rms = |start_bar: u32| -> f64 {
            let mut st = MusicState {
                t: start_bar as f64 * bar_secs,
                ..MusicState::new()
            };
            let n = (bar_secs * rate as f64) as usize;
            let mut sum = 0.0f64;
            for _ in 0..n {
                let s = music_sample(&mut st, rate, 6, 3) as f64;
                sum += s * s;
            }
            (sum / n as f64).sqrt()
        };
        let climax = rms(5);
        let cadence = rms(7);
        assert!(cadence < climax, "cadence {cadence} >= climax {climax}");
    }
}
