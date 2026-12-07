//! Jak 1's and Jak II's musics and ambient sounds in a level of Jak 3: a zone's `music` or `sound`
//! named "jak1-<name>" / "jak2-<name>" (io/zones.rs), read from those games' disc files
//! (iso_data/<game>: MUS/*.MUS their music banks, SBK/*.SBK their sound banks), the games installed
//! left as they are:
//! - the choices: each game's musics (its MUS files) and ambient loops (the named sounds of its
//!   sound banks whose sample loops)
//! - the level's own sound bank, `<bank>.SBK` (bank_name: "jle" and 5 hex digits of the level's
//!   name), a bank as OpenGOAL's sound library reads them (989snd's SBlk): the ambient loops copied
//!   from their banks (their grains, samples, the sounds they start), each music played into a
//!   looping stereo sample (io/music_render) on the music's volume, heard alike everywhere (the
//!   game's falloff curve 10: no distance, no pan); each named play_name ("jle" and 8 hex digits)
//! - in the game, as Jak 3's (zone_forms): the zone's regions play them by their name while Jak is
//!   inside (sound-play-loop; a music stops the game's), the bank wanted by the game where Jak
//!   starts and continues (the level's continue points) and when he enters such a zone (its code)
//! - the export writes the bank next to the level, its README says to copy it into the game's
//!   out/jak3/iso/; a try puts it there while it runs (editor/game_test.rs)
//! - heard in the editor (preview): an ambient loop's sample, a music played a minute

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::game_install::disc_folder;
use super::music_render::{K_RATE, Tone, chunks, encode_adpcm, render_music, tone_pitch};
use super::voices::{decode_blocks, wav};

/// The games whose sounds a zone can play beside Jak 3's, the prefix of their names
pub const K_GAMES: [&str; 2] = ["jak1", "jak2"];

/// how long a music plays at most before its loop is cut (seconds); heard in the editor
const K_MUSIC_SECONDS: f32 = 300.0;
const K_PREVIEW_SECONDS: f32 = 60.0;

/// The game and the name of a zone's sound or music of another game ("jak1-village1"), None for
/// Jak 3's
pub fn other_game(value: &str) -> Option<(&'static str, &str)> {
  K_GAMES.iter().find_map(|g| {
    value
      .strip_prefix(g)
      .and_then(|r| r.strip_prefix('-'))
      .filter(|r| !r.is_empty())
      .map(|r| (*g, r))
  })
}

fn fnv(s: &str) -> u32 {
  s.bytes().fold(0x811c_9dc5u32, |h, b| {
    (h ^ b as u32).wrapping_mul(0x0100_0193)
  })
}

/// The name a sound or music of another game has in a level's bank (16 characters at most, none
/// of Jak 3's): the same in every level
pub fn play_name(value: &str) -> String {
  format!("jle{:08x}", fnv(value))
}

/// The level's sound bank: its name in the game (8 characters at most), its file is the same in
/// capitals with ".SBK"
pub fn bank_name(level: &str) -> String {
  format!("jle{:05x}", fnv(level) & 0xf_ffff)
}

fn clean(s: &str) -> String {
  s.chars()
    .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
    .collect()
}

// ---- where the games' discs are

/// the games' folders given by the host (the OpenGOAL Launcher's installation folder)
static HOST: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
  m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The games installed the host gives (Editor::set_host)
pub fn set_host_installs(installs: &BTreeMap<String, PathBuf>) {
  *lock(&HOST) = installs.clone();
}

/// The disc files of `game` (iso_data/<game>): in its own folder (the host's, the settings', the
/// OpenGOAL Launcher's), else in another game's (the Launcher's folder holds them all)
pub fn disc(game: &str) -> Option<PathBuf> {
  let host = lock(&HOST).clone();
  let prefs = crate::prefs::Prefs::get().game_installs.clone();
  let launcher = crate::io::game_install::launcher_installs();
  let mut roots: Vec<PathBuf> = Vec::new();
  for g in [game, "jak3", "jak2", "jak1"] {
    roots.extend(host.get(g).cloned());
    roots.extend(prefs.get(g).map(PathBuf::from));
    roots.extend(launcher.get(g).map(PathBuf::from));
  }
  roots.iter().find_map(|r| disc_folder(game, r))
}

// ---- the sound banks (SBK)

/// A grain of a sound, as 989snd's version 1 holds it: its kind, its delay, its data (a tone, a
/// sound started...)
#[derive(Clone, Debug)]
struct Grain {
  kind: u32,
  delay: i32,
  data: [u8; 32],
}

#[derive(Clone, Debug, Default)]
struct Sound {
  vol: i8,
  group: i8,
  pan: i16,
  limit: i8,
  flags: u16,
  grains: Vec<Grain>,
  /// fo-min, fo-max, fo-curve (the game's falloff), 0
  user: [u32; 4],
}

/// A sound bank of a game: its sounds, their names (normalized: lower case, '-'), its samples
#[derive(Default)]
struct Bank {
  sounds: Vec<Sound>,
  names: Vec<(String, usize)>,
  samples: Vec<u8>,
}

fn u32_at(d: &[u8], p: usize) -> Option<u32> {
  Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?))
}
fn i16_at(d: &[u8], p: usize) -> Option<i16> {
  Some(i16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?))
}

