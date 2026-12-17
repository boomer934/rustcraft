// Sound: sintesi PCM semplice (no asset), playback con rodio

use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use std::num::NonZero;

pub const SAMPLE_RATE: u32 = 44100;
const TAU: f32 = std::f32::consts::TAU;

pub struct Sounds {
    // Il device sink tiene vivo l'output audio finché Sounds esiste
    _sink: MixerDeviceSink,
    step_timer: f32,
    rng: u32,
}

// PRNG locale per il noise (xorshift32)
fn next_rand(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state as f32) / (u32::MAX as f32) * 2.0 - 1.0
}

// Burst di noise white con inviluppo lineare in decay (calci, rotture)
fn noise_burst(dur: f32, amp: f32, rng: &mut u32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = (1.0 - t / dur).max(0.0);
            next_rand(rng) * amp * env
        })
        .collect()
}

// Tone sinusoidale con decay (pitch fisso)
fn tone(freq: f32, dur: f32, amp: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = (1.0 - t / dur).max(0.0);
            (t * freq * TAU).sin() * amp * env
        })
        .collect()
}

// Sweep: frequenza che scende linearmente da f0 a f1 (versi mono)
fn sweep(f0: f32, f1: f32, dur: f32, amp: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = (1.0 - t / dur).max(0.0);
            let f = f0 + (f1 - f0) * (t / dur);
            phase += f / SAMPLE_RATE as f32 * TAU;
            phase.sin() * amp * env
        })
        .collect()
}

impl Sounds {
    pub fn new() -> Option<Self> {
        // Su machine senza audio device: None = gioco muto, nessun panico
        let sink = DeviceSinkBuilder::open_default_sink().ok()?;
        Some(Self {
            _sink: sink,
            step_timer: 0.0,
            rng: 99991,
        })
    }

    fn play(&self, samples: Vec<f32>) {
        let player = Player::connect_new(self._sink.mixer());
        player.append(rodio::buffer::SamplesBuffer::new(
            NonZero::new(1).unwrap(),
            NonZero::new(SAMPLE_RATE).unwrap(),
            samples,
        ));
        // detached: il suono continua a fine anche se il player viene scartato
        player.detach();
    }

    // Passi: burst di noise ogni ~0.35s mentre si cammina per terra
    pub fn step(&mut self, dt: f32, moving: bool, on_ground: bool) {
        if !moving || !on_ground {
            self.step_timer = 0.0;
            return;
        }
        self.step_timer -= dt;
        if self.step_timer <= 0.0 {
            self.step_timer = 0.35;
            let s = noise_burst(0.06, 0.12, &mut self.rng);
            self.play(s);
        }
    }

    pub fn break_block(&mut self) {
        let s = noise_burst(0.18, 0.35, &mut self.rng);
        self.play(s);
    }

    pub fn place_block(&mut self) {
        let mut s = tone(180.0, 0.07, 0.25);
        // Sovrapponi un poco di noise per il "click"
        let n = noise_burst(0.05, 0.15, &mut self.rng);
        for (a, b) in s.iter_mut().zip(n.iter()) {
            *a += *b;
        }
        self.play(s);
    }

    pub fn eat(&mut self) {
        // Doppio "crunch" breve
        let mut s = noise_burst(0.08, 0.2, &mut self.rng);
        s.extend_from_slice(&noise_burst(0.08, 0.2, &mut self.rng));
        self.play(s);
    }

    pub fn pig_hurt(&mut self) {
        let s = sweep(320.0, 200.0, 0.12, 0.3);
        self.play(s);
    }

    pub fn pig_death(&mut self) {
        let s = sweep(260.0, 110.0, 0.25, 0.35);
        self.play(s);
    }
}