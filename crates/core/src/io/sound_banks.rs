//! The game's ambient sounds heard in the editor (a zone's ambient loop): read from the sound banks
//! of the game installed (iso_data/jak3/SBK/<bank>.SBK), one sound at a time: its name looked up
//! in the bank's names, its first tone's sample decoded from the PS2's ADPCM (until the sample's
//! end mark: one turn of a loop) at the rate its tone plays it, into a WAV. As OpenGOAL's sound
//! library reads them (game/sound/989snd/loader.cpp: SFXBlock::ReadBlock, util.cpp: the pitch).

use std::path::Path;

use super::voices::{decode_blocks, wav};

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
  fn u32(&self, at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(self.0.get(at..at + 4)?.try_into().ok()?))
  }
  fn i16(&self, at: usize) -> Option<i16> {
    Some(i16::from_le_bytes(self.0.get(at..at + 2)?.try_into().ok()?))
  }
  fn i8(&self, at: usize) -> Option<i8> {
    self.0.get(at).map(|&b| b as i8)
  }
}

/// Where the bank starts in the file (its file attributes: type 1 or 3, 2 or 3 chunks, the first
/// one an SBlk), on a 2048-byte boundary
fn bank_offset(d: &[u8]) -> Option<usize> {
  let r = Reader(d);
  (0..d.len().saturating_sub(16)).step_by(2048).find(|&off| {
    let (Some(t), Some(n)) = (r.u32(off), r.u32(off + 4)) else {
      return false;
    };
    (t == 1 || t == 3)
      && (2..=3).contains(&n)
      && r
        .u32(off + 8)
        .is_some_and(|c| d.get(off + c as usize..off + c as usize + 4) == Some(b"SBlk"))
  })
}

/// A sound's first tone: (its sample's bytes from their start, its center note, its fine tune)
fn first_tone<'a>(
  block: &[u8],
  samples: &'a [u8],
  name: &str,
) -> Result<(&'a [u8], i8, i8), String> {
  let r = Reader(block);
  let version = r.u32(4).ok_or("short bank")?;
  let flags = r.u32(8).ok_or("short bank")?;
  let first_sound = r.u32(28).ok_or("short bank")? as usize;
  let first_grain = r.u32(32).ok_or("short bank")? as usize;
  let (grain_data, names) = if version >= 2 {
    (
      r.u32(52).unwrap_or(0) as usize,
      r.u32(56).unwrap_or(0) as usize,
    )
  } else {
    (0, r.u32(52).unwrap_or(0) as usize)
  };
  if flags & 0x100 == 0 {
    return Err("the bank has no names".into());
  }
  // the names: 32 hash lists of {name[16], index, reserved}
  let table = names + r.u32(names + 8).ok_or("short names")? as usize;
  // the bank says CAN_FIRE, the game can-fire
  let norm = |n: &str| n.to_lowercase().replace('_', "-");
  let wanted = norm(name);
  let mut index = None;
  'lists: for h in 0..32 {
    let Some(start) = r.i16(names + 24 + 2 * h) else {
      continue;
    };
    let mut e = table + start.max(0) as usize * 0x14;
    while let Some(raw) = block.get(e..e + 16) {
      if raw[0] == 0 {
        break;
      }
      let n: String = raw
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as char)
        .collect();
      if norm(&n) == wanted {
        index = r.i16(e + 16);
        break 'lists;
      }
      e += 0x14;
    }
  }
  let index = index.ok_or_else(|| format!("no sound {name} in the bank"))? as usize;
  // its record: vol, group, pan, number of grains, instance limit, flags, first grain
  let s = first_sound + index * 12;
  let grains = r.i8(s + 4).ok_or("short sound")? as usize;
  let first = first_grain + r.u32(s + 8).ok_or("short sound")? as usize;
  for g in 0..grains {
    let (kind, tone_at) = if version >= 2 {
      let op = r.u32(first + g * 8).ok_or("short grain")?;
      (op >> 24, grain_data + (op & 0xff_ffff) as usize)
    } else {
      // a grain of its own size: its type, its delay, its data (a tone)
      (
        r.u32(first + g * 0x28).ok_or("short grain")?,
        first + g * 0x28 + 8,
      )
    };
    if kind == 1 || kind == 9 {
      let center = r.i8(tone_at + 2).ok_or("short tone")?;
      let fine = r.i8(tone_at + 3).ok_or("short tone")?;
      let offset = r.u32(tone_at + 16).ok_or("short tone")? as usize;
      let sample = samples.get(offset..).ok_or("sample out of the bank")?;
      return Ok((sample, center, fine));
    }
  }
  Err(format!("{name}: no tone"))
}

/// The rate a tone plays at its sound's note (60, as the game's sound handler does): 48 kHz at its
/// center note (44.1 kHz for a PS1 note, a center note >= 0), an octave a 12 notes, fine tune
/// in 128ths of a note
fn tone_rate(center: i8, fine: i8) -> u32 {
  let base = if center >= 0 { 44100.0 } else { 48000.0 };
  let notes = 60.0 - (center as i32).abs() as f64 + fine as f64 / 128.0;
  (base * 2f64.powf(notes / 12.0))
    .round()
    .clamp(4000.0, 96000.0) as u32
}

/// The ambient sound `name` ("can-fire") of the first of `banks` ("ctyslmah") that has it, as a
/// WAV, from the disc's SBK folder
pub fn sound_wav(sbk: &Path, banks: &[String], name: &str) -> Result<Vec<u8>, String> {
  let mut why = format!("{name}: in none of its banks");
  for bank in banks {
    let path = sbk.join(format!("{}.SBK", bank.to_uppercase()));
    let Ok(d) = std::fs::read(&path) else {
      why = format!("{}: not found", path.display());
      continue;
    };
    let Some(off) = bank_offset(&d) else {
      continue;
    };
    let r = Reader(&d[off..]);
    let chunk = |i: usize| -> Option<&[u8]> {
      let at = off + r.u32(8 + i * 8)? as usize;
      let size = r.u32(12 + i * 8)? as usize;
      d.get(at..at + size)
    };
    let (Some(block), Some(samples)) = (chunk(0), chunk(1)) else {
      continue;
    };
    match first_tone(block, samples, name) {
      Ok((sample, center, fine)) => {
        let pcm = decode_blocks(sample);
        if pcm.is_empty() {
          return Err(format!("{name}: an empty sample"));
        }
        return Ok(wav(&pcm, &[], tone_rate(center, fine)));
      }
      Err(e) => why = e,
    }
  }
  Err(why)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_rate_of_a_tone() {
    // at the note played: 48 kHz, or 44.1 kHz for a PS1 note; an octave lower: half
    assert_eq!(tone_rate(-60, 0), 48000);
    assert_eq!(tone_rate(60, 0), 44100);
    assert_eq!(tone_rate(-72, 0), 24000);
  }

  /// An ambient loop of the installed game: JLE_SBK=<...iso_data/jak3/SBK> cargo test sound_banks -- --ignored
  #[test]
  #[ignore]
  fn an_ambient_loop_of_the_game() {
    let Ok(sbk) = std::env::var("JLE_SBK") else {
      return;
    };
    let w = sound_wav(Path::new(&sbk), &["ctyslmah".into()], "can-fire").unwrap();
    eprintln!(
      "{} bytes, {} Hz",
      w.len(),
      u32::from_le_bytes(w[24..28].try_into().unwrap())
    );
    if let Ok(out) = std::env::var("JLE_SOUND_OUT") {
      std::fs::write(out, &w).unwrap();
    }
    assert!(w.len() > 4_000);
  }
}