/// a name as the games' code says it (Jak II's banks: "FOREST_BROOK")
fn normal_name(raw: &[u8]) -> String {
  raw
    .iter()
    .take_while(|&&c| c != 0)
    .map(|&c| (c as char).to_ascii_lowercase())
    .map(|c| if c == '_' { '-' } else { c })
    .collect()
}

impl Bank {
  /// A sound bank file (989snd's SFXBlock::ReadBlock, version 1 or 2; Jak 1's names before it)
  fn read(d: &[u8]) -> Result<Bank, String> {
    let short = || "short sound bank".to_string();
    let (off, ch) = (0..d.len().saturating_sub(16))
      .step_by(2048)
      .find_map(|off| {
        let ch = chunks(d, off)?;
        (ch.len() >= 2 && d.get(ch[0].0..ch[0].0 + 4) == Some(b"SBlk")).then_some((off, ch))
      })
      .ok_or("not a sound bank")?;
    let b = &d[ch[0].0..ch[0].0 + ch[0].1];
    let samples = d[ch[1].0..ch[1].0 + ch[1].1].to_vec();
    let version = u32_at(b, 4).ok_or_else(short)?;
    let flags = u32_at(b, 8).ok_or_else(short)?;
    let n = i16_at(b, 22).ok_or_else(short)?.max(0) as usize;
    let first_sound = u32_at(b, 28).ok_or_else(short)? as usize;
    let first_grain = u32_at(b, 32).ok_or_else(short)? as usize;
    let v2 = version >= 2;
    let grain_data = if v2 {
      u32_at(b, 52).unwrap_or(0) as usize
    } else {
      0
    };
    let names_at = u32_at(b, if v2 { 56 } else { 52 }).unwrap_or(0) as usize;
    let user_at = u32_at(b, if v2 { 60 } else { 56 }).unwrap_or(0) as usize;
    let mut sounds = Vec::with_capacity(n);
    for i in 0..n {
      let s = first_sound + i * 12;
      let n_grains = *b.get(s + 4).ok_or_else(short)? as i8 as usize;
      let first = first_grain + u32_at(b, s + 8).ok_or_else(short)? as usize;
      let mut grains = Vec::with_capacity(n_grains);
      for g in 0..n_grains {
        let mut data = [0u8; 32];
        let (kind, delay) = if v2 {
          let at = first + g * 8;
          let op = u32_at(b, at).ok_or_else(short)?;
          let (kind, value) = (op >> 24, (op & 0xff_ffff) as usize);
          let copy = |data: &mut [u8; 32], n: usize| -> Result<(), String> {
            let at = grain_data + value;
            let src = b.get(at..(at + n).min(b.len())).ok_or_else(short)?;
            data[..src.len()].copy_from_slice(src);
            Ok(())
          };
          // the data of version 1's grains (loader.cpp: ReadGrainV2)
          match kind {
            1 | 9 => copy(&mut data, 24)?,
            4 => copy(&mut data, 16)?,
            5..=8 => copy(&mut data, 32)?,
            26 => data[..4].copy_from_slice(&(value as i32 + 1).to_le_bytes()),
            _ => {
              for k in 0..3 {
                let arg = ((op >> (8 * k)) & 0xff) as u8 as i8 as i16;
                data[2 * k..2 * k + 2].copy_from_slice(&arg.to_le_bytes());
              }
            }
          }
          (kind, u32_at(b, at + 4).ok_or_else(short)? as i32)
        } else {
          let at = first + g * 0x28;
          data.copy_from_slice(b.get(at + 8..at + 40).ok_or_else(short)?);
          (
            u32_at(b, at).ok_or_else(short)?,
            u32_at(b, at + 4).ok_or_else(short)? as i32,
          )
        };
        grains.push(Grain { kind, delay, data });
      }
      let mut user = [0u32; 4];
      if flags & 0x200 != 0 {
        for (k, u) in user.iter_mut().enumerate() {
          *u = u32_at(b, user_at + i * 16 + k * 4).unwrap_or(0);
        }
      }
      sounds.push(Sound {
        vol: *b.get(s).ok_or_else(short)? as i8,
        group: *b.get(s + 1).ok_or_else(short)? as i8,
        pan: i16_at(b, s + 2).ok_or_else(short)?,
        limit: *b.get(s + 5).ok_or_else(short)? as i8,
        flags: u16::from_le_bytes([b[s + 6], b[s + 7]]),
        grains,
        user,
      });
    }
    let mut names = Vec::new();
    if flags & 0x100 != 0 {
      // 32 lists of {name[16], index, reserved}
      let table = names_at + u32_at(b, names_at + 8).unwrap_or(0) as usize;
      for h in 0..32 {
        let Some(start) = i16_at(b, names_at + 24 + 2 * h) else {
          continue;
        };
        let mut e = table + start.max(0) as usize * 0x14;
        while let Some(raw) = b.get(e..e + 16) {
          if raw[0] == 0 {
            break;
          }
          let k = i16_at(b, e + 16).unwrap_or(-1);
          if k >= 0 && (k as usize) < n {
            names.push((normal_name(raw), k as usize));
          }
          e += 0x14;
        }
      }
    } else if off > 0 {
      // Jak 1's: its names before the bank, in its sounds' order, with their falloff
      let count = (u32_at(d, 20).unwrap_or(0) as usize).min(n);
      for (i, s) in sounds.iter_mut().enumerate().take(count) {
        let at = 24 + i * 20;
        if let Some(raw) = d.get(at..at + 16) {
          names.push((normal_name(raw), i));
        }
        let p = u32_at(d, at + 16).unwrap_or(0);
        s.user = [p & 0x3fff, (p >> 14) & 0x3fff, p >> 28, 0];
      }
    }
    names.sort_by_key(|n| n.1);
    names.dedup_by(|a, b| a.0 == b.0);
    Ok(Bank {
      sounds,
      names,
      samples,
    })
  }

