//! The game's voice lines and musics heard in the editor (a zone's voice line or music, ui
//! ZoneSection; Jak 3's musics are streams of the same files): read from the disc's files the game
//! installed (iso_data/jak3/VAG: VAGDIR.AYB, the directory; VAGWAD.<lang>,
//! the streams), one at a time, decoded from the PS2's ADPCM into a WAV. Nothing is extracted.
//! As OpenGOAL's extractor reads them (decompiler/data/streamed_audio.cpp, common/audio).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// A stream of the directory: where it starts in its file, stereo, in the international file
#[derive(Clone, Debug, PartialEq)]
pub struct VagEntry {
  pub name: String,
  pub stereo: bool,
  pub international: bool,
  pub start: u64,
}

/// Jak 3's packed name: 8 characters of " A-Z0-9-", 4 in each 21 bits
fn unpack_name(packed: u64) -> String {
  const MAP: &[u8] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-";
  let mut buf = [b' '; 8];
  let mut chars = packed & 0x1f_ffff;
  for i in 0..8 {
    if i == 4 {
      chars = (packed >> 21) & 0x1f_ffff;
    }
    buf[7 - i] = MAP[(chars % 38) as usize];
    chars /= 38;
  }
  String::from_utf8_lossy(&buf).trim_end().to_string()
}

/// Jak 3's VAGDIR.AYB: (its version, its streams)
pub fn read_dir(data: &[u8]) -> Result<(u32, Vec<VagEntry>), String> {
  let u32_at =
    |p: usize| -> Option<u32> { Some(u32::from_le_bytes(data.get(p..p + 4)?.try_into().ok()?)) };
  if u32_at(0) != Some(0x4157_4756) || u32_at(4) != Some(0x5249_4444) {
    return Err("not a VAGDIR of Jak 3".into());
  }
  let version = u32_at(8).unwrap_or(0);
  let count = u32_at(12).unwrap_or(0) as usize;
  let mut out = Vec::with_capacity(count);
  for i in 0..count {
    let at = 16 + i * 8;
    let Some(b) = data.get(at..at + 8) else { break };
    let v = u64::from_le_bytes(b.try_into().unwrap());
    out.push(VagEntry {
      name: unpack_name(v & ((1 << 42) - 1)),
      stereo: v >> 42 & 1 == 1,
      international: v >> 43 & 1 == 1,
      start: 0x8000 * (v >> 48),
    });
  }
  Ok((version, out))
}

/// The PS2's ADPCM of a stream (its 48-byte header skipped, a stereo one's channels in chunks of
/// 0x1000 bytes (version 3) or 0x2000): (left, right) samples
fn decode(data: &[u8], stereo: bool, version: u32) -> (Vec<i16>, Vec<i16>) {
  const F1: [i32; 5] = [0, 60, 115, 98, 122];
  const F2: [i32; 5] = [0, 0, -52, -55, -60];
  let chunk = if version == 3 { 0x1000 } else { 0x2000 };
  let (mut left, mut right) = (Vec::new(), Vec::new());
  let (mut prev_l, mut prev_r) = ([0i32; 2], [0i32; 2]);
  let mut at = 48;
  let mut read = 48;
  let mut on_left = true;
  let mut first_right = true;
  while at + 16 <= data.len() {
    if stereo && read == chunk {
      on_left = !on_left;
      read = 0;
      if first_right {
        at += 48;
        read += 48;
        first_right = false;
        if at + 16 > data.len() {
          break;
        }
      }
    }
    let b = &data[at..at + 16];
    let shift = (b[0] & 15) as i32;
    let filter = ((b[0] >> 4) as usize).min(4);
    let (samples, prev) = if !stereo || on_left {
      (&mut left, &mut prev_l)
    } else {
      (&mut right, &mut prev_r)
    };
    for i in 0..28 {
      let byte = b[2 + i / 2];
      let nibble = if i % 2 == 0 { byte & 15 } else { byte >> 4 };
      let mut s = (((nibble as i16) << 12) as i32) >> shift;
      s += (prev[0] * F1[filter] + prev[1] * F2[filter] + 32) / 64;
      let s = s.clamp(-0x8000, 0x7fff);
      prev[1] = prev[0];
      prev[0] = s;
      samples.push(s as i16);
    }
    at += 16;
    read += 16;
  }
  (left, right)
}

/// The PS2's ADPCM of a sample of a sound bank (no header): its 16-byte blocks decoded until the one
/// marked as its end (flag 1: the end of a loop's turn too), 2 minutes at most
pub(crate) fn decode_blocks(data: &[u8]) -> Vec<i16> {
  const F1: [i32; 5] = [0, 60, 115, 98, 122];
  const F2: [i32; 5] = [0, 0, -52, -55, -60];
  let mut out = Vec::new();
  let mut prev = [0i32; 2];
  for b in data.chunks_exact(16).take(2 * 60 * 48000 / 28) {
    let shift = (b[0] & 15) as i32;
    let filter = ((b[0] >> 4) as usize).min(4);
    for i in 0..28 {
      let byte = b[2 + i / 2];
      let nibble = if i % 2 == 0 { byte & 15 } else { byte >> 4 };
      let mut s = (((nibble as i16) << 12) as i32) >> shift;
      s += (prev[0] * F1[filter] + prev[1] * F2[filter] + 32) / 64;
      let s = s.clamp(-0x8000, 0x7fff);
      prev[1] = prev[0];
      prev[0] = s;
      out.push(s as i16);
    }
    if b[1] & 1 != 0 {
      break;
    }
  }
  out
}

