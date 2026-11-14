//! Jak 1's and Jak II's musics played into PCM (io/game_audio: shipped in a level's sound bank,
//! heard in the editor). Their music banks (MUS: the 989snd library's SBv2, instruments, MIDI
//! sequences and the AME scripts linking them) played as OpenGOAL's sound library plays them
//! (game/sound/989snd: musicbank, midi_handler, ame_handler, vagvoice; game/sound/common: voice,
//! envelope, synth): 240 sequencer ticks a second, the SPU's voices at 48 kHz. The music's loop is
//! found where the sequencer comes back to a state it was in. Also the PS2's ADPCM written, as
//! the game's sound banks hold their samples.
//!
//! Left out: the SPU's reverb (OpenGOAL has none either), its gaussian interpolation (a cubic
//! B-spline, of the same shape).

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// the rate the music is played at
pub const K_RATE: u32 = 48_000;
/// sequencer ticks a second, samples a tick
const K_TICKS: usize = 240;
const K_TICK_SAMPLES: usize = K_RATE as usize / K_TICKS;
const K_MICS_PER_TICK: i64 = 1_000_000 / K_TICKS as i64;

fn u32_at(d: &[u8], p: usize) -> Option<u32> {
  Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?))
}
fn i16_at(d: &[u8], p: usize) -> Option<i16> {
  Some(i16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?))
}
fn u16_at(d: &[u8], p: usize) -> Option<u16> {
  Some(u16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?))
}
fn i8_at(d: &[u8], p: usize) -> Option<i8> {
  d.get(p).map(|&b| b as i8)
}

/// A file's chunks (989snd's FileAttributes at `at`): (offset, size) each, from `at`
pub fn chunks(d: &[u8], at: usize) -> Option<Vec<(usize, usize)>> {
  let kind = u32_at(d, at)?;
  let n = u32_at(d, at + 4)? as usize;
  if !(kind == 1 || kind == 3) || !(2..=3).contains(&n) {
    return None;
  }
  (0..n)
    .map(|i| {
      let off = u32_at(d, at + 8 + i * 8)? as usize;
      let size = u32_at(d, at + 12 + i * 8)? as usize;
      (at + off + size <= d.len()).then_some((at + off, size))
    })
    .collect()
}

/// A tone: how an instrument (or a sound's grain) plays a sample (989snd's Tone, 24 bytes)
#[derive(Clone, Copy, Debug, Default)]
pub struct Tone {
  pub vol: i8,
  pub center_note: i8,
  pub center_fine: i8,
  pub pan: i16,
  pub map_low: i8,
  pub map_high: i8,
  pub pb_low: i8,
  pub pb_high: i8,
  pub adsr1: u16,
  pub adsr2: u16,
  pub flags: u16,
  /// its sample: a byte offset in the bank's samples
  pub sample: usize,
}

impl Tone {
  pub fn read(d: &[u8], at: usize) -> Option<Tone> {
    Some(Tone {
      vol: i8_at(d, at + 1)?,
      center_note: i8_at(d, at + 2)?,
      center_fine: i8_at(d, at + 3)?,
      pan: i16_at(d, at + 4)?,
      map_low: i8_at(d, at + 6)?,
      map_high: i8_at(d, at + 7)?,
      pb_low: i8_at(d, at + 8)?,
      pb_high: i8_at(d, at + 9)?,
      adsr1: u16_at(d, at + 10)?,
      adsr2: u16_at(d, at + 12)?,
      flags: u16_at(d, at + 14)?,
      sample: u32_at(d, at + 16)? as usize,
    })
  }
}

struct Prog {
  vol: i8,
  pan: i16,
  tones: Vec<Tone>,
}

/// A sequence of the bank (the MIDI, or a segment of the multi-MIDI): where its events start in
/// `seq`, its tempo and pulses per quarter note, whether it is MIDI (the multi-MIDI has others)
struct Segment {
  start: usize,
  tempo: u32,
  ppq: u32,
  midi: bool,
}

/// A music bank (MUS)
struct Bank {
  vol: i32,
  pan: i32,
  repeats: i8,
  multi: bool,
  progs: Vec<Prog>,
  samples: Vec<u8>,
  seq: Vec<u8>,
  segments: Vec<Segment>,
}

/// A sequence's header at `at` of `seq` (989snd's ReadMidi): its events relative to it
fn read_segment(seq: &[u8], at: usize, midi: bool) -> Option<Segment> {
  Some(Segment {
    start: at + u32_at(seq, at + 24)? as usize,
    tempo: u32_at(seq, at + 32)?,
    ppq: u32_at(seq, at + 36)?.max(1),
    midi,
  })
}