  /// The bytes of the sample at `offset`: its blocks up to its end's
  fn sample(&self, offset: usize) -> &[u8] {
    let mut end = offset;
    while end + 16 <= self.samples.len() {
      end += 16;
      if self.samples[end - 15] & 1 != 0 {
        break;
      }
    }
    &self.samples[offset.min(end)..end]
  }

  /// The tones a sound plays (its own, else those of the first sound it starts)
  fn tones(&self, i: usize, depth: u32) -> Vec<Tone> {
    let Some(s) = self.sounds.get(i) else {
      return Vec::new();
    };
    let tones: Vec<Tone> = s
      .grains
      .iter()
      .filter(|g| g.kind == 1 || g.kind == 9)
      .filter_map(|g| Tone::read(&g.data, 0))
      .collect();
    if !tones.is_empty() || depth > 3 {
      return tones;
    }
    s.grains
      .iter()
      .filter(|g| g.kind == 5 || g.kind == 8)
      .filter_map(|g| u32_at(&g.data, 12).map(|v| v as i32))
      .filter(|&k| k >= 0)
      .map(|k| self.tones(k as usize, depth + 1))
      .find(|t| !t.is_empty())
      .unwrap_or_default()
  }

  /// Whether a sound loops: a sample of its tones goes round again
  fn loops(&self, i: usize) -> bool {
    self.tones(i, 0).iter().any(|t| {
      let s = self.sample(t.sample);
      s.len() >= 16 && s[s.len() - 15] & 3 == 3
    })
  }
}

// ---- the choices

/// A music or an ambient loop of another game: its zone name ("jak1-village1"), the level whose
/// bank has it (the music's: its own), its file, its sound in the bank
#[derive(Clone, Debug)]
pub struct Entry {
  pub name: String,
  pub level: String,
  pub file: PathBuf,
  pub index: usize,
}

#[derive(Default, Debug)]
pub struct Choices {
  pub musics: Vec<Entry>,
  pub sounds: Vec<Entry>,
}

/// the files of a folder of the disc, sorted, by their name without extension in lower case
fn files(dir: &Path, ext: &str) -> Vec<(String, PathBuf)> {
  let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
    .into_iter()
    .flatten()
    .flatten()
    .map(|e| e.path())
    .filter(|p| {
      p.extension()
        .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(ext))
    })
    .filter_map(|p| {
      let stem = p.file_stem()?.to_string_lossy().to_ascii_lowercase();
      Some((stem, p))
    })
    .collect();
  out.sort();
  out
}

/// What the disc of `game` (iso_data/<game>) has: its musics, its ambient loops (the named sounds
/// of its banks whose sample loops, the first bank's when several have one, none playing a stream)
pub fn scan(game: &str, disc: &Path) -> Choices {
  let mut c = Choices::default();
  for (stem, path) in files(&disc.join("MUS"), "MUS") {
    if stem != "tweakval" {
      c.musics.push(Entry {
        name: format!("{game}-{stem}"),
        level: stem,
        file: path,
        index: 0,
      });
    }
  }
  for (stem, path) in files(&disc.join("SBK"), "SBK") {
    if stem.starts_with("empty") || stem == "testtone" || stem == "commonj" {
      continue;
    }
    let Ok(bank) = std::fs::read(&path)
      .map_err(|e| e.to_string())
      .and_then(|d| Bank::read(&d))
    else {
      continue;
    };
    for (name, i) in &bank.names {
      let good = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
      let full = format!("{game}-{name}");
      if !good || c.sounds.iter().any(|s| s.name == full) {
        continue;
      }
      let plays_stream = bank.sounds[*i].grains.iter().any(|g| g.kind == 7);
      if !plays_stream && bank.loops(*i) {
        c.sounds.push(Entry {
          name: full,
          level: stem.clone(),
          file: path.clone(),
          index: *i,
        });
      }
    }
  }
  c
}

/// The choices of `game` from its disc (read once), None without one
pub fn choices(game: &str) -> Option<Arc<Choices>> {
  static CACHE: Mutex<Option<HashMap<PathBuf, Arc<Choices>>>> = Mutex::new(None);
  let disc = disc(game)?;
  let mut cache = lock(&CACHE);
  let cache = cache.get_or_insert_with(HashMap::new);
  Some(
    cache
      .entry(disc.clone())
      .or_insert_with(|| Arc::new(scan(game, &disc)))
      .clone(),
  )
}