/// A WAV of 16-bit samples (two channels when `right` has some)
pub(crate) fn wav(left: &[i16], right: &[i16], rate: u32) -> Vec<u8> {
  let channels: u16 = if right.is_empty() { 1 } else { 2 };
  let frames = if right.is_empty() {
    left.len()
  } else {
    left.len().min(right.len())
  };
  let bytes = frames * channels as usize * 2;
  let mut out = Vec::with_capacity(44 + bytes);
  let mut put = |b: &[u8]| out.extend_from_slice(b);
  put(b"RIFF");
  put(&(36 + bytes as u32).to_le_bytes());
  put(b"WAVEfmt ");
  put(&16u32.to_le_bytes());
  put(&1u16.to_le_bytes());
  put(&channels.to_le_bytes());
  put(&rate.to_le_bytes());
  put(&(rate * channels as u32 * 2).to_le_bytes());
  put(&(channels * 2).to_le_bytes());
  put(&16u16.to_le_bytes());
  put(b"data");
  put(&(bytes as u32).to_le_bytes());
  for i in 0..frames {
    out.extend_from_slice(&left[i].to_le_bytes());
    if channels == 2 {
      out.extend_from_slice(&right[i].to_le_bytes());
    }
  }
  out
}

/// The voice line `name` ("DSbop002", any case) as a WAV, from the disc's VAG folder; `lang`: the
/// file of the voices ("ENG", "FRE"...; the international streams are in VAGWAD.INT)
pub fn voice_wav(vag: &Path, name: &str, lang: &str) -> Result<Vec<u8>, String> {
  let dir_path = vag.join("VAGDIR.AYB");
  let dir = std::fs::read(&dir_path).map_err(|e| format!("{}: {e}", dir_path.display()))?;
  let (version, entries) = read_dir(&dir)?;
  let wanted = name.to_uppercase();
  let e = entries
    .iter()
    .find(|e| e.name == wanted)
    .ok_or_else(|| format!("no voice line {name}"))?;
  let file = vag.join(format!(
    "VAGWAD.{}",
    if e.international { "INT" } else { lang }
  ));
  let mut f = File::open(&file).map_err(|err| format!("{}: {err}", file.display()))?;
  f.seek(SeekFrom::Start(e.start))
    .map_err(|err| err.to_string())?;
  let mut header = [0u8; 48];
  f.read_exact(&mut header).map_err(|err| err.to_string())?;
  // "VAGp" big-endian (the PS2's), or little
  let be = &header[0..4] == b"VAGp";
  let field = |p: usize| {
    let b: [u8; 4] = header[p..p + 4].try_into().unwrap();
    if be {
      u32::from_be_bytes(b)
    } else {
      u32::from_le_bytes(b)
    }
  };
  let (size, rate) = (field(12) as usize, field(16));
  if size == 0 || size > 64 << 20 || rate == 0 {
    return Err(format!("{name}: not a stream"));
  }
  let mut data = header.to_vec();
  data.resize(size.max(48), 0);
  f.read_exact(&mut data[48..])
    .map_err(|err| err.to_string())?;
  let (l, r) = decode(&data, e.stereo, version);
  Ok(wav(&l, &r, rate))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_and_samples() {
    // "DSBOP002": its two halves of 4 characters, base 38
    let pack = |s: &str| -> u64 {
      const MAP: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-";
      let half = |h: &str| {
        h.chars()
          .fold(0u64, |v, c| v * 38 + MAP.find(c).unwrap() as u64)
      };
      half(&s[4..8]) | half(&s[0..4]) << 21
    };
    assert_eq!(unpack_name(pack("DSBOP002")), "DSBOP002");
    // a block of shift 12, filter 0, nibbles 1: each sample 1 << 12 >> 12
    let mut d = vec![0u8; 48];
    d.extend_from_slice(&[12, 0]);
    d.extend_from_slice(&[0x11; 14]);
    let (l, r) = decode(&d, false, 3);
    assert_eq!((l.len(), r.len(), l[0]), (28, 0, 1));
    let w = wav(&l, &r, 24000);
    assert_eq!((&w[0..4], w.len()), (&b"RIFF"[..], 44 + 56));
  }

  /// A voice line of the installed game: JLE_VAG=<...iso_data/jak3/VAG> cargo test voices -- --ignored
  #[test]
  #[ignore]
  fn a_voice_line_of_the_game() {
    let Ok(vag) = std::env::var("JLE_VAG") else {
      return;
    };
    let name = std::env::var("JLE_VOICE_NAME").unwrap_or("DSbop002".into());
    let w = voice_wav(Path::new(&vag), &name, "ENG").unwrap();
    eprintln!("{} bytes", w.len());
    if let Ok(out) = std::env::var("JLE_VOICE_OUT") {
      std::fs::write(out, &w).unwrap();
    }
    assert!(w.len() > 10_000);
  }
}