impl Bank {
  /// A MUS file (989snd's MusicBank::ReadBank)
  fn read(d: &[u8]) -> Result<Bank, String> {
    let ch = chunks(d, 0).ok_or("not a sound bank")?;
    if ch.len() != 3 {
      return Err("a music bank without its sequences".into());
    }
    let b = &d[ch[0].0..ch[0].0 + ch[0].1];
    if b.get(0..4) != Some(b"SBv2") {
      return Err("not a music bank".into());
    }
    let short = || "short music bank".to_string();
    let n_sounds = i16_at(b, 20).ok_or_else(short)?;
    let n_progs = i16_at(b, 22).ok_or_else(short)?.max(0) as usize;
    let first_sound = u32_at(b, 28).ok_or_else(short)? as usize;
    let first_prog = u32_at(b, 32).ok_or_else(short)? as usize;
    if n_sounds < 1 {
      return Err("a music bank without music".into());
    }
    // the music: its first sound (type 4 a MIDI, 5 a multi-MIDI)
    let s = first_sound;
    let kind = u32_at(b, s).ok_or_else(short)?;
    let vol = i16_at(b, s + 16).ok_or_else(short)? as i32;
    let repeats = i8_at(b, s + 18).ok_or_else(short)?;
    // (64: a MIDI pan's middle, as some banks have it, 64 degrees to the right else)
    let pan = match i16_at(b, s + 20).ok_or_else(short)? as i32 {
      64 => 0,
      p => p,
    };
    let mut progs = Vec::with_capacity(n_progs);
    for i in 0..n_progs {
      let p = first_prog + i * 8;
      let n_tones = i8_at(b, p).ok_or_else(short)?.max(0) as usize;
      let first_tone = u32_at(b, p + 4).ok_or_else(short)? as usize;
      progs.push(Prog {
        vol: i8_at(b, p + 1).ok_or_else(short)?,
        pan: i16_at(b, p + 2).ok_or_else(short)?,
        tones: (0..n_tones)
          .map(|k| Tone::read(b, first_tone + k * 24).ok_or_else(short))
          .collect::<Result<_, _>>()?,
      });
    }
    let samples = d[ch[1].0..ch[1].0 + ch[1].1].to_vec();
    let midi = &d[ch[2].0..ch[2].0 + ch[2].1];
    // the sequences' chunk: its own attributes, the MIDI after them
    let at = u32_at(midi, 8).ok_or("no sequence")? as usize;
    let seq = midi.get(at..).ok_or("no sequence")?.to_vec();
    let multi = match seq.get(0..4) {
      Some(b"MID ") => false,
      Some(b"MMID") => true,
      _ => return Err("an unknown sequence".into()),
    };
    if (kind == 5) != multi {
      return Err("a music of another kind".into());
    }
    let segments = if multi {
      let n = i8_at(&seq, 7).ok_or_else(short)?.max(0) as usize;
      (0..n)
        .map(|i| {
          let at = u32_at(&seq, 16 + i * 4)? as usize;
          let handle = u32_at(&seq, at + 40)?;
          let t = (handle >> 24) & 0xf;
          read_segment(&seq, at, t == 1 || t == 3)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(short)?
    } else {
      vec![read_segment(&seq, 0, true).ok_or_else(short)?]
    };
    Ok(Bank {
      vol,
      pan,
      repeats,
      multi,
      progs,
      samples,
      seq,
      segments,
    })
  }
}

// ---- pitch, volume (989snd util.cpp, vagvoice.cpp)

const K_NOTE_PITCH: [u16; 140] = [
  0x8000, 0x879C, 0x8FAC, 0x9837, 0xA145, 0xAADC, 0xB504, 0xBFC8, 0xCB2F, 0xD744, 0xE411, 0xF1A1,
  0x8000, 0x800E, 0x801D, 0x802C, 0x803B, 0x804A, 0x8058, 0x8067, 0x8076, 0x8085, 0x8094, 0x80A3,
  0x80B1, 0x80C0, 0x80CF, 0x80DE, 0x80ED, 0x80FC, 0x810B, 0x811A, 0x8129, 0x8138, 0x8146, 0x8155,
  0x8164, 0x8173, 0x8182, 0x8191, 0x81A0, 0x81AF, 0x81BE, 0x81CD, 0x81DC, 0x81EB, 0x81FA, 0x8209,
  0x8218, 0x8227, 0x8236, 0x8245, 0x8254, 0x8263, 0x8272, 0x8282, 0x8291, 0x82A0, 0x82AF, 0x82BE,
  0x82CD, 0x82DC, 0x82EB, 0x82FA, 0x830A, 0x8319, 0x8328, 0x8337, 0x8346, 0x8355, 0x8364, 0x8374,
  0x8383, 0x8392, 0x83A1, 0x83B0, 0x83C0, 0x83CF, 0x83DE, 0x83ED, 0x83FD, 0x840C, 0x841B, 0x842A,
  0x843A, 0x8449, 0x8458, 0x8468, 0x8477, 0x8486, 0x8495, 0x84A5, 0x84B4, 0x84C3, 0x84D3, 0x84E2,
  0x84F1, 0x8501, 0x8510, 0x8520, 0x852F, 0x853E, 0x854E, 0x855D, 0x856D, 0x857C, 0x858B, 0x859B,
  0x85AA, 0x85BA, 0x85C9, 0x85D9, 0x85E8, 0x85F8, 0x8607, 0x8617, 0x8626, 0x8636, 0x8645, 0x8655,
  0x8664, 0x8674, 0x8683, 0x8693, 0x86A2, 0x86B2, 0x86C1, 0x86D1, 0x86E0, 0x86F0, 0x8700, 0x870F,
  0x871F, 0x872E, 0x873E, 0x874E, 0x875D, 0x876D, 0x877D, 0x878C,
];

/// The SPU's pitch (0x1000: 48 kHz) of `note`+`fine` for a sample whose `center` note plays it at
/// its rate (sceSdNote2Pitch, its integer arithmetic)
fn note_to_pitch(center_note: u16, center_fine: u16, note: u16, fine: i16) -> u16 {
  let fine_all = fine as i32 + center_fine as i32;
  let mut fine2 = fine_all;
  if fine_all < 0 {
    fine2 = fine_all + 127;
  }
  fine2 /= 128;
  let n = note as i32 + fine2 - center_note as i32;
  let mut val3 = n / 6;
  if n < 0 {
    val3 -= 1;
  }
  let mut offset2 = fine_all - fine2 * 128;
  let mut val2 = if n < 0 { -1 } else { 0 };
  if val3 < 0 {
    val3 -= 1;
  }
  val2 = (val3 / 2) - val2;
  let mut val = val2 - 2;
  let mut offset1 = n - val2 * 12;
  if offset1 < 0 || (offset1 == 0 && offset2 < 0) {
    offset1 += 12;
    val = val2 - 3;
  }
  if offset2 < 0 {
    offset1 = (offset1 - 1) + fine2;
    offset2 += (fine2 + 1) * 128;
  }
  let t = |i: i32| *K_NOTE_PITCH.get(i.max(0) as usize).unwrap_or(&0x8000) as i32;
  let mut ret = (t(offset1) * t(offset2 + 12)) / 0x10000;
  if val < 0 {
    let s = (-val).min(31);
    ret = (ret + (1 << (s - 1))) >> s;
  }
  ret as u16
}

/// A tone's pitch at `note`+`fine` (PS1Note2Pitch: a center note >= 0 is the PS1's, 44.1 kHz)
pub fn tone_pitch(center_note: i8, center_fine: i8, note: i16, fine: i16) -> u16 {
  let ps1 = center_note >= 0;
  let center = (center_note as i16).unsigned_abs();
  let pitch = note_to_pitch(center, center_fine as i16 as u16, note as u16, fine);
  if ps1 {
    (44100 * pitch as u32 / 48000) as u16
  } else {
    pitch
  }
}

/// The note a tone plays bent by `pb` (the wheel, -0x8000..0x7fff) and moved by `pm` (128ths of a
/// note): (note, fine) (989snd's PitchBend)
fn pitch_bend(t: &Tone, pb: i32, pm: i32, note: i32, fine: i32) -> (i16, i16) {
  let v9 = (note << 7) + fine + pm;
  let v7 = if pb >= 0 {
    t.pb_high as i32 * (pb << 7) / 0x7fff + v9
  } else {
    t.pb_low as i32 * (pb << 7) / 0x8000 + v9
  };
  ((v7 / 128) as i16, (v7 % 128) as i16)
}

/// 989snd's pan table: 0..180 half degrees, (left, right)
fn pan_table(i: usize) -> (i32, i32) {
  let a = (i as f64) * std::f64::consts::PI / 360.0;
  ((16383.0 * a.cos()) as i32, (16383.0 * a.sin()) as i32)
}

/// A voice's volumes (989snd's MakeVolumeB): the sound's, the note's, the program's and the tone's,
/// their pans added (degrees)
fn make_volume(
  sound_vol: i32,
  velocity_vol: i32,
  pan: i32,
  prog_vol: i32,
  prog_pan: i32,
  tone_vol: i32,
  tone_pan: i32,
) -> (i32, i32) {
  let mut vol = sound_vol * 258;
  vol = vol * velocity_vol / 0x7f;
  vol = vol * prog_vol / 0x7f;
  vol = vol * tone_vol / 0x7f;
  if vol == 0 {
    return (0, 0);
  }
  let mut p = (pan + tone_pan + prog_pan).rem_euclid(360);
  if p >= 270 {
    p -= 270;
  } else {
    p += 90;
  }
  let p = p as usize;
  if p < 180 {
    let (l, r) = pan_table(p);
    (
      (l * vol / 0x3fff) as i16 as i32,
      (r * vol / 0x3fff) as i16 as i32,
    )
  } else {
    let (l, r) = pan_table(p - 180);
    (
      (r * vol / 0x3fff) as i16 as i32,
      (l * vol / 0x3fff) as i16 as i32,
    )
  }
}

/// A volume through its group's master volume (full: 0x400), as the SPU's: squared
/// (AdjustVolToGroup), then as the voice's register holds it
fn group_volume(v: i32) -> i32 {
  let v = v.min(0x7ffe);
  let sign = if v < 0 { -1 } else { 1 };
  let adj = (v * v / 0x7ffe * sign) as i16 as i32;
  ((adj >> 1) << 1) as i16 as i32
}

// ---- the SPU's voice (game/sound/common: voice.cpp, envelope.cpp)

#[derive(Clone, Copy, PartialEq)]
enum Phase {
  Attack,
  Decay,
  Sustain,
  Release,
  Stopped,
}

#[derive(Clone, Copy)]
struct Adsr {
  reg: u32,
  phase: Phase,
  shift: u8,
  step: i8,
  exp: bool,
  decrease: bool,
  counter: u32,
  level: i32,
  target: i32,
}

impl Adsr {
  fn new(adsr1: u16, adsr2: u16) -> Adsr {
    Adsr {
      reg: adsr1 as u32 | (adsr2 as u32) << 16,
      phase: Phase::Stopped,
      shift: 0,
      step: 0,
      exp: false,
      decrease: false,
      counter: 0,
      level: 0,
      target: 0,
    }
  }

  fn bits(&self, at: u32, n: u32) -> u32 {
    (self.reg >> at) & ((1 << n) - 1)
  }

  fn update(&mut self) {
    match self.phase {
      Phase::Attack => {
        self.exp = self.bits(15, 1) != 0;
        self.decrease = false;
        self.shift = self.bits(10, 5) as u8;
        self.step = 7 - self.bits(8, 2) as i8;
        self.target = 0x7fff;
      }
      Phase::Decay => {
        self.exp = true;
        self.decrease = true;
        self.shift = self.bits(4, 4) as u8;
        self.step = -8;
        self.target = ((self.bits(0, 4) + 1) << 11) as i32;
      }
      Phase::Sustain => {
        self.exp = self.bits(31, 1) != 0;
        self.decrease = self.bits(30, 1) != 0;
        self.shift = self.bits(24, 5) as u8;
        let s = self.bits(22, 2) as i8;
        self.step = if self.decrease { -8 + s } else { 7 - s };
        self.target = 0;
      }
      Phase::Release => {
        self.exp = self.bits(21, 1) != 0;
        self.decrease = true;
        self.shift = self.bits(16, 5) as u8;
        self.step = -8;
        self.target = 0;
      }
      Phase::Stopped => {}
    }
  }

  fn attack(&mut self) {
    self.phase = Phase::Attack;
    self.level = 0;
    self.counter = 0;
    self.update();
  }

  fn release(&mut self) {
    if self.phase != Phase::Stopped {
      self.phase = Phase::Release;
      self.counter = 0;
      self.update();
    }
  }

  fn stop(&mut self) {
    self.phase = Phase::Stopped;
    self.level = 0;
  }

  /// Envelope::Step
  fn step(&mut self) {
    let mut c_step: u32 = 0x80_0000;
    let shift = self.shift as i32 - 11;
    if shift > 0 {
      c_step >>= shift.min(31);
    }
    let mut step = ((self.step as i32) << (11 - self.shift as i32).max(0)) as i16 as i32;
    if self.exp {
      if !self.decrease && self.level > 0x6000 {
        c_step >>= 2;
      }
      if self.decrease {
        step = ((step * self.level) >> 15) as i16 as i32;
      }
    }
    self.counter += c_step;
    if self.counter >= 0x80_0000 {
      self.counter = 0;
      self.level = (self.level + step).clamp(0, 0x7fff);
    }
  }

  fn run(&mut self) {
    if self.phase == Phase::Stopped {
      return;
    }
    self.step();
    if self.phase == Phase::Sustain {
      return;
    }
    let reached = if self.decrease {
      self.level <= self.target
    } else {
      self.level >= self.target
    };
    if reached {
      self.phase = match self.phase {
        Phase::Attack => Phase::Decay,
        Phase::Decay => Phase::Sustain,
        Phase::Release => Phase::Stopped,
        p => p,
      };
      self.update();
    }
  }
}

const K_COEFS: [[i32; 2]; 5] = [[0, 0], [60, 0], [115, -52], [98, -55], [122, -60]];

/// A voice playing a tone of the bank for a note of a sequence
struct Voice {
  /// the sequence playing it (Midi::id), its channel and note
  owner: u32,
  channel: u8,
  note: u8,
  tone: Tone,
  start_note: i32,
  pb: i32,
  pm: i32,
  pitch: u16,
  vol: (i32, i32),
  adsr: Adsr,
  /// where it reads its sample: in 16-bit words from the tone's sample, the loop's start
  nax: u32,
  lsa: u32,
  header: u16,
  hist: (i32, i32),
  buf: [i16; 32],
  read: usize,
  len: usize,
  counter: u32,
}

impl Voice {
  fn word(&self, samples: &[u8], i: u32) -> u16 {
    u16_at(samples, self.tone.sample + 2 * i as usize).unwrap_or(0x0100)
  }

  fn set_pitch(&mut self) {
    let (n, f) = pitch_bend(&self.tone, self.pb, self.pm, self.start_note, 0);
    self.pitch = tone_pitch(self.tone.center_note, self.tone.center_fine, n, f);
  }

  fn key_on(&mut self, samples: &[u8]) {
    self.nax = 1;
    self.update_header(samples);
    self.adsr.attack();
    self.counter = 0;
    self.hist = (0, 0);
    self.len = 0;
  }

  fn update_header(&mut self, samples: &[u8]) {
    self.header = self.word(samples, self.nax & !7);
    if self.header & 0x400 != 0 {
      self.lsa = self.nax & !7;
    }
  }

  fn push(&mut self, s: i16) {
    self.buf[(self.read + self.len) & 31] = s;
    self.len += 1;
  }

  fn decode(&mut self, samples: &[u8]) {
    if self.len >= 16 {
      return;
    }
    if self.adsr.phase == Phase::Stopped {
      for _ in 0..4 {
        self.push(0);
      }
    } else {
      let mut data = self.word(samples, self.nax) as u32;
      let shift = (self.header & 0xf) as u32;
      let c = K_COEFS[((self.header >> 4) & 7).min(4) as usize];
      for _ in 0..4 {
        let mut s = ((((data & 0xf) << 12) as u16 as i16) as i32) >> shift;
        s += (c[0] * self.hist.0) >> 6;
        s += (c[1] * self.hist.1) >> 6;
        let s = s.clamp(-0x8000, 0x7fff);
        self.hist = (s, self.hist.0);
        self.push(s as i16);
        data >>= 4;
      }
    }
    self.nax += 1;
    if self.nax & 7 == 0 {
      if self.header & 0x100 != 0 {
        self.nax = self.lsa;
        if self.header & 0x200 == 0 {
          self.adsr.stop();
        }
      }
      self.update_header(samples);
      self.nax += 1;
    }
  }

  /// A sample out: (left, right)
  fn run(&mut self, samples: &[u8]) -> (i32, i32) {
    self.decode(samples);
    let p = |k: usize| self.buf[(self.read + k) & 31] as f32;
    let t = (self.counter & 0xfff) as f32 / 4096.0;
    // the SPU's gaussian, nearly: a cubic B-spline over the next 4 samples
    let (t2, t3) = (t * t, t * t * t);
    let w0 = (1.0 - t).powi(3) / 6.0;
    let w1 = (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0;
    let w2 = (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0;
    let w3 = t3 / 6.0;
    let s = (p(0) * w0 + p(1) * w1 + p(2) * w2 + p(3) * w3) as i32;
    self.counter += (self.pitch as u32).min(0x3fff);
    let steps = (self.counter >> 12) as usize;
    self.counter &= 0xfff;
    let steps = steps.min(self.len);
    self.read = (self.read + steps) & 31;
    self.len -= steps;
    let s = ((s * self.adsr.level) >> 15) as i16 as i32;
    let out = ((s * self.vol.0) >> 15, (s * self.vol.1) >> 15);
    self.adsr.run();
    out
  }
}

// ---- the sequencer (midi_handler.cpp, ame_handler.cpp)

/// A sequence playing: its state
struct Midi {
  /// its own id (the voices it plays)
  id: u32,
  start: usize,
  ptr: usize,
  status: u8,
  tempo: u32,
  ppq: u32,
  tick_error: i32,
  ppt: i32,
  countdown: u64,
  get_delta: bool,
  complete: bool,
  repeats: i8,
  vol: i32,
  pan: i32,
  mute: [bool; 16],
  chan_vol: [i8; 16],
  chan_pan: [i16; 16],
  bend: [i16; 16],
  programs: [u8; 16],
  /// times it went back to its start, the tick it last (re)started (the loop's search)
  loops: u32,
  started_at: usize,
}

/// A sequence (re)starting: when, the AME's state and the sequences playing, how far each other
/// one is from its own start (ticks)
struct Mark {
  tick: usize,
  segment: u32,
  state: u64,
  others: Vec<(u32, usize)>,
}

/// What a sequence's events change beyond it: the voices, the AME's state
struct Player<'a> {
  bank: &'a Bank,
  voices: Vec<Voice>,
  next_id: u32,
}

/// The AME's state (what its scripts read and write), the segments it plays
#[derive(Clone, Default, Hash)]
struct Ame {
  registers: [u8; 16],
  groups: [Group; 16],
  macros: [usize; 16],
  /// segments to start, segments to stop (applied by the AME's tick)
  start: Vec<u32>,
  stop: Vec<u32>,
}

/// The voices a sequence plays on a channel
fn of_channel(voices: &mut [Voice], id: u32, channel: u8) -> impl Iterator<Item = &mut Voice> {
  voices
    .iter_mut()
    .filter(move |v| v.owner == id && v.channel == channel)
}

/// an AME group: its basis (0: the excitement, else a register + 1), its channels and the range
/// each plays in
type Group = (u8, Vec<(u8, i8, i8)>);

fn midi_to_360_pan(pan: u8) -> i16 {
  if pan >= 64 {
    (90 * (pan as i32 - 64) / 63) as i16
  } else {
    (90 * pan as i32 / 64 + 270) as i16
  }
}

impl Midi {
  fn new(id: u32, s: &Segment, repeats: i8, vol: i32, pan: i32) -> Midi {
    Midi {
      id,
      start: s.start,
      ptr: s.start,
      status: 0,
      tempo: s.tempo,
      ppq: s.ppq,
      tick_error: 0,
      ppt: 0,
      countdown: 0,
      get_delta: true,
      complete: false,
      repeats,
      vol,
      pan,
      mute: [false; 16],
      chan_vol: [0x7f; 16],
      chan_pan: [0; 16],
      bend: [0; 16],
      programs: [0; 16],
      loops: 0,
      started_at: 0,
    }
  }

  fn byte(&self, seq: &[u8], k: usize) -> u8 {
    seq.get(self.ptr + k).copied().unwrap_or(0xff)
  }

  fn ppt(&self) -> i32 {
    (100 * K_MICS_PER_TICK / (self.tempo / self.ppq).max(1) as i64) as i32
  }

  fn new_delta(&mut self, seq: &[u8]) {
    let mut delta: u32 = 0;
    loop {
      let b = seq.get(self.ptr).copied().unwrap_or(0);
      self.ptr += 1;
      delta = (delta << 7) | (b & 0x7f) as u32;
      if b & 0x80 == 0 {
        break;
      }
    }
    self.ppt = self.ppt();
    let mut tick_delta = (100 * delta as i64 + self.tick_error as i64) as i32;
    if tick_delta < 0 || tick_delta < self.ppt / 2 {
      self.tick_error = tick_delta;
      tick_delta = 0;
    }
    if tick_delta != 0 {
      self.countdown = ((tick_delta / 100) as i64 * self.tempo as i64 / self.ppq as i64 - 1
        + K_MICS_PER_TICK)
        .max(0) as u64
        / K_MICS_PER_TICK as u64;
      self.tick_error = (tick_delta as i64 - self.ppt as i64 * self.countdown as i64) as i32;
    }
  }

  fn note_on(&mut self, p: &mut Player, seq: &[u8]) {
    let channel = self.status & 0xf;
    let (note, velocity) = (self.byte(seq, 0), self.byte(seq, 1));
    if velocity == 0 {
      return self.note_off(p, seq);
    }
    self.ptr += 2;
    if self.mute[channel as usize] {
      return;
    }
    let bank = p.bank;
    let Some(prog) = bank.progs.get(self.programs[channel as usize] as usize) else {
      return;
    };
    for t in &prog.tones {
      if (note as i32) < t.map_low as i32
        || (note as i32) > t.map_high as i32
        || t.flags & 0x10 != 0
      {
        continue;
      }
      let pan = self.chan_pan[channel as usize] as i32 + self.pan;
      let base = make_volume(
        self.vol,
        velocity as i32 * self.chan_vol[channel as usize] as i32 / 0x7f,
        if pan >= 360 { pan - 360 } else { pan },
        prog.vol as i32,
        prog.pan as i32,
        t.vol as i32,
        t.pan as i32,
      );
      let mut v = Voice {
        owner: self.id,
        channel,
        note,
        tone: *t,
        start_note: note as i32,
        // (OpenGOAL's swaps the wheel and the modulation here, a note started while the wheel is
        // turned then sounding notes away)
        pb: self.bend[channel as usize] as i32,
        pm: 0,
        pitch: 0,
        vol: (group_volume(base.0), group_volume(base.1)),
        adsr: Adsr::new(t.adsr1, t.adsr2),
        nax: 0,
        lsa: 0,
        header: 0,
        hist: (0, 0),
        buf: [0; 32],
        read: 0,
        len: 0,
        counter: 0,
      };
      v.set_pitch();
      v.key_on(&bank.samples);
      p.voices.push(v);
    }
  }

  fn note_off(&mut self, p: &mut Player, seq: &[u8]) {
    let channel = self.status & 0xf;
    let note = self.byte(seq, 0);
    for v in of_channel(&mut p.voices, self.id, channel) {
      if v.note == note {
        v.adsr.release();
      }
    }
    self.ptr += 2;
  }

  fn pitch_wheel(&mut self, p: &mut Player, seq: &[u8]) {
    let channel = self.status & 0xf;
    let raw = (self.byte(seq, 0) & 0x7f) as i32 | ((self.byte(seq, 1) & 0x7f) as i32) << 7;
    let bend = (0xffff * raw / 0x3fff + 0x8000) as u16 as i16;
    self.bend[channel as usize] = bend;
    for v in of_channel(&mut p.voices, self.id, channel) {
      v.pb = bend as i32;
      v.set_pitch();
    }
    self.ptr += 2;
  }

  fn meta(&mut self, seq: &[u8]) {
    let kind = self.byte(seq, 0);
    let len = self.byte(seq, 1) as usize;
    if kind == 0x2f {
      // the end: again from the start, as many times as the sound repeats (0: always)
      self.ptr = self.start;
      self.loops += 1;
      self.repeats = self.repeats.wrapping_sub(1);
      if self.repeats == 0 {
        self.complete = true;
      }
      if self.repeats < 0 {
        self.repeats = 0;
      }
      return;
    }
    if kind == 0x51 {
      self.tempo = (self.byte(seq, 2) as u32) << 16
        | (self.byte(seq, 3) as u32) << 8
        | self.byte(seq, 4) as u32;
      self.ppt = self.ppt();
    }
    self.ptr += len + 2;
  }

  /// One tick of the sequencer (MidiHandler::Step): the events due
  fn step(&mut self, p: &mut Player, ame: &mut Ame, seq: &[u8]) {
    if self.get_delta {
      self.new_delta(seq);
      self.get_delta = false;
    } else {
      self.countdown = self.countdown.saturating_sub(1);
    }
    let mut guard = 0;
    while self.countdown == 0 && !self.complete {
      guard += 1;
      if guard > 100_000 || self.ptr >= seq.len() {
        self.complete = true;
        break;
      }
      // running status: a new status has its top bit
      if self.byte(seq, 0) & 0x80 != 0 {
        self.status = self.byte(seq, 0);
        self.ptr += 1;
      }
      match self.status >> 4 {
        0x8 => self.note_off(p, seq),
        0x9 => self.note_on(p, seq),
        0xa => self.ptr += 2,
        0xb => {
          let (c, v) = (self.byte(seq, 0), self.byte(seq, 1));
          let ch = (self.status & 0xf) as usize;
          match c {
            0x7 => self.chan_vol[ch] = v as i8,
            0xa => self.chan_pan[ch] = midi_to_360_pan(v),
            // (OpenGOAL's stops the sequence on another controller)
            _ => {}
          }
          self.ptr += 2;
        }
        0xc => {
          self.programs[(self.status & 0xf) as usize] = self.byte(seq, 0);
          self.ptr += 1;
        }
        // as OpenGOAL's: the channel's note let go
        0xd => {
          let note = self.byte(seq, 0);
          for v in of_channel(&mut p.voices, self.id, self.status & 0xf) {
            if v.note == note {
              v.adsr.release();
            }
          }
          self.ptr += 1;
        }
        0xe => self.pitch_wheel(p, seq),
        0xf if self.status == 0xff => self.meta(seq),
        0xf if self.status == 0xf0 && self.byte(seq, 0) == 0x75 => {
          self.ptr += 1;
          if !p.bank.multi {
            self.complete = true;
            break;
          }
          let at = self.ptr;
          let (cont, at) = ame.run(self, seq, at, 0);
          self.ptr = at;
          if !cont {
            self.complete = true;
          }
        }
        _ => {
          self.complete = true;
          break;
        }
      }
      self.new_delta(seq);
    }
  }
}

impl Ame {
  /// An AME script at `at` (AmeHandler::RunAME): whether the sequence running it goes on, where it
  /// ends
  fn run(&mut self, midi: &mut Midi, seq: &[u8], mut at: usize, depth: u32) -> (bool, usize) {
    let b = |k: usize| seq.get(k).copied().unwrap_or(0xf7);
    let (mut skip, mut done, mut cont) = (0u8, false, true);
    let excite: u8 = 0;
    if depth > 8 {
      return (true, at);
    }
    while !done {
      let op = b(at);
      at += 1;
      // an op of `n` arguments, skipped when the last test failed
      macro_rules! op {
        ($n:expr, $body:block) => {{
          if skip != 0 {
            if skip == 1 {
              skip = 0;
            }
          } else $body
          at += $n;
        }};
      }
      match op {
        0x0 => op!(1, {
          if excite as i32 <= b(at) as i32 + 1 {
            skip = 1;
          }
        }),
        0x1 => op!(1, {
          if excite as i32 != b(at) as i32 + 1 {
            skip = 1;
          }
        }),
        0x2 => op!(1, {
          if excite as i32 > b(at) as i32 + 1 {
            skip = 1;
          }
        }),
        0x3 => op!(1, { self.stop.push(b(at) as u32) }),
        0x4 => {
          if skip == 1 {
            skip = 2;
          }
        }
        0x5 => {
          if skip == 2 {
            skip = 0;
          }
        }
        0x6 => op!(2, {
          if self.registers[(b(at) & 15) as usize] as i32 > b(at + 1) as i32 - 1 {
            skip = 1;
          }
        }),
        0x7 => op!(2, {
          if (self.registers[(b(at) & 15) as usize] as i32) < b(at + 1) as i32 + 1 {
            skip = 1;
          }
        }),
        0xb => {
          self.macros[(b(at) & 15) as usize] = at + 1;
          while b(at) != 0xf7 && at < seq.len() {
            at += 1;
          }
          at += 1;
        }
        0xc => op!(1, {
          let m = self.macros[(b(at) & 15) as usize];
          let (sub, _) = self.run(midi, seq, m, depth + 1);
          if !sub {
            cont = false;
            done = true;
          }
        }),
        0xd => op!(1, {
          cont = false;
          done = true;
          self
            .start
            .push((self.registers[(b(at) & 15) as usize] as u32).wrapping_sub(1));
        }),
        0xe => op!(1, {
          self
            .start
            .push((self.registers[(b(at) & 15) as usize] as u32).wrapping_sub(1));
        }),
        0xf => {
          if skip != 0 {
            while b(at) != 0x7f && at < seq.len() {
              at += 1;
            }
            at += 1;
            if skip == 1 {
              skip = 0;
            }
          } else {
            let group = (b(at) & 15) as usize;
            let basis = b(at + 1);
            at += 2;
            let mut channels = Vec::new();
            while b(at) != 0xf7 && at < seq.len() {
              channels.push((b(at), b(at + 1) as i8, b(at + 2) as i8));
              at += 3;
            }
            self.groups[group] = (basis, channels);
            at += 1;
          }
        }
        0x10 => op!(1, {
          let (basis, channels) = &self.groups[(b(at) & 15) as usize];
          let comp = if *basis == 0 {
            excite
          } else {
            self.registers[((*basis - 1) & 15) as usize]
          } as i32;
          for &(ch, lo, hi) in channels {
            midi.mute[(ch & 15) as usize] = comp < lo as i32 || comp > hi as i32;
          }
        }),
        0x11 => op!(1, {
          done = true;
          cont = false;
          self.start.push(b(at) as u32);
        }),
        0x12 => op!(1, { self.start.push(b(at) as u32) }),
        0x13 => op!(2, { self.registers[(b(at) & 15) as usize] = b(at + 1) }),
        0x14 => op!(1, {
          let r = &mut self.registers[(b(at) & 15) as usize];
          if *r < 0x7f {
            *r += 1;
          }
        }),
        0x15 => op!(1, {
          let r = &mut self.registers[(b(at) & 15) as usize];
          if *r > 0 {
            *r -= 1;
          }
        }),
        0x16 => op!(2, {
          if self.registers[(b(at) & 15) as usize] != b(at + 1) {
            skip = 1;
          }
        }),
        // (OpenGOAL's fails there)
        _ => return (false, at),
      }
      if b(at) == 0xf7 {
        at += 1;
        done = true;
      }
    }
    (cont, at)
  }
}

/// A music played: 48 kHz stereo, its loop from `loop_start` to its end
pub struct Music {
  pub left: Vec<i16>,
  pub right: Vec<i16>,
  pub loop_start: usize,
}

/// The music of a MUS file played, `max_seconds` at most: until it comes back to where its loop
/// starts (then the loop's first seconds as they follow its end), or ends
pub fn render_music(mus: &[u8], max_seconds: f32) -> Result<Music, String> {
  let bank = Bank::read(mus)?;
  let mut p = Player {
    bank: &bank,
    voices: Vec::new(),
    next_id: 1,
  };
  let mut ame = Ame::default();
  let mut midis: BTreeMap<u32, Midi> = BTreeMap::new();
  let vol = bank.vol.min(127);
  let first = |p: &mut Player, seg: u32| -> Option<Midi> {
    let s = bank.segments.get(seg as usize).filter(|s| s.midi)?;
    p.next_id += 1;
    Some(Midi::new(p.next_id, s, bank.repeats, vol, bank.pan))
  };
  if let Some(m) = first(&mut p, 0) {
    midis.insert(0, m);
  }
  let (mut left, mut right): (Vec<i32>, Vec<i32>) = (Vec::new(), Vec::new());
  let max_ticks = (max_seconds.max(1.0) * K_TICKS as f32) as usize;
  // where each sequence (re)started: the loop's search compares them
  let mut marks: Vec<Mark> = Vec::new();
  // the loop (ticks), once found: rendered on a little after its end
  let mut found: Option<(usize, usize)> = None;
  const K_AFTER: usize = 2 * K_TICKS;
  for tick in 0.. {
    if found.is_some_and(|(_, end)| tick >= end + K_AFTER) || tick >= max_ticks + K_AFTER {
      break;
    }
    // the sequences' events; those starting (their first step) or going back to their start
    let mut restarted: Vec<u32> = Vec::new();
    let ids: Vec<u32> = midis.keys().copied().collect();
    for seg in ids {
      let Some(mut m) = midis.remove(&seg) else {
        continue;
      };
      let (loops, first_step) = (m.loops, m.get_delta);
      m.step(&mut p, &mut ame, &bank.seq);
      if m.loops != loops || first_step {
        m.started_at = tick;
        restarted.push(seg);
      }
      for s in std::mem::take(&mut ame.stop) {
        if s == seg {
          m.complete = true;
        } else if let Some(o) = midis.get_mut(&s) {
          o.complete = true;
        }
        let owner = if s == seg {
          m.id
        } else {
          midis.get(&s).map_or(0, |o| o.id)
        };
        for v in p.voices.iter_mut().filter(|v| v.owner == owner) {
          v.adsr.release();
        }
      }
      let starts = std::mem::take(&mut ame.start);
      if m.complete {
        // its notes cut (989snd's handler gone)
        for v in p.voices.iter_mut().filter(|v| v.owner == m.id) {
          v.adsr.stop();
        }
      } else {
        midis.insert(seg, m);
      }
      for s in starts {
        if s != seg
          && !midis.contains_key(&s)
          && let Some(n) = first(&mut p, s)
        {
          midis.insert(s, n);
        }
      }
    }
    p.voices.retain(|v| v.adsr.phase != Phase::Stopped);
    if found.is_none() && tick < max_ticks {
      // a sequence starting again as it started before: the AME's state the same, the same
      // sequences playing, each as far from its own start (to a few ticks: each sequence keeps its
      // own fractions of ticks): the music loops from there
      let mut h = DefaultHasher::new();
      ame.hash(&mut h);
      for (seg, m) in &midis {
        (seg, m.mute).hash(&mut h);
      }
      let state = h.finish();
      for seg in restarted.into_iter().filter(|s| midis.contains_key(s)) {
        let others: Vec<(u32, usize)> = midis
          .iter()
          .filter(|(s, _)| **s != seg)
          .map(|(s, m)| (*s, tick - m.started_at))
          .collect();
        let same = |m: &Mark| {
          m.segment == seg
            && m.state == state
            && m.others.len() == others.len()
            && m
              .others
              .iter()
              .zip(&others)
              .all(|(a, b)| a.0 == b.0 && a.1.abs_diff(b.1) <= 6)
        };
        if let Some(m) = marks.iter().find(|m| same(m)) {
          found = Some((m.tick, tick));
          break;
        }
        marks.push(Mark {
          tick,
          segment: seg,
          state,
          others,
        });
      }
    }
    if midis.is_empty() && p.voices.is_empty() {
      break;
    }
    for _ in 0..K_TICK_SAMPLES {
      let (mut l, mut r) = (0i32, 0i32);
      for v in p.voices.iter_mut() {
        let (a, b) = v.run(&bank.samples);
        l += a;
        r += b;
      }
      // the synth's sum (OpenGOAL's then halves it: the game halves this one, played)
      left.push(l);
      right.push(r);
    }
  }
  let (start, end) = match found {
    Some((s, e)) => (s * K_TICK_SAMPLES, e * K_TICK_SAMPLES),
    None => (0, left.len().min(max_ticks * K_TICK_SAMPLES)),
  };
  // the loop's first seconds as they follow its end (the notes still sounding there), faded into
  // the loop as it was
  let after = left.len().saturating_sub(end).min(end - start);
  for k in 0..after {
    let w = if k < after * 3 / 4 {
      1.0
    } else {
      (after - k) as f32 / (after / 4).max(1) as f32
    };
    for ch in [&mut left, &mut right] {
      let a = ch[end + k] as f32;
      let b = ch[start + k] as f32;
      ch[start + k] = (a * w + b * (1.0 - w)) as i32;
    }
  }
  left.truncate(end);
  right.truncate(end);
  // as loud as 16 bits hold, never clipped: the game plays a sound's sample on the square of the
  // music's volume, where its own musics (streams) go by the volume itself
  let peak = left
    .iter()
    .chain(&right)
    .map(|v| v.unsigned_abs())
    .max()
    .unwrap_or(0)
    .max(1);
  let to16 = |ch: Vec<i32>| -> Vec<i16> {
    ch.into_iter()
      .map(|v| (v as i64 * 0x7a00 / peak as i64) as i16)
      .collect()
  };
  Ok(Music {
    left: to16(left),
    right: to16(right),
    loop_start: start,
  })
}

// ---- the PS2's ADPCM

type Encoded = (i64, u8, u8, [u8; 28], (i32, i32));

/// `pcm` as the PS2's ADPCM (16 bytes for 28 samples), as a voice plays it: its loop from sample
/// `loop_start` (a multiple of 28) to its end, else played once
pub fn encode_adpcm(pcm: &[i16], loop_start: Option<usize>) -> Vec<u8> {
  let blocks = pcm.len().div_ceil(28).max(1);
  let loop_block = loop_start.map(|s| s / 28);
  let mut out = Vec::with_capacity(blocks * 16);
  let mut hist = (0i32, 0i32);
  for k in 0..blocks {
    let mut x = [0i32; 28];
    for (i, v) in x.iter_mut().enumerate() {
      *v = *pcm.get(k * 28 + i).unwrap_or(&0) as i32;
    }
    // no prediction where the voice comes from elsewhere (its start, the loop's)
    let only_flat = k == 0 || Some(k) == loop_block;
    // (error, filter, shift, nibbles, the history after it)
    let mut best: Option<Encoded> = None;
    for (f, &c) in K_COEFS
      .iter()
      .enumerate()
      .take(if only_flat { 1 } else { 5 })
    {
      let pred = |h: (i32, i32)| ((c[0] * h.0) >> 6) + ((c[1] * h.1) >> 6);
      // the shift that holds the largest step
      let (mut h, mut most) = (hist, 0i32);
      for &s in &x {
        most = most.max((s - pred(h)).abs());
        h = (s, h.0);
      }
      let mut k_bits = 0u32;
      while k_bits < 12 && (most >> k_bits) > 7 {
        k_bits += 1;
      }
      let shift = 12 - k_bits as u8;
      let (mut h, mut err) = (hist, 0i64);
      let mut nib = [0u8; 28];
      for (i, &s) in x.iter().enumerate() {
        let p = pred(h);
        let r = s - p;
        let q = ((r as f32 / (1 << k_bits) as f32).round() as i32).clamp(-8, 7);
        nib[i] = (q & 0xf) as u8;
        let dec = ((((q & 0xf) << 12) as u16 as i16 as i32) >> shift) + p;
        let dec = dec.clamp(-0x8000, 0x7fff);
        err += ((s - dec) as i64).pow(2);
        h = (dec, h.0);
      }
      if best.as_ref().is_none_or(|b| err < b.0) {
        best = Some((err, f as u8, shift, nib, h));
      }
    }
    let (_, f, shift, nib, h) = best.unwrap_or((0, 0, 12, [0; 28], (0, 0)));
    hist = h;
    let mut flags = 0u8;
    if Some(k) == loop_block {
      flags |= 0x04;
    }
    if k + 1 == blocks {
      flags |= if loop_block.is_some() { 0x03 } else { 0x01 };
    }
    out.push(f << 4 | shift);
    out.push(flags);
    for i in 0..14 {
      out.push(nib[2 * i] | nib[2 * i + 1] << 4);
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn pitches_as_the_sound_library_computes_them() {
    // a PS2 tone at its note: 48 kHz; an octave up: twice; a PS1 tone: 44.1 kHz
    assert_eq!(tone_pitch(-60, 0, 60, 0), 0x1000);
    assert_eq!(tone_pitch(-60, 0, 72, 0), 0x2000);
    assert_eq!(tone_pitch(-60, 0, 48, 0), 0x800);
    assert_eq!(tone_pitch(60, 0, 60, 0), (0x1000 * 44100 / 48000) as u16);
    // the pan table's ends and middle, as 989snd's
    assert_eq!(pan_table(0), (0x3fff, 0));
    assert_eq!(pan_table(1), (0x3ffe, 0x008e));
    assert_eq!(pan_table(90), (0x2d40, 0x2d40));
  }

  #[test]
  fn adpcm_written_reads_back() {
    // a tone, its loop from block 2: the blocks' flags, the samples as a voice decodes them
    let pcm: Vec<i16> = (0..28 * 10)
      .map(|i| ((i as f32 * 0.07).sin() * 12000.0) as i16)
      .collect();
    let data = encode_adpcm(&pcm, Some(56));
    assert_eq!(data.len(), 160);
    assert_eq!(data[1], 0);
    assert_eq!(data[2 * 16 + 1], 0x04);
    assert_eq!(data[9 * 16 + 1], 0x03);
    let back = crate::io::voices::decode_blocks(&data);
    assert_eq!(back.len(), pcm.len());
    // close, but where nothing is predicted (the start, the loop's start: a block each)
    let err = |flat: bool| {
      (0..pcm.len())
        .filter(|i| (i / 28 == 0 || i / 28 == 2) == flat)
        .map(|i| (pcm[i] as i32 - back[i] as i32).abs())
        .max()
        .unwrap()
    };
    assert!(
      err(false) < 200 && err(true) < 1100,
      "{} {}",
      err(false),
      err(true)
    );
    // a voice playing it: its loop's start found, the loop gone round again
    let mut v = Voice {
      owner: 0,
      channel: 0,
      note: 60,
      tone: Tone {
        center_note: -60,
        sample: 0,
        adsr1: 0x000f,
        adsr2: 0x1f0a,
        ..Default::default()
      },
      start_note: 60,
      pb: 0,
      pm: 0,
      pitch: 0,
      vol: (0x7ffe, 0x7ffe),
      adsr: Adsr::new(0x000f, 0x1f0a),
      nax: 0,
      lsa: 0,
      header: 0,
      hist: (0, 0),
      buf: [0; 32],
      read: 0,
      len: 0,
      counter: 0,
    };
    v.set_pitch();
    assert_eq!(v.pitch, 0x1000);
    v.key_on(&data);
    let out: Vec<i32> = (0..28 * 30).map(|_| v.run(&data).0).collect();
    assert!(v.adsr.phase != Phase::Stopped && v.lsa == 16);
    assert!(out.iter().skip(100).any(|s| s.abs() > 5000));
  }

  /// A music of a game: JLE_MUS=<...iso_data/jak1/MUS/VILLAGE1.MUS> cargo test music_render -- --ignored
  #[test]
  #[ignore]
  fn a_music_of_the_game() {
    let Ok(path) = std::env::var("JLE_MUS") else {
      return;
    };
    let t = std::time::Instant::now();
    let m = render_music(&std::fs::read(&path).unwrap(), 300.0).unwrap();
    let peak = m.left.iter().map(|s| (*s as i32).abs()).max().unwrap_or(0);
    eprintln!(
      "{path}: {:.1} s, loop from {:.1} s, peak {peak}, in {:.1} s",
      m.left.len() as f32 / K_RATE as f32,
      m.loop_start as f32 / K_RATE as f32,
      t.elapsed().as_secs_f32()
    );
    if let Ok(out) = std::env::var("JLE_SOUND_OUT") {
      std::fs::write(out, crate::io::voices::wav(&m.left, &m.right, K_RATE)).unwrap();
    }
    assert!(m.left.len() > K_RATE as usize * 10 && peak > 1000);
  }
}