/// The entry of a zone's sound or music of another game ("sound", "music"), None for Jak 3's or
/// an unknown one
pub fn entry(kind: &str, value: &str) -> Option<Entry> {
  let (game, _) = other_game(value)?;
  let c = choices(game)?;
  let list = if kind == "music" {
    &c.musics
  } else {
    &c.sounds
  };
  list.iter().find(|e| e.name == value).cloned()
}

/// Whether a zone can play `value` of another game as its `kind` ("sound", "music")
pub fn known(kind: &str, value: &str) -> bool {
  entry(kind, value).is_some()
}

/// The zone choices (zone_choices) with the other games' musics (names) and ambient loops ({name,
/// level}) after Jak 3's
pub fn add_choices(j: &mut Value) {
  for game in K_GAMES {
    let Some(c) = choices(game) else { continue };
    if let Some(list) = j["musics"].as_array_mut() {
      list.extend(c.musics.iter().map(|e| json!(e.name)));
    }
    if let Some(list) = j["sounds"].as_array_mut() {
      list.extend(
        c.sounds
          .iter()
          .map(|e| json!({"name": e.name, "level": e.level})),
      );
    }
  }
}

// ---- in the game

/// What a zone plays (io/zones.rs zone_regions): `sound` and `music` (Jak 3's or another game's)
/// as its regions' script forms while Jak is inside, the bank of another game's wanted when he
/// enters (`code`: the level's code, the function doing it added once)
pub fn zone_forms(
  sound: &str,
  music: &str,
  level: &str,
  enter: &mut Vec<String>,
  inside: &mut Vec<String>,
  code: &mut String,
) {
  let mut bank = false;
  if !sound.is_empty() {
    let name = if other_game(sound).is_some() {
      bank = true;
      play_name(sound)
    } else {
      sound.to_string()
    };
    inside.push(format!("(sound-play-loop \"{name}\")"));
  }
  if !music.is_empty() {
    if other_game(music).is_some() {
      // the game's music stopped, this one heard alike everywhere in the zone (its falloff)
      bank = true;
      inside.push("(setting-pers music mode #f)".into());
      inside.push(format!("(sound-play-loop \"{}\")", play_name(music)));
    } else {
      inside.push(format!("(setting-pers music mode (quote {music}))"));
    }
  }
  if bank {
    let level = clean(level);
    let f = format!("jle-{level}-bank");
    if !code.contains(&format!("(defun {f} ")) {
      *code += &bank_code(&f, &bank_name(&level));
    }
    enter.push(format!("(apply {f})"));
  }
}

/// The code wanting the level's bank `bank` (in a free place of the game's 3, else the last), for
/// when Jak comes in by another way than the level's continue points
fn bank_code(f: &str, bank: &str) -> String {
  format!(
    "(defun {f} ()
  \"The level's sound bank (Jak 1's and Jak II's sounds of its zones) wanted by the game.\"
  (let ((free -1)
        (have #f)
        )
    (dotimes (i 3)
      (if (= (-> *load-state* want-sound i name) '{bank})
          (set! have #t)
          )
      (if (and (< free 0) (not (-> *load-state* want-sound i name)))
          (set! free i)
          )
      )
    (when (not have)
      (let ((k (if (>= free 0) free 2)))
        (set! (-> *load-state* want-sound k name) '{bank})
        (set! (-> *load-state* want-sound k mode) (sound-bank-mode unknown))
        )
      )
    )
  (none)
  )

"
  )
}

/// The other games' sounds and musics of zones `zones`, each once
fn wanted<'a>(zones: impl IntoIterator<Item = &'a super::zones::Zone>) -> Vec<(String, String)> {
  let mut out: Vec<(String, String)> = Vec::new();
  for z in zones {
    for (kind, v) in [("sound", &z.sound), ("music", &z.music)] {
      if other_game(v).is_some() && !out.iter().any(|o| &o.1 == v) {
        out.push((kind.to_string(), v.clone()));
      }
    }
  }
  out
}

/// The sound banks a level's continue points want (`banks`, Jak 3's for its zones' ambient loops):
/// its own first when its zones play another game's sounds, 3 at most
pub fn with_level_bank<'a>(
  level: &str,
  zones: impl IntoIterator<Item = &'a super::zones::Zone>,
  mut banks: Vec<String>,
) -> Vec<String> {
  if !wanted(zones).is_empty() {
    banks.insert(0, bank_name(&clean(level)));
    banks.truncate(3);
  }
  banks
}

/// The bank of these sounds and musics: (the file's bytes, those not found and why)
fn level_bank(wanted: &[(String, String)], bank: &str) -> (Option<Vec<u8>>, Vec<(String, String)>) {
  let mut out = Builder::default();
  let mut missing = Vec::new();
  let mut banks: HashMap<PathBuf, Bank> = HashMap::new();
  for (kind, value) in wanted {
    let Some(e) = entry(kind, value) else {
      missing.push((value.clone(), "not found".to_string()));
      continue;
    };
    let name = play_name(value);
    let r = if kind == "music" {
      std::fs::read(&e.file)
        .map_err(|err| err.to_string())
        .and_then(|d| render_music(&d, K_MUSIC_SECONDS))
        .map(|m| out.add_music(&name, &m.left, &m.right, m.loop_start))
    } else {
      if !banks.contains_key(&e.file) {
        match std::fs::read(&e.file)
          .map_err(|err| err.to_string())
          .and_then(|d| Bank::read(&d))
        {
          Ok(b) => {
            banks.insert(e.file.clone(), b);
          }
          Err(err) => {
            missing.push((value.clone(), err));
            continue;
          }
        }
      }
      let k = out.add_sound(&e.file, &banks[&e.file], e.index, 0);
      out.names.push((name, k));
      Ok(())
    };
    if let Err(err) = r {
      missing.push((value.clone(), err));
    }
  }
  if out.names.is_empty() {
    return (None, missing);
  }
  (Some(out.write(bank)), missing)
}

/// The level's own sound bank written into `dir` (the export's level folder) when its zones play
/// other games' sounds or musics, its file added to `files`; those it lacks: (name, why)
pub fn write_level_bank<'a>(
  level: &str,
  zones: impl IntoIterator<Item = &'a super::zones::Zone>,
  dir: &Path,
  files: &mut Vec<String>,
) -> Vec<(String, String)> {
  let wanted = wanted(zones);
  let bank = bank_name(&clean(level));
  let path = dir.join(format!("{}.SBK", bank.to_uppercase()));
  if wanted.is_empty() {
    let _ = std::fs::remove_file(&path);
    return Vec::new();
  }
  let (bytes, mut missing) = level_bank(&wanted, &bank);
  if let Some(b) = bytes {
    match std::fs::write(&path, b) {
      Ok(()) => files.push(path.to_string_lossy().replace('\\', "/")),
      Err(e) => missing.push((path.to_string_lossy().into_owned(), e.to_string())),
    }
  }
  missing
}

/// The level's own sound banks in an export's level folder (what a try puts into the game)
pub fn bank_files(level_dir: &Path) -> Vec<PathBuf> {
  std::fs::read_dir(level_dir)
    .into_iter()
    .flatten()
    .flatten()
    .map(|e| e.path())
    .filter(|p| {
      let n = p.file_name().unwrap_or_default().to_string_lossy();
      n.starts_with("JLE") && n.ends_with(".SBK")
    })
    .collect()
}

/// The README's part on the level's sound bank (in `files`, under `install_dir`): "" without one
pub fn readme_part(files: &[String], install_dir: &str) -> String {
  let Some(bank) = files
    .iter()
    .filter_map(|f| f.rsplit('/').next())
    .find(|n| n.starts_with("JLE") && n.ends_with(".SBK"))
  else {
    return String::new();
  };
  format!(
    "## Its sound bank

The musics and ambient sounds of Jak 1 and Jak II its zones play are in its own sound bank,
`{install_dir}{bank}`. Copy it into the game's `out/jak3/iso/` (where the game reads its sound
banks; nothing of the game is replaced). The game loads it where the player starts or continues in
the level, and when he enters one of these zones.

"
  )
}

/// A bank being written: sounds copied from the games' banks (their samples, the sounds they
/// start), musics
#[derive(Default)]
struct Builder {
  sounds: Vec<Sound>,
  names: Vec<(String, usize)>,
  samples: Vec<u8>,
  copied: HashMap<(PathBuf, usize), usize>,
  samples_at: HashMap<(PathBuf, usize), usize>,
}

impl Builder {
  fn add_sample(&mut self, data: &[u8]) -> usize {
    let at = self.samples.len();
    self.samples.extend_from_slice(data);
    at
  }

  /// Sound `i` of `bank` (read from `file`) copied, with the sounds it starts: its index
  fn add_sound(&mut self, file: &Path, bank: &Bank, i: usize, depth: u32) -> usize {
    if let Some(&k) = self.copied.get(&(file.to_path_buf(), i)) {
      return k;
    }
    let k = self.sounds.len();
    self.copied.insert((file.to_path_buf(), i), k);
    self.sounds.push(Sound::default());
    let mut s = bank.sounds.get(i).cloned().unwrap_or_default();
    for g in s.grains.iter_mut() {
      match g.kind {
        1 | 9 => {
          let offset = u32_at(&g.data, 16).unwrap_or(0) as usize;
          let at = match self.samples_at.get(&(file.to_path_buf(), offset)) {
            Some(&at) => at,
            None => {
              let at = self.add_sample(bank.sample(offset));
              self.samples_at.insert((file.to_path_buf(), offset), at);
              at
            }
          };
          g.data[16..20].copy_from_slice(&(at as u32).to_le_bytes());
        }
        5 | 6 | 8 => {
          let child = u32_at(&g.data, 12).unwrap_or(u32::MAX) as i32;
          if child >= 0 && (child as usize) < bank.sounds.len() && depth < 8 {
            let c = self.add_sound(file, bank, child as usize, depth + 1);
            g.data[12..16].copy_from_slice(&(c as i32).to_le_bytes());
          }
        }
        _ => {}
      }
    }
    self.sounds[k] = s;
    k
  }

  /// A music played: a sound of two tones (left, right) looping from `loop_start`, on the music's
  /// volume, heard alike everywhere (the game's falloff curve 10)
  fn add_music(&mut self, name: &str, left: &[i16], right: &[i16], loop_start: usize) {
    // its loop on the samples' blocks of 28: the music a little later, the loop's end made up of
    // its first samples again
    let pad = (28 - loop_start % 28) % 28;
    let ls = loop_start + pad;
    let fit = |ch: &[i16]| -> Vec<i16> {
      let mut v = vec![0i16; pad];
      v.extend_from_slice(ch);
      let over = (v.len() - ls) % 28;
      if over != 0 {
        for k in 0..28 - over {
          let s = v[ls + k];
          v.push(s);
        }
      }
      v
    };
    let mut grains = Vec::new();
    for (ch, pan) in [(left, 270i16), (right, 90)] {
      let at = self.add_sample(&encode_adpcm(&fit(ch), Some(ls)));
      let mut data = [0u8; 32];
      data[1] = 127;
      // a PS2 tone at its note: 48 kHz
      data[2] = (-60i8) as u8;
      data[4..6].copy_from_slice(&pan.to_le_bytes());
      data[7] = 127;
      // attack at once, held, let go in 40 ms
      data[10..12].copy_from_slice(&0x000fu16.to_le_bytes());
      data[12..14].copy_from_slice(&0x1f0au16.to_le_bytes());
      data[16..20].copy_from_slice(&(at as u32).to_le_bytes());
      grains.push(Grain {
        kind: 1,
        delay: 0,
        data,
      });
    }
    self.names.push((name.to_string(), self.sounds.len()));
    self.sounds.push(Sound {
      vol: 127,
      // the game's sound group music
      group: 1,
      pan: 0,
      limit: 0,
      flags: 0,
      grains,
      user: [5, 30, 10, 0],
    });
  }

  /// The bank's file: 989snd's attributes, its block (version 1, names and falloff), its samples
  fn write(&self, bank: &str) -> Vec<u8> {
    let n = self.sounds.len();
    let n_grains: usize = self.sounds.iter().map(|s| s.grains.len()).sum();
    let first_sound = 60;
    let first_grain = first_sound + n * 12;
    let names_at = first_grain + n_grains * 0x28;
    let table = 0x98;
    let user_at = names_at + table + (self.names.len() + 1) * 0x14;
    let size = user_at + n * 16;
    let mut b = vec![0u8; size];
    let put32 =
      |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    let put16 =
      |b: &mut Vec<u8>, at: usize, v: u16| b[at..at + 2].copy_from_slice(&v.to_le_bytes());
    b[0..4].copy_from_slice(b"SBlk");
    put32(&mut b, 4, 1);
    put32(&mut b, 8, 0x300);
    put16(&mut b, 22, n as u16);
    put16(&mut b, 24, n_grains as u16);
    put32(&mut b, 28, first_sound as u32);
    put32(&mut b, 32, first_grain as u32);
    put32(&mut b, 40, self.samples.len() as u32);
    put32(&mut b, 52, names_at as u32);
    put32(&mut b, 56, user_at as u32);
    let mut g_at = 0usize;
    for (i, s) in self.sounds.iter().enumerate() {
      let at = first_sound + i * 12;
      b[at] = s.vol as u8;
      b[at + 1] = s.group as u8;
      put16(&mut b, at + 2, s.pan as u16);
      b[at + 4] = s.grains.len() as u8;
      b[at + 5] = s.limit as u8;
      put16(&mut b, at + 6, s.flags);
      put32(&mut b, at + 8, (g_at * 0x28) as u32);
      for g in &s.grains {
        let at = first_grain + g_at * 0x28;
        put32(&mut b, at, g.kind);
        put32(&mut b, at + 4, g.delay as u32);
        b[at + 8..at + 40].copy_from_slice(&g.data);
        g_at += 1;
      }
      for (k, u) in s.user.iter().enumerate() {
        put32(&mut b, user_at + i * 16 + k * 4, *u);
      }
    }
    // the names: all in the first list (OpenGOAL's library reads them all), the others empty
    let block_name: Vec<u8> = bank.bytes().take(8).collect();
    b[names_at..names_at + block_name.len()].copy_from_slice(&block_name);
    put32(&mut b, names_at + 8, table as u32);
    for h in 1..32 {
      put16(&mut b, names_at + 24 + 2 * h, self.names.len() as u16);
    }
    for (k, (name, i)) in self.names.iter().enumerate() {
      let at = names_at + table + k * 0x14;
      // as the game looks them up: in capitals, '_' for '-' (Jak 3's overlord, strcpy_toupper)
      let raw: Vec<u8> = name
        .to_ascii_uppercase()
        .replace('-', "_")
        .bytes()
        .take(16)
        .collect();
      b[at..at + raw.len()].copy_from_slice(&raw);
      put16(&mut b, at + 16, *i as u16);
    }
    // the file: attributes, the block, the samples (16-byte aligned)
    let block_at = 32;
    let samples_at = (block_at + b.len()).div_ceil(16) * 16;
    let mut f = vec![0u8; samples_at];
    f[0..4].copy_from_slice(&1u32.to_le_bytes());
    f[4..8].copy_from_slice(&2u32.to_le_bytes());
    f[8..12].copy_from_slice(&(block_at as u32).to_le_bytes());
    f[12..16].copy_from_slice(&(b.len() as u32).to_le_bytes());
    f[16..20].copy_from_slice(&(samples_at as u32).to_le_bytes());
    f[20..24].copy_from_slice(&(self.samples.len() as u32).to_le_bytes());
    f[block_at..block_at + b.len()].copy_from_slice(&b);
    f.extend_from_slice(&self.samples);
    f
  }
}

// ---- heard in the editor

/// A zone's sound or music of another game as a WAV (an ambient loop: its sample once round; a
/// music: its first minute), None for Jak 3's
pub fn preview(value: &str) -> Option<Result<Vec<u8>, String>> {
  other_game(value)?;
  Some(preview_of(value))
}

fn preview_of(value: &str) -> Result<Vec<u8>, String> {
  if let Some(e) = entry("music", value) {
    let d = std::fs::read(&e.file).map_err(|err| err.to_string())?;
    let m = render_music(&d, K_PREVIEW_SECONDS)?;
    return Ok(wav(&m.left, &m.right, K_RATE));
  }
  let e = entry("sound", value).ok_or_else(|| format!("{value}: not found"))?;
  let d = std::fs::read(&e.file).map_err(|err| err.to_string())?;
  let bank = Bank::read(&d)?;
  let t = *bank
    .tones(e.index, 0)
    .first()
    .ok_or_else(|| format!("{value}: no tone"))?;
  let pcm = decode_blocks(bank.sample(t.sample));
  if pcm.is_empty() {
    return Err(format!("{value}: an empty sample"));
  }
  let rate = (K_RATE as u64 * tone_pitch(t.center_note, t.center_fine, 60, 0) as u64 / 0x1000)
    .clamp(4000, 96_000) as u32;
  Ok(wav(&pcm, &[], rate))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_of_other_games_sounds() {
    assert_eq!(other_game("jak1-village1"), Some(("jak1", "village1")));
    assert_eq!(
      other_game("jak2-forest-brook"),
      Some(("jak2", "forest-brook"))
    );
    assert_eq!(other_game("city1"), None);
    assert_eq!(other_game("jak1-"), None);
    let n = play_name("jak1-village1");
    assert!(n.len() <= 16 && n.starts_with("jle") && n == play_name("jak1-village1"));
    assert_ne!(n, play_name("jak2-village1"));
    assert!(bank_name("my-level").len() <= 8);
    assert_eq!(normal_name(b"FOREST_BROOK\0\0\0\0"), "forest-brook");
  }

  #[test]
  fn a_zone_playing_other_games_sounds() {
    let (mut enter, mut inside, mut code) = (Vec::new(), Vec::new(), String::new());
    zone_forms(
      "jak1-ocean-bg",
      "jak2-city1",
      "my-lv",
      &mut enter,
      &mut inside,
      &mut code,
    );
    assert_eq!(
      inside[0],
      format!("(sound-play-loop \"{}\")", play_name("jak1-ocean-bg"))
    );
    assert_eq!(inside[1], "(setting-pers music mode #f)");
    assert_eq!(
      inside[2],
      format!("(sound-play-loop \"{}\")", play_name("jak2-city1"))
    );
    assert_eq!(enter, ["(apply jle-my-lv-bank)"]);
    assert!(code.contains(&format!("'{}", bank_name("my-lv"))));
    assert_eq!(
      code.matches('(').count(),
      code.matches(')').count(),
      "{code}"
    );
    // the function once; Jak 3's as before
    let (mut enter, mut inside) = (Vec::new(), Vec::new());
    zone_forms(
      "jak1-fountain",
      "",
      "my-lv",
      &mut enter,
      &mut inside,
      &mut code,
    );
    assert_eq!(code.matches("(defun jle-my-lv-bank ").count(), 1);
    let (mut enter, mut inside, mut code) = (Vec::new(), Vec::new(), String::new());
    zone_forms(
      "can-fire",
      "city1",
      "my-lv",
      &mut enter,
      &mut inside,
      &mut code,
    );
    assert_eq!(
      inside,
      [
        "(sound-play-loop \"can-fire\")",
        "(setting-pers music mode (quote city1))"
      ]
    );
    assert!(enter.is_empty() && code.is_empty());
    // the continue points want the level's bank first
    let z = super::super::zones::Zone {
      music: "jak1-village1".into(),
      ..Default::default()
    };
    let banks = with_level_bank("my-lv", [&z], vec!["a".into(), "b".into(), "c".into()]);
    assert_eq!(banks, [bank_name("my-lv"), "a".into(), "b".into()]);
  }

  #[test]
  fn a_bank_written_as_the_sound_library_reads_it() {
    // a music (a second of a tone, its loop from the middle) and a sound copied from a bank
    let tone: Vec<i16> = (0..48_000)
      .map(|i| ((i as f32 * 0.05).sin() * 9000.0) as i16)
      .collect();
    let mut src = Builder::default();
    src.add_music("m", &tone, &tone, 20_000);
    let mut grain = src.sounds[0].grains[0].clone();
    grain.data[16..20].copy_from_slice(&0u32.to_le_bytes());
    let child = Grain {
      kind: 5,
      delay: 0,
      data: {
        let mut d = [0u8; 32];
        d[12..16].copy_from_slice(&0i32.to_le_bytes());
        d
      },
    };
    let bank = Bank {
      sounds: vec![
        Sound {
          vol: 100,
          group: 4,
          grains: vec![grain],
          user: [3, 40, 0, 0],
          ..Default::default()
        },
        Sound {
          vol: 90,
          grains: vec![child],
          ..Default::default()
        },
      ],
      names: vec![("loop".into(), 0), ("starter".into(), 1)],
      samples: src.samples[..src.samples.len() / 2].to_vec(),
    };
    let mut out = Builder::default();
    out.add_music("jle00000001", &tone, &tone, 20_000);
    let k = out.add_sound(Path::new("x"), &bank, 1, 0);
    out.names.push(("jle00000002".into(), k));
    let file = out.write("jletest");
    // the names as the game looks them up: in capitals
    assert!(file.windows(11).any(|w| w == b"JLE00000001"));
    let back = Bank::read(&file).unwrap();
    // the music, the sound and the sound it starts (copied once), their names, groups, falloff
    assert_eq!(back.sounds.len(), 3);
    assert_eq!(
      back.names,
      [
        ("jle00000001".to_string(), 0),
        ("jle00000002".to_string(), 1)
      ]
    );
    assert_eq!((back.sounds[0].group, back.sounds[0].user[2]), (1, 10));
    assert_eq!(back.sounds[1].grains[0].kind, 5);
    assert_eq!(u32_at(&back.sounds[1].grains[0].data, 12), Some(2));
    assert_eq!((back.sounds[2].group, back.sounds[2].user[1]), (4, 40));
    // the music's two tones, left and right, looping; the copied sample once round
    let tones = back.tones(0, 0);
    assert_eq!((tones.len(), tones[0].pan, tones[1].pan), (2, 270, 90));
    assert!(back.loops(0) && back.loops(1));
    let s = back.sample(tones[0].sample);
    assert_eq!(s.len() % 16, 0);
    assert_eq!(
      decode_blocks(s).len(),
      48_000 + 20,
      "the loop on blocks of 28"
    );
  }

  #[test]
  fn a_level_bank_without_its_sounds() {
    let dir = std::env::temp_dir().join("jle-game-audio-test");
    let _ = std::fs::create_dir_all(&dir);
    let z = super::super::zones::Zone {
      sound: "jak1-no-such-sound".into(),
      ..Default::default()
    };
    // what is not found is said, no bank
    let mut files = Vec::new();
    let missing = write_level_bank("lv", [&z], &dir, &mut files);
    assert_eq!(missing.len(), 1);
    assert!(files.is_empty() && bank_files(&dir).is_empty());
    // Jak 3's sounds only: no bank, the one of an export before taken away; no README part
    let old = dir.join(format!("{}.SBK", bank_name("lv").to_uppercase()));
    std::fs::write(&old, b"x").unwrap();
    assert_eq!(bank_files(&dir), [old.clone()]);
    let none = super::super::zones::Zone::default();
    assert!(write_level_bank("lv", [&none], &dir, &mut files).is_empty());
    assert!(!old.exists() && readme_part(&files, "x/").is_empty());
    let part = readme_part(&["a/JLE12345.SBK".into()], "custom_assets/jak3/levels/lv/");
    assert!(
      part.contains("`custom_assets/jak3/levels/lv/JLE12345.SBK`")
        && part.contains("out/jak3/iso/")
    );
  }

  /// The other games' choices and a level's bank from their discs:
  /// JLE_PREFS_DIR=<a folder> with game_installs, or the settings: cargo test game_audio -- --ignored
  #[test]
  #[ignore]
  fn the_other_games_sounds() {
    crate::prefs::Prefs::get().load();
    for game in K_GAMES {
      let Some(c) = choices(game) else {
        eprintln!("{game}: no disc");
        continue;
      };
      eprintln!(
        "{game}: {} musics, {} ambient loops",
        c.musics.len(),
        c.sounds.len()
      );
      assert!(c.musics.len() > 10 && c.sounds.len() > 50);
    }
    let Some(c) = choices("jak1") else { return };
    let ocean = c.sounds.iter().find(|s| s.name == "jak1-ocean-bg").unwrap();
    assert_eq!(ocean.level, "training");
    let t = std::time::Instant::now();
    let wanted = vec![
      ("sound".to_string(), "jak1-ocean-bg".to_string()),
      ("music".to_string(), "jak1-village1".to_string()),
    ];
    let (bytes, missing) = level_bank(&wanted, "jletest");
    assert!(missing.is_empty(), "{missing:?}");
    let bytes = bytes.unwrap();
    eprintln!(
      "bank: {} bytes in {:.1} s",
      bytes.len(),
      t.elapsed().as_secs_f32()
    );
    let back = Bank::read(&bytes).unwrap();
    assert!(back.loops(0) && back.loops(1));
    if let Ok(out) = std::env::var("JLE_BANK_OUT") {
      std::fs::write(out, &bytes).unwrap();
    }
    assert!(preview("jak1-ocean-bg").unwrap().unwrap().len() > 1000);
    if let Ok(dir) = std::env::var("JLE_PREVIEW_OUT") {
      for v in [
        "jak1-ocean-bg",
        "jak2-forest-brook",
        "jak1-village1",
        "jak2-city1",
      ] {
        std::fs::write(
          Path::new(&dir).join(format!("{v}.wav")),
          preview(v).unwrap().unwrap(),
        )
        .unwrap();
      }
    }
  }
}
